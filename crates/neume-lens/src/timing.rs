//! Micro-timing modifiers: per-beat push/pull and vinyl drift.

use std::collections::HashMap;
use std::hash::BuildHasher;

use neume_core::Pattern;
use neume_core::event::Event;
use neume_core::ticks::{BAR, QUARTER, Ticks};

use crate::common::LensTarget;
use crate::noise::uniform_noise;

/// Push or pull specific beat positions by tick offsets.
///
/// `beat_offsets[i]` is the tick offset applied to beat-grid index
/// `i` (0..=3 in 4/4 at the default grid). Positive is late
/// ("laid back"), negative is early ("push"). `grid` defaults to
/// `QUARTER` so the keys read as beat indices.
#[must_use]
pub fn push_pull_beats<S: BuildHasher>(
    pattern: &Pattern,
    beat_offsets: &HashMap<i64, i64, S>,
    grid: Ticks,
) -> Pattern {
    let grid = if grid == 0 { QUARTER } else { grid };
    let mut out: Vec<Event> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let beat_idx = ev.start_tick.rem_euclid(BAR).div_euclid(grid);
        let offset = beat_offsets.get(&beat_idx).copied().unwrap_or(0);
        if offset == 0 {
            out.push(*ev);
        } else {
            out.push(Event {
                start_tick: (ev.start_tick + offset).max(0),
                ..*ev
            });
        }
    }
    Pattern::from_events(out, pattern.name.clone())
}

/// Add small random timing jitter; thin wrapper over
/// [`uniform_noise`] on the onset axis.
#[must_use]
pub fn apply_vinyl_drift(pattern: &Pattern, jitter: u32, seed: Option<u64>) -> Pattern {
    if jitter == 0 {
        return pattern.clone();
    }
    uniform_noise(pattern, LensTarget::Onset, f64::from(jitter), seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_offsets_is_identity() {
        let p = Pattern::from_events([Event::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = push_pull_beats(&p, &HashMap::new(), QUARTER);
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn beat_offset_pushes_only_matching_beat() {
        let p = Pattern::from_events(
            [
                Event::new(0, 240, 60, 80, 0).unwrap(),
                Event::new(QUARTER, 240, 60, 80, 0).unwrap(),
            ],
            "p",
        );
        let mut offsets = HashMap::new();
        offsets.insert(1_i64, 30_i64);
        let q = push_pull_beats(&p, &offsets, QUARTER);
        assert_eq!(q.events()[0].start_tick, 0);
        assert_eq!(q.events()[1].start_tick, QUARTER + 30);
    }

    #[test]
    fn vinyl_drift_zero_jitter_is_identity() {
        let p = Pattern::from_events([Event::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = apply_vinyl_drift(&p, 0, Some(7));
        assert_eq!(p.events(), q.events());
    }
}
