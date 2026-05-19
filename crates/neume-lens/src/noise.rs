//! Uniform-noise lens: deterministic per-event jitter on one axis.

use neume_core::{MidiEvent, Pattern};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::common::{LensTarget, clamp_velocity};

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
    target: LensTarget,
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
            LensTarget::Onset => MidiEvent {
                start_tick: (ev.start_tick + jitter.round() as i64).max(0),
                ..*ev
            },
            LensTarget::Velocity => MidiEvent {
                velocity: clamp_velocity(f64::from(ev.velocity) + jitter),
                ..*ev
            },
            LensTarget::Pitch => MidiEvent {
                pitch: (i32::from(ev.pitch) + jitter.round() as i32).clamp(0, 127) as u8,
                ..*ev
            },
            LensTarget::Duration => MidiEvent {
                duration_ticks: ((ev.duration_ticks as f64) + jitter).max(0.0).round() as i64,
                ..*ev
            },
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
        let q = uniform_noise(&p, LensTarget::Onset, 0.0, Some(7));
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn seeded_runs_are_deterministic() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62), ev(480, 64)], "p");
        let a = uniform_noise(&p, LensTarget::Onset, 30.0, Some(42));
        let b = uniform_noise(&p, LensTarget::Onset, 30.0, Some(42));
        assert_eq!(a.events(), b.events());
    }

    #[test]
    fn uniform_noise_preserves_event_count() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62), ev(480, 64), ev(720, 66)], "p");
        let q = uniform_noise(&p, LensTarget::Onset, 30.0, Some(42));
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn onset_jitter_within_amplitude() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62), ev(480, 64), ev(720, 66)], "p");
        let amp: f64 = 25.0;
        let q = uniform_noise(&p, LensTarget::Onset, amp, Some(42));
        for orig in p.events() {
            let new_ev = q.events().iter().find(|e| e.pitch == orig.pitch).unwrap();
            let delta = (new_ev.start_tick - orig.start_tick).abs();
            // Account for rounding +/- 1.
            assert!(
                delta <= amp.round() as i64 + 1,
                "delta {delta} exceeds amplitude"
            );
            // Untargeted axes unchanged.
            assert_eq!(orig.pitch, new_ev.pitch);
            assert_eq!(orig.velocity, new_ev.velocity);
            assert_eq!(orig.duration_ticks, new_ev.duration_ticks);
        }
    }

    #[test]
    fn velocity_axis_leaves_other_axes_unchanged() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62), ev(480, 64), ev(720, 66)], "p");
        let q = uniform_noise(&p, LensTarget::Velocity, 10.0, Some(42));
        for (orig, new_ev) in p.events().iter().zip(q.events()) {
            assert_eq!(orig.start_tick, new_ev.start_tick);
            assert_eq!(orig.pitch, new_ev.pitch);
            assert_eq!(orig.duration_ticks, new_ev.duration_ticks);
        }
    }

    #[test]
    fn velocity_jitter_stays_in_midi_range() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62), ev(480, 64), ev(720, 66)], "p");
        let q = uniform_noise(&p, LensTarget::Velocity, 200.0, Some(1));
        for e in q.events() {
            assert!((1..=127).contains(&e.velocity));
        }
    }
}
