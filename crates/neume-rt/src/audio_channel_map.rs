//! Bounded physical-channel mapping primitives.
//!
//! The audio profile and live mixer own names and musical routing. This module
//! owns only the real-time copy law between a negotiated hardware layout and a
//! caller-defined logical layout. Maps are validated and allocated on the
//! control side. Applying a map performs bounded scalar copies, clears every
//! unmapped destination, and never allocates.

use serde::{Deserialize, Serialize};

/// Channel of a mono or stereo logical audio bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioBusChannel {
    /// Equal-gain fold-down of the left and right channels.
    Mono,
    /// Left channel of a stereo bus.
    Left,
    /// Right channel of a stereo bus.
    Right,
}

/// Polarity applied while crossing the physical audio boundary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioChannelPolarity {
    /// Preserve the sample sign.
    #[default]
    Normal,
    /// Invert the sample sign.
    Inverted,
}

impl AudioChannelPolarity {
    /// Apply this polarity to one sample.
    #[must_use]
    pub fn apply(self, sample: f32) -> f32 {
        match self {
            Self::Normal => sample,
            Self::Inverted => -sample,
        }
    }
}

/// One hardware-to-logical input copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HardwareInputChannelRoute {
    /// Zero-based hardware channel in the CPAL input block.
    pub hardware_channel: u16,
    /// Zero-based channel in the mapped logical block.
    pub logical_channel: u16,
    /// Polarity applied during the copy.
    pub polarity: AudioChannelPolarity,
}

/// A validated, allocation-free hardware input map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HardwareInputChannelMap {
    hardware_channels: u16,
    logical_channels: u16,
    routes: Vec<HardwareInputChannelRoute>,
}

/// Invalid physical-channel map.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AudioChannelMapError {
    /// A layout cannot have zero hardware channels.
    #[error("hardware channel count must be greater than zero")]
    ZeroHardwareChannels,
    /// A layout cannot have zero logical channels.
    #[error("logical channel count must be greater than zero")]
    ZeroLogicalChannels,
    /// A prepared map was attached to a differently sized hardware endpoint.
    #[error("hardware channel count mismatch: endpoint has {expected}, map has {actual}")]
    HardwareChannelCountMismatch {
        /// Negotiated endpoint width.
        expected: u16,
        /// Prepared map width.
        actual: u16,
    },
    /// A route references a hardware channel outside the negotiated layout.
    #[error("hardware channel {channel} is outside 0..{channels}")]
    HardwareChannelOutOfRange {
        /// Invalid channel.
        channel: u16,
        /// Negotiated channel count.
        channels: u16,
    },
    /// A route references a logical channel outside the destination layout.
    #[error("logical channel {channel} is outside 0..{channels}")]
    LogicalChannelOutOfRange {
        /// Invalid channel.
        channel: u16,
        /// Logical channel count.
        channels: u16,
    },
    /// Two hardware channels target the same logical input channel.
    #[error("logical input channel {channel} is mapped more than once")]
    DuplicateLogicalInput {
        /// Repeated logical channel.
        channel: u16,
    },
}

impl HardwareInputChannelMap {
    /// Validate an input map prepared on the control side.
    ///
    /// A logical input has one physical owner. Physical channels omitted from
    /// `routes` are ignored. Logical channels omitted from `routes` are
    /// explicitly silent.
    pub fn new(
        hardware_channels: u16,
        logical_channels: u16,
        mut routes: Vec<HardwareInputChannelRoute>,
    ) -> Result<Self, AudioChannelMapError> {
        if hardware_channels == 0 {
            return Err(AudioChannelMapError::ZeroHardwareChannels);
        }
        if logical_channels == 0 {
            return Err(AudioChannelMapError::ZeroLogicalChannels);
        }
        routes.sort_by_key(|route| (route.logical_channel, route.hardware_channel));
        let mut logical_seen = vec![false; usize::from(logical_channels)];
        for route in &routes {
            if route.hardware_channel >= hardware_channels {
                return Err(AudioChannelMapError::HardwareChannelOutOfRange {
                    channel: route.hardware_channel,
                    channels: hardware_channels,
                });
            }
            if route.logical_channel >= logical_channels {
                return Err(AudioChannelMapError::LogicalChannelOutOfRange {
                    channel: route.logical_channel,
                    channels: logical_channels,
                });
            }
            let seen = &mut logical_seen[usize::from(route.logical_channel)];
            if *seen {
                return Err(AudioChannelMapError::DuplicateLogicalInput {
                    channel: route.logical_channel,
                });
            }
            *seen = true;
        }
        Ok(Self {
            hardware_channels,
            logical_channels,
            routes,
        })
    }

