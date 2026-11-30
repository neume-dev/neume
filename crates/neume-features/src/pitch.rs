//! Pitch-axis features.

use serde::{Deserialize, Serialize};

use crate::Parameters;
use crate::core::{Algebra, Cardinality};

/// Algebraic structure of the interval group.
///
/// - `Additive`: `(Z, +)` (semitones, EDO steps, śruti steps).
/// - `Multiplicative`: `(Q+, *)` (frequency ratios; just,
///   spectral).
/// - `Free`: pitches are opaque labels; no interval structure.
/// - `Stochastic`: intervals drawn from a distribution.
/// - `Graphic`: positions in 2-D notation space.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntervalGroupKind {
    /// `(Z, +)`.
    Additive,
    /// `(Q+, *)`.
    Multiplicative,
    /// Opaque labels with no interval structure.
    #[default]
    Free,
    /// Distribution-drawn intervals.
    Stochastic,
    /// 2-D notation positions.
    Graphic,
}

/// Orthogonal feature dimensions of a pitch theory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PitchFeatures {
    /// Identifier for registries / debugging.
    pub name: String,
    /// Domain size and quotient structure.
    pub cardinality: Cardinality,
    /// Structure of the interval set as a transformation algebra.
    pub interval_group: Algebra,
    /// Whether pitches an octave apart are identified.
    pub octave_equivalence: bool,
    /// Cents per step in equal-tempered systems.
    pub cents_per_step: Option<f64>,
    /// `Z/n` quotient size when `octave_equivalence` is true.
    pub pc_modulus: Option<i32>,
    /// For spectral / harmonic-series indexing.
    pub fundamental_hz: Option<f64>,
    /// Pitches are rational frequency ratios.
    pub is_just: bool,
    /// Pitches indexed by partials of an explicit fundamental.
    pub is_spectral: bool,
    /// Step size strictly smaller than 100 cents.
    pub is_microtonal: bool,
    /// The theory carries pitch at all (`false` for sound-object work).
    pub has_pitch_content: bool,
    /// Open extension point for variant-specific scalars.
    pub parameters: Parameters,
    /// Free-form notes.
    pub notes: String,
}

impl PitchFeatures {
    /// Construct features with the default `has_pitch_content = true`.
    pub fn new() -> Self {
        Self {
            has_pitch_content: true,
            ..Self::default()
        }
    }

    /// Whether pitches are real-valued without a discrete step grid.
    #[must_use]
    pub const fn is_continuous(&self) -> bool {
        matches!(self.cardinality.kind, crate::CardinalityKind::Continuous)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_features_defaults_to_pitch_content_true_via_new() {
        let p = PitchFeatures::new();
        assert!(p.has_pitch_content);
    }

    #[test]
    fn interval_group_kind_round_trips() {
        let k = IntervalGroupKind::Multiplicative;
        let s = serde_json::to_string(&k).unwrap();
        assert_eq!(s, "\"multiplicative\"");
        let back: IntervalGroupKind = serde_json::from_str(&s).unwrap();
        assert_eq!(back, k);
    }
}
