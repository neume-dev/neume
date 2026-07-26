//! End-to-end proof that typed tonal structure reaches generic scheduling.

use std::collections::BTreeSet;
use std::path::PathBuf;

use neume_dsl::{ScheduleError, parse, schedule};

#[path = "support/tonal_boundary.rs"]
mod tonal_boundary;

fn source() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/gis_walk.neu");
    std::fs::read_to_string(path).expect("GIS example is readable")
}

#[test]
fn typed_plr_path_uses_global_voicing_and_retains_every_plan() {
    let program = parse(&source()).expect("GIS example parses");
    let schedule = tonal_boundary::schedule(&program).expect("typed tonal boundary schedules");
    let materialization = schedule
        .materializations
        .get("plr_path")
        .expect("typed PLR binding is retained");

    assert_eq!(materialization.segments().len(), 4);
    assert_eq!(
        materialization
            .segments()
            .iter()
            .map(|segment| segment.offset_ticks())
            .collect::<Vec<_>>(),
        [0, 1_920, 3_840, 5_760]
    );
    assert!(
        materialization
            .segments()
            .iter()
            .all(|segment| segment.plan().provenance().len() == 4)
    );

    let pads = &schedule.voices["pads"];
    assert_eq!(pads.len(), 16);
    assert_eq!(
        pads.events()
            .iter()
            .map(neume_core::MidiEvent::channel)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([0])
    );
    assert_eq!(pads.duration_ticks(), 7_680);
}

#[test]
fn legacy_plr_walk_is_rejected_instead_of_materialized_as_fixed_midi() {
    let program = parse(
        "bus synth : synth 'default'\n\
         voice pads on synth = walk pads over :plr from 'C' step { P:1 } every 1 bar\n",
    )
    .expect("legacy source still parses for a clean scheduling diagnostic");
    assert!(matches!(
        schedule(&program),
        Err(ScheduleError::UnschedulableVoiceBody { voice, .. }) if voice == "pads"
    ));
}
