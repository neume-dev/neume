//! Phrase-contour velocity envelopes spanning N-bar phrases.

use std::f64::consts::PI;

use neume_core::ticks::BAR;
use neume_core::{MidiEvent, Pattern};

use crate::common::clamp_velocity;

/// Phrase-contour template.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PhraseContour {
    /// Sinusoidal breathing across the phrase.
    Breathe,
    /// Crescendo into the next phrase's downbeat.
    Swell,
    /// Boost the downbeat (first quarter of the bar) of every phrase.
    AccentOne,
}

/// Scale velocities according to a phrase-position envelope.
///
/// `phrase_bars` must be positive; passing zero panics in a strict
/// interpretation; here passing 0 returns the input unchanged.
#[must_use]
pub fn apply_phrase_contour(
    pattern: &Pattern<MidiEvent>,
    phrase_bars: u32,
    contour: PhraseContour,
    strength: f64,
) -> Pattern<MidiEvent> {
    if phrase_bars == 0 {
        return pattern.clone();
    }
    let phrase_ticks = i64::from(phrase_bars) * BAR;
    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let pos_in_phrase = ev.start_tick.rem_euclid(phrase_ticks);
        let progress = pos_in_phrase as f64 / phrase_ticks as f64;
        let scale = match contour {
            PhraseContour::Breathe => 1.0 + strength * ((PI * progress).sin() - 0.5),
            PhraseContour::Swell => (1.0 - strength) + 2.0 * strength * progress,
            PhraseContour::AccentOne => {
                if pos_in_phrase < BAR / 4 {
                    1.0 + strength
                } else {
                    1.0
                }
            }
        };
        let new_v = clamp_velocity(f64::from(ev.velocity) * scale);
        out.push(MidiEvent {
            velocity: new_v,
            ..*ev
        });
    }
    Pattern::from_events(out, pattern.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_phrase_returns_clone() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = apply_phrase_contour(&p, 0, PhraseContour::Breathe, 0.3);
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn phrase_preserves_event_count() {
        let p = Pattern::from_events(
            (0..8).map(|i| MidiEvent::new(i * (BAR / 4), 240, 60, 80, 0).unwrap()),
            "p",
        );
        let q = apply_phrase_contour(&p, 2, PhraseContour::Breathe, 0.5);
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn breathe_mid_higher_than_edges() {
        // Phrase = 4 bars. Events at start, mid, near-end.
        let p = Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 80, 0).unwrap(),
                MidiEvent::new(2 * BAR, 240, 60, 80, 0).unwrap(),
                MidiEvent::new(4 * BAR - BAR / 4, 240, 60, 80, 0).unwrap(),
            ],
            "p",
        );
        let q = apply_phrase_contour(&p, 4, PhraseContour::Breathe, 0.5);
        let v: Vec<u8> = q.events().iter().map(|e| e.velocity).collect();
        assert!(v[1] > v[0], "mid {} should exceed edge {}", v[1], v[0]);
        assert!(v[1] > v[2], "mid {} should exceed edge {}", v[1], v[2]);
    }

    #[test]
    fn accent_one_boosts_only_first_quarter() {
        let p = Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 80, 0).unwrap(),
                MidiEvent::new(BAR / 2, 240, 60, 80, 0).unwrap(),
            ],
            "p",
        );
        let q = apply_phrase_contour(&p, 1, PhraseContour::AccentOne, 0.5);
        assert!(q.events()[0].velocity > 80);
        assert_eq!(q.events()[1].velocity, 80);
    }
}
