//! End-to-end coverage for package-aware scheduling at the application root.

use std::path::PathBuf;

use neume_live::Clip;

fn gis_walk() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/gis_walk.neu")
}

#[test]
fn gis_walk_reaches_schedule_and_live_session_through_one_root() {
    let loaded = neume_cli::source::load_program(&gis_walk()).expect("GIS example loads");
    let schedule =
        neume_cli::composition::schedule(&loaded.program).expect("typed PLR plan schedules");
    let materialization = schedule
        .materializations
        .get("keyboard_plan")
        .expect("typed plan is retained");
    assert_eq!(materialization.segments().len(), 4);
    assert_eq!(schedule.voices["pads"].len(), 16);
    assert_eq!(schedule.voices["pads"].duration_ticks(), 7_680);

    let session = neume_cli::source::session_from_program(&loaded.program, "gis-walk")
        .expect("the same composition root builds the live session");
    let pads = session
        .tracks
        .iter()
        .position(|track| track.name == "pads")
        .expect("pads track exists");
    match session.clip(pads, 0).expect("pads audition clip exists") {
        Clip::Midi { pattern, .. } => {
            assert_eq!(pattern.len(), 16);
            assert_eq!(pattern.duration_ticks(), 7_680);
        }
        other => panic!("expected MIDI pads clip, got {other:?}"),
    }
}
