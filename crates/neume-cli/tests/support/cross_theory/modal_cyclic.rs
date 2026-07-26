#![allow(missing_docs)]

use neume_cat::Operad;
use neume_cat::instances::ensemble_operad::{EnsembleOp, EnsembleOperad};
use neume_core::{CycleForm, MidiEvent, Pattern, StrokeClass};
use neume_cyclic::{
    BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
    DensityLevel, cyclic_package_contract, realize,
};
use neume_dsl::{denote::denote, elaborate, parse, unparse};
use neume_modal::{analyze_route, decode_route, pedagogical_yaman, pedagogical_yaman_opening};
use neume_output::write_midi;
use neume_pattern_transform::ModalNeighborResolver;
use neume_structure::{
    DeterministicSeedPath, ModelContextRequirements, ModelRef, MusicalContext, TemporalContext,
    TheoryRef,
};

use crate::{ExecutedFixtureRow, ExecutionLedger, Surface, row, supported};

pub(crate) fn modal_row() -> ExecutedFixtureRow {
    const SOURCE: &str =
        include_str!("../../../../../examples/book/directional-yaman/pedagogical-opening.neu");
    let mut execution = ExecutionLedger::default();
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let program = execution.probe(Surface::Parse, || {
        parse(SOURCE).expect("directional modal source parses")
    });
    let expanded = execution.probe(Surface::Elaborate, || {
        elaborate(&program, root.packages()).expect("modal source elaborates")
    });
    execution.probe(Surface::Transform, || {
        assert!(
            expanded
                .canonical()
                .contains("neume.modal.transform.target_fixed_midi")
        );
    });
    execution.probe(Surface::Denote, || {
        assert!(
            !denote(&program)
                .expect("directional modal source denotes")
                .vertices
                .is_empty()
        );
    });
    let formatted = execution.probe(Surface::Unparse, || unparse(&program));
    execution.probe(Surface::Reparse, || {
        assert_eq!(
            formatted,
            unparse(&parse(&formatted).expect("canonical modal source reparses"))
        );
    });
    let schedule = execution.probe(Surface::Schedule, || {
        root.schedule(&program)
            .expect("directional modal plan realizes and schedules")
    });
    let pattern = schedule.voices["yaman_opening"].clone();
    assert_eq!(pattern.events().len(), 16);
    let result = execution.probe(Surface::Realize, || {
        schedule.materializations["rendered"].segments()[0]
            .plan()
            .realization()
    });
    execution.probe(Surface::Inspect, || {
        let realized_text = neume_cli::inspect::render_provenance(
            result,
            None,
            neume_cli::inspect::InspectDetail::Expanded,
        )
        .expect("retained modal realization inspects");
        for evidence in [
            "tradition.hindustani.yaman.pedagogical",
            "approach.Ga.through.Re",
            "descending",
            "madhya.to.tara",
            "cadence.n.R.S",
            "discrete_positions",
        ] {
            assert!(
                realized_text.contains(evidence),
                "modal inspection omitted `{evidence}`:\n{realized_text}"
            );
        }
    });
    execution.probe(Surface::Render, || render_midi(&pattern, "modal"));

    let framework = pedagogical_yaman().expect("Yaman framework builds");
    let route = pedagogical_yaman_opening().expect("Yaman opening builds");
    let context = modal_context();
    let analyzed = analyze_route(&context, &framework, &route).expect("modal route analyzes");
    assert_eq!(
        decode_route(analyzed.projection().diagram()).expect("modal projection decodes"),
        route
    );
    let carrier = framework
        .directed_sub_gis()
        .expect("directional sub-GIS builds");
    assert_ne!(
        framework.neighbor(69, 1),
        framework.neighbor(69, -1),
        "modal transform must retain direction"
    );
    assert!(!format!("{carrier:?}").is_empty());
    assert!(
        analyzed
            .projection()
            .diagram()
            .entities()
            .all(|entity| entity.kind().as_str() == "neume.modal.entity.route_movement")
    );
    let diagram_text = neume_cli::inspect::render_diagram(
        analyzed.projection().diagram(),
        neume_cli::inspect::InspectDetail::Expanded,
        "modal",
    );
    let analysis_text = neume_cli::inspect::render_analysis(
        analyzed.analysis(),
        neume_cli::inspect::InspectDetail::Expanded,
    );
    assert!(diagram_text.contains("route_movement"));
    assert!(analysis_text.contains("neume.modal.route_admissibility"));
    let anti_western = format!(
        "{:?}{:?}",
        analyzed.projection().diagram(),
        analyzed.analysis()
    )
    .to_lowercase();
    assert!(!anti_western.contains("chord quality"));

    row(
        "directional_modal",
        "Directional modal route with register-aware positions",
        [
            supported(
                Surface::Parse,
                "neume_dsl::parse accepts concise framework, route, target, and realization notation",
            ),
            supported(
                Surface::Elaborate,
                "the public modal PackageDefinition resolves constructors, target transform, and realizer",
            ),
            supported(
                Surface::Denote,
                "project_route denotes every movement into canonical entities, relations, and regions",
            ),
            supported(
                Surface::Transform,
                "DirectionalFramework supplies both a directed sub-GIS and ModalNeighborResolver",
            ),
            supported(
                Surface::Realize,
                "the modal realizer preserves framework, approach, direction, register, cadence, gesture, and policy evidence",
            ),
            supported(
                Surface::Schedule,
                "the installed modal StructuralRealizationBoundary feeds retained MIDI materialization to the generic scheduler",
            ),
            supported(
                Surface::Unparse,
                "the directional modal source unparses to canonical Neume",
            ),
            supported(
                Surface::Reparse,
                "canonical directional modal source reparses and formats idempotently",
            ),
            supported(
                Surface::Render,
                "the fixed-MIDI modal materialization serializes through neume-output",
            ),
            supported(
                Surface::Inspect,
                "retained provenance exposes framework, approach, direction, register, cadence, gesture policy, trace, and correspondence",
            ),
        ],
    )
    .with_execution(execution)
}

