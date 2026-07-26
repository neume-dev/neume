//! Timing contracts for complete scores whose rhythm recipes use different
//! pulse units. These tests run through the production composition root so
//! package-owned structural materialization is wired exactly as it is for the
//! source files readers actually play.

use std::path::{Path, PathBuf};

use neume_core::ticks::{BAR, EIGHTH, QUARTER};
use neume_dsl::parse;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn schedule_file(path: impl AsRef<Path>) -> neume_dsl::Schedule {
    let path = workspace_root().join(path);
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let program =
        parse(&source).unwrap_or_else(|error| panic!("parse {}: {error}", path.display()));
    neume_cli::composition::schedule(&program)
        .unwrap_or_else(|error| panic!("realize and schedule {}: {error}", path.display()))
}

#[test]
fn microhouse_kick_is_four_quarters_at_122_bpm() {
    let rendered = schedule_file("examples/compositions/microhouse_d_dorian.neu");
    assert!((rendered.bpm - 122.0).abs() < f64::EPSILON);
    assert_eq!(rendered.cycle.cycle_ticks(), BAR);

    let starts = rendered.voices["kick"]
        .events()
        .iter()
        .take(5)
        .map(neume_core::MidiEvent::start_tick)
        .collect::<Vec<_>>();
    assert_eq!(starts, vec![0, QUARTER, 2 * QUARTER, 3 * QUARTER, BAR]);
}

#[test]
fn microhouse_harmonic_floor_spans_the_full_arrangement() {
    let rendered = schedule_file("examples/compositions/microhouse_d_dorian.neu");
    let sub = &rendered.voices["sub"];

    // The root anchor enters at bar 8 and then keeps sounding through both
    // drum breakdowns. Every remaining bar has bass events, including the
    // final outro bar.
    for bar in 8..128 {
        let lo = i64::from(bar) * BAR;
        let hi = i64::from(bar + 1) * BAR;
        assert!(
            sub.events()
                .iter()
                .any(|event| lo <= event.start_tick() && event.start_tick() < hi),
            "sub has an unintended empty bar at {bar}",
        );
    }

    // All three upper harmonic voices also reach the outro instead of ending
    // early because a local segment was mistaken for an absolute timeline.
    for voice in ["pad", "pad_air", "stab"] {
        assert!(
            rendered.voices[voice]
                .events()
                .iter()
                .any(|event| event.start_tick() >= 127 * BAR),
            "{voice} ends before the final bar",
        );
    }
}

#[test]
fn microhouse_local_fades_act_at_each_harmonic_voice_entry() {
    let rendered = schedule_file("examples/compositions/microhouse_d_dorian.neu");
    for (voice, entry_bar) in [("pad_air", 16), ("stab", 24), ("pad", 32)] {
        let entry_tick = i64::from(entry_bar) * BAR;
        let first_start = rendered.voices[voice]
            .events()
            .iter()
            .find(|event| event.start_tick() >= entry_tick)
            .map_or_else(
                || panic!("{voice} has no entry notes"),
                neume_core::MidiEvent::start_tick,
            );
        let entry_velocities = rendered.voices[voice]
            .events()
            .iter()
            .filter(|event| event.start_tick() == first_start)
            .map(neume_core::MidiEvent::velocity)
            .collect::<Vec<_>>();
        assert!(!entry_velocities.is_empty(), "{voice} has no entry notes");
        assert!(
            entry_velocities.iter().all(|velocity| *velocity <= 10),
            "{voice} does not start at its local fade floor: {entry_velocities:?}",
        );
    }

    // The chord pad takes eight local bars (global 32..40) to reach full
    // velocity. Halfway through, it must still sit well below the first
    // fully open chord.
    let pad = &rendered.voices["pad"];
    let halfway = pad
        .events()
        .iter()
        .filter(|event| 36 * BAR <= event.start_tick() && event.start_tick() < 37 * BAR)
        .map(neume_core::MidiEvent::velocity)
        .max()
        .expect("pad chord halfway through its entrance");
    let open = pad
        .events()
        .iter()
        .filter(|event| 40 * BAR <= event.start_tick() && event.start_tick() < 41 * BAR)
        .map(neume_core::MidiEvent::velocity)
        .max()
        .expect("pad chord after its entrance");
    assert!(
        halfway < open.saturating_sub(25),
        "pad entrance is too abrupt: halfway={halfway}, open={open}",
    );
}

