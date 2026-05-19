//! Silence stripping: remove events in a bar window.

use neume_core::{MidiEvent, Pattern};
use neume_core::ticks::BAR;

/// Remove every event whose start tick falls in `[start_bar, end_bar)`.
///
/// Used to punch silence gaps before drops or to give a section
/// breathing room.
#[must_use]
pub fn strip(pattern: &Pattern<MidiEvent>, start_bar: i64, end_bar: i64) -> Pattern<MidiEvent> {
    let lo = start_bar * BAR;
    let hi = end_bar * BAR;
    pattern.filter(|e| !(lo <= e.start_tick && e.start_tick < hi))
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::MidiEvent;

    #[test]
    fn events_inside_bar_window_are_dropped() {
        let p = Pattern::from_events(
            (0..8).map(|i| MidiEvent::new(i * BAR / 4, 240, 60, 100, 0).unwrap()),
            "p",
        );
        let q = strip(&p, 1, 2);
        for e in q.events() {
            assert!(e.start_tick < BAR || e.start_tick >= 2 * BAR);
        }
    }

    #[test]
    fn events_outside_window_untouched() {
        let p = Pattern::from_events(
            (0..8).map(|i| MidiEvent::new(i * BAR / 4, 240, 60, 100, 0).unwrap()),
            "p",
        );
        let q = strip(&p, 1, 2);
        for orig in p.events() {
            let outside = orig.start_tick < BAR || orig.start_tick >= 2 * BAR;
            if outside {
                assert!(q.events().iter().any(|e| e == orig));
            }
        }
    }

    #[test]
    fn empty_pattern_strip_is_empty() {
        let p = Pattern::empty("p");
        let q = strip(&p, 0, 4);
        assert!(q.is_empty());
    }

    #[test]
    fn inverted_window_removes_nothing() {
        let p = Pattern::from_events(
            (0..4).map(|i| MidiEvent::new(i * BAR, 240, 60, 100, 0).unwrap()),
            "p",
        );
        let q = strip(&p, 2, 2);
        assert_eq!(p.events(), q.events());
    }
}
