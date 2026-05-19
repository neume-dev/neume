//! Random-walk CC-value generator.
//!
//! Produces a deterministic sequence of `(tick, value)` pairs over
//! one bar, walking the current value by `±step` per step within
//! `[0, range]`. `period` controls the tick spacing between
//! emissions. The output is a numeric pattern suitable for routing
//! to a MIDI CC, an audio-rate control signal, or any other
//! continuous-modulation target.
//!
//! Parallel to Tidal's `rand` / `irand` generators but with explicit
//! step size and clipping range. The sequence is bounded — the walk
//! reflects off the `[0, range]` walls, so the output stays inside
//! the legal range without drift.
//!
//! ## Reproducibility law
//!
//! `random_walk(step, range, period, Some(s)) =
//!   random_walk(step, range, period, Some(s))` for every `s`.
//! Verified by `seeded_is_reproducible`.
//!
//! ## Bounding law
//!
//! Every emitted value lies in `[0, range]`. Verified by
//! `values_stay_in_range`.

use neume_core::ticks::{Ticks, BAR};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// One emission: `(tick_in_bar, value)`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct RandomWalkPoint {
    /// Absolute tick within the bar.
    pub tick: Ticks,
    /// Walk value in `[0, range]`.
    pub value: f64,
}

/// Generate a one-bar random-walk sequence.
///
/// Starts at `range / 2` (mid-range). At every `period` ticks the
/// generator chooses a uniform random step in `[-step, +step]` and
/// reflects the new value back into `[0, range]` (so the walk stays
/// bounded). `period <= 0` is treated as one tick.
#[must_use]
pub fn random_walk(
    step: f64,
    range: f64,
    period: Ticks,
    seed: Option<u64>,
) -> Vec<RandomWalkPoint> {
    if range <= 0.0 {
        return Vec::new();
    }
    let period = period.max(1);
    let mut rng = match seed {
        Some(s) => ChaCha8Rng::seed_from_u64(s),
        None => ChaCha8Rng::seed_from_u64(rand::rng().random()),
    };
    let mut out: Vec<RandomWalkPoint> = Vec::new();
    let mut value: f64 = range / 2.0;
    let mut tick: Ticks = 0;
    while tick < BAR {
        let delta: f64 = rng.random_range(-step..=step);
        value = reflect_into_range(value + delta, 0.0, range);
        out.push(RandomWalkPoint { tick, value });
        tick += period;
    }
    out
}

/// Fold `x` into `[lo, hi]` by reflection (a triangle wave on the
/// real line keyed to the interval boundaries). For any `x ∈ ℝ` the
/// result lies in `[lo, hi]`.
fn reflect_into_range(x: f64, lo: f64, hi: f64) -> f64 {
    if hi <= lo {
        return lo;
    }
    let span = hi - lo;
    let two = span * 2.0;
    let mut t = (x - lo).rem_euclid(two);
    if t > span {
        t = two - t;
    }
    lo + t
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::ticks::QUARTER;

    #[test]
    fn zero_range_yields_empty() {
        let walk = random_walk(10.0, 0.0, QUARTER, Some(0));
        assert!(walk.is_empty());
    }

    #[test]
    fn seeded_is_reproducible() {
        let a = random_walk(0.1, 1.0, QUARTER, Some(7));
        let b = random_walk(0.1, 1.0, QUARTER, Some(7));
        assert_eq!(a, b);
    }

    #[test]
    fn different_seeds_diverge() {
        let a = random_walk(0.1, 1.0, QUARTER, Some(1));
        let b = random_walk(0.1, 1.0, QUARTER, Some(2));
        assert_ne!(a, b);
    }

    #[test]
    fn values_stay_in_range() {
        // 16 points at quarter-resolution; large step relative to range
        // to maximise reflection events.
        let walk = random_walk(0.5, 1.0, BAR / 16, Some(42));
        assert!(!walk.is_empty());
        for p in &walk {
            assert!(
                (0.0..=1.0).contains(&p.value),
                "out of range: {}",
                p.value
            );
        }
    }

    #[test]
    fn first_point_at_tick_zero_with_midrange_value() {
        let walk = random_walk(0.1, 1.0, QUARTER, Some(99));
        // Starting position is range/2; the first step alters this by
        // up to ±step, then reflects.
        assert_eq!(walk[0].tick, 0);
        assert!((0.0..=1.0).contains(&walk[0].value));
    }

    #[test]
    fn points_spaced_by_period() {
        let walk = random_walk(0.1, 1.0, BAR / 4, Some(0));
        for win in walk.windows(2) {
            assert_eq!(win[1].tick - win[0].tick, BAR / 4);
        }
    }

    #[test]
    fn reflect_into_range_is_idempotent_inside_interval() {
        for x in [0.0, 0.25, 0.5, 0.99, 1.0] {
            assert_eq!(reflect_into_range(x, 0.0, 1.0), x);
        }
    }

    #[test]
    fn reflect_into_range_folds_overflow() {
        // 1.2 reflects to 0.8; 2.5 reflects to 0.5 (via two folds).
        assert!((reflect_into_range(1.2, 0.0, 1.0) - 0.8).abs() < 1e-9);
        assert!((reflect_into_range(-0.3, 0.0, 1.0) - 0.3).abs() < 1e-9);
    }
}