#[test]
fn microhouse_drum_segment_fades_use_local_coordinates() {
    let rendered = schedule_file("examples/compositions/microhouse_d_dorian.neu");

    // The clap's local 0..2 fade reaches normal playing strength within its
    // first eight-bar window. With the old global-looking 40..42 arguments,
    // the entire local segment was clamped to the velocity floor.
    let clap_before_first_break = rendered.voices["clap"]
        .events()
        .iter()
        .filter(|event| 47 * BAR <= event.start_tick() && event.start_tick() < 48 * BAR)
        .map(neume_core::MidiEvent::velocity)
        .max()
        .expect("clap events before first break");
    assert!(clap_before_first_break > 50);

    // Tail segments that finish fading at global bar 124 stay at the MIDI
    // velocity floor for the rest of the outro.
    for voice in ["hat_open", "shaker", "perc_wood_dub", "ride", "clap"] {
        let tail = rendered.voices[voice]
            .events()
            .iter()
            .filter(|event| event.start_tick() >= 124 * BAR)
            .map(neume_core::MidiEvent::velocity)
            .collect::<Vec<_>>();
        assert!(!tail.is_empty(), "{voice} has no outro events");
        assert!(
            tail.iter().all(|velocity| *velocity == 1),
            "{voice} does not remain at the outro fade floor: {tail:?}",
        );
    }

    let closed_hat_tail = rendered.voices["hat_closed"]
        .events()
        .iter()
        .filter(|event| event.start_tick() >= 124 * BAR)
        .map(neume_core::MidiEvent::velocity)
        .collect::<Vec<_>>();
    assert!(
        closed_hat_tail
            .first()
            .is_some_and(|velocity| *velocity > 80)
            && closed_hat_tail
                .last()
                .is_some_and(|velocity| *velocity <= 2),
        "closed hat does not fade across the final four bars: {closed_hat_tail:?}",
    );

    let last_kick_bar = rendered.voices["kick"]
        .events()
        .iter()
        .filter(|event| event.start_tick() >= 127 * BAR)
        .map(neume_core::MidiEvent::velocity)
        .max()
        .expect("kick events in final bar");
    assert!(last_kick_bar <= 25);
}

#[test]
fn four_on_floor_compositions_keep_a_one_bar_cycle() {
    for file in [
        "examples/compositions/microhouse_d_dorian.neu",
        "examples/compositions/night_axis/night_axis_i_zcell.neu",
        "examples/compositions/night_axis/night_axis_ii_polymodal.neu",
        "examples/compositions/night_axis/night_axis_iii_alpha.neu",
        "examples/compositions/night_axis/night_axis_iv_reflection.neu",
        "examples/compositions/night_axis/night_axis_v_inversion.neu",
        "examples/compositions/night_axis/night_axis_master.neu",
    ] {
        let rendered = schedule_file(file);
        assert_eq!(rendered.cycle.cycle_ticks(), BAR, "{file}");
        assert_eq!(rendered.meter, Some((16, 16)), "{file}");
    }
}

#[test]
fn son_clave_book_programs_use_one_four_four_bar_per_cycle() {
    for file in [
        "examples/book/son-clave/01-son-clave-3-2.neu",
        "examples/book/son-clave/02-son-clave-2-3.neu",
        "examples/book/son-clave/03-orientation-landmarks.neu",
        "examples/book/son-clave/04-onset-map.neu",
    ] {
        let rendered = schedule_file(file);
        assert_eq!(rendered.cycle.cycle_ticks(), BAR, "{file}");
        assert_eq!(rendered.meter, Some((16, 16)), "{file}");
    }
}

#[test]
fn long_cycle_and_additive_meter_examples_keep_their_units() {
    let teental = schedule_file("examples/book/hindustani/03-teental-theka.neu");
    assert_eq!(teental.cycle.cycle_ticks(), 16 * QUARTER);
    assert_eq!(teental.meter, Some((16, 4)));

    let aksak = schedule_file("examples/book/ottoman-aksak/01-aksak-punctuation.neu");
    assert_eq!(aksak.cycle.cycle_ticks(), 9 * EIGHTH);
    assert_eq!(aksak.meter, Some((9, 8)));
}
