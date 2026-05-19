//! Color lens: probabilistic per-event pitch substitution.
//!
//! For each event in the input pattern, replace its pitch with one
//! drawn from `notes` (uniform random) with probability `chance ∈
//! [0, 1]`; otherwise leave the pitch unchanged. Deterministic per
//! `seed`.
//!
//! Parallel to [`crate::humanize`] but on the pitch axis: where
//! humanize randomly jitters velocity / time, color randomly
//! substitutes pitches from a chosen scale or chord.
//!
//! ## Lens laws
//!
//! - **Identity at `chance = 0`**: `color(p, notes, 0.0, seed) ≡
//!   p`. Verified by `zero_chance_is_identity`.
//! - **Reproducibility**: `color(p, n, c, Some(s)) =
//!   color(p, n, c, Some(s))`. Verified by `seeded_is_reproducible`.
//! - **Event-count preservation**: `|color(p, n, c, s)| = |p|`.
//!   Verified by `event_count_preserved`.

use neume_core::{MidiEvent, Pattern};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Probabilistically replace each event's pitch with one from `notes`.
///
/// `notes` empty or `chance <= 0` returns the input pattern
/// unchanged. `chance >= 1` replaces every event's pitch.
#[must_use]
pub fn color(
    pattern: &Pattern<MidiEvent>,
    notes: &[u8],
    chance: f64,
    seed: Option<u64>,
) -> Pattern<MidiEvent> {
    if notes.is_empty() || chance <= 0.0 {
        return pattern.clone();
    }
    let mut rng = match seed {
        Some(s) => ChaCha8Rng::seed_from_u64(s),
        None => ChaCha8Rng::seed_from_u64(rand::rng().random()),
    };
    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let r: f64 = rng.random_range(0.0..1.0);
        if r < chance {
            let idx: usize = rng.random_range(0..notes.len());
            out.push(MidiEvent {
                pitch: notes[idx],
                ..*ev
            });
        } else {
            out.push(*ev);
        }
    }
    Pattern::from_events(out, pattern.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Pattern<MidiEvent> {
        Pattern::from_events(
            (0..8).map(|i| MidiEvent::new(i * 240, 240, 60, 80, 0).unwrap()),
            "p",
        )
    }

    #[test]
    fn zero_chance_is_identity() {
        let p = fixture();
        let q = color(&p, &[64, 67], 0.0, Some(7));
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn empty_notes_is_identity() {
        let p = fixture();
        let q = color(&p, &[], 1.0, Some(7));
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn full_chance_replaces_every_pitch() {
        let p = fixture();
        let q = color(&p, &[64, 67], 1.0, Some(7));
        for e in q.events() {
            assert!(matches!(e.pitch, 64 | 67));
        }
    }

    #[test]
    fn event_count_preserved() {
        let p = fixture();
        let q = color(&p, &[64, 67, 71], 0.5, Some(42));
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn seeded_is_reproducible() {
        let p = fixture();
        let a = color(&p, &[64, 67], 0.5, Some(11));
        let b = color(&p, &[64, 67], 0.5, Some(11));
        assert_eq!(a.events(), b.events());
    }

    #[test]
    fn ticks_velocities_channels_unchanged() {
        // Color only substitutes pitch; every other axis is preserved.
        let p = fixture();
        let q = color(&p, &[64, 67, 71], 1.0, Some(1));
        for (a, b) in p.events().iter().zip(q.events().iter()) {
            assert_eq!(a.start_tick, b.start_tick);
            assert_eq!(a.duration_ticks, b.duration_ticks);
            assert_eq!(a.velocity, b.velocity);
            assert_eq!(a.channel, b.channel);
        }
    }
}
