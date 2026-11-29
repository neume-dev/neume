//! End-to-end integration tests that drive `neume-rt`'s public
//! `Engine` / `Transport` / `TempoMap` / `Scheduler` surface as an
//! external consumer.
//!
//! These tests import only `pub` items from the crate, so they double
//! as an API-visibility regression net: if a type or method the
//! runtime coordinator needs stops being public, this binary fails to
//! compile.
//!
//! Coverage:
//! - complete dispatch of a multi-block `Pattern`, with every note-on
//!   and note-off delivered exactly once and in non-decreasing tick
//!   order;
//! - monotonic transport advance under a linear BPM ramp, with
//!   dispatched frame offsets proportional to the block's tick window;
//! - half-open `[start, end)` window semantics at a block boundary;
//! - count-in holding scheduled events back until it completes.

use neume_core::ticks::Ticks;
use neume_core::{Ease, MidiEvent, Pattern};
use neume_engine::{DispatchedEvent, SchedEvent, TempoMap, TempoPoint, Transport};
use neume_rt::Engine;

/// Build a playing transport at 48 kHz / 120 BPM / 480 PPQ / 4-4.
fn transport_120_4_4() -> Transport {
    let t = Transport::new();
    t.set_sample_rate(48_000);
    t.set_bpm(120.0);
    t.set_ppq(480);
    t.set_meter(4, 4);
    t.play();
    t
}

/// Split a dispatched batch into the (pitch) keys of every note-on and
/// every note-off it carries, in the order they were dispatched.
fn note_on_off_keys(batch: &[DispatchedEvent]) -> (Vec<u8>, Vec<u8>) {
    let mut ons = Vec::new();
    let mut offs = Vec::new();
    for ev in batch {
        match &ev.event {
            SchedEvent::NoteOn { key, .. } => ons.push(*key),
            SchedEvent::NoteOff { key, .. } => offs.push(*key),
            _ => {}
        }
    }
    (ons, offs)
}

#[test]
fn multi_block_pattern_dispatches_every_note_once_in_tick_order() {
    // Four notes, each with a unique pitch so identity survives
    // dispatch, spanning far more than one audio block. At 120 BPM /
    // 480 PPQ / 48 kHz, one 12_000-frame block is exactly 240 ticks,
    // so the pattern's 0..1680-tick span crosses eight block windows.
    let engine = Engine::new(transport_120_4_4());
    let pattern = Pattern::from_events(
        [
            MidiEvent::new(0, 240, 60, 100, 0).unwrap(),
            MidiEvent::new(480, 240, 62, 100, 0).unwrap(),
            MidiEvent::new(960, 240, 64, 100, 0).unwrap(),
            MidiEvent::new(1440, 240, 65, 100, 0).unwrap(),
        ],
        "four",
    );
    engine.schedule_pattern(&pattern, 0, "synth:default");

    // Pump the whole duration block by block, concatenating the
    // per-block batches in dispatch order. Ten 240-tick blocks reach
    // tick 2400, well past the final note-off at tick 1680.
    let block = 12_000_u32;
    let mut all: Vec<DispatchedEvent> = Vec::new();
    for _ in 0..10 {
        all.extend(engine.pump_block(block));
    }

    // The concatenated dispatch order is non-decreasing by tick: each
    // block window is half-open and strictly later than the last, and
    // events inside a block come out tick-sorted.
    for pair in all.windows(2) {
        assert!(
            pair[0].tick <= pair[1].tick,
            "dispatch order regressed: {} then {}",
            pair[0].tick,
            pair[1].tick,
        );
    }

    // Each of the four notes produced exactly one note-on and one
    // note-off, no duplicates and none dropped.
    let (mut ons, mut offs) = note_on_off_keys(&all);
    ons.sort_unstable();
    offs.sort_unstable();
    assert_eq!(
        ons,
        vec![60, 62, 64, 65],
        "note-ons not delivered once each"
    );
    assert_eq!(
        offs,
        vec![60, 62, 64, 65],
        "note-offs not delivered once each"
    );

    // Note-on ticks are the pattern starts; note-off ticks are start +
    // duration. Pinning them proves the multi-block walk lost nothing.
    let mut on_ticks: Vec<Ticks> = all
        .iter()
        .filter(|e| matches!(e.event, SchedEvent::NoteOn { .. }))
        .map(|e| e.tick)
        .collect();
    on_ticks.sort_unstable();
    assert_eq!(on_ticks, vec![0, 480, 960, 1440]);
    let mut off_ticks: Vec<Ticks> = all
        .iter()
        .filter(|e| matches!(e.event, SchedEvent::NoteOff { .. }))
        .map(|e| e.tick)
        .collect();
    off_ticks.sort_unstable();
    assert_eq!(off_ticks, vec![240, 720, 1200, 1680]);
}

