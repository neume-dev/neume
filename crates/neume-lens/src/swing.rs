//! Swing: delay every other grid position to add shuffle feel.

use neume_core::ticks::{BAR, SIXTEENTH, Ticks};
use neume_core::{MidiEvent, Pattern};

/// Delay odd-numbered grid positions by `swing_ticks`.
///
/// 15 ticks at 480 PPQ is roughly 9 ms at 120 BPM, a subtle shuffle
/// feel. The `grid` argument selects the grid resolution; the
/// default is a sixteenth note.
#[must_use]
pub fn swing(pattern: &Pattern<MidiEvent>, swing_ticks: Ticks, grid: Ticks) -> Pattern<MidiEvent> {
    let g = if grid == 0 { SIXTEENTH } else { grid };
    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let pos_in_bar = ev.start_tick.rem_euclid(BAR);
        let grid_index = pos_in_bar.div_euclid(g);
        if grid_index % 2 == 1 {
            out.push(MidiEvent {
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

    fn ev(t: Ticks) -> MidiEvent {
        MidiEvent::new(t, 240, 60, 100, 0).unwrap()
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

    fn fixture() -> Pattern<MidiEvent> {
        Pattern::from_events(
            [ev(0), ev(480), ev(960), ev(1440)],
            "p",
        )
    }

    #[test]
    fn swing_preserves_event_count() {
        let p = fixture();
        let q = swing(&p, 15, SIXTEENTH);
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn swing_zero_ticks_is_identity() {
        let p = fixture();
        let q = swing(&p, 0, SIXTEENTH);
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn swing_shifts_only_odd_grid_indices() {
        let p = Pattern::from_events(
            (0..8).map(|i| ev(i * SIXTEENTH)),
            "p",
        );
        let q = swing(&p, 15, SIXTEENTH);
        for (i, e) in q.events().iter().enumerate() {
            let expected = i as i64 * SIXTEENTH + if i % 2 == 1 { 15 } else { 0 };
            assert_eq!(e.start_tick, expected);
        }
    }
}
