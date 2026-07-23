//! Groove-axis features.

use serde::{Deserialize, Serialize};

use crate::Parameters;

/// Kind of micro-timing deviation.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviationKind {
    /// Strict grid; no deviation.
    None,
    /// Uniform push (early relative to grid).
    UniformPush,
    /// Uniform lag (late relative to grid).
    UniformLag,
    /// Per-event Gaussian jitter.
    GaussianJitter,
    /// Uneven subdivision (swing / shuffle).
    UnevenSubdivision,
    /// Irregular subdivision (aksak, etc.).
    IrregularSubdivision,
    /// Per-voice Gaussian jitter.
    VoiceSpecificJitter,
    /// Per-voice uniform lag.
    VoiceSpecificLag,
    /// Vinyl-flutter style low-frequency tempo modulation.
    LowFreqTempoModulation,
    /// Captured live micro-timing curve.
    CapturedMicroTiming,
    /// Continuous tempo drift (rubato).
    ContinuousTempoDrift,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// Determinism of the groove process.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrooveDeterminism {
    /// Deterministic given the input pattern.
    Deterministic,
    /// Stochastic process driving deviations.
    Stochastic,
    /// Captured live performance replayed at performance.
    Playback,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// Orthogonal feature dimensions of a groove theory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GrooveFeatures {
    /// Identifier for registries / debugging.
    pub name: String,
    /// Kind of micro-timing deviation.
    pub deviation_kind: DeviationKind,
    /// Determinism of the groove process.
    pub determinism: GrooveDeterminism,
    /// Beat subdivisions are uneven. This is orthogonal to
    /// [`DeviationKind`]: swing can accompany voice-specific or irregular
    /// deviations as well as [`DeviationKind::UnevenSubdivision`].
    pub has_swing: bool,
    /// Swing ratio: 0.5 even, 0.67 jazz, 0.75 shuffle.
    pub swing_ratio: Option<f64>,
    /// Voices land slightly before the beat. This may accompany deviation
    /// kinds other than [`DeviationKind::UniformPush`].
    pub has_anticipation: bool,
    /// Voices land slightly after the beat. This may accompany deviation
    /// kinds other than [`DeviationKind::UniformLag`].
    pub has_lag: bool,
    /// Mean push (negative) or lag (positive) in milliseconds.
    pub offset_ms: Option<f64>,
    /// Standard deviation of stochastic timing jitter, in ms.
    pub jitter_stddev_ms: Option<f64>,
    /// Drift period in seconds.
    pub drift_period_seconds: Option<f64>,
    /// Drift depth as a percentage (0.3 == 30%).
    pub drift_depth_pct: Option<f64>,
    /// Open extension point.
    pub parameters: Parameters,
    /// Free-form notes.
    pub notes: String,
}

impl GrooveFeatures {
    /// Whether different voices use distinct timing deviations.
    #[must_use]
    pub const fn is_voice_specific(&self) -> bool {
        matches!(
            self.deviation_kind,
            DeviationKind::VoiceSpecificJitter | DeviationKind::VoiceSpecificLag
        )
    }

    /// Whether tempo has low-frequency drift.
    #[must_use]
    pub const fn has_low_freq_drift(&self) -> bool {
        matches!(self.deviation_kind, DeviationKind::LowFreqTempoModulation)
    }

    /// Whether timing follows continuous rubato.
    #[must_use]
    pub const fn is_rubato(&self) -> bool {
        matches!(self.deviation_kind, DeviationKind::ContinuousTempoDrift)
    }

    /// Whether timing replays a captured performance.
    #[must_use]
    pub const fn is_captured_replay(&self) -> bool {
        matches!(self.deviation_kind, DeviationKind::CapturedMicroTiming)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deviation_kind_default_is_free() {
        assert_eq!(DeviationKind::default(), DeviationKind::Free);
    }

    #[test]
    fn groove_features_round_trip_through_serde() {
        let g = GrooveFeatures {
            name: "swing".into(),
            deviation_kind: DeviationKind::UnevenSubdivision,
            determinism: GrooveDeterminism::Deterministic,
            has_swing: true,
            swing_ratio: Some(0.67),
            ..Default::default()
        };
        let json = serde_json::to_string(&g).unwrap();
        let back: GrooveFeatures = serde_json::from_str(&json).unwrap();
        assert_eq!(back, g);
    }
}
