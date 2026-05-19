//! A composition: an ordered sequence of [`Section`]s with metadata.

use serde::{Deserialize, Serialize};

use crate::event::Event;
use crate::section::Section;
use crate::section_metadata::SectionMetadata;
use crate::ticks::{Meter, Ticks};
use crate::timeline::TimelineMeter;

/// A whole piece: title, default tempo and meter, ordered sections,
/// piecewise-constant timeline of meter / tempo changes, and free-form
/// header metadata.
///
/// `bpm` and `meter` are the *ambient* defaults — the values in force
/// when no [`TimelineMeter`] segment covers a query tick. `timeline`
/// records explicit overrides (Lilypond `\time` / `\tempo`, ABC mid-
/// piece `M:` and `Q:`, MusicXML `<sound>` tempo, MIDI tempo metas).
/// Sections store their own playback ordering via `start_tick`;
/// `timeline` is decoupled from section boundaries so a section can
/// span a tempo change or a meter change can fall inside a section.
///
/// `metadata` carries piece-level header data (title, composer, ...).
/// Defaults to the empty record so existing serialised fixtures
/// deserialise unchanged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound(serialize = "E: Event", deserialize = "E: Event"))]
pub struct Composition<E: Event> {
    /// Title of the piece.
    pub title: String,
    /// Ambient (default) tempo in beats per minute.
    pub bpm: f64,
    /// Ambient (default) time signature.
    pub meter: Meter,
    /// Sections in playback order.
    pub sections: Vec<Section<E>>,
    /// Piecewise overrides of `(meter, bpm)` over absolute tick ranges.
    /// Empty timeline means "the ambient `bpm` and `meter` apply
    /// everywhere".
    #[serde(default, skip_serializing_if = "TimelineMeter::is_empty")]
    pub timeline: TimelineMeter,
    /// Piece-level header / engraving metadata.
    #[serde(default, skip_serializing_if = "SectionMetadata::is_empty")]
    pub metadata: SectionMetadata,
}

impl<E: Event> Default for Composition<E> {
    fn default() -> Self {
        Self {
            title: String::new(),
            bpm: 120.0,
            meter: Meter::default(),
            sections: Vec::new(),
            timeline: TimelineMeter::empty(),
            metadata: SectionMetadata::empty(),
        }
    }
}

impl<E: Event> Composition<E> {
    /// Construct a composition with no timeline overrides and empty metadata.
    pub fn new(
        title: impl Into<String>,
        bpm: f64,
        meter: Meter,
        sections: Vec<Section<E>>,
    ) -> Self {
        Self {
            title: title.into(),
            bpm,
            meter,
            sections,
            timeline: TimelineMeter::empty(),
            metadata: SectionMetadata::empty(),
        }
    }

    /// Builder: install a TimelineMeter on the composition.
    #[must_use]
    pub fn with_timeline(mut self, timeline: TimelineMeter) -> Self {
        self.timeline = timeline;
        self
    }

    /// Builder: install metadata.
    #[must_use]
    pub fn with_metadata(mut self, metadata: SectionMetadata) -> Self {
        self.metadata = metadata;
        self
    }

    /// Resolve `(meter, bpm)` at an absolute tick: if any timeline
    /// segment covers `tick`, that segment's values win; otherwise the
    /// composition's ambient `meter` and `bpm` apply.
    #[must_use]
    pub fn meter_bpm_at(&self, tick: Ticks) -> (Meter, f64) {
        if let Some(seg) = self.timeline.at(tick) {
            (seg.meter, seg.bpm)
        } else {
            (self.meter, self.bpm)
        }
    }

    /// Total length in ticks: the maximum section end across the
    /// composition.
    pub fn duration_ticks(&self) -> Ticks {
        self.sections
            .iter()
            .map(Section::end_tick)
            .max()
            .unwrap_or(0)
    }

    /// Look up a section by name.
    pub fn section(&self, name: &str) -> Option<&Section<E>> {
        self.sections.iter().find(|s| s.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::MidiEvent;
    use crate::ticks::BAR;
    use crate::timeline::{TickRange, TimelineSegment};

    #[test]
    fn duration_uses_furthest_section_end() {
        let c: Composition<MidiEvent> = Composition::new(
            "Untitled",
            120.0,
            Meter::standard(),
            vec![
                Section::new("A", 0, 1920, Vec::new()),
                Section::new("B", 1920, 1920, Vec::new()),
            ],
        );
        assert_eq!(c.duration_ticks(), 3840);
    }

    #[test]
    fn meter_bpm_at_falls_back_to_ambient_outside_timeline() {
        let c: Composition<MidiEvent> = Composition::new(
            "U",
            120.0,
            Meter::standard(),
            Vec::new(),
        );
        let (m, b) = c.meter_bpm_at(0);
        assert_eq!(m, Meter::standard());
        assert_eq!(b, 120.0);
    }

    #[test]
    fn timeline_overrides_meter_bpm_inside_segment() {
        let timeline = TimelineMeter::from_segments([TimelineSegment::new(
            TickRange::new(BAR, 2 * BAR),
            Meter::new(6, 8),
            132.0,
        )])
        .unwrap();
        let c: Composition<MidiEvent> = Composition::new(
            "U",
            120.0,
            Meter::standard(),
            Vec::new(),
        )
        .with_timeline(timeline);
        // Outside segment: ambient.
        assert_eq!(c.meter_bpm_at(0), (Meter::standard(), 120.0));
        // Inside segment: timeline override.
        assert_eq!(c.meter_bpm_at(BAR + 100), (Meter::new(6, 8), 132.0));
    }

    #[test]
    fn legacy_json_without_new_fields_deserialises() {
        let j = r#"{
            "title":"X","bpm":120.0,
            "meter":{"beats_per_bar":4,"beat_unit":4},
            "sections":[]
        }"#;
        let c: Composition<MidiEvent> = serde_json::from_str(j).unwrap();
        assert!(c.timeline.is_empty());
        assert!(c.metadata.is_empty());
    }
}
