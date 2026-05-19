//! Grace-note insertion lens.

use neume_core::ticks::{PPQ, Ticks};
use neume_core::{MidiEvent, Pattern};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

const SIXTYFOURTH: Ticks = PPQ / 16;

/// Direction of the grace note relative to the main pitch.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GraceDirection {
    /// Grace note is above the main note.
    Above,
    /// Grace note is below the main note.
    Below,
    /// Direction picked at random per main event.
    Either,
}

/// Insert grace notes before a fraction of existing events.
///
/// `probability` is the per-event chance, `interval` is the semitone
/// distance, `pre_ticks` is the offset before the main note, and
/// `velocity_drop` is the velocity reduction applied to the grace.
#[must_use]
pub fn add_grace_notes(
    pattern: &Pattern<MidiEvent>,
    probability: f64,
    interval: i32,
    pre_ticks: Option<Ticks>,
    velocity_drop: i32,
    direction: GraceDirection,
    seed: Option<u64>,
) -> Pattern<MidiEvent> {
    let pre = pre_ticks.unwrap_or(SIXTYFOURTH);
    let mut rng: Box<dyn RngLike> = match seed {
        Some(s) => Box::new(ChaChaRng(ChaCha8Rng::seed_from_u64(s))),
        None => Box::new(ThreadRng(rand::rng())),
    };

    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len() * 2);
    for ev in pattern.events() {
        out.push(*ev);
        if rng.unit() >= probability {
            continue;
        }
        let d: i32 = match direction {
            GraceDirection::Above => interval,
            GraceDirection::Below => -interval,
            GraceDirection::Either => {
                if rng.unit() < 0.5 {
                    -interval
                } else {
                    interval
                }
            }
        };
        let grace_pitch = (i32::from(ev.pitch) + d).clamp(0, 127) as u8;
        let grace_tick = (ev.start_tick - pre).max(0);
        let new_vel = (i32::from(ev.velocity) - velocity_drop).clamp(1, 127) as u8;
        if let Ok(g) = MidiEvent::new(grace_tick, pre, grace_pitch, new_vel, ev.channel) {
            out.push(g);
        }
    }
    Pattern::from_events(out, pattern.name.clone())
}

trait RngLike {
    fn unit(&mut self) -> f64;
}

struct ChaChaRng(ChaCha8Rng);
impl RngLike for ChaChaRng {
    fn unit(&mut self) -> f64 {
        self.0.random_range(0.0..1.0)
    }
}

struct ThreadRng(rand::rngs::ThreadRng);
impl RngLike for ThreadRng {
    fn unit(&mut self) -> f64 {
        self.0.random_range(0.0..1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::ticks::BAR;

    #[test]
    fn zero_probability_inserts_no_graces() {
        let p = Pattern::from_events(
            (0..8).map(|i| MidiEvent::new(i * BAR / 8, 240, 60, 80, 0).unwrap()),
            "p",
        );
        let q = add_grace_notes(&p, 0.0, 1, None, 20, GraceDirection::Below, Some(7));
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn full_probability_inserts_one_grace_per_event() {
        let p = Pattern::from_events(
            (1..=4).map(|i| MidiEvent::new(i * BAR, 240, 60, 80, 0).unwrap()),
            "p",
        );
        let q = add_grace_notes(
            &p,
            1.0,
            1,
            Some(SIXTYFOURTH),
            20,
            GraceDirection::Below,
            Some(7),
        );
        assert_eq!(q.len(), p.len() * 2);
    }

    #[test]
    fn zero_probability_is_identity() {
        let p = Pattern::from_events(
            (1..=4).map(|i| MidiEvent::new(i * BAR, 240, 60, 80, 0).unwrap()),
            "p",
        );
        let q = add_grace_notes(&p, 0.0, 1, None, 20, GraceDirection::Above, Some(42));
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn grace_above_pitch_is_main_plus_interval() {
        let p = Pattern::from_events(
            [MidiEvent::new(BAR, 240, 60, 80, 0).unwrap()],
            "p",
        );
        let q = add_grace_notes(
            &p,
            1.0,
            3,
            Some(SIXTYFOURTH),
            10,
            GraceDirection::Above,
            Some(42),
        );
        let grace = q
            .events()
            .iter()
            .find(|e| e.start_tick != BAR)
            .expect("grace not found");
        assert_eq!(grace.pitch, 63);
    }

    #[test]
    fn grace_below_pitch_is_main_minus_interval() {
        let p = Pattern::from_events(
            [MidiEvent::new(BAR, 240, 60, 80, 0).unwrap()],
            "p",
        );
        let q = add_grace_notes(
            &p,
            1.0,
            3,
            Some(SIXTYFOURTH),
            10,
            GraceDirection::Below,
            Some(42),
        );
        let grace = q
            .events()
            .iter()
            .find(|e| e.start_tick != BAR)
            .expect("grace not found");
        assert_eq!(grace.pitch, 57);
    }
}
