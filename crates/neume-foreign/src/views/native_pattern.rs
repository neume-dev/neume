//! Typed timing-grid helpers for executable score targets.

use neume_core::ticks::{BAR, Ticks};
use neume_core::{MidiEvent, Pattern};

#[derive(Clone, Debug)]
pub(crate) struct GridStep {
    pub(crate) duration_ticks: Ticks,
    pub(crate) event: Option<MidiEvent>,
}

pub(crate) fn pattern_to_grid(pattern: &Pattern<MidiEvent>) -> Vec<GridStep> {
    if pattern.is_empty() {
        return vec![GridStep {
            duration_ticks: BAR,
            event: None,
        }];
    }
    let slot = pattern
        .events()
        .iter()
        .map(MidiEvent::duration_ticks)
        .min()
        .unwrap_or(BAR)
        .max(1);
    let slots = (BAR / slot).max(1);
    (0..slots)
        .map(|index| {
            let start = index * slot;
            GridStep {
                duration_ticks: slot,
                event: pattern
                    .events()
                    .iter()
                    .find(|event| event.start_tick() == start)
                    .copied(),
            }
        })
        .collect()
}

pub(crate) fn ticks_to_beats(ticks: Ticks) -> f64 {
    ticks as f64 / (BAR as f64 / 4.0)
}
