//! Uniform-noise transform: deterministic per-event jitter on one axis.

use neume_core::{MidiEvent, Pattern};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::common::{PatternTransformTarget, clamp_velocity};

/// Apply uniform jitter of `+/- amplitude` units along `target`.
///
/// `seed = None` means the generator is keyed by `rand::rng()`'s
/// non-deterministic source; otherwise `ChaCha8Rng` is seeded from
/// the supplied integer, yielding reproducible jitter.
///
/// The transformation preserves event count and per-event identity;
/// only the targeted axis changes.
#[must_use]
pub fn uniform_noise(
    pattern: &Pattern<MidiEvent>,
    target: PatternTransformTarget,
    amplitude: f64,
    seed: Option<u64>,
) -> Pattern<MidiEvent> {
    if amplitude <= 0.0 || pattern.is_empty() {
        return pattern.clone();
    }

    let mut rng: Box<dyn RngLike> = match seed {
        Some(s) => Box::new(ChaChaRng(ChaCha8Rng::seed_from_u64(s))),
        None => Box::new(ThreadRng(rand::rng())),
    };

    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let jitter = rng.uniform(-amplitude, amplitude);
        let new_event = match target {
            PatternTransformTarget::Onset => {
                (*ev).with_start_tick(ev.start_tick() + jitter.round() as i64)
            }
            PatternTransformTarget::Velocity => {
                (*ev).with_velocity(clamp_velocity(f64::from(ev.velocity()) + jitter))
            }
            PatternTransformTarget::Pitch => (*ev)
                .with_pitch((i32::from(ev.pitch()) + jitter.round() as i32).clamp(0, 127) as u8),
            PatternTransformTarget::Duration => (*ev).with_duration_ticks(
                ((ev.duration_ticks() as f64) + jitter).max(0.0).round() as i64,
            ),
        };
        out.push(new_event);
    }

    Pattern::from_events(out, pattern.name.clone())
}

trait RngLike {
    fn uniform(&mut self, lo: f64, hi: f64) -> f64;
}

struct ChaChaRng(ChaCha8Rng);
impl RngLike for ChaChaRng {
    fn uniform(&mut self, lo: f64, hi: f64) -> f64 {
        self.0.random_range(lo..=hi)
    }
}

