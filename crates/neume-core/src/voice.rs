//! A named voice: a labelled pattern that participates in
//! constraint-based composition.

use serde::{Deserialize, Serialize};

use crate::pattern::Pattern;

/// A named voice carrying a [`Pattern`].
///
/// Voices are the smallest unit identified in arrangement and
/// constraint evaluation. The legacy Python implementation also carried
/// per-voice MIDI channel and program defaults; in the Rust port both
/// live as direct fields so a voice fully describes its rendering
/// surface without an external lookup.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Voice {
    /// Voice identifier; unique within a [`crate::Section`].
    pub name: String,
    /// The events the voice plays.
    pub pattern: Pattern,
    /// Default MIDI channel for events without a per-event override.
    pub channel: u8,
    /// Free-form role tag (`"lead"`, `"bass"`, `"perc"`, ...).
    pub role: String,
}

impl Voice {
    /// Construct a voice with all fields explicit.
    pub fn new(
        name: impl Into<String>,
        pattern: Pattern,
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
    pub fn from_pattern(name: impl Into<String>, pattern: Pattern) -> Self {
        Self::new(name, pattern, 0, "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Event;

    #[test]
    fn channel_is_clamped_to_15() {
        let v = Voice::new("lead", Pattern::empty(""), 99, "lead");
        assert_eq!(v.channel, 15);
    }

    #[test]
    fn from_pattern_defaults_channel_and_role() {
        let p = Pattern::from_events([Event::new(0, 240, 60, 100, 0).unwrap()], "p");
        let v = Voice::from_pattern("a", p);
        assert_eq!(v.channel, 0);
        assert!(v.role.is_empty());
    }
}
