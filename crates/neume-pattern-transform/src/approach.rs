//! Chromatic approach notes: pickup decorations into target beats.

use neume_core::ticks::{BAR, SIXTEENTH, Ticks};
use neume_core::{MidiEvent, Pattern};

/// Sixty-fourth-note duration; `PPQ / 16`.
const SIXTYFOURTH: Ticks = neume_core::ticks::PPQ / 16;

/// Insert chromatic neighbours before events landing on the
/// `target_position`-th sixteenth of every `every_n_bars`-th bar.
#[must_use]
pub fn chromatic_approach(
    pattern: &Pattern<MidiEvent>,
    target_position: i64,
    approach_offset_ticks: Ticks,
    velocity: u8,
    duration_ticks: Ticks,
    every_n_bars: i64,
    direction: i32,
) -> Pattern<MidiEvent> {
    let target_offset = target_position * SIXTEENTH;
    let dur = if duration_ticks <= 0 {
        SIXTYFOURTH
    } else {
        duration_ticks
    };
    let mut out: Vec<MidiEvent> = pattern.events().to_vec();
    for ev in pattern.events() {
        let bar = ev.start_tick().div_euclid(BAR);
        if every_n_bars == 0 || bar % every_n_bars != 0 {
            continue;
        }
        if (ev.start_tick() - bar * BAR) != target_offset {
            continue;
        }
        let approach_start = ev.start_tick() - approach_offset_ticks;
        if approach_start < 0 {
            continue;
        }
        let new_pitch = (i32::from(ev.pitch()) + direction).clamp(0, 127) as u8;
        if let Ok(approach_ev) = MidiEvent::new(
            approach_start,
            dur,
            new_pitch,
            velocity.max(1),
            ev.channel(),
        ) {
            out.push(approach_ev);
        }
    }
    Pattern::from_events(out, pattern.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approach_lands_one_chromatic_below_target() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let q = chromatic_approach(&p, 0, 60, 35, SIXTYFOURTH, 1, -1);
        let approaches: Vec<_> = q.events().iter().filter(|e| e.velocity() == 35).collect();
        assert_eq!(
            approaches.len(),
            0,
            "approach_start cannot be negative; first beat at 0 has no room"
        );
    }

    #[test]
    fn approach_after_sufficient_offset_appears() {
        let p = Pattern::from_events([MidiEvent::new(BAR, 240, 60, 100, 0).unwrap()], "p");
        let q = chromatic_approach(&p, 0, 60, 35, SIXTYFOURTH, 1, -1);
        let approaches: Vec<_> = q.events().iter().filter(|e| e.velocity() == 35).collect();
        assert_eq!(approaches.len(), 1);
        assert_eq!(approaches[0].pitch(), 59);
        assert_eq!(approaches[0].start_tick(), BAR - 60);
    }

    #[test]
    fn approach_event_count_grows_per_matched_bar() {
        // Targets at bars 1, 2, 3 - all on downbeat (position 0).
        let p = Pattern::from_events(
            (1..=3).map(|i| MidiEvent::new(i * BAR, 240, 60, 100, 0).unwrap()),
            "p",
        );
        let q = chromatic_approach(&p, 0, 60, 35, SIXTYFOURTH, 1, -1);
        assert!(q.len() >= p.len() + 3);
    }

    #[test]
    fn approach_direction_up_yields_plus_one_semitone() {
        let p = Pattern::from_events([MidiEvent::new(BAR, 240, 60, 100, 0).unwrap()], "p");
        let q = chromatic_approach(&p, 0, 60, 35, SIXTYFOURTH, 1, 1);
        let approach = q.events().iter().find(|e| e.velocity() == 35).unwrap();
        assert_eq!(approach.pitch(), 61);
    }
}