    /// Hardware channel count expected by this map.
    #[must_use]
    pub fn hardware_channels(&self) -> u16 {
        self.hardware_channels
    }

    /// Logical channel count produced by this map.
    #[must_use]
    pub fn logical_channels(&self) -> u16 {
        self.logical_channels
    }

    /// Validated channel-copy routes in canonical logical-channel order.
    #[must_use]
    pub fn routes(&self) -> &[HardwareInputChannelRoute] {
        &self.routes
    }

    /// Map one interleaved hardware block into a logical block.
    ///
    /// Complete frames only are processed. The destination is cleared first,
    /// so every unmapped logical channel is silent even when the caller reuses
    /// its buffer.
    pub fn map_block(&self, hardware: &[f32], logical: &mut [f32]) -> usize {
        let hardware_channels = usize::from(self.hardware_channels);
        let logical_channels = usize::from(self.logical_channels);
        let frames = (hardware.len() / hardware_channels).min(logical.len() / logical_channels);
        logical[..frames * logical_channels].fill(0.0);
        for frame in 0..frames {
            let source = frame * hardware_channels;
            let destination = frame * logical_channels;
            for route in &self.routes {
                logical[destination + usize::from(route.logical_channel)] = route
                    .polarity
                    .apply(hardware[source + usize::from(route.hardware_channel)]);
            }
        }
        frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_eight_input_fixture_proves_order_polarity_and_silence() {
        let map = HardwareInputChannelMap::new(
            8,
            4,
            vec![
                HardwareInputChannelRoute {
                    hardware_channel: 5,
                    logical_channel: 0,
                    polarity: AudioChannelPolarity::Normal,
                },
                HardwareInputChannelRoute {
                    hardware_channel: 2,
                    logical_channel: 1,
                    polarity: AudioChannelPolarity::Inverted,
                },
                HardwareInputChannelRoute {
                    hardware_channel: 7,
                    logical_channel: 3,
                    polarity: AudioChannelPolarity::Normal,
                },
            ],
        )
        .unwrap();
        let hardware = [
            0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0,
        ];
        let mut logical = [99.0; 8];
        assert_eq!(map.map_block(&hardware, &mut logical), 2);
        let expected = [5.0, -2.0, 0.0, 7.0, 15.0, -12.0, 0.0, 17.0];
        assert!(
            logical
                .iter()
                .zip(expected)
                .all(|(actual, expected)| (*actual - expected).abs() < f32::EPSILON)
        );
    }

    #[test]
    fn duplicate_logical_input_is_rejected_before_callback_use() {
        let error = HardwareInputChannelMap::new(
            8,
            1,
            vec![
                HardwareInputChannelRoute {
                    hardware_channel: 0,
                    logical_channel: 0,
                    polarity: AudioChannelPolarity::Normal,
                },
                HardwareInputChannelRoute {
                    hardware_channel: 1,
                    logical_channel: 0,
                    polarity: AudioChannelPolarity::Normal,
                },
            ],
        )
        .unwrap_err();
        assert_eq!(
            error,
            AudioChannelMapError::DuplicateLogicalInput { channel: 0 }
        );
    }
}
