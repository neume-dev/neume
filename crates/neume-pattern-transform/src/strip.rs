//! Silence stripping: remove events in a bar window.

use neume_core::ticks::Ticks;
use neume_core::{MidiEvent, Pattern};

/// Remove every event whose start tick falls in `[start_bar, end_bar)`.
///
/// Used to punch silence gaps before drops or to give a section
/// breathing room. `bar_ticks` is the active meter's bar length, so
/// the window aligns to the meter rather than a fixed 4/4 bar.
#[must_use]
pub fn strip(
    pattern: &Pattern<MidiEvent>,
    start_bar: i64,
    end_bar: i64,
    bar_ticks: Ticks,
) -> Pattern<MidiEvent> {
    let lo = start_bar * bar_ticks;
    let hi = end_bar * bar_ticks;
    pattern.filter(|e| !(lo <= e.start_tick() && e.start_tick() < hi))
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::MidiEvent;
    use neume_core::ticks::BAR;

    #[test]
    fn events_inside_bar_window_are_dropped() {
        let p = Pattern::from_events(
            (0..8).map(|i| MidiEvent::new(i * BAR / 4, 240, 60, 100, 0).unwrap()),
            "p",
        );
        let q = strip(&p, 1, 2, BAR);
        for e in q.events() {
            assert!(e.start_tick() < BAR || e.start_tick() >= 2 * BAR);
        }
    }

    #[test]
    fn events_outside_window_untouched() {
        let p = Pattern::from_events(
            (0..8).map(|i| MidiEvent::new(i * BAR / 4, 240, 60, 100, 0).unwrap()),
            "p",
        );
        let q = strip(&p, 1, 2, BAR);
        for orig in p.events() {
            let outside = orig.start_tick() < BAR || orig.start_tick() >= 2 * BAR;
            if outside {
                assert!(q.events().iter().any(|e| e == orig));
            }
        }
    }

    #[test]
    fn empty_pattern_strip_is_empty() {
        let p = Pattern::empty("p");
        let q = strip(&p, 0, 4, BAR);
        assert!(q.is_empty());
    }

    #[test]
    fn inverted_window_removes_nothing() {
        let p = Pattern::from_events(
            (0..4).map(|i| MidiEvent::new(i * BAR, 240, 60, 100, 0).unwrap()),
            "p",
        );
        let q = strip(&p, 2, 2, BAR);
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn strip_window_honors_non_4_4_bar_ticks() {
        // With a half-length bar, stripping bars [1, 2) removes only the
        // half-bar window [half, BAR), leaving the event at BAR intact.
        let half = BAR / 2;
        let p = Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 100, 0).unwrap(),
                MidiEvent::new(half, 240, 60, 100, 0).unwrap(),
                MidiEvent::new(BAR, 240, 60, 100, 0).unwrap(),
            ],
            "p",
        );
        let q = strip(&p, 1, 2, half);
        let starts: Vec<i64> = q
            .events()
            .iter()
            .map(neume_core::MidiEvent::start_tick)
            .collect();
        assert_eq!(starts, vec![0, BAR]);
    }
}
