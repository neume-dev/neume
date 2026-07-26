#![allow(missing_docs)]

#[path = "../../../../neume-package/tests/fixtures/external-tradition/src/lib.rs"]
mod external_echo_package;

use neume_core::Pattern;
use neume_dsl::{compile, denote::denote, elaborate, parse, unparse};
use neume_output::write_midi;
use neume_package::{PackageRegistry, PackageValue, RegistryId};
use neume_serial::{
    decode_ordered_series_value, serial_package_contract, serial_package_definition,
};
use neume_tonal::tonal_package_definition;

use crate::{ExecutedFixtureRow, ExecutionLedger, Surface, row, supported};

use super::echo_runtime;

pub(crate) fn tonal_keyboard() -> ExecutedFixtureRow {
    const SOURCE: &str = "\
@bars 2
use org.neume.tonal.western exposing [chord_symbol, plr, keyboard_voicing_plan]
bus synth : synth 'default'
plan = keyboard_voicing_plan([chord_symbol('C'), chord_symbol('C') |> plr(generator=:parallel, spelling=:flats)], texture=:shell, low=40, high=76, voices=3, doubling=:none, maximum_candidates=16)
voice pads on synth = plan
";
    let mut execution = ExecutionLedger::default();
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let program = execution.probe(Surface::Parse, || {
        parse(SOURCE).expect("tonal source parses")
    });
    let expanded = execution.probe(Surface::Elaborate, || {
        elaborate(&program, root.packages()).expect("tonal source elaborates")
    });
    execution.probe(Surface::Transform, || {
        assert!(expanded.canonical().contains("neume.tonal.transform.plr"));
    });
    execution.probe(Surface::Denote, || {
        let schema = denote(&program).expect("tonal AST denotes");
        assert!(!schema.vertices.is_empty());
    });
    let formatted = execution.probe(Surface::Unparse, || unparse(&program));
    execution.probe(Surface::Reparse, || {
        let reparsed = parse(&formatted).expect("canonical tonal source reparses");
        assert_eq!(formatted, unparse(&reparsed));
    });
    let schedule = execution.probe(Surface::Schedule, || {
        root.schedule(&program)
            .expect("tonal plan realizes and schedules")
    });
    let selected = execution.probe(Surface::Realize, || {
        schedule.materializations["plan"].segments()[0]
            .plan()
            .realization()
    });
    let keyboard_note = selected
        .traces()
        .first()
        .expect("tonal result traces a concrete keyboard note")
        .concrete_entity_id();
    execution.probe(Surface::Inspect, || {
        let inspection = neume_cli::inspect::render_provenance(
            selected,
            Some(keyboard_note),
            neume_cli::inspect::InspectDetail::Expanded,
        )
        .expect("retained tonal realization inspects");
        for evidence in [
            "package=org.neume.tonal.western@1.0.0",
            "source_sonority",
            "soft_policies",
            "neume.tonal.keyboard.policy.voice_leading",
            "neume.tonal.realize.keyboard",
            "correspondence=",
            "chord",
            "notes",
        ] {
            assert!(
                inspection.contains(evidence),
                "tonal inspection omitted `{evidence}`:\n{inspection}"
            );
        }
    });
    let pattern = Pattern::from_events(
        schedule
            .voices
            .values()
            .flat_map(|voice| voice.events().iter().copied()),
        "cross-theory-tonal",
    );
    assert!(!pattern.is_empty());
    execution.probe(Surface::Render, || render_midi(&pattern, "tonal"));

    row(
        "tonal_keyboard",
        "Western tonal keyboard progression",
        [
            supported(
                Surface::Parse,
                "neume_dsl::parse accepts the package-importing source",
            ),
            supported(
                Surface::Elaborate,
                "public tonal PackageDefinition resolves constructors and typed PLR",
            ),
            supported(
                Surface::Denote,
                "the parsed program denotes to a non-empty panproto schema",
            ),
            supported(
                Surface::Transform,
                "typed PLR is invoked during elaboration and remains in canonical core",
            ),
            supported(
                Surface::Realize,
                "ApplicationCompositionRoot selects keyboard candidates through RealizationEngine",
            ),
            supported(
                Surface::Schedule,
                "the generic DSL scheduler consumes retained named materialization plans",
            ),
            supported(
                Surface::Unparse,
                "the AST unparses to canonical Neume source",
            ),
            supported(
                Surface::Reparse,
                "canonical source reparses and formats idempotently",
            ),
            supported(
                Surface::Render,
                "scheduled MIDI events serialize through neume-output",
            ),
            supported(
                Surface::Inspect,
                "the retained selected RealizationResult traces a keyboard note through package, sonority, policy, candidate, transform, and correspondence evidence",
            ),
        ],
    )
    .with_execution(execution)
}

