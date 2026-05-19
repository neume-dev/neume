//! A named voice: a labelled pattern that participates in
//! constraint-based composition.

use serde::{Deserialize, Serialize};

use crate::event::Event;
use crate::pattern::Pattern;

/// A named voice carrying a [`Pattern`].
///
/// Voices are the smallest unit identified in arrangement and
/// constraint evaluation. Generic over event type `E`; the `channel`
/// field is MIDI-routing metadata that downstream consumers may use
/// when collapsing the symbolic voice down to a realtime MIDI stream
/// (it is invariant under event-type substitution because every event
/// type ultimately renders through a MIDI bus by default).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound(serialize = "E: Event", deserialize = "E: Event"))]
pub struct Voice<E: Event> {
    /// Voice identifier; unique within a [`crate::Section`].
    pub name: String,
    /// The events the voice plays.
    pub pattern: Pattern<E>,
    /// Default MIDI channel for events without a per-event override.
    pub channel: u8,
    /// Free-form role tag (`"lead"`, `"bass"`, `"perc"`, ...).
    pub role: String,
}

impl<E: Event> Default for Voice<E> {
    fn default() -> Self {
        Self {
            name: String::new(),
            pattern: Pattern::empty(""),
            channel: 0,
            role: String::new(),
        }
    }
}

impl<E: Event> Voice<E> {
    /// Construct a voice with all fields explicit.
    pub fn new(
        name: impl Into<String>,
        pattern: Pattern<E>,
        channel: u8,
        role: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            pattern,
            channel: channel.min(15),
            role: role.into(),
        }
    }

    /// Construct a voice with default channel 0 and an empty role.
    pub fn from_pattern(name: impl Into<String>, pattern: Pattern<E>) -> Self {
        Self::new(name, pattern, 0, "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::MidiEvent;

    #[test]
    fn channel_is_clamped_to_15() {
        let v: Voice<MidiEvent> = Voice::new("lead", Pattern::empty(""), 99, "lead");
        assert_eq!(v.channel, 15);
    }

    #[test]
    fn from_pattern_defaults_channel_and_role() {
        let p: Pattern<MidiEvent> =
            Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let v = Voice::from_pattern("a", p);
        assert_eq!(v.channel, 0);
        assert!(v.role.is_empty());
    }
}
