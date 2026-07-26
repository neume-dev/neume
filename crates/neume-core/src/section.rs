//! A section: a window of musical time with a bag of voices.

use serde::{Deserialize, Serialize};

use crate::event::Event;
use crate::section_metadata::SectionMetadata;
use crate::ticks::Ticks;
use crate::voice::Voice;

/// A bounded musical span with one or more voices playing concurrently.
///
/// `[start_tick, start_tick + duration_ticks)` is the section's
/// half-open time window in absolute ticks. Voices' patterns are
/// authored relative to `start_tick = 0`; the [`Section::voices`] vector
/// is the authoritative ordering when that ordering matters (mixer
/// stack, constraint evaluation, render order).
///
/// `metadata` carries free-form per-section header data (composer,
/// performer, instrument hint, copyright) used by foreign-DSL bridges
/// that emit section-scoped headers: Lilypond `\header { }` in a
/// `\score { }`, ABC `T:`/`C:`/`O:` per tune, MusicXML `<work>` /
/// `<identification>`. It is explicit in the serialized representation so
/// there is one canonical schema.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound(serialize = "E: Event", deserialize = "E: Event"))]
pub struct Section<E: Event> {
    /// Display name for diagnostics and arrangement views.
    pub name: String,
    /// Absolute tick where the section begins.
    pub start_tick: Ticks,
    /// Length of the section in ticks.
    pub duration_ticks: Ticks,
    /// Voices playing within the section.
    pub voices: Vec<Voice<E>>,
    /// Free-form section-scoped header / engraving metadata.
    pub metadata: SectionMetadata,
}

impl<E: Event> Default for Section<E> {
    fn default() -> Self {
        Self {
            name: String::new(),
            start_tick: 0,
            duration_ticks: 0,
            voices: Vec::new(),
            metadata: SectionMetadata::empty(),
        }
    }
}

impl<E: Event> Section<E> {
    /// Construct a named section with no metadata.
    pub fn new(
        name: impl Into<String>,
        start_tick: Ticks,
        duration_ticks: Ticks,
        voices: Vec<Voice<E>>,
    ) -> Self {
        Self {
            name: name.into(),
            start_tick,
            duration_ticks,
            voices,
            metadata: SectionMetadata::empty(),
        }
    }

    /// Builder-style metadata setter; returns a copy with metadata replaced.
    #[must_use]
    pub fn with_metadata(mut self, metadata: SectionMetadata) -> Self {
        self.metadata = metadata;
        self
    }

    /// Tick position immediately after the section ends.
    pub const fn end_tick(&self) -> Ticks {
        self.start_tick + self.duration_ticks
    }

    /// Look up a voice by name.
    pub fn voice(&self, name: &str) -> Option<&Voice<E>> {
        self.voices.iter().find(|v| v.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::MidiEvent;

    #[test]
    fn end_tick_is_start_plus_duration() {
        let s: Section<MidiEvent> = Section::new("A", 100, 1920, Vec::new());
        assert_eq!(s.end_tick(), 2020);
    }

    #[test]
    fn new_starts_with_empty_metadata() {
        let s: Section<MidiEvent> = Section::new("A", 0, 1920, Vec::new());
        assert!(s.metadata.is_empty());
    }

    #[test]
    fn with_metadata_replaces_field() {
        let m = SectionMetadata::empty().with_title("Etude");
        let s: Section<MidiEvent> = Section::new("A", 0, 1920, Vec::new()).with_metadata(m.clone());
        assert_eq!(s.metadata, m);
    }

    #[test]
    fn serialized_section_requires_metadata() {
        let j = r#"{
            "name":"A","start_tick":0,"duration_ticks":1920,"voices":[]
        }"#;
        let error = serde_json::from_str::<Section<MidiEvent>>(j).unwrap_err();
        assert!(error.to_string().contains("missing field `metadata`"));
    }

    #[test]
    fn empty_metadata_round_trips_explicitly() {
        let section: Section<MidiEvent> = Section::new("A", 0, 1920, Vec::new());
        let value = serde_json::to_value(&section).unwrap();
        assert!(value.get("metadata").is_some());
        assert_eq!(
            serde_json::from_value::<Section<MidiEvent>>(value).unwrap(),
            section
        );
    }
}
