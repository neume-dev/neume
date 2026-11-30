//! Shared helpers used across the transform module.

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

pub(crate) fn transform_rng(seed: Option<u64>) -> ChaCha8Rng {
    #[cfg(not(target_family = "wasm"))]
    let seed = seed.unwrap_or_else(|| rand::RngExt::random(&mut rand::rng()));
    #[cfg(target_family = "wasm")]
    let seed = seed.unwrap_or_default();
    ChaCha8Rng::seed_from_u64(seed)
}

/// Axis selector for axis-targeted transforms.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum PatternTransformTarget {
    /// Per-event start tick (timing axis).
    Onset,
    /// Per-event velocity (intensity axis).
    Velocity,
    /// Per-event MIDI pitch.
    Pitch,
    /// Per-event tick duration.
    Duration,
}

/// Clamp `v` into the MIDI velocity range `1..=127`.
///
/// Velocity 0 is reserved for NoteOff in MIDI semantics, so the lower
/// bound here is 1, not 0. Mirrors `neume._helpers.clamp_velocity`.
pub fn clamp_velocity(v: f64) -> u8 {
    let i = v.round() as i64;
    i.clamp(1, 127) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_velocity_floors_at_one_not_zero() {
        assert_eq!(clamp_velocity(0.0), 1);
        assert_eq!(clamp_velocity(-50.0), 1);
    }

    #[test]
    fn clamp_velocity_ceilings_at_127() {
        assert_eq!(clamp_velocity(200.0), 127);
        assert_eq!(clamp_velocity(64.0), 64);
    }

    #[test]
    fn clamp_velocity_passes_through_valid_range() {
        for v in 1..=127u8 {
            assert_eq!(clamp_velocity(f64::from(v)), v);
        }
    }

    #[test]
    fn clamp_velocity_rounds_to_nearest() {
        assert_eq!(clamp_velocity(63.4), 63);
        assert_eq!(clamp_velocity(63.6), 64);
    }
}
