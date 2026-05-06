//! Silence stripping: remove events in a bar window.

use neume_core::Pattern;
use neume_core::ticks::BAR;

/// Remove every event whose start tick falls in `[start_bar, end_bar)`.
///
/// Used to punch silence gaps before drops or to give a section
/// breathing room.
#[must_use]
pub fn strip(pattern: &Pattern, start_bar: i64, end_bar: i64) -> Pattern {
    let lo = start_bar * BAR;
    let hi = end_bar * BAR;
    pattern.filter(|e| !(lo <= e.start_tick && e.start_tick < hi))
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::Event;

    #[test]
    fn events_inside_bar_window_are_dropped() {
        let p = Pattern::from_events(
            (0..8).map(|i| Event::new(i * BAR / 4, 240, 60, 100, 0).unwrap()),
            "p",
        );
        let q = strip(&p, 1, 2);
        for e in q.events() {
            assert!(e.start_tick < BAR || e.start_tick >= 2 * BAR);
        }
    }
}
