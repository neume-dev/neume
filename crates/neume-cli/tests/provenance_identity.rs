//! Property tests for semantic identity across user-facing pipeline stages.
//!
//! Assertions deliberately name the first pipeline boundary being checked.
//! A regression therefore reports where identity first diverged instead of
//! merely comparing two final artifacts.

#![allow(missing_docs)]

use std::collections::BTreeMap;
use std::fmt::Debug;

use neume_core::{MidiEvent, Pattern};
use neume_dsl::{ExpandedProgram, Schedule, elaborate, parse, unparse};
use neume_foreign::Language;
use neume_foreign::views::{emit_view, parse_view};
use neume_realize::{MaterializationUse, OutputReference};

const SOURCE: &str = "\
@bpm 108
@bars 2
use org.neume.tonal.western exposing [chord_symbol, plr, keyboard_voicing_plan]
bus synth : synth 'default'
plan = keyboard_voicing_plan([chord_symbol('C'), chord_symbol('C') |> plr(generator=:parallel, spelling=:flats)], texture=:shell, low=40, high=76, voices=3, doubling=:none, maximum_candidates=16)
voice lead on synth = plan
";

const IDENTITY_PRESERVING_VIEWS: [Language; 3] =
    [Language::Abc, Language::SuperCollider, Language::Csound];
const PRESERVED_EXPORT_KINDS: [&str; 6] = [
    "render_derivation",
    "artifact_digest",
    "bridge_invocation",
    "crate_version",
    "transform_application",
    "schema_colimit",
];

#[test]
fn formatting_and_view_changes_preserve_elaborated_core_identity() {
    let root = at_stage("composition-root", neume_cli::composition::standard());
    let original_program = at_stage("parse/original", parse(SOURCE));
    let original_core = at_stage(
        "elaboration/original",
        elaborate(&original_program, root.packages()),
    );
    let original_ids = core_ids(&original_core);
    assert!(
        !original_ids.is_empty(),
        "identity first lost at stage `elaboration/original`: no core identities were emitted"
    );

    let formatted = unparse(&original_program);
    let formatted_program = at_stage("format/reparse", parse(&formatted));
    let formatted_core = at_stage(
        "format/elaboration",
        elaborate(&formatted_program, root.packages()),
    );
    same(
        "format",
        &original_core.canonical(),
        &formatted_core.canonical(),
    );
    same(
        "format/core-identity",
        &original_ids,
        &core_ids(&formatted_core),
    );

    let canonical_view = at_stage(
        "view/neume-project",
        parse_view(Language::Neume, &formatted),
    );
    assert!(
        !canonical_view.voices.is_empty() && !canonical_view.complement.is_empty(),
        "identity first lost at stage `view/neume-project`: fixture no longer exercises both voice and complement carriers"
    );

    for language in IDENTITY_PRESERVING_VIEWS {
        let foreign = at_stage(
            &format!("view/{language:?}/emit"),
            emit_view(language, &canonical_view),
        );
        let recovered = at_stage(
            &format!("view/{language:?}/recover"),
            parse_view(language, &foreign),
        );
        same(
            &format!("view/{language:?}/semantic-identity"),
            &canonical_view,
            &recovered,
        );

        let recovered_neume = at_stage(
            &format!("view/{language:?}/return-to-neume"),
            emit_view(Language::Neume, &recovered),
        );
        let recovered_program = at_stage(
            &format!("view/{language:?}/reparse"),
            parse(&recovered_neume),
        );
        let recovered_core = at_stage(
            &format!("view/{language:?}/elaboration"),
            elaborate(&recovered_program, root.packages()),
        );
        same(
            &format!("view/{language:?}/core-identity"),
            &original_ids,
            &core_ids(&recovered_core),
        );
        same(
            &format!("view/{language:?}/canonical-core"),
            &original_core.canonical(),
            &recovered_core.canonical(),
        );
    }
}

#[test]
fn realization_scheduling_and_export_preserve_one_provenance_lineage() {
    let root = at_stage("composition-root", neume_cli::composition::standard());
    let variants = identity_variants();
    let original = at_stage("parse/original", parse(SOURCE));
    let baseline = at_stage("realization/original", root.schedule(&original));
    let baseline_realization = realization_identity(&baseline);
    let baseline_schedule = schedule_identity(&baseline);
    assert!(
        !baseline_realization.is_empty(),
        "identity first lost at stage `realization/original`: no retained materialization"
    );
    verify_provenance_links(&baseline);

    for (name, source) in &variants {
        let program = at_stage(&format!("schedule/{name}/parse"), parse(source));
        let scheduled = at_stage(&format!("schedule/{name}/run"), root.schedule(&program));
        verify_provenance_links(&scheduled);
        same(
            &format!("realization/{name}/identity"),
            &baseline_realization,
            &realization_identity(&scheduled),
        );
        same(
            &format!("scheduling/{name}/identity"),
            &baseline_schedule,
            &schedule_identity(&scheduled),
        );
    }

    export_variants(&variants);
}

