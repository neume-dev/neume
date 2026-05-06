//! A composition: an ordered sequence of [`Section`]s with metadata.

use serde::{Deserialize, Serialize};

use crate::section::Section;
use crate::ticks::{Meter, Ticks};

/// A whole piece: title, tempo, meter, and ordered sections.
///
/// Sections are stored in the order they play; `start_tick` on each
/// section is authoritative for non-contiguous arrangements (a coda
/// that jumps backward, a pickup before bar 1, ...).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Composition {
    /// Title of the piece.
    pub title: String,
    /// Tempo in beats per minute.
    pub bpm: f64,
    /// Time signature.
    pub meter: Meter,
    /// Sections in playback order.
    pub sections: Vec<Section>,
}

impl Composition {
    /// Construct a composition.
    pub fn new(title: impl Into<String>, bpm: f64, meter: Meter, sections: Vec<Section>) -> Self {
        Self {
            title: title.into(),
            bpm,
            meter,
            sections,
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
    pub fn section(&self, name: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_uses_furthest_section_end() {
        let c = Composition::new(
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
}
