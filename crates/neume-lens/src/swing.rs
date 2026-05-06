//! Swing: delay every other grid position to add shuffle feel.

use neume_core::ticks::{BAR, SIXTEENTH, Ticks};
use neume_core::{Event, Pattern};

/// Delay odd-numbered grid positions by `swing_ticks`.
///
/// 15 ticks at 480 PPQ is roughly 9 ms at 120 BPM, a subtle shuffle
/// feel. The `grid` argument selects the grid resolution; the
/// default is a sixteenth note.
#[must_use]
pub fn swing(pattern: &Pattern, swing_ticks: Ticks, grid: Ticks) -> Pattern {
    let g = if grid == 0 { SIXTEENTH } else { grid };
    let mut out: Vec<Event> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let pos_in_bar = ev.start_tick.rem_euclid(BAR);
        let grid_index = pos_in_bar.div_euclid(g);
        if grid_index % 2 == 1 {
            out.push(Event {
                start_tick: ev.start_tick + swing_ticks,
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

    fn ev(t: Ticks) -> Event {
        Event::new(t, 240, 60, 100, 0).unwrap()
    }

    #[test]
    fn even_positions_unaffected() {
        let p = Pattern::from_events([ev(0), ev(SIXTEENTH * 2), ev(SIXTEENTH * 4)], "p");
        let q = swing(&p, 15, SIXTEENTH);
        let starts: Vec<_> = q.events().iter().map(|e| e.start_tick).collect();
        assert_eq!(starts, vec![0, SIXTEENTH * 2, SIXTEENTH * 4]);
    }

    #[test]
    fn odd_positions_shifted_by_swing_ticks() {
        let p = Pattern::from_events(
            [ev(0), ev(SIXTEENTH), ev(SIXTEENTH * 2), ev(SIXTEENTH * 3)],
            "p",
        );
        let q = swing(&p, 15, SIXTEENTH);
        let starts: Vec<_> = q.events().iter().map(|e| e.start_tick).collect();
        assert_eq!(
            starts,
            vec![0, SIXTEENTH + 15, SIXTEENTH * 2, SIXTEENTH * 3 + 15]
        );
    }
}
