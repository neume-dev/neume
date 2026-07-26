#![allow(missing_docs)]

use neume_core::Pattern;
use neume_dsl::{denote::denote, elaborate, parse, unparse};
use neume_output::write_midi;

use crate::{FixtureRow, Surface, row, supported, unsupported};

pub(crate) fn satb_counterpoint() -> FixtureRow {
    const SOURCE: &str = "\
@bars 2
use org.neume.traditions.counterpoint exposing [frame, ranges, anchor, satb_plan, transpose, satb]
bus choir : synth 'default'
domains = ranges(bass=[48, 48], tenor=[55, 55], alto=[60, 62], soprano=[64, 67])
plan = satb_plan([frame([0, 4, 7]), frame([0, 7, 11])], ranges=domains, anchors=[anchor(:bass, 0, 48), anchor(:tenor, 0, 55), anchor(:soprano, 0, 64), anchor(:bass, 1, 48), anchor(:tenor, 1, 55), anchor(:soprano, 1, 67)], rules=:chorale, motion_weight=2, maximum_candidates=32) |> transpose(semitones=0)
realized = realize(plan, with=satb(), seed=17)
voice ensemble on choir = realized
";
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let program = parse(SOURCE).expect("counterpoint source parses");
    let expanded = elaborate(&program, root.packages()).expect("counterpoint source elaborates");
    assert!(
        expanded
            .canonical()
            .contains("neume.counterpoint.transform.transpose")
    );
    assert!(
        !denote(&program)
            .expect("counterpoint AST denotes")
            .vertices
            .is_empty()
    );
    let formatted = unparse(&program);
    let reparsed = parse(&formatted).expect("canonical counterpoint source reparses");
    assert_eq!(formatted, unparse(&reparsed));

    let schedule = root
        .schedule(&program)
        .expect("counterpoint plan realizes and schedules");
    let pattern = Pattern::from_events(
        schedule
            .voices
            .values()
            .flat_map(|voice| voice.events().iter().copied()),
        "cross-theory-satb",
    );
    assert_eq!(pattern.len(), 8);
    let selected = schedule.materializations["realized"].segments()[0]
        .plan()
        .realization();
    let concrete_voice = selected
        .traces()
        .first()
        .expect("SATB result traces a concrete voice")
        .concrete_entity_id();
    let inspection = neume_cli::inspect::render_provenance(
        selected,
        Some(concrete_voice),
        neume_cli::inspect::InspectDetail::Expanded,
    )
    .expect("retained SATB realization inspects");
    for evidence in [
        "package=org.neume.traditions.counterpoint@1.0.0",
        "notes",
        "tradition",
        "correspondence=",
    ] {
        assert!(
            inspection.contains(evidence),
            "SATB inspection omitted `{evidence}`:\n{inspection}"
        );
    }
    let directory = tempfile::tempdir().expect("temporary render directory");
    write_midi(
        &pattern,
        &directory.path().join("satb.mid"),
        120.0,
        480,
        "cross-theory-satb",
        &[],
        None,
    )
    .expect("scheduled SATB MIDI serializes");
    let direct_runtime = satb_spectral_runtime::run_satb();
    assert_eq!(direct_runtime.rendered_events, 4);
    assert!(direct_runtime.inspection.contains("candidate"));

    row(
        "satb_counterpoint",
        "Four-part contrapuntal realization with global voice-leading",
        [
            supported(
                Surface::Parse,
                "neume_dsl::parse accepts concise frames, ranges, anchors, plans, transforms, and realization",
            ),
            supported(
                Surface::Elaborate,
                "the public counterpoint PackageDefinition resolves every package-owned component",
            ),
            supported(
                Surface::Denote,
                "the parsed counterpoint program denotes to a non-empty panproto schema",
            ),
            supported(
                Surface::Transform,
                "the registered typed transposition evaluates during package elaboration",
            ),
            supported(
                Surface::Realize,
                "CounterpointPlan reuses registered candidates, hard constraints, anchors, and exact path policy",
            ),
            supported(
                Surface::Schedule,
                "the generic scheduler consumes two retained four-voice materialization plans",
            ),
            supported(
                Surface::Unparse,
                "the counterpoint AST unparses to canonical Neume source",
            ),
            supported(
                Surface::Reparse,
                "canonical counterpoint source reparses and formats idempotently",
            ),
            supported(
                Surface::Render,
                "scheduled four-channel SATB events serialize through neume-output",
            ),
            supported(
                Surface::Inspect,
                "retained SATB results expose package, selected notes, tradition, transform, trace, and correspondence evidence",
            ),
        ],
    )
}

pub(crate) fn spectral_row() -> FixtureRow {
    let evidence = satb_spectral_runtime::run_spectral();
    assert_eq!(evidence.rendered_events, 3);
    assert!(evidence.inspection.contains("selected path"));

    row(
        "ratio_spectral",
        "Exact-ratio lattice sonority with explicit MIDI approximation target",
        [
            unsupported(
                Surface::Parse,
                "neume-spectral has no PackageDefinition notation or DSL adapter",
            ),
            unsupported(
                Surface::Elaborate,
                "SpectralRealizationPlan is a Rust API and has no generic package component contract",
            ),
            supported(
                Surface::Denote,
                "the spectral request carries a canonical abstract ratio-sonority diagram",
            ),
            supported(
                Surface::Transform,
                "FreeAbelian lattice realization and retuning preserve exact rational structure",
            ),
            supported(
                Surface::Realize,
                "capability-aware spectral generators select an explicit MIDI approximation candidate",
            ),
            unsupported(
                Surface::Schedule,
                "no spectral StructuralRealizationBoundary is installed in the DSL scheduler",
            ),
            unsupported(
                Surface::Unparse,
                "without spectral DSL notation there is no package source form to unparse",
            ),
            unsupported(
                Surface::Reparse,
                "without spectral DSL notation there is no canonical source form to reparse",
            ),
            supported(
                Surface::Render,
                "MidiApproximationMaterializer output serializes through neume-output",
            ),
            supported(
                Surface::Inspect,
                "generic selected-path and provenance inspectors consume spectral artifacts",
            ),
        ],
    )
}

mod satb_spectral_runtime {
    // Kept in a child module so the large set of realization carrier imports
    // cannot obscure the matrix declarations above.
    include!("satb_spectral_runtime.inc.rs");
}
