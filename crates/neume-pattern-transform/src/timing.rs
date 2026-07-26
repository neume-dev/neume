//! Micro-timing modifiers: per-beat push/pull and vinyl drift.

use std::collections::HashMap;
use std::hash::BuildHasher;

use neume_core::Pattern;
use neume_core::event::MidiEvent;
use neume_core::ticks::{BAR, QUARTER, Ticks};

use crate::common::PatternTransformTarget;
use crate::noise::uniform_noise;

/// Push or pull specific beat positions by tick offsets.
///
/// `beat_offsets[i]` is the tick offset applied to beat-grid index
/// `i` (0..=3 in 4/4 at the default grid). Positive is late
/// ("laid back"), negative is early ("push"). `grid` defaults to
/// `QUARTER` so the keys read as beat indices.
#[must_use]
pub fn push_pull_beats<S: BuildHasher>(
    pattern: &Pattern<MidiEvent>,
    beat_offsets: &HashMap<i64, i64, S>,
    grid: Ticks,
) -> Pattern<MidiEvent> {
    let grid = if grid == 0 { QUARTER } else { grid };
    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let beat_idx = ev.start_tick().rem_euclid(BAR).div_euclid(grid);
        let offset = beat_offsets.get(&beat_idx).copied().unwrap_or(0);
        if offset == 0 {
            out.push(*ev);
        } else {
            out.push((*ev).with_start_tick(ev.start_tick() + offset));
        }
    }
    Pattern::from_events(out, pattern.name.clone())
}

/// Add small random timing jitter; thin wrapper over
/// [`uniform_noise`] on the onset axis.
#[must_use]
pub fn apply_vinyl_drift(
    pattern: &Pattern<MidiEvent>,
    jitter: u32,
    seed: Option<u64>,
) -> Pattern<MidiEvent> {
    if jitter == 0 {
        return pattern.clone();
    }
    uniform_noise(
        pattern,
        PatternTransformTarget::Onset,
        f64::from(jitter),
        seed,
    )
}

/// Apply a smooth, low-frequency onset drift with an explicit period.
///
/// A zero period retains the established seeded jitter behavior from
/// [`apply_vinyl_drift`]. Otherwise the seed selects a stable phase and the
/// drift follows one sinusoidal cycle every `period_ticks`.
#[must_use]
pub fn apply_vinyl_drift_periodic(
    pattern: &Pattern<MidiEvent>,
    jitter: u32,
    seed: Option<u64>,
    period_ticks: Ticks,
) -> Pattern<MidiEvent> {
    if jitter == 0 {
        return pattern.clone();
    }
    if period_ticks <= 0 {
        return apply_vinyl_drift(pattern, jitter, seed);
    }
    let phase = seed.unwrap_or_default() as f64 / u64::MAX as f64 * std::f64::consts::TAU;
    Pattern::from_events(
        pattern.events().iter().map(|event| {
            let position = event.start_tick() as f64 / period_ticks as f64;
            let offset = (f64::from(jitter) * (std::f64::consts::TAU * position + phase).sin())
                .round() as Ticks;
            (*event).with_start_tick(event.start_tick().saturating_add(offset).max(0))
        }),
        pattern.name.clone(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_offsets_is_identity() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = push_pull_beats(&p, &HashMap::new(), QUARTER);
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn beat_offset_pushes_only_matching_beat() {
        let p = Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 80, 0).unwrap(),
                MidiEvent::new(QUARTER, 240, 60, 80, 0).unwrap(),
            ],
            "p",
        );
        let mut offsets = HashMap::new();
        offsets.insert(1_i64, 30_i64);
        let q = push_pull_beats(&p, &offsets, QUARTER);
        assert_eq!(q.events()[0].start_tick(), 0);
        assert_eq!(q.events()[1].start_tick(), QUARTER + 30);
    }

    #[test]
    fn vinyl_drift_zero_jitter_is_identity() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = apply_vinyl_drift(&p, 0, Some(7));
        assert_eq!(p.events(), q.events());
    }

    fn fixture() -> Pattern<MidiEvent> {
        Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 80, 0).unwrap(),
                MidiEvent::new(480, 240, 62, 80, 0).unwrap(),
                MidiEvent::new(960, 240, 64, 80, 0).unwrap(),
                MidiEvent::new(1440, 240, 65, 80, 0).unwrap(),
            ],
            "p",
        )
    }

    #[test]
    fn vinyl_drift_preserves_event_count() {
        let p = fixture();
        let q = apply_vinyl_drift(&p, 20, Some(42));
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn vinyl_drift_within_jitter_bound() {
        let p = fixture();
        let jitter: u32 = 25;
        let q = apply_vinyl_drift(&p, jitter, Some(42));
        for orig in p.events() {
            let new_ev = q
                .events()
                .iter()
                .find(|e| e.pitch() == orig.pitch())
                .unwrap();
            let delta = (new_ev.start_tick() - orig.start_tick()).abs();
            assert!(delta <= i64::from(jitter), "delta {delta} exceeds {jitter}");
        }
    }

    #[test]
    fn vinyl_drift_seed_is_reproducible() {
        let p = fixture();
        let a = apply_vinyl_drift(&p, 30, Some(42));
        let b = apply_vinyl_drift(&p, 30, Some(42));
        assert_eq!(a.events(), b.events());
    }

    #[test]
    fn periodic_vinyl_drift_uses_authored_period() {
        let pattern = Pattern::from_events(
            [
                MidiEvent::new(0, 120, 60, 80, 0).unwrap(),
                MidiEvent::new(480, 120, 62, 80, 0).unwrap(),
                MidiEvent::new(960, 120, 64, 80, 0).unwrap(),
            ],
            "period",
        );
        let drifted = apply_vinyl_drift_periodic(&pattern, 20, Some(0), 1920);
        assert_eq!(drifted.events()[0].start_tick(), 0);
        assert_eq!(drifted.events()[1].start_tick(), 500);
        assert_eq!(drifted.events()[2].start_tick(), 960);
    }

    #[test]
    fn push_pull_preserves_event_count() {
        let p = fixture();
        let mut offsets = HashMap::new();
        offsets.insert(1_i64, 30_i64);
        offsets.insert(3_i64, -10_i64);
        let q = push_pull_beats(&p, &offsets, QUARTER);
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn push_pull_shifts_only_matching_beats() {
        // 4 events on each quarter of bar 0.
        let p = Pattern::from_events(
            (0..4).map(|i| MidiEvent::new(i * QUARTER, 240, 60 + i as u8, 80, 0).unwrap()),
            "p",
        );
        let mut offsets = HashMap::new();
        offsets.insert(2_i64, 17_i64);
        let q = push_pull_beats(&p, &offsets, QUARTER);
        for (i, e) in q.events().iter().enumerate() {
            let expected = i as i64 * QUARTER + if i as i64 == 2 { 17 } else { 0 };
            assert_eq!(e.start_tick(), expected);
        }
    }
}