fn core_ids(program: &ExpandedProgram) -> Vec<String> {
    program
        .identities
        .iter()
        .map(|identity| identity.core_id.clone())
        .collect()
}

fn identity_variants() -> Vec<(String, String)> {
    let program = at_stage("format/variant-parse", parse(SOURCE));
    let formatted = unparse(&program);
    let canonical_view = at_stage(
        "view/variant-neume-project",
        parse_view(Language::Neume, &formatted),
    );
    let mut variants = vec![("formatted".to_owned(), formatted)];
    for language in IDENTITY_PRESERVING_VIEWS {
        let foreign = at_stage(
            &format!("view/{language:?}/variant-emit"),
            emit_view(language, &canonical_view),
        );
        let recovered = at_stage(
            &format!("view/{language:?}/variant-recover"),
            parse_view(language, &foreign),
        );
        same(
            &format!("view/{language:?}/variant-semantic-identity"),
            &canonical_view,
            &recovered,
        );
        variants.push((
            format!("{language:?}"),
            at_stage(
                &format!("view/{language:?}/variant-return-to-neume"),
                emit_view(Language::Neume, &recovered),
            ),
        ));
    }
    variants
}

#[derive(Debug, PartialEq, Eq)]
struct PlanIdentity {
    binding: String,
    offset_ticks: i64,
    plan_id: String,
    realization_result_id: String,
    provenance: Vec<ProvenanceIdentity>,
}

#[derive(Debug, PartialEq, Eq)]
struct ProvenanceIdentity {
    output: OutputReference,
    output_fingerprint: serde_json::Value,
    abstract_entities: Vec<String>,
    concrete_entity: String,
    transform_step_id: String,
    correspondence_id: String,
    derivation_node_id: String,
    request_id: String,
    result_id: String,
    decisions: serde_json::Value,
}

fn realization_identity(schedule: &Schedule) -> Vec<PlanIdentity> {
    schedule
        .materializations
        .iter()
        .flat_map(|(binding, materialization)| {
            materialization.segments().iter().map(|segment| {
                let plan = segment.plan();
                PlanIdentity {
                    binding: binding.clone(),
                    offset_ticks: segment.offset_ticks(),
                    plan_id: plan.id().to_string(),
                    realization_result_id: plan.realization_result_id().to_string(),
                    provenance: plan
                        .provenance()
                        .iter()
                        .map(|provenance| ProvenanceIdentity {
                            output: provenance.output(),
                            output_fingerprint: at_stage(
                                "realization/provenance-output-fingerprint",
                                serde_json::to_value(provenance.output_fingerprint()),
                            ),
                            abstract_entities: provenance
                                .abstract_entities()
                                .iter()
                                .map(ToString::to_string)
                                .collect(),
                            concrete_entity: provenance.concrete_entity().to_string(),
                            transform_step_id: provenance.transform_step_id().to_string(),
                            correspondence_id: provenance.correspondence_id().to_string(),
                            derivation_node_id: provenance.derivation_node_id().to_string(),
                            request_id: provenance.request_id().to_string(),
                            result_id: provenance.result_id().to_string(),
                            decisions: at_stage(
                                "realization/provenance-decisions",
                                serde_json::to_value(provenance.decisions()),
                            ),
                        })
                        .collect(),
                }
            })
        })
        .collect()
}

#[derive(Debug, PartialEq)]
struct ScheduleIdentity {
    voices: BTreeMap<String, Pattern<MidiEvent>>,
    materialized_patterns: BTreeMap<String, Pattern<MidiEvent>>,
}

fn schedule_identity(schedule: &Schedule) -> ScheduleIdentity {
    ScheduleIdentity {
        voices: schedule.voices.clone(),
        materialized_patterns: schedule
            .materializations
            .iter()
            .map(|(binding, materialization)| (binding.clone(), materialization.pattern().clone()))
            .collect(),
    }
}

