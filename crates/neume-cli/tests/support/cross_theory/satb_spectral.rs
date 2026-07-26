#![allow(missing_docs)]

use neume_core::Pattern;
use neume_dsl::{denote::denote, elaborate, parse, unparse};
use neume_output::write_midi;

use crate::{ExecutedFixtureRow, ExecutionLedger, Surface, row, supported};

pub(crate) fn satb_counterpoint() -> ExecutedFixtureRow {
    const SOURCE: &str = "\
@bars 2
use org.neume.traditions.counterpoint exposing [frame, ranges, anchor, satb_plan, transpose, satb]
bus choir : synth 'default'
domains = ranges(bass=[48, 48], tenor=[55, 55], alto=[60, 62], soprano=[64, 67])
plan = satb_plan([frame([0, 4, 7]), frame([0, 7, 11])], ranges=domains, anchors=[anchor(:bass, 0, 48), anchor(:tenor, 0, 55), anchor(:soprano, 0, 64), anchor(:bass, 1, 48), anchor(:tenor, 1, 55), anchor(:soprano, 1, 67)], rules=:chorale, motion_weight=2, maximum_candidates=32) |> transpose(semitones=0)
realized = realize(plan, with=satb(), seed=17)
voice ensemble on choir = realized
";
    let mut execution = ExecutionLedger::default();
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let program = execution.probe(Surface::Parse, || {
        parse(SOURCE).expect("counterpoint source parses")
    });
    let expanded = execution.probe(Surface::Elaborate, || {
        elaborate(&program, root.packages()).expect("counterpoint source elaborates")
    });
    execution.probe(Surface::Transform, || {
        assert!(
            expanded
                .canonical()
                .contains("neume.counterpoint.transform.transpose")
        );
    });
    execution.probe(Surface::Denote, || {
        assert!(
            !denote(&program)
                .expect("counterpoint AST denotes")
                .vertices
                .is_empty()
        );
    });
    let formatted = execution.probe(Surface::Unparse, || unparse(&program));
    execution.probe(Surface::Reparse, || {
        let reparsed = parse(&formatted).expect("canonical counterpoint source reparses");
        assert_eq!(formatted, unparse(&reparsed));
    });

    let schedule = execution.probe(Surface::Schedule, || {
        root.schedule(&program)
            .expect("counterpoint plan realizes and schedules")
    });
    let pattern = Pattern::from_events(
        schedule
            .voices
            .values()
            .flat_map(|voice| voice.events().iter().copied()),
        "cross-theory-satb",
    );
    assert_eq!(pattern.len(), 8);
    let selected = execution.probe(Surface::Realize, || {
        schedule.materializations["realized"].segments()[0]
            .plan()
            .realization()
    });
    let concrete_voice = selected
        .traces()
        .first()
        .expect("SATB result traces a concrete voice")
        .concrete_entity_id();
    execution.probe(Surface::Inspect, || {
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
    });
    execution.probe(Surface::Render, || {
        let directory = tempfile::tempdir().expect("temporary render directory");
        write_midi(
            &pattern,
            directory.path().join("satb.mid"),
            120.0,
            480,
            "cross-theory-satb",
            &[],
            None,
        )
        .expect("scheduled SATB MIDI serializes");
    });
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
    .with_execution(execution)
}

pub(crate) fn spectral_row() -> ExecutedFixtureRow {
    const SOURCE: &str =
        include_str!("../../../../../examples/book/spectral/inharmonic-breath.neu");
    let mut execution = ExecutionLedger::default();
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let program = execution.probe(Surface::Parse, || {
        parse(SOURCE).expect("spectral source parses")
    });
    let expanded = execution.probe(Surface::Elaborate, || {
        elaborate(&program, root.packages()).expect("spectral source elaborates")
    });
    execution.probe(Surface::Transform, || {
        assert!(
            expanded
                .canonical()
                .contains("neume.spectral.transform.with_retuning")
        );
    });
    execution.probe(Surface::Denote, || {
        assert!(
            !denote(&program)
                .expect("spectral AST denotes")
                .vertices
                .is_empty()
        );
    });
    let formatted = execution.probe(Surface::Unparse, || unparse(&program));
    execution.probe(Surface::Reparse, || {
        let reparsed = parse(&formatted).expect("canonical spectral source reparses");
        assert_eq!(formatted, unparse(&reparsed));
    });
    let schedule = execution.probe(Surface::Schedule, || {
        root.schedule(&program)
            .expect("spectral plan realizes and schedules")
    });
    let pattern = Pattern::from_events(
        schedule
            .voices
            .values()
            .flat_map(|voice| voice.events().iter().copied()),
        "cross-theory-spectral",
    );
    assert_eq!(pattern.len(), 6);
    let result = execution.probe(Surface::Realize, || {
        schedule.materializations["rendered"].segments()[0]
            .plan()
            .realization()
    });
    execution.probe(Surface::Inspect, || {
        let inspection = neume_cli::inspect::render_provenance(
            result,
            None,
            neume_cli::inspect::InspectDetail::Expanded,
        )
        .expect("retained spectral realization inspects");
        for evidence in [
            "org.neume.ratio_spectral@1.0.0",
            "frequency_ratio",
            "signed_error_millicents",
            "midi_12edo_approximation",
        ] {
            assert!(
                inspection.contains(evidence),
                "spectral inspection omitted `{evidence}`:\n{inspection}"
            );
        }
    });
    execution.probe(Surface::Render, || {
        let directory = tempfile::tempdir().expect("temporary render directory");
        write_midi(
            &pattern,
            directory.path().join("spectral.mid"),
            60.0,
            480,
            "cross-theory-spectral",
            &[],
            None,
        )
        .expect("scheduled spectral MIDI serializes");
    });

    row(
        "ratio_spectral",
        "Exact-ratio lattice sonority with explicit MIDI approximation target",
        [
            supported(
                Surface::Parse,
                "neume_dsl::parse accepts concise exact ratios, partials, trajectories, plans, and explicit targets",
            ),
            supported(
                Surface::Elaborate,
                "the public spectral PackageDefinition resolves every exact structural component",
            ),
            supported(
                Surface::Denote,
                "the parsed spectral process denotes to a non-empty panproto schema",
            ),
            supported(
                Surface::Transform,
                "the registered with_retuning transform preserves exact rational source and trajectory values",
            ),
            supported(
                Surface::Realize,
                "capability-aware spectral generators select an explicit MIDI approximation candidate",
            ),
            supported(
                Surface::Schedule,
                "the installed spectral StructuralRealizationBoundary feeds retained MIDI materialization to the generic scheduler",
            ),
            supported(
                Surface::Unparse,
                "the spectral source unparses to canonical Neume",
            ),
            supported(
                Surface::Reparse,
                "canonical spectral source reparses and formats idempotently",
            ),
            supported(
                Surface::Render,
                "scheduled MidiApproximationMaterializer output serializes through neume-output",
            ),
            supported(
                Surface::Inspect,
                "retained results expose exact ratios, explicit target, criterion, signed error, traces, and correspondence",
            ),
        ],
    )
    .with_execution(execution)
}

mod satb_spectral_runtime {
    // Kept in a child module so the large set of realization carrier imports
    // cannot obscure the matrix declarations above.
    include!("satb_spectral_runtime.inc.rs");
}