pub(crate) fn cyclic_row() -> ExecutedFixtureRow {
    const SOURCE: &str =
        include_str!("../../../../../examples/book/cyclic-interlocking/cycle-flower.neu");
    let mut execution = ExecutionLedger::default();
    let root = neume_cli::composition::standard().expect("bundled composition root builds");
    let program = execution.probe(Surface::Parse, || {
        parse(SOURCE).expect("cycle flower source parses")
    });
    let expanded = execution.probe(Surface::Elaborate, || {
        elaborate(&program, root.packages()).expect("cycle flower elaborates")
    });
    execution.probe(Surface::Transform, || {
        assert!(
            expanded
                .canonical()
                .contains("neume.cyclic.constructor.pointed_cycle")
        );
    });
    execution.probe(Surface::Denote, || {
        assert!(
            !denote(&program)
                .expect("cycle flower denotes")
                .vertices
                .is_empty()
        );
    });
    let formatted = execution.probe(Surface::Unparse, || unparse(&program));
    execution.probe(Surface::Reparse, || {
        assert_eq!(
            formatted,
            unparse(&parse(&formatted).expect("canonical cycle flower reparses"))
        );
    });
    let schedule = execution.probe(Surface::Schedule, || {
        root.schedule(&program)
            .expect("cycle flower realizes and schedules")
    });
    let scheduled = schedule.voices["cycle_flower"].clone();
    assert_eq!(scheduled.events().len(), 168);
    let scheduled_result = execution.probe(Surface::Realize, || {
        schedule.materializations["rendered"].segments()[0]
            .plan()
            .realization()
    });
    let role_entity = scheduled_result
        .concrete()
        .entities()
        .find(|entity| entity.kind().as_str() == "neume.cyclic.complementary_role")
        .expect("cyclic result has a complementary role")
        .id();
    execution.probe(Surface::Inspect, || {
        let scheduled_inspection = neume_cli::inspect::render_provenance(
            scheduled_result,
            Some(role_entity),
            neume_cli::inspect::InspectDetail::Expanded,
        )
        .expect("scheduled cyclic provenance inspects");
        for evidence in [
            "bronze-flower-source",
            "owned_phases",
            "half-density",
            "cycle_anchor",
            "maximum_parts",
        ] {
            assert!(
                scheduled_inspection.contains(evidence),
                "cyclic inspection omitted `{evidence}`:\n{scheduled_inspection}"
            );
        }
    });
    execution.probe(Surface::Render, || render_midi(&scheduled, "cyclic-dsl"));

    let plan = cyclic_plan();
    let realized = realize(&plan, 0xC1C1_E123).expect("cyclic ensemble realizes");
    assert_eq!(realized.role_patterns().len(), 4);
    assert!(!realized.combined().is_empty());
    assert!(!realized.structural().correspondence().branches().is_empty());
    let contract = cyclic_package_contract().expect("cyclic contract builds");
    let vocabulary = contract
        .vocabulary
        .object_sorts
        .iter()
        .map(|sort| format!("{} {}", sort.key, sort.description))
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    assert!(!vocabulary.contains("chord"));
    assert!(!vocabulary.contains("root quality"));
    let inspected = neume_cli::inspect::render_provenance(
        realized.structural(),
        None,
        neume_cli::inspect::InspectDetail::Expanded,
    )
    .expect("cyclic provenance inspects");
    assert!(inspected.contains("provenance"));
    render_midi(realized.combined(), "cyclic");

    row(
        "cyclic_interlocking",
        "Pointed cycle, hierarchical density, and complementary ensemble roles",
        [
            supported(
                Surface::Parse,
                "neume_dsl::parse accepts pointed cycles, density sections, roles, boundaries, capabilities, and realization",
            ),
            supported(
                Surface::Elaborate,
                "the complete cyclic PackageDefinition resolves every structural constructor and global realizer",
            ),
            supported(
                Surface::Denote,
                "realization request carries an abstract MusicalDiagram for source and boundary roles",
            ),
            supported(
                Surface::Transform,
                "existing density, role-splitting, and punctuation abstractions derive the parts",
            ),
            supported(
                Surface::Realize,
                "the public cyclic realizer globally selects all complementary and boundary roles",
            ),
            supported(
                Surface::Schedule,
                "the installed cyclic StructuralRealizationBoundary feeds retained global materialization to the generic scheduler",
            ),
            supported(
                Surface::Unparse,
                "the cycle flower source unparses to canonical Neume",
            ),
            supported(
                Surface::Reparse,
                "canonical cycle flower source reparses and formats idempotently",
            ),
            supported(
                Surface::Render,
                "the concrete combined MIDI pattern serializes through neume-output",
            ),
            supported(
                Surface::Inspect,
                "retained provenance exposes source identity, phase ownership, density arc, boundary punctuation, capacity, trace, and correspondence",
            ),
        ],
    )
    .with_execution(execution)
}