fn verify_provenance_links(schedule: &Schedule) {
    for (binding, materialization) in &schedule.materializations {
        for segment in materialization.segments() {
            let plan = segment.plan();
            assert!(
                !plan.provenance().is_empty(),
                "identity first lost at stage `realization/{binding}/provenance`: plan has no output provenance"
            );
            for provenance in plan.provenance() {
                same(
                    &format!("realization/{binding}/result-link"),
                    &plan.realization_result_id(),
                    &provenance.result_id(),
                );
            }
            for usage in [
                MaterializationUse::Playback,
                MaterializationUse::OfflineRender,
                MaterializationUse::Export,
                MaterializationUse::Highlighting,
            ] {
                same(
                    &format!("realization/{binding}/{usage:?}-plan"),
                    &plan.id(),
                    &plan.for_use(usage).id(),
                );
            }
            let shared = segment.shared_plan();
            same(
                &format!("scheduling/{binding}/retained-plan"),
                &plan.id(),
                &shared.id(),
            );
        }
    }
}

fn export_variants(variants: &[(String, String)]) {
    use neume_cli::export::{ExportArgs, Format};

    let directory = tempfile::tempdir().expect("temporary export directory");
    let input = directory.path().join("identity.neu");
    let output = directory.path().join("identity.mid");
    let history_directory = directory.path().join("history");
    let args = ExportArgs {
        input: input.to_string_lossy().into_owned(),
        output: output.clone(),
        format: Format::Midi,
        bpm: None,
        ppq: None,
        track_name: "lead".to_owned(),
        provenance: Some(history_directory.clone()),
    };
    let mut expected_bytes: Option<Vec<u8>> = None;
    let mut expected_export_identity = None;
    let sources =
        std::iter::once(("original".to_owned(), SOURCE.to_owned())).chain(variants.iter().cloned());

    for (name, source) in sources {
        at_stage(
            &format!("export/{name}/write-source"),
            std::fs::write(&input, source),
        );
        at_stage(
            &format!("export/{name}/render"),
            neume_cli::export::run(&args),
        );
        let bytes = at_stage(
            &format!("export/{name}/read-artifact"),
            std::fs::read(&output),
        );
        assert!(
            !bytes.is_empty(),
            "identity first lost at stage `export/{name}/artifact`: MIDI output is empty"
        );
        if let Some(expected) = &expected_bytes {
            same(&format!("export/{name}/artifact-bytes"), expected, &bytes);
        } else {
            expected_bytes = Some(bytes);
        }

        let history = at_stage(
            &format!("export/{name}/open-provenance"),
            neume_history::History::open(&history_directory),
        );
        let revisions = at_stage(
            &format!("export/{name}/provenance-revisions"),
            history.revisions(),
        );
        assert!(
            !revisions.is_empty(),
            "identity first lost at stage `export/{name}/provenance`: no revision was committed"
        );
        let head = at_stage(&format!("export/{name}/provenance-head"), history.head())
            .expect("provenance history has a head");
        let schema = at_stage(
            &format!("export/{name}/provenance-schema"),
            history.schema_at(head),
        );
        let identity = schema
            .vertices
            .iter()
            .filter(|(_, vertex)| PRESERVED_EXPORT_KINDS.contains(&vertex.kind.as_ref()))
            .map(|(id, vertex)| {
                let mut constraints = schema
                    .constraints
                    .get(id)
                    .into_iter()
                    .flatten()
                    .map(|constraint| {
                        (
                            constraint.sort.as_ref().to_owned(),
                            constraint.value.clone(),
                        )
                    })
                    .collect::<Vec<_>>();
                constraints.sort();
                (
                    id.as_ref().to_owned(),
                    (vertex.kind.as_ref().to_owned(), constraints),
                )
            })
            .collect::<BTreeMap<_, _>>();
        if let Some(expected) = &expected_export_identity {
            same(
                &format!("export/{name}/derivation-identity"),
                expected,
                &identity,
            );
        } else {
            assert!(
                schema.vertices.values().any(|vertex| {
                    matches!(
                        vertex.kind.as_ref(),
                        "artifact_digest" | "render_derivation"
                    )
                }),
                "identity first lost at stage `export/original/provenance-schema`: derivation and digest were not committed"
            );
            expected_export_identity = Some(identity);
        }
    }
}

fn at_stage<T, E: Debug>(stage: &str, result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| {
        panic!("identity first lost at stage `{stage}`: {error:#?}");
    })
}

fn same<T: Debug + PartialEq>(stage: &str, expected: &T, actual: &T) {
    assert_eq!(
        expected, actual,
        "identity first diverged at stage `{stage}`"
    );
}