pub(crate) fn serial_row() -> ExecutedFixtureRow {
    const SOURCE: &str = "\
@bars 2
use org.neume.theory.pitch_class_set_serial exposing [ordered_series, series_retrograde, register_path, event_rhythm, realization_plan, ordered_midi]
bus keys : synth 'fm_epiano'
source = ordered_series([0, 1, 4, 2])
row = source |> series_retrograde()
register_target = register_path([60, 64, 67, 72])
timing_target = event_rhythm([0, 240, 600, 960], durations=[180, 300, 180, 420], velocities=[84, 70, 90, 76])
plan = realization_plan(row, source=source, form=:retrograde, parameter=0, partitions=[2, 2], registers=register_target, timing=timing_target)
realized = realize(plan, with=ordered_midi(), seed=23)
voice line on keys = realized
";
    let mut execution = ExecutionLedger::default();
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let program = execution.probe(Surface::Parse, || {
        parse(SOURCE).expect("serial source parses")
    });
    let expanded = execution.probe(Surface::Elaborate, || {
        elaborate(&program, root.packages()).expect("serial source elaborates")
    });
    let encoded = expanded
        .definitions
        .iter()
        .find_map(|(name, expression)| {
            (name == "row")
                .then_some(expression.value.as_ref())
                .flatten()
        })
        .expect("serial transform evaluates structurally");
    execution.probe(Surface::Transform, || {
        assert_eq!(
            decode_ordered_series_value(encoded)
                .expect("ordered series decodes")
                .pitch_classes(),
            &[2, 4, 1, 0]
        );
    });
    execution.probe(Surface::Denote, || {
        assert!(
            !denote(&program)
                .expect("serial program denotes")
                .vertices
                .is_empty()
        );
    });
    let formatted = execution.probe(Surface::Unparse, || unparse(&program));
    execution.probe(Surface::Reparse, || {
        assert_eq!(
            formatted,
            unparse(&parse(&formatted).expect("serial source reparses"))
        );
    });
    let schedule = execution.probe(Surface::Schedule, || {
        root.schedule(&program)
            .expect("explicit serial plan realizes and schedules")
    });
    let pattern = schedule.voices["line"].clone();
    assert_eq!(
        pattern
            .events()
            .iter()
            .map(|event| event.pitch() % 12)
            .collect::<Vec<_>>(),
        [2, 4, 1, 0]
    );
    let result = execution.probe(Surface::Realize, || {
        schedule.materializations["realized"].segments()[0]
            .plan()
            .realization()
    });
    let concrete = result
        .traces()
        .first()
        .expect("serial result traces an ordered event")
        .concrete_entity_id();
    execution.probe(Surface::Inspect, || {
        let inspection = neume_cli::inspect::render_provenance(
            result,
            Some(concrete),
            neume_cli::inspect::InspectDetail::Expanded,
        )
        .expect("retained serial result inspects");
        for evidence in [
            "package=org.neume.theory.pitch_class_set_serial@1.0.0",
            "source_row",
            "realized_row",
            "row_form",
            "partitions",
            "ordered_position",
            "correspondence=",
        ] {
            assert!(
                inspection.contains(evidence),
                "serial inspection omitted `{evidence}`:\n{inspection}"
            );
        }
    });
    execution.probe(Surface::Render, || render_midi(&pattern, "serial"));

    let contract = serial_package_contract().expect("serial contract builds");
    assert!(
        contract
            .vocabulary
            .object_sorts
            .iter()
            .any(|sort| sort.description.contains("no root or chord quality")),
        "serial package must state its root-free carrier"
    );
    let mut mixed =
        PackageRegistry::new(RegistryId::new("test.cross-theory.anti-western").expect("valid id"));
    mixed
        .register(serial_package_definition().expect("serial package builds"))
        .expect("serial package registers");
    let mixed = mixed
        .register(tonal_package_definition().expect("tonal package builds"))
        .expect("tonal package registers");
    let diagnostics = compile(
        "\
use org.neume.theory.pitch_class_set_serial as serial
use org.neume.tonal.western as tonal
row = serial.ordered_series([0, 1, 4, 2])
wrong = row |> tonal.plr(generator=:parallel, spelling=:flats)
",
        &mixed,
    )
    .expect_err("a root-free serial row must not be accepted as a chord");
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code.as_ref() == "dsl.transform-source-mismatch"),
        "unexpected cross-theory diagnostics: {diagnostics:#?}"
    );

    row(
        "pitch_class_serial",
        "Root-free ordered pitch-class series",
        [
            supported(
                Surface::Parse,
                "neume_dsl::parse accepts the serial package source",
            ),
            supported(
                Surface::Elaborate,
                "public serial PackageDefinition constructs and transforms the ordered series",
            ),
            supported(
                Surface::Denote,
                "the serial AST denotes to a non-empty panproto schema",
            ),
            supported(
                Surface::Transform,
                "registered retrograde evaluates to the exact reversed ordered carrier",
            ),
            supported(
                Surface::Realize,
                "an explicit checked plan selects registered register and event-rhythm targets",
            ),
            supported(
                Surface::Schedule,
                "the bundled generic scheduler consumes retained ordered-event materialization",
            ),
            supported(
                Surface::Unparse,
                "the serial AST unparses to canonical source",
            ),
            supported(
                Surface::Reparse,
                "canonical serial source reparses idempotently",
            ),
            supported(
                Surface::Render,
                "the explicit serial MIDI target serializes through neume-output",
            ),
            supported(
                Surface::Inspect,
                "inspection retains source row, derived row form, partition, ordered position, and concrete event identity",
            ),
        ],
    )
    .with_execution(execution)
}

