//! Space-axis features.

use serde::{Deserialize, Serialize};

use crate::Parameters;

/// Spatial dimensionality.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpatialDimensionality {
    /// Single point (mono).
    #[serde(rename = "0d")]
    Zero,
    /// Single axis (left/right).
    #[serde(rename = "1d")]
    One,
    /// Plane.
    #[serde(rename = "2d")]
    Two,
    /// Volume.
    #[serde(rename = "3d")]
    Three,
    /// Spherical (Ambisonics-style).
    #[serde(rename = "spherical")]
    Spherical,
    /// Unspecified (default sentinel).
    #[serde(rename = "free")]
    #[default]
    Free,
}

/// How spatialisation is encoded.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpatialEncoding {
    /// Single mono channel.
    SingleChannel,
    /// Discrete-channel array.
    DiscreteChannels,
    /// Spherical-harmonic (Ambisonics).
    SphericalHarmonics,
    /// Binaural via HRTF.
    HrtfBinaural,
    /// Wavefield synthesis.
    Wavefield,
    /// Continuous 2-D coordinates.
    ContinuousXy,
    /// Continuous 3-D coordinates.
    ContinuousXyz,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// Orthogonal feature dimensions of a space theory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpaceFeatures {
    /// Identifier for registries / debugging.
    pub name: String,
    /// Spatial dimensionality.
    pub dimensionality: SpatialDimensionality,
    /// How the spatialisation is encoded.
    pub encoding: SpatialEncoding,
    /// Discrete-channel count, when applicable.
    pub channel_count: Option<i32>,
    /// Whether the Z (vertical) axis is meaningful.
    pub has_height: bool,
    /// Sources move during the piece.
    pub has_motion: bool,
    /// Velocity affects pitch.
    pub has_doppler: bool,
    /// Space defined relative to a fixed listener position.
    pub is_listener_centric: bool,
    /// Voices pinned to discrete spatial zones / channel groups.
    pub has_spatial_zones: bool,
    /// Distance attenuation / air absorption modelled.
    pub has_distance_modeling: bool,
    /// Open extension point.
    pub parameters: Parameters,
    /// Free-form notes.
    pub notes: String,
}

impl SpaceFeatures {
    /// Construct space features with the legacy default
    /// `is_listener_centric = true`.
    pub fn new() -> Self {
        Self {
            is_listener_centric: true,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_defaults_listener_centric_true() {
        assert!(SpaceFeatures::new().is_listener_centric);
    }

    #[test]
    fn dimensionality_serialises_with_digit_suffix() {
        assert_eq!(
            serde_json::to_string(&SpatialDimensionality::Two).unwrap(),
            "\"2d\""
        );
    }
}