fn modal_context() -> MusicalContext {
    let theory = TheoryRef::new("neume.modal.theory", "1").expect("theory is valid");
    let model = ModelRef::new(
        &theory,
        "neume.modal.model.directional",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model is valid");
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(900),
    )
    .build()
    .expect("modal context is valid")
}

fn cyclic_plan() -> CyclicEnsemblePlan {
    let cycle = CycleForm::new(
        120,
        vec![4, 4],
        0,
        vec![StrokeClass::Anchor, StrokeClass::Stressed],
    )
    .expect("cycle is valid");
    let source = Pattern::from_events(
        [60, 64, 62, 67, 65, 69, 67, 62]
            .into_iter()
            .enumerate()
            .map(|(phase, pitch)| {
                MidiEvent::new(
                    i64::try_from(phase).expect("phase fits") * 120,
                    90,
                    pitch,
                    92,
                    0,
                )
                .expect("source event is valid")
            }),
        "cross-theory-cycle",
    );
    let pair = EnsembleOp::scheme("register_pair", ["low", "high"]).expect("outer roles");
    let hands = EnsembleOp::scheme("interlock_pair", ["first", "second"]).expect("inner roles");
    let tree = EnsembleOperad::compose(&pair, &[hands.clone(), hands]);
    let roles = vec![
        ComplementaryRole::with_velocity_ratio("low.first", [0, 4], 0, 4, 5).unwrap(),
        ComplementaryRole::with_velocity_ratio("low.second", [1, 5], 1, 4, 5).unwrap(),
        ComplementaryRole::new("high.first", [2, 6], 2).unwrap(),
        ComplementaryRole::new("high.second", [3, 7], 3).unwrap(),
    ];
    let form = CycleHierarchy::sections(
        "two-cycle flower",
        vec![CycleSection::new("flower", 2, DensityLevel::one()).unwrap()],
    )
    .unwrap();
    CyclicEnsemblePlan::builder(cycle, source)
        .form(form)
        .roles(tree, roles)
        .boundary(vec![
            BoundaryStroke::new("cycle_anchor", 0, 2, 108, 36, 9).unwrap(),
        ])
        .build()
        .expect("cyclic plan is valid")
}

fn render_midi(pattern: &Pattern<MidiEvent>, stem: &str) {
    let directory = tempfile::tempdir().expect("temporary render directory");
    let path = directory.path().join(format!("{stem}.mid"));
    write_midi(pattern, &path, 120.0, 480, stem, &[], None).expect("MIDI renders");
    assert!(std::fs::metadata(path).expect("rendered file exists").len() > 0);
}
