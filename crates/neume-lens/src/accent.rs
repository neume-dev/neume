//! Per-grid-position velocity-accent modifier.

use neume_core::ticks::{BAR, SIXTEENTH, Ticks};
use neume_core::{Event, Pattern};

use crate::common::clamp_velocity;

/// Apply a repeating velocity-offset accent pattern across grid
/// positions.
///
/// `accents[i]` is the velocity offset applied to grid cell `i`,
/// modulo `accents.len()`. `strength` blends between identity (0.0)
/// and full application (1.0).
#[must_use]
pub fn apply_accent_pattern(
    pattern: &Pattern,
    accents: &[i32],
    grid: Ticks,
    strength: f64,
) -> Pattern {
    if accents.is_empty() {
        return pattern.clone();
    }
    let grid = if grid == 0 { SIXTEENTH } else { grid };
    let n = accents.len() as i64;
    let mut out: Vec<Event> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let idx = (ev.start_tick.rem_euclid(BAR).div_euclid(grid)).rem_euclid(n) as usize;
        let offset = (f64::from(accents[idx]) * strength) as i32;
        let new_v = clamp_velocity(f64::from(ev.velocity) + f64::from(offset));
        out.push(Event {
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
        let p = Pattern::from_events([Event::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = apply_accent_pattern(&p, &[], SIXTEENTH, 1.0);
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn first_position_gets_first_accent_offset() {
        let p = Pattern::from_events([Event::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = apply_accent_pattern(&p, &[10, -5, 0, 5], SIXTEENTH, 1.0);
        assert_eq!(q.events()[0].velocity, 90);
    }
}
