//! Read-only structural inspector regressions.

use std::sync::Arc;

use crossterm::event::KeyCode;
use neume_structure::{
    DeterministicSeedPath, Entity, EntityKey, EntityKind, ExtensionPayload, FiniteInterval,
    ModelContextRequirements, ModelRef, MusicalContext, MusicalDiagram, MusicalRegion,
    RegionSupport, TemporalContext, TheoryRef,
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
    app.snapshot.transport.playing = true;
    app.snapshot.transport.tick = 731;
    app.focus = Focus::Ast;
    let program = Arc::clone(app.snapshot.program.as_ref().unwrap());

    app.handle_event(&key(KeyCode::Right));

    assert_eq!(app.structure_view.pane(), StructurePane::Regions);
    assert!(Arc::ptr_eq(
        &program,
        app.snapshot.program.as_ref().unwrap()
    ));
    assert!(app.snapshot.transport.playing);
    assert_eq!(app.snapshot.transport.tick, 731);
}

#[test]
fn structural_refresh_retains_the_composers_selected_page() {
    let mut view = StructureViewState::default();
    view.set_pane(StructurePane::Analyses);
    view.refresh(&[region(0, 480)], &[], None);
    assert_eq!(view.pane(), StructurePane::Analyses);
}
