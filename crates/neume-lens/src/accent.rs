//! Per-grid-position velocity-accent modifier.

use neume_core::ticks::{BAR, SIXTEENTH, Ticks};
use neume_core::{MidiEvent, Pattern};

use crate::common::clamp_velocity;

/// Apply a repeating velocity-offset accent pattern across grid
/// positions.
///
/// `accents[i]` is the velocity offset applied to grid cell `i`,
/// modulo `accents.len()`. `strength` blends between identity (0.0)
/// and full application (1.0).
#[must_use]
pub fn apply_accent_pattern(
    pattern: &Pattern<MidiEvent>,
    accents: &[i32],
    grid: Ticks,
    strength: f64,
) -> Pattern<MidiEvent> {
    if accents.is_empty() {
        return pattern.clone();
    }
    let grid = if grid == 0 { SIXTEENTH } else { grid };
    let n = accents.len() as i64;
    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let idx = (ev.start_tick.rem_euclid(BAR).div_euclid(grid)).rem_euclid(n) as usize;
        let offset = (f64::from(accents[idx]) * strength) as i32;
        let new_v = clamp_velocity(f64::from(ev.velocity) + f64::from(offset));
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
    fn empty_accents_returns_clone() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = apply_accent_pattern(&p, &[], SIXTEENTH, 1.0);
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn first_position_gets_first_accent_offset() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = apply_accent_pattern(&p, &[10, -5, 0, 5], SIXTEENTH, 1.0);
        assert_eq!(q.events()[0].velocity, 90);
    }

    #[test]
    fn accent_preserves_event_count() {
        let p = Pattern::from_events(
            (0..8).map(|i| MidiEvent::new(i * SIXTEENTH, 240, 60, 80, 0).unwrap()),
            "p",
        );
        let q = apply_accent_pattern(&p, &[10, -5, 0, 5], SIXTEENTH, 1.0);
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn accent_grid_positions_higher_than_offgrid() {
        // Accents: [+20, -10] on a sixteenth grid; grid 0 events should
        // end up higher velocity than grid 1 events.
        let p = Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 80, 0).unwrap(),
                MidiEvent::new(SIXTEENTH, 240, 60, 80, 0).unwrap(),
                MidiEvent::new(SIXTEENTH * 2, 240, 60, 80, 0).unwrap(),
                MidiEvent::new(SIXTEENTH * 3, 240, 60, 80, 0).unwrap(),
            ],
            "p",
        );
        let q = apply_accent_pattern(&p, &[20, -10], SIXTEENTH, 1.0);
        let vs: Vec<u8> = q.events().iter().map(|e| e.velocity).collect();
        assert!(vs[0] > vs[1]);
        assert!(vs[2] > vs[3]);
    }
}
