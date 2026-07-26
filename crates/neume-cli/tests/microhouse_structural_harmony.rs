//! End-to-end PKG-011 acceptance tests through the production composition root.

use std::collections::BTreeSet;
use std::path::PathBuf;

use neume_core::ticks::BAR;

fn program() -> neume_dsl::Program {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/compositions/microhouse_d_dorian.neu");
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    neume_dsl::parse(&source).unwrap_or_else(|error| panic!("parse {}: {error}", path.display()))
}

fn schedule() -> neume_dsl::Schedule {
    neume_cli::composition::schedule(&program())
        .unwrap_or_else(|error| panic!("realize and schedule microhouse: {error}"))
}

#[test]
fn every_harmonic_role_is_a_traced_tonal_materialization() {
    let schedule = schedule();
    let expected = BTreeSet::from([
        "air_harmony",
        "pad_harmony",
        "stab_half_harmony",
        "stab_harmony",
    ]);
    assert_eq!(
        schedule
            .materializations
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        expected
    );
    for (binding, positions) in [
        ("pad_harmony", 16),
        ("air_harmony", 16),
        ("stab_harmony", 16),
        ("stab_half_harmony", 8),
    ] {
        let materialization = &schedule.materializations[binding];
        assert_eq!(materialization.segments().len(), positions);
        assert!(
            materialization
                .segments()
                .iter()
                .all(|segment| !segment.plan().provenance().is_empty()),
            "{binding} lost output provenance"
        );
    }
}

#[test]
fn structural_harmony_preserves_the_reviewed_128_bar_arrangement() {
    let schedule = schedule();
    assert_eq!(schedule.voices["pad"].duration_ticks(), 128 * BAR);
    assert_eq!(schedule.voices["pad_air"].duration_ticks(), 128 * BAR);

    for (voice, entry_bar) in [("pad_air", 16), ("stab", 24), ("pad", 32)] {
        let entry_tick = entry_bar * BAR;
        let first = schedule.voices[voice]
            .events()
            .iter()
            .find(|event| event.start_tick() >= entry_tick)
            .unwrap_or_else(|| panic!("{voice} has no entry event"));
        assert!(
            first.start_tick() < (entry_bar + 1) * BAR,
            "{voice} missed its reviewed entry bar"
        );
        assert!(
            first.velocity() <= 10,
            "{voice} no longer enters at its fade floor"
        );
        assert!(
            schedule.voices[voice]
                .events()
                .iter()
                .any(|event| event.start_tick() >= 127 * BAR),
            "{voice} ends before the reviewed outro"
        );
    }

    for break_bar in [48, 96] {
        let low = break_bar * BAR;
        let high = (break_bar + 8) * BAR;
        assert!(
            schedule.voices["stab"]
                .events()
                .iter()
                .all(|event| event.start_tick() < low || event.start_tick() >= high),
            "stab survived breakdown at bar {break_bar}"
        );
        for floor in ["sub", "pad", "pad_air"] {
            assert!(
                schedule.voices[floor]
                    .events()
                    .iter()
                    .any(|event| low <= event.start_tick() && event.start_tick() < high),
                "{floor} dropped out during breakdown at bar {break_bar}"
            );
        }
    }
}

#[test]
fn production_session_uses_the_package_aware_composition_boundary() {
    let session = neume_cli::source::session_from_program(&program(), "microhouse")
        .expect("realize structural harmony and build live session");

    for voice in ["sub", "pad", "pad_air", "stab"] {
        assert!(
            session.tracks.iter().any(|track| track.name == voice),
            "missing materialized {voice} track"
        );
    }
    assert_eq!(
        session.arrangement.first().map(|section| section.start_bar),
        Some(0)
    );
    assert_eq!(
        session.arrangement.last().map(|section| section.end_bar),
        Some(128)
    );

    let pad = session
        .tracks
        .iter()
        .find(|track| track.name == "pad")
        .expect("pad track");
    let neume_live::EffectKind::Compressor(compressor) =
        &pad.effects.first().expect("pad swell compressor").kind
    else {
        panic!("pad's first insert is not a compressor");
    };
    assert!((compressor.threshold_db + 16.0).abs() < f32::EPSILON);
    assert!((compressor.ratio - 3.0).abs() < f32::EPSILON);
    assert!((compressor.knee_db - 8.0).abs() < f32::EPSILON);
    assert!((compressor.attack_ms - 80.0).abs() < f32::EPSILON);
    assert!((compressor.release_ms - 500.0).abs() < f32::EPSILON);

    let keys = session
        .groups
        .iter()
        .find(|group| group.name == "keys")
        .expect("chord-pad group");
    assert!(keys.submix);
    assert!((keys.volume_db + 6.0).abs() < f32::EPSILON);
}
