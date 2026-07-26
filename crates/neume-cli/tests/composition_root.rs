//! End-to-end coverage for package-aware scheduling at the application root.

use std::path::PathBuf;

use neume_live::Clip;

fn gis_walk() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/gis_walk.neu")
}

fn walking_bass() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/walking_bass.neu")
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

#[test]
fn walking_bass_uses_the_package_figuration_boundary() {
    let loaded =
        neume_cli::source::load_program(&walking_bass()).expect("walking-bass example loads");
    let schedule =
        neume_cli::composition::schedule(&loaded.program).expect("walking-bass plan schedules");
    let materialization = schedule
        .materializations
        .get("bass_plan")
        .expect("typed figuration plan is retained");
    assert_eq!(materialization.segments().len(), 3);

    let bass = &schedule.voices["bass"];
    assert_eq!(bass.len(), 12);
    assert_eq!(bass.duration_ticks(), 5_760);
    assert_eq!(
        bass.events()
            .iter()
            .map(neume_core::MidiEvent::start_tick)
            .collect::<Vec<_>>(),
        [
            0, 480, 960, 1_440, 1_920, 2_400, 2_880, 3_360, 3_840, 4_320, 4_800, 5_280
        ]
    );
    assert_eq!(
        bass.events()
            .iter()
            .map(neume_core::MidiEvent::velocity)
            .collect::<Vec<_>>(),
        [104, 92, 92, 64, 104, 92, 92, 64, 104, 92, 92, 64]
    );
    assert_eq!(
        [3, 7, 11].map(|index| bass.events()[index].pitch() % 12),
        [6, 11, 1],
        "each ghosted fourth beat approaches the next package chord chromatically"
    );
}
