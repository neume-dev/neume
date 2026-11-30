//! Read-only structural inspector regressions.

use std::sync::Arc;

use crossterm::event::KeyCode;
use neume_cli::inspect::{InspectDetail, render_analysis};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisInspectionProjection, AnalysisKind,
    AnalysisMethod, AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath,
    Entity, EntityKey, EntityKind, ExtensionPayload, FiniteInterval, ModelContextRequirements,
    ModelRef, MusicalContext, MusicalDiagram, MusicalRegion, PackageRef, RegionSupport,
    TemporalContext, TheoryRef, project_analyses,
};
use neume_tui::event::key;
use neume_tui::structure_view::{StructurePane, StructureViewState};
use neume_tui::{App, Focus};

fn region(start: i64, end: i64) -> MusicalRegion {
    let theory = TheoryRef::new("fixture.structure-view", "1").unwrap();
    let model = ModelRef::new(
        &theory,
        "fixture.structure-view",
        "1",
        ModelContextRequirements::new(),
    )
    .unwrap();
    let context = MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(7),
    )
    .build()
    .unwrap();
    let entity = Entity::new(
        &context,
        EntityKey::new("fixture.voice").unwrap(),
        EntityKind::new("fixture.material").unwrap(),
        ExtensionPayload::new(),
    );
    let entity_id = entity.id();
    let mut builder = MusicalDiagram::builder(&context);
    builder.add_entity(entity).unwrap();
    let diagram = builder.build().unwrap();
    MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(start, end).unwrap()),
        [entity_id],
        [],
    )
    .unwrap()
}

fn analysis(kind: &str, seed: u64) -> Analysis {
    let theory = TheoryRef::new("fixture.structure-view", "1").unwrap();
    let model = ModelRef::new(
        &theory,
        "fixture.structure-view",
        "1",
        ModelContextRequirements::new(),
    )
    .unwrap();
    let context = MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(seed),
    )
    .build()
    .unwrap();
    let entity = Entity::new(
        &context,
        EntityKey::new("fixture.voice").unwrap(),
        EntityKind::new("fixture.material").unwrap(),
        ExtensionPayload::new(),
    );
    let entity_id = entity.id();
    let mut builder = MusicalDiagram::builder(&context);
    builder.add_entity(entity).unwrap();
    let diagram = builder.build().unwrap();
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, 480).unwrap()),
        [entity_id],
        [],
    )
    .unwrap();
    Analysis::new(
        &context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("fixture.frame", "1").unwrap(),
            AnalysisKind::new(kind).unwrap(),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("fixture.authored").unwrap(),
                PackageRef::new("fixture.structure-view", "1").unwrap(),
                [],
                ExtensionPayload::new(),
            )
            .unwrap(),
            AnalysisAuthority::Authored,
            AnalysisStatus::Prescriptive,
        ),
    )
    .unwrap()
}

#[test]
fn live_highlight_is_derived_from_canonical_region_support() {
    let early = region(0, 960);
    let late = region(960, 1_920);
    let early_id = early.id();
    let late_id = late.id();
    let mut view = StructureViewState::default();
    view.refresh(&[early, late], &[], None);

    assert_eq!(view.active_regions(959).collect::<Vec<_>>(), [early_id]);
    assert_eq!(view.active_regions(960).collect::<Vec<_>>(), [late_id]);
}

#[test]
fn switching_structural_pages_does_not_mutate_program_or_transport() {
    neume_tui::widgets::instrument_picker::skip_plugin_scan_for_tests();
    let mut app = App::new();
    app.load_buffer("scratch", "voice lead on synth = \"60 62 64 65\"\n")
        .unwrap();
    app.snapshot.request_playing(true);
    app.snapshot.request_transport_tick(731);
    app.focus = Focus::Ast;
    let program = Arc::clone(app.snapshot.program.as_ref().unwrap());

    app.handle_event(&key(KeyCode::Right));

    assert_eq!(app.structure_view.pane(), StructurePane::Regions);
    assert!(Arc::ptr_eq(
        &program,
        app.snapshot.program.as_ref().unwrap()
    ));
    assert!(app.snapshot.effective_playing());
    assert_eq!(app.snapshot.effective_transport_tick(), 731);
}

#[test]
fn structural_refresh_retains_the_composers_selected_page() {
    let mut view = StructureViewState::default();
    view.set_pane(StructurePane::Analyses);
    view.refresh(&[region(0, 480)], &[], None);
    assert_eq!(view.pane(), StructurePane::Analyses);
}

#[test]
fn cli_and_tui_share_owner_projected_analysis_identity_and_order() {
    let first = analysis("fixture.first", 11);
    let second = analysis("fixture.second", 12);
    let expected = project_analyses(&[second.clone(), first.clone()]);

    let mut view = StructureViewState::default();
    view.refresh(&[], &[second, first.clone()], None);
    assert_eq!(view.analyses(), expected);

    let projected = AnalysisInspectionProjection::from(&first);
    let rendered = render_analysis(&first, InspectDetail::Concise);
    assert!(rendered.contains(&format!("analysis {}", projected.id)));
    assert!(rendered.contains(&format!("region={}", projected.region_id)));
    assert!(rendered.contains(&format!(
        "frame={} kind={} status={:?}",
        projected.frame, projected.kind, projected.status
    )));
    assert!(rendered.contains(&format!(
        "provenance method={} package={}",
        projected.method, projected.package
    )));
}
