//! MIDI continuous-controller event records.
//!
//! `ControlPattern` is the analogue of [`neume_core::Pattern<MidiEvent>`] for
//! continuous controllers (CC) rather than note events. The MIDI
//! writer accepts any iterable of these and merges their CC messages
//! into the same track as the note events.

use neume_core::ticks::Ticks;
use serde::{Deserialize, Serialize};

/// A single MIDI control-change message at an absolute tick.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ControlEvent {
    /// Absolute tick where the controller value changes.
    pub start_tick: Ticks,
    /// CC number, 0..=127.
    pub cc_number: u8,
    /// Controller value, 0..=127.
    pub value: u8,
    /// MIDI channel, 0..=15.
    pub channel: u8,
}

/// A sequence of [`ControlEvent`]s authored against the same channel
/// or controller surface.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlPattern {
    /// Display name; surfaces in MIDI track-name diagnostics.
    pub name: String,
    /// Controller-change events the pattern emits.
    pub events: Vec<ControlEvent>,
}

impl ControlPattern {
    /// Construct a control pattern.
    pub fn new(name: impl Into<String>, events: Vec<ControlEvent>) -> Self {
        Self {
            name: name.into(),
            events,
        }
    }
}