struct ThreadRng(rand::rngs::ThreadRng);
impl RngLike for ThreadRng {
    fn uniform(&mut self, lo: f64, hi: f64) -> f64 {
        self.0.random_range(lo..=hi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::{MidiEvent, Pattern};

    fn ev(t: i64, p: u8) -> MidiEvent {
        MidiEvent::new(t, 240, p, 64, 0).unwrap()
    }

    #[test]
    fn zero_amplitude_returns_clone() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62)], "p");
        let q = uniform_noise(&p, PatternTransformTarget::Onset, 0.0, Some(7));
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn seeded_runs_are_deterministic() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62), ev(480, 64)], "p");
        let a = uniform_noise(&p, PatternTransformTarget::Onset, 30.0, Some(42));
        let b = uniform_noise(&p, PatternTransformTarget::Onset, 30.0, Some(42));
        assert_eq!(a.events(), b.events());
    }

    #[test]
    fn uniform_noise_preserves_event_count() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62), ev(480, 64), ev(720, 66)], "p");
        let q = uniform_noise(&p, PatternTransformTarget::Onset, 30.0, Some(42));
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn onset_jitter_within_amplitude() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62), ev(480, 64), ev(720, 66)], "p");
        let amp: f64 = 25.0;
        let q = uniform_noise(&p, PatternTransformTarget::Onset, amp, Some(42));
        for orig in p.events() {
            let new_ev = q
                .events()
                .iter()
                .find(|e| e.pitch() == orig.pitch())
                .unwrap();
            let delta = (new_ev.start_tick() - orig.start_tick()).abs();
            // Account for rounding +/- 1.
            assert!(
                delta <= amp.round() as i64 + 1,
                "delta {delta} exceeds amplitude"
            );
            // Untargeted axes unchanged.
            assert_eq!(orig.pitch(), new_ev.pitch());
            assert_eq!(orig.velocity(), new_ev.velocity());
            assert_eq!(orig.duration_ticks(), new_ev.duration_ticks());
        }
    }

    #[test]
    fn velocity_axis_leaves_other_axes_unchanged() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62), ev(480, 64), ev(720, 66)], "p");
        let q = uniform_noise(&p, PatternTransformTarget::Velocity, 10.0, Some(42));
        for (orig, new_ev) in p.events().iter().zip(q.events()) {
            assert_eq!(orig.start_tick(), new_ev.start_tick());
            assert_eq!(orig.pitch(), new_ev.pitch());
            assert_eq!(orig.duration_ticks(), new_ev.duration_ticks());
        }
    }

    #[test]
    fn velocity_jitter_stays_in_midi_range() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62), ev(480, 64), ev(720, 66)], "p");
        let q = uniform_noise(&p, PatternTransformTarget::Velocity, 200.0, Some(1));
        for e in q.events() {
            assert!((1..=127).contains(&e.velocity()));
        }
    }

    use proptest::prelude::*;

    fn events_strategy() -> impl Strategy<Value = Vec<(i64, u8, u8)>> {
        prop::collection::vec((0_i64..2000, 0_u8..=127, 1_u8..=127), 0..8)
    }

    fn pattern_from(raw: &[(i64, u8, u8)]) -> Pattern<MidiEvent> {
        Pattern::from_events(
            raw.iter()
                .map(|(t, pitch, vel)| MidiEvent::new(*t, 240, *pitch, *vel, 0).unwrap()),
            "p",
        )
    }

    proptest! {
        /// Reproducibility law: a seeded `uniform_noise` is a pure
        /// function of `(pattern, target, amplitude, seed)`, so two
        /// runs with the same seed produce identical output on every
        /// axis, and event count is preserved.
        #[test]
        fn seeded_noise_is_reproducible(
            raw in events_strategy(),
            amp in 0.0_f64..50.0,
            seed in any::<u64>(),
        ) {
            let p = pattern_from(&raw);
            for target in [
                PatternTransformTarget::Onset,
                PatternTransformTarget::Velocity,
                PatternTransformTarget::Pitch,
                PatternTransformTarget::Duration,
            ] {
                let a = uniform_noise(&p, target, amp, Some(seed));
                let b = uniform_noise(&p, target, amp, Some(seed));
                prop_assert_eq!(a.events(), b.events());
                prop_assert_eq!(a.len(), p.len());
            }
        }

        /// Bounding law on the velocity axis: however large the
        /// amplitude, jittered velocities stay in the MIDI range
        /// `1..=127` (0 is reserved for NoteOff). The velocity axis
        /// leaves `start_tick` untouched, so event indexing is stable.
        #[test]
        fn velocity_axis_stays_in_midi_range_prop(
            raw in events_strategy(),
            amp in 0.0_f64..300.0,
            seed in any::<u64>(),
        ) {
            let p = pattern_from(&raw);
            let q = uniform_noise(&p, PatternTransformTarget::Velocity, amp, Some(seed));
            for e in q.events() {
                prop_assert!((1..=127).contains(&e.velocity()), "velocity {} out of range", e.velocity());
            }
        }

        /// Bounding law on the pitch axis: jittered pitches stay in the
        /// MIDI pitch range `0..=127` for any amplitude.
        #[test]
        fn pitch_axis_stays_in_midi_range_prop(
            raw in events_strategy(),
            amp in 0.0_f64..400.0,
            seed in any::<u64>(),
        ) {
            let p = pattern_from(&raw);
            let q = uniform_noise(&p, PatternTransformTarget::Pitch, amp, Some(seed));
            for e in q.events() {
                prop_assert!(e.pitch() <= 127, "pitch {} out of range", e.pitch());
            }
        }
    }
}
