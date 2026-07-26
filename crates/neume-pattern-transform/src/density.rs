//! Density transform: deterministic per-seed pattern emission.
//!
//! Subdivides a one-bar span into `grid` equal slots and fills each
//! slot with a chosen note from `notes` (round-robin) with
//! probability `density ∈ [0, 1]`. The seed parameter is the sole
//! source of stochastic variation; the same `(notes, grid, density,
//! velocity, seed)` quintuple is guaranteed to produce the same
//! output sequence on every call.
//!
//! ## Mathematical structure
//!
//! Treat the density transform as a function `DensityParams → Pattern`.
//! The transform isn't a `Pattern → Pattern` morphism (it generates
//! events from parameters rather than transforming an existing
//! pattern), so it lives at the *source* of a transform chain. Once a
//! `Pattern` exists, any of the existing `Pattern → Pattern`
//! transforms (`humanize`, `swing`, `accent`, ...) can post-process it.
//!
//! ## Seed reproducibility law
//!
//! `density(notes, grid, density, velocity, Some(s)) =
//!   density(notes, grid, density, velocity, Some(s))`
//! for every `s ∈ u64`. Verified by the `seeded_is_reproducible`
//! test.

use neume_core::ticks::BAR;
use neume_core::{MidiEvent, Pattern};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Emit a `Pattern<MidiEvent>` of length one bar by sampling each
/// of `grid` slots independently with probability `density`. Slot
/// `i` (when fired) plays `notes[i % notes.len()]` at the supplied
/// `velocity` on channel `0`.
///
/// `notes` empty or `grid == 0` returns an empty pattern.
/// `density <= 0` returns an empty pattern. `density >= 1` fills
/// every slot.
///
/// # Panics
///
/// Never.
#[must_use]
pub fn density(
    notes: &[u8],
    grid: u32,
    density: f64,
    velocity: u8,
    seed: Option<u64>,
) -> Pattern<MidiEvent> {
    if notes.is_empty() || grid == 0 || density <= 0.0 {
        return Pattern::empty("density");
    }
    let slot_ticks = BAR / i64::from(grid.max(1));
    let mut rng = match seed {
        Some(s) => ChaCha8Rng::seed_from_u64(s),
        None => ChaCha8Rng::seed_from_u64(rand::rng().random()),
    };
    let mut events: Vec<MidiEvent> = Vec::new();
    let velocity = velocity.clamp(1, 127);
    for i in 0..grid {
        let r: f64 = rng.random_range(0.0..1.0);
        if r < density {
            let pitch = notes[(i as usize) % notes.len()];
            let ev = MidiEvent::new(i64::from(i) * slot_ticks, slot_ticks, pitch, velocity, 0)
                .expect("slot params are in range by construction");
            events.push(ev);
        }
    }
    Pattern::from_events(events, "density")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_notes_yields_empty_pattern() {
        let p = density(&[], 8, 1.0, 100, Some(0));
        assert!(p.is_empty());
    }

    #[test]
    fn zero_grid_yields_empty_pattern() {
        let p = density(&[60], 0, 1.0, 100, Some(0));
        assert!(p.is_empty());
    }

    #[test]
    fn zero_density_yields_empty_pattern() {
        let p = density(&[60, 62, 64], 8, 0.0, 100, Some(0));
        assert!(p.is_empty());
    }

    #[test]
    fn full_density_fills_every_slot() {
        let p = density(&[60], 8, 1.0, 100, Some(0));
        assert_eq!(p.len(), 8);
    }

    #[test]
    fn seeded_is_reproducible() {
        let a = density(&[60, 62, 64], 16, 0.5, 100, Some(42));
        let b = density(&[60, 62, 64], 16, 0.5, 100, Some(42));
        assert_eq!(a.events(), b.events());
    }

    #[test]
    fn different_seeds_diverge() {
        // 16 slots at density 0.5: by the pigeonhole principle two
        // different seeds will produce different bit-patterns with
        // overwhelming probability.
        let a = density(&[60], 16, 0.5, 100, Some(1));
        let b = density(&[60], 16, 0.5, 100, Some(2));
        assert_ne!(a.events(), b.events());
    }

    #[test]
    fn notes_cycle_round_robin_at_full_density() {
        let p = density(&[60, 62, 64], 6, 1.0, 100, Some(0));
        let pitches: Vec<u8> = p
            .events()
            .iter()
            .map(neume_core::MidiEvent::pitch)
            .collect();
        assert_eq!(pitches, vec![60, 62, 64, 60, 62, 64]);
    }

    #[test]
    fn velocity_clamps_to_legal_range() {
        let p = density(&[60], 4, 1.0, 0, Some(0));
        for e in p.events() {
            assert!(e.velocity() >= 1);
        }
    }
}
