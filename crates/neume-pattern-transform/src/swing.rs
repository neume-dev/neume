//! Swing: delay every other grid position to add shuffle feel.

use neume_core::ticks::{SIXTEENTH, Ticks};
use neume_core::{MidiEvent, Pattern};

/// Delay odd-numbered grid positions by `swing_ticks`.
///
/// 15 ticks at 480 PPQ is roughly 9 ms at 120 BPM, a subtle shuffle
/// feel. The `grid` argument selects the grid resolution; the
/// default is a sixteenth note. `bar_ticks` is the active meter's bar
/// length, so grid indexing resets at the meter's bar rather than a
/// fixed 4/4 bar.
#[must_use]
pub fn swing(
    pattern: &Pattern<MidiEvent>,
    swing_ticks: Ticks,
    grid: Ticks,
    bar_ticks: Ticks,
) -> Pattern<MidiEvent> {
    let g = if grid == 0 { SIXTEENTH } else { grid };
    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let pos_in_bar = ev.start_tick().rem_euclid(bar_ticks);
        let grid_index = pos_in_bar.div_euclid(g);
        if grid_index % 2 == 1 {
            out.push((*ev).with_start_tick(ev.start_tick() + swing_ticks));
        } else {
            out.push(*ev);
        }
    }
    Pattern::from_events(out, pattern.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::ticks::BAR;

    fn ev(t: Ticks) -> MidiEvent {
        MidiEvent::new(t, 240, 60, 100, 0).unwrap()
    }

    #[test]
    fn even_positions_unaffected() {
        let p = Pattern::from_events([ev(0), ev(SIXTEENTH * 2), ev(SIXTEENTH * 4)], "p");
        let q = swing(&p, 15, SIXTEENTH, BAR);
        let starts: Vec<_> = q
            .events()
            .iter()
            .map(neume_core::MidiEvent::start_tick)
            .collect();
        assert_eq!(starts, vec![0, SIXTEENTH * 2, SIXTEENTH * 4]);
    }

    #[test]
    fn odd_positions_shifted_by_swing_ticks() {
        let p = Pattern::from_events(
            [ev(0), ev(SIXTEENTH), ev(SIXTEENTH * 2), ev(SIXTEENTH * 3)],
            "p",
        );
        let q = swing(&p, 15, SIXTEENTH, BAR);
        let starts: Vec<_> = q
            .events()
            .iter()
            .map(neume_core::MidiEvent::start_tick)
            .collect();
        assert_eq!(
            starts,
            vec![0, SIXTEENTH + 15, SIXTEENTH * 2, SIXTEENTH * 3 + 15]
        );
    }

    fn fixture() -> Pattern<MidiEvent> {
        Pattern::from_events([ev(0), ev(480), ev(960), ev(1440)], "p")
    }

    #[test]
    fn swing_preserves_event_count() {
        let p = fixture();
        let q = swing(&p, 15, SIXTEENTH, BAR);
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn swing_zero_ticks_is_identity() {
        let p = fixture();
        let q = swing(&p, 0, SIXTEENTH, BAR);
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn swing_shifts_only_odd_grid_indices() {
        let p = Pattern::from_events((0..8).map(|i| ev(i * SIXTEENTH)), "p");
        let q = swing(&p, 15, SIXTEENTH, BAR);
        for (i, e) in q.events().iter().enumerate() {
            let expected = i as i64 * SIXTEENTH + if i % 2 == 1 { 15 } else { 0 };
            assert_eq!(e.start_tick(), expected);
        }
    }

    #[test]
    fn swing_grid_index_resets_at_bar_ticks() {
        // A three-sixteenth bar resets the grid index every three cells,
        // so the odd-cell shift lands on cells 1 and 4, not the 1, 3, 5
        // a fixed 4/4 bar would shift.
        let bar = SIXTEENTH * 3;
        let p = Pattern::from_events((0..6).map(|i| ev(i * SIXTEENTH)), "p");
        let q = swing(&p, 15, SIXTEENTH, bar);
        let starts: Vec<_> = q
            .events()
            .iter()
            .map(neume_core::MidiEvent::start_tick)
            .collect();
        assert_eq!(
            starts,
            vec![
                0,
                SIXTEENTH + 15,
                SIXTEENTH * 2,
                SIXTEENTH * 3,
                SIXTEENTH * 4 + 15,
                SIXTEENTH * 5,
            ]
        );
    }
}
