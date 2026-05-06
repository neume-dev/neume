//! A section: a window of musical time with a bag of voices.

use serde::{Deserialize, Serialize};

use crate::ticks::Ticks;
use crate::voice::Voice;

/// A bounded musical span with one or more voices playing concurrently.
///
/// `[start_tick, start_tick + duration_ticks)` is the section's
/// half-open time window in absolute ticks. Voices' patterns are
/// authored relative to `start_tick = 0`; the [`Section::voices`] vector
/// is the authoritative ordering when that ordering matters (mixer
/// stack, constraint evaluation, render order).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    /// Display name for diagnostics and arrangement views.
    pub name: String,
    /// Absolute tick where the section begins.
    pub start_tick: Ticks,
    /// Length of the section in ticks.
    pub duration_ticks: Ticks,
    /// Voices playing within the section.
    pub voices: Vec<Voice>,
}

impl Section {
    /// Construct a named section.
    pub fn new(
        name: impl Into<String>,
        start_tick: Ticks,
        duration_ticks: Ticks,
        voices: Vec<Voice>,
    ) -> Self {
        Self {
            name: name.into(),
            start_tick,
            duration_ticks,
            voices,
        }
    }

    /// Tick position immediately after the section ends.
    pub const fn end_tick(&self) -> Ticks {
        self.start_tick + self.duration_ticks
    }

    /// Look up a voice by name.
    pub fn voice(&self, name: &str) -> Option<&Voice> {
        self.voices.iter().find(|v| v.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_tick_is_start_plus_duration() {
        let s = Section::new("A", 100, 1920, Vec::new());
        assert_eq!(s.end_tick(), 2020);
    }
}