pub(crate) fn external_echo() -> ExecutedFixtureRow {
    const SOURCE: &str = "\
use org.example.echo exposing [construct, reverse]
bus echo : synth 'default'
call = construct('call answer return') |> reverse()
voice response on echo = call
";
    let mut execution = ExecutionLedger::default();
    let mut registry =
        PackageRegistry::new(RegistryId::new("test.cross-theory.echo").expect("valid id"));
    let snapshot = registry
        .register(external_echo_package::definition())
        .expect("downstream package registers");
    let program = execution.probe(Surface::Parse, || {
        parse(SOURCE).expect("external package source parses")
    });
    let expanded = execution.probe(Surface::Elaborate, || {
        elaborate(&program, &snapshot).expect("external package source elaborates")
    });
    let transformed = expanded.definitions[0]
        .1
        .value
        .clone()
        .expect("external transform evaluates structurally");
    execution.probe(Surface::Transform, || {
        assert_eq!(
            transformed,
            PackageValue::List(vec![
                PackageValue::Text("return".to_owned()),
                PackageValue::Text("answer".to_owned()),
                PackageValue::Text("call".to_owned()),
            ])
        );
    });
    execution.probe(Surface::Denote, || {
        assert!(
            !denote(&program)
                .expect("echo source denotes")
                .vertices
                .is_empty()
        );
    });
    let formatted = execution.probe(Surface::Unparse, || unparse(&program));
    execution.probe(Surface::Reparse, || {
        assert_eq!(
            formatted,
            unparse(&parse(&formatted).expect("external source reparses"))
        );
    });
    let scheduled = execution.probe(Surface::Schedule, || {
        echo_runtime::schedule(&program, &snapshot)
    });
    assert_eq!(scheduled.pattern.len(), 3);
    execution.probe(Surface::Realize, || {
        assert!(!scheduled.realization.traces().is_empty());
        assert!(scheduled.realization.concrete().entities().count() > 0);
    });
    execution.probe(Surface::Inspect, || {
        let inspection = neume_cli::inspect::render_provenance(
            &scheduled.realization,
            None,
            neume_cli::inspect::InspectDetail::Expanded,
        )
        .expect("downstream realization provenance inspects");
        assert!(inspection.contains("fixture.echo"));
    });
    execution.probe(Surface::Render, || render_midi(&scheduled.pattern, "echo"));

    row(
        "external_echo",
        "Standalone downstream call-and-response extension",
        [
            supported(
                Surface::Parse,
                "generic Neume syntax parses without fixture-specific grammar",
            ),
            supported(
                Surface::Elaborate,
                "a standalone PackageDefinition installs through the public registry",
            ),
            supported(
                Surface::Denote,
                "the external-package AST denotes through the generic schema path",
            ),
            supported(
                Surface::Transform,
                "the downstream reverse component executes during generic elaboration",
            ),
            supported(
                Surface::Realize,
                "the downstream realizer executes inside its application-owned boundary through RegistrySnapshot::invoke",
            ),
            supported(
                Surface::Schedule,
                "an external StructuralRealizationBoundary feeds a retained plan to the unchanged generic scheduler",
            ),
            supported(
                Surface::Unparse,
                "generic AST unparse needs no package switch",
            ),
            supported(
                Surface::Reparse,
                "canonical downstream source reparses idempotently",
            ),
            supported(
                Surface::Render,
                "realized downstream event records adapt to MIDI and serialize without core switches",
            ),
            supported(
                Surface::Inspect,
                "the external boundary emits standard realization provenance for the generic inspector",
            ),
        ],
    )
    .with_execution(execution)
}

fn render_midi(pattern: &Pattern<neume_core::MidiEvent>, stem: &str) {
    let directory = tempfile::tempdir().expect("temporary render directory");
    let path = directory.path().join(format!("{stem}.mid"));
    write_midi(pattern, &path, 120.0, 480, stem, &[], None).expect("MIDI renders");
    assert!(std::fs::metadata(path).expect("rendered file exists").len() > 0);
}
