//! Timbre-axis features.

use serde::{Deserialize, Serialize};

use crate::Parameters;

/// Synthesis method.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SynthesisMethod {
    /// Unspecified (default sentinel).
    #[default]
    Free,
    /// Subtractive synthesis.
    Subtractive,
    /// Additive synthesis.
    Additive,
    /// Frequency modulation.
    Fm,
    /// Granular synthesis.
    Granular,
    /// Physical modelling.
    PhysicalModelling,
    /// Wavetable.
    Wavetable,
    /// Sample playback.
    Sampled,
    /// Schaefferian musique concrete.
    Concrete,
    /// Vocal-formant synthesis.
    VocalFormant,
    /// Percussive class (kick / snare / hat / ...).
    PercussiveClass,
    /// Spectromorphological evolution.
    Spectromorphological,
    /// Hybrid of multiple methods.
    Hybrid,
}

/// Spectral structure.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpectralStructure {
    /// Harmonic.
    Harmonic,
    /// Inharmonic.
    Inharmonic,
    /// Noise band.
    NoiseBand,
    /// Harmonic with noise.
    HarmonicWithNoise,
    /// Spectromorphological evolution.
    Spectromorphological,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// Orthogonal feature dimensions of a timbre theory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TimbreFeatures {
    /// Identifier for registries / debugging.
    pub name: String,
    /// Synthesis method.
    pub synthesis_method: SynthesisMethod,
    /// Spectral structure.
    pub spectral_structure: SpectralStructure,
    /// A single fundamental governs the spectrum.
    pub has_explicit_fundamental: bool,
    /// Spectrum is decomposable as a sum of named partials.
    pub has_explicit_partials: bool,
    /// Has an attack envelope segment.
    pub has_envelope_attack: bool,
    /// Has a release envelope segment.
    pub has_envelope_release: bool,
    /// Carries a discriminable pitch.
    pub is_pitched: bool,
    /// Percussive timbre class.
    pub is_percussive: bool,
    /// Spectrum changes over the note's duration.
    pub is_evolving: bool,
    /// Timbre is bound to spatial trajectory.
    pub has_spatial_motion: bool,
    /// Approximate dimensionality of the synthesis-parameter space.
    pub parameter_space_dim: Option<i32>,
    /// Open extension point.
    pub parameters: Parameters,
    /// Free-form notes.
    pub notes: String,
}

impl TimbreFeatures {
    /// Construct timbre features with the canonical defaults
    /// `has_envelope_attack = true`, `has_envelope_release = true`,
    /// and `is_pitched = true`.
    pub fn new() -> Self {
        Self {
            has_envelope_attack: true,
            has_envelope_release: true,
            is_pitched: true,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_defaults_envelope_segments_and_pitched() {
        let t = TimbreFeatures::new();
        assert!(t.has_envelope_attack);
        assert!(t.has_envelope_release);
        assert!(t.is_pitched);
    }

    #[test]
    fn synthesis_method_round_trips_for_fm() {
        assert_eq!(
            serde_json::to_string(&SynthesisMethod::Fm).unwrap(),
            "\"fm\""
        );
    }
}
