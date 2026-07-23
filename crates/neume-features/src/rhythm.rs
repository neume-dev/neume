//! Rhythm-axis features.

use serde::{Deserialize, Serialize};

use crate::Parameters;
use crate::core::{Cardinality, Order};

/// How the cycle is internally subdivided.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupingDiscipline {
    /// Western metric (4, 3, 2 sub-divisions).
    Even,
    /// Carnatic / Hindustani / aksak additive grouping.
    Additive,
    /// No internal grouping (default sentinel).
    #[default]
    Free,
    /// Simultaneous distinct subdivisions.
    Polymetric,
    /// Kotekan-style polos / sangsih.
    Interlocking,
    /// Hasty's continuous metric projection.
    Projected,
}

/// Which pulses carry accent.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccentDiscipline {
    /// Strong on the downbeat only.
    Downbeat,
    /// First pulse of each grouping carries accent.
    FirstOfGroup,
    /// Hindustani khali / tāli alternation.
    KhaliPattern,
    /// Irregular accent placement.
    Irregular,
    /// Off-grid syncopation.
    Syncopated,
    /// No fixed accent discipline (default sentinel).
    #[default]
    Free,
}

/// Orthogonal feature dimensions of a rhythm theory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RhythmFeatures {
    /// Identifier for registries / debugging.
    pub name: String,
    /// Discrete pulse count vs. continuous time.
    pub cardinality: Cardinality,
    /// Order structure on the pulse sequence.
    pub order: Order,
    /// Number of pulses per cycle (e.g. 16 for Teental).
    pub cycle_length: Option<i64>,
    /// Internal grouping pattern (e.g. `(4,4,4,4)` for Teental).
    pub grouping: Vec<i64>,
    /// Discipline governing the grouping.
    pub grouping_discipline: GroupingDiscipline,
    /// Anchor unit string for pulses (e.g. `"beat"`, `"matra"`).
    pub pulse_unit: String,
    /// Indices of accented pulses within a cycle.
    pub accent_pattern: Vec<i64>,
    /// Discipline governing accent placement.
    pub accent_discipline: AccentDiscipline,
    /// Whether the cycle starts with an upbeat.
    pub has_anacrusis: bool,
    /// Pulse counts of each polymetric layer.
    pub polymetric_layers: Vec<i64>,
    /// Pulse offset between two interlocking voices.
    pub interlock_offset: Option<i64>,
    /// Beat subdivisions are uneven (swing / shuffle).
    pub is_swung: bool,
    /// Swing ratio: 0.5 even, 0.67 jazz, 0.75 heavy shuffle.
    pub swing_ratio: Option<f64>,
    /// Open extension point.
    pub parameters: Parameters,
    /// Free-form notes.
    pub notes: String,
}

impl RhythmFeatures {
    /// Construct rhythm features with the default `pulse_unit = "beat"`.
    pub fn new() -> Self {
        Self {
            pulse_unit: "beat".into(),
            ..Self::default()
        }
    }

    /// Whether multiple meters run simultaneously.
    #[must_use]
    pub const fn is_polymetric(&self) -> bool {
        matches!(self.grouping_discipline, GroupingDiscipline::Polymetric)
    }

    /// Whether meter is continuously re-projected.
    #[must_use]
    pub const fn has_metric_projection(&self) -> bool {
        matches!(self.grouping_discipline, GroupingDiscipline::Projected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_defaults_pulse_unit_to_beat() {
        let r = RhythmFeatures::new();
        assert_eq!(r.pulse_unit, "beat");
    }

    #[test]
    fn grouping_discipline_serialises_snake_case() {
        let g = GroupingDiscipline::Interlocking;
        assert_eq!(serde_json::to_string(&g).unwrap(), "\"interlocking\"");
    }
}