#[test]
fn linear_bpm_ramp_advances_monotonically_with_proportional_offsets() {
    // A linear tempo ramp from 60 to 120 BPM over the first four bars
    // (7680 ticks at 480 PPQ). Under the ramp the play-head covers more
    // ticks per fixed-frame block as time passes, so a constant-tempo
    // transport would fail the strictly-increasing-delta assertion
    // below: this exercises the tempo-map integration, not a scalar.
    let t = Transport::new();
    t.set_sample_rate(48_000);
    t.set_ppq(480);
    let ramp = TempoMap::new(
        480,
        vec![
            TempoPoint::ramp(0, 60.0, 7680, 120.0, Ease::Linear),
            TempoPoint::constant(7680, 120.0),
        ],
    );
    t.set_tempo_map(ramp);
    t.play();
    let engine = Engine::new(t.clone());

    // Events near the start land inside the ramp; their frame offsets
    // must match the scheduler's proportional placement within the
    // block window that contains them.
    for tick in [10_i64, 100, 500, 1500] {
        engine.schedule(
            tick,
            SchedEvent::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
                destination: "d".into(),
            },
        );
    }

    // Drive the transport ourselves (100 ms blocks) so we know each
    // block's tick window and can check offset placement against it.
    let block = 4_800_u32;
    let mut ends: Vec<Ticks> = Vec::new();
    let mut tick_deltas: Vec<Ticks> = Vec::new();
    let mut seen_ticks: Vec<Ticks> = Vec::new();
    let mut prev_end: Ticks = 0;
    for _ in 0..40 {
        let (start, end) = t.advance(block);
        // Contiguous, monotonic windows: each block starts where the
        // last one ended and never runs backward.
        assert_eq!(start, prev_end, "window not contiguous");
        assert!(end >= start, "transport tick advanced backward");
        let batch = engine.pump_block_window(start, end, block);
        for ev in &batch {
            // The event's tick falls inside this half-open window.
            assert!(
                start <= ev.tick && ev.tick < end,
                "event tick {} outside window [{start}, {end})",
                ev.tick,
            );
            // Frame offset is proportional to the tick position within
            // the window, exactly as the scheduler interpolates it.
            let span = (end - start) as u64;
            let expected = (((ev.tick - start) as u64) * u64::from(block) / span)
                .min(u64::from(block - 1)) as u32;
            assert_eq!(
                ev.frame_offset, expected,
                "frame offset not proportional at tick {}",
                ev.tick,
            );
            assert!(ev.frame_offset < block, "offset escaped the block");
            seen_ticks.push(ev.tick);
        }
        if end > start {
            tick_deltas.push(end - start);
        }
        ends.push(end);
        prev_end = end;
    }

    // The play-head ticks are strictly monotonic across blocks (the
    // transport is always rolling here).
    for pair in ends.windows(2) {
        assert!(pair[0] < pair[1], "transport ticks not monotonic: {ends:?}");
    }

    // All four scheduled events dispatched exactly once.
    seen_ticks.sort_unstable();
    assert_eq!(seen_ticks, vec![10, 100, 500, 1500]);

    // The ramp is genuinely non-constant: a block near 120 BPM covers
    // more ticks than a block near 60 BPM at the start.
    assert!(
        tick_deltas.last().unwrap() > tick_deltas.first().unwrap(),
        "tempo ramp did not accelerate the tick advance: {tick_deltas:?}",
    );
}

#[test]
fn event_on_window_boundary_dispatches_in_next_block() {
    // Half-open [start, end) semantics: an event scheduled at exactly a
    // window end belongs to the following block, never the current one.
    let engine = Engine::new(transport_120_4_4());
    engine.schedule(
        240,
        SchedEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
            destination: "d".into(),
        },
    );

    // The block ending at tick 240 excludes the boundary event.
    let first = engine.pump_block_window(0, 240, 12_000);
    assert!(
        first.is_empty(),
        "boundary event fired in the block ending at its tick",
    );

    // The next block, which starts at tick 240, dispatches it once.
    let second = engine.pump_block_window(240, 480, 12_000);
    assert_eq!(second.len(), 1, "boundary event not carried to next block");
    assert_eq!(second[0].tick, 240);
}

#[test]
fn count_in_holds_scheduled_events_until_it_completes() {
    // Two bars of count-in at 120 BPM / 4-4 / 48 kHz = 192_000 frames.
    // While the count-in runs the play-head tick is frozen at 0, so an
    // event scheduled inside that region must not dispatch.
    let t = Transport::new();
    t.set_sample_rate(48_000);
    t.set_bpm(120.0);
    t.set_ppq(480);
    t.set_meter(4, 4);
    t.arm_count_in(2);
    assert_eq!(t.count_in_remaining_frames(), 192_000);
    t.play();
    let engine = Engine::new(t.clone());
    engine.schedule(
        0,
        SchedEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
            destination: "d".into(),
        },
    );

    // Pump the count-in in two 96_000-frame halves. The play-head stays
    // at tick 0 throughout, so every window is empty and nothing fires.
    for _ in 0..2 {
        let (start, end) = t.advance(96_000);
        assert_eq!(start, 0, "play-head moved during count-in");
        assert_eq!(end, 0, "tick window opened during count-in");
        let batch = engine.pump_block_window(start, end, 96_000);
        assert!(batch.is_empty(), "event fired while frozen in count-in");
    }
    assert_eq!(
        t.count_in_remaining_frames(),
        0,
        "count-in did not elapse after its full frame budget",
    );

    // With the count-in spent, the next block advances the play-head
    // and the held-back event finally dispatches, exactly once.
    let (start, end) = t.advance(24_000);
    assert_eq!(start, 0, "post-count-in block should start at tick 0");
    assert!(end > start, "play-head did not advance after count-in");
    let batch = engine.pump_block_window(start, end, 24_000);
    assert_eq!(batch.len(), 1, "count-in swallowed the scheduled event");
    assert_eq!(batch[0].tick, 0);
}
