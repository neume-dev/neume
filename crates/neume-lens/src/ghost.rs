//! Ghost notes: low-velocity grid hits added between primary onsets.

use std::collections::HashMap;

use neume_core::ticks::{BAR, SIXTEENTH, Ticks};
use neume_core::{MidiEvent, Pattern};

/// Add ghost notes at `positions` (indices in `grid`-tick units) within
/// each bar.
///
/// Each ghost inherits its pitch from the most common pitch in its
/// bar (falling back to the first event in the pattern when the bar
/// is empty). Ghost duration defaults to one `grid` cell.
#[must_use]
pub fn ghost(
    pattern: &Pattern<MidiEvent>,
    positions: &[i64],
    velocity: u8,
    grid: Ticks,
    duration_ticks: Option<Ticks>,
) -> Pattern<MidiEvent> {
    let grid = if grid == 0 { SIXTEENTH } else { grid };
    let dur = duration_ticks.unwrap_or(grid);

    if pattern.is_empty() {
        return Pattern::empty(pattern.name.clone());
    }

    let mut by_bar: HashMap<i64, Vec<MidiEvent>> = HashMap::new();
    for ev in pattern.events() {
        let bar = ev.start_tick.div_euclid(BAR);
        by_bar.entry(bar).or_default().push(*ev);
    }
    let last_bar = *by_bar.keys().max().unwrap_or(&0);
    let primary_channel = pattern.events()[0].channel;
    let primary_pitch = pattern.events()[0].pitch;

    let mut out: Vec<MidiEvent> = pattern.events().to_vec();
    for bar in 0..=last_bar {
        let bar_events = by_bar.get(&bar).cloned().unwrap_or_default();
        let (pitch, channel) = if bar_events.is_empty() {
            (primary_pitch, primary_channel)
        } else {
            let mut counts: HashMap<u8, usize> = HashMap::new();
            for ev in &bar_events {
                *counts.entry(ev.pitch).or_insert(0) += 1;
            }
            let p = counts
                .into_iter()
                .max_by_key(|(pitch, count)| (*count, std::cmp::Reverse(*pitch)))
                .map_or(primary_pitch, |(pitch, _)| pitch);
            (p, bar_events[0].channel)
        };
        let bar_offset = bar * BAR;
        for &pos in positions {
            let tick = bar_offset + pos * grid;
            if let Ok(ev) = MidiEvent::new(tick, dur, pitch, velocity.max(1), channel) {
                out.push(ev);
            }
        }
    }

    Pattern::from_events(out, pattern.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_pattern_stays_empty() {
        let p = Pattern::empty("p");
        let q = ghost(&p, &[2, 6, 10, 14], 20, SIXTEENTH, None);
        assert!(q.is_empty());
    }

    #[test]
    fn ghosts_inherit_modal_pitch_per_bar() {
        let p = Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 100, 0).unwrap(),
                MidiEvent::new(BAR / 2, 240, 60, 100, 0).unwrap(),
                MidiEvent::new(BAR + 240, 240, 64, 100, 0).unwrap(),
            ],
            "p",
        );
        let q = ghost(&p, &[2], 20, SIXTEENTH, None);
        let in_bar_0_ghosts: Vec<_> = q
            .events()
            .iter()
            .filter(|e| e.velocity == 20 && e.start_tick.div_euclid(BAR) == 0)
            .collect();
        assert!(in_bar_0_ghosts.iter().all(|e| e.pitch == 60));
    }

    #[test]
    fn ghost_grows_event_count_by_positions_times_bars() {
        // 4 events spread across 2 bars; bar 0 and bar 1.
        let p = Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 100, 0).unwrap(),
                MidiEvent::new(BAR / 2, 240, 60, 100, 0).unwrap(),
                MidiEvent::new(BAR, 240, 60, 100, 0).unwrap(),
                MidiEvent::new(BAR + BAR / 2, 240, 60, 100, 0).unwrap(),
            ],
            "p",
        );
        let positions = [2_i64, 6, 10, 14];
        let q = ghost(&p, &positions, 20, SIXTEENTH, None);
        // last_bar = 1, so bars 0..=1 inclusive = 2 bars.
        let expected_added = positions.len() * 2;
        assert_eq!(q.len(), p.len() + expected_added);
    }

    #[test]
    fn ghost_velocity_not_exceeding_configured() {
        let p = Pattern::from_events(
            [MidiEvent::new(0, 240, 60, 100, 0).unwrap()],
            "p",
        );
        let q = ghost(&p, &[2, 6, 10, 14], 20, SIXTEENTH, None);
        let ghosts: Vec<&MidiEvent> = q
            .events()
            .iter()
            .filter(|e| e.start_tick != 0)
            .collect();
        for g in &ghosts {
            assert!(g.velocity <= 20, "ghost velocity {} > 20", g.velocity);
        }
    }

    #[test]
    fn ghost_originals_untouched() {
        let p = Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 100, 0).unwrap(),
                MidiEvent::new(BAR / 2, 240, 60, 100, 0).unwrap(),
            ],
            "p",
        );
        let q = ghost(&p, &[2, 6, 10, 14], 20, SIXTEENTH, None);
        for orig in p.events() {
            assert!(q.events().iter().any(|e| e == orig), "orig {orig:?} missing");
        }
    }
}
