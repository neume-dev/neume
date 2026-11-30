//! Duplex clock relationships and long-run drift measurement.
//!
//! The output device remains the [`neume_engine::Transport`] frame authority. An
//! input endpoint either shares that exact backend-qualified device clock or
//! crosses an explicit bounded bridge. Two independently identified devices
//! are never treated as synchronous merely because their nominal rates match.

use serde::{Deserialize, Serialize};

use crate::{
    AsyncBridgeConfig, AsyncBridgeError, AsyncBridgeTuning, AudioDeviceIdentity, AudioDirection,
    PreparedAudioEndpoint,
};
use neume_engine::Transport;

/// Relationship between the physical input and output clocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuplexClockMode {
    /// No input stream participates in the active plan.
    #[default]
    OutputOnly,
    /// Input and output use one backend-qualified device and one rate.
    SharedDevice,
    /// Input and output are independently identified hardware clocks.
    IndependentDevices,
}

impl DuplexClockMode {
    /// Stable diagnostic label for UI and performance-log projections.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OutputOnly => "output_only",
            Self::SharedDevice => "shared_device",
            Self::IndependentDevices => "independent_devices",
        }
    }
}

/// Explicit policy for independently clocked devices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", content = "tuning", rename_all = "snake_case")]
pub enum SplitClockPolicy {
    /// Reject the split-device plan before either stream starts.
    #[default]
    Reject,
    /// Cross the input into the output transport domain with a bounded bridge.
    BoundedAdaptation(AsyncBridgeTuning),
}

/// Resolved clock facts for one transactional audio-open plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuplexClockPlan {
    /// Physical clock relationship.
    pub mode: DuplexClockMode,
    /// Output transport authority.
    pub output_device: AudioDeviceIdentity,
    /// Output transport rate.
    pub output_rate_hz: u32,
    /// Input device when present.
    pub input_device: Option<AudioDeviceIdentity>,
    /// Input frame-clock rate when present.
    pub input_rate_hz: Option<u32>,
    /// Validated bridge tuning for independent clocks only.
    pub bridge_tuning: Option<AsyncBridgeTuning>,
}

impl DuplexClockPlan {
    /// Resolve a clock plan from the same prepared identities used to open
    /// CPAL streams.
    pub fn resolve(
        output: &PreparedAudioEndpoint,
        input: Option<&PreparedAudioEndpoint>,
        split_policy: SplitClockPolicy,
    ) -> Result<Self, DuplexClockError> {
        if output.direction != AudioDirection::Output {
            return Err(DuplexClockError::WrongEndpointDirection {
                expected: AudioDirection::Output,
                actual: output.direction,
            });
        }
        let Some(input) = input else {
            return Ok(Self {
                mode: DuplexClockMode::OutputOnly,
                output_device: output.device.clone(),
                output_rate_hz: output.sample_rate_hz,
                input_device: None,
                input_rate_hz: None,
                bridge_tuning: None,
            });
        };
        if input.direction != AudioDirection::Input {
            return Err(DuplexClockError::WrongEndpointDirection {
                expected: AudioDirection::Input,
                actual: input.direction,
            });
        }

        let shared_device = output.device == input.device;
        if shared_device && output.sample_rate_hz != input.sample_rate_hz {
            return Err(DuplexClockError::SharedDeviceRateMismatch {
                output: output.sample_rate_hz,
                input: input.sample_rate_hz,
            });
        }

        let (mode, bridge_tuning) = if shared_device {
            (DuplexClockMode::SharedDevice, None)
        } else {
            match split_policy {
                SplitClockPolicy::Reject => {
                    return Err(DuplexClockError::IndependentDevicesRejected {
                        output: output.device.clone(),
                        input: input.device.clone(),
                    });
                }
                SplitClockPolicy::BoundedAdaptation(tuning) => {
                    tuning.validate()?;
                    (DuplexClockMode::IndependentDevices, Some(tuning))
                }
            }
        };

        Ok(Self {
            mode,
            output_device: output.device.clone(),
            output_rate_hz: output.sample_rate_hz,
            input_device: Some(input.device.clone()),
            input_rate_hz: Some(input.sample_rate_hz),
            bridge_tuning,
        })
    }

    /// Build the bounded bridge configuration after the live owner has
    /// resolved the input profile's logical channel map.
    pub fn bridge_config(
        &self,
        logical_channels: u16,
    ) -> Result<Option<AsyncBridgeConfig>, DuplexClockError> {
        let Some(tuning) = self.bridge_tuning else {
            return Ok(None);
        };
        let input_rate_hz = self
            .input_rate_hz
            .expect("independent clock plan always has an input rate");
        Ok(Some(
            AsyncBridgeConfig {
                channels: logical_channels,
                input_rate_hz,
                output_rate_hz: self.output_rate_hz,
                tuning,
            }
            .validate()?,
        ))
    }

    /// Verify that the current transport is bound to the output authority.
    pub fn validate_transport(&self, transport: &Transport) -> Result<(), DuplexClockError> {
        let actual = transport.sample_rate();
        if actual != self.output_rate_hz {
            return Err(DuplexClockError::TransportRateMismatch {
                expected: self.output_rate_hz,
                actual,
            });
        }
        Ok(())
    }
}

/// Unsafe clock plan or invalid bridge configuration.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DuplexClockError {
    /// A prepared endpoint appeared in the wrong plan position.
    #[error("expected {expected:?} endpoint, got {actual:?}")]
    WrongEndpointDirection {
        /// Required direction.
        expected: AudioDirection,
        /// Supplied direction.
        actual: AudioDirection,
    },
    /// One physical device cannot be opened as one clock at two rates.
    #[error("shared duplex device has output rate {output} Hz and input rate {input} Hz")]
    SharedDeviceRateMismatch {
        /// Output rate.
        output: u32,
        /// Input rate.
        input: u32,
    },
    /// Split clocks lacked an explicit bounded-adaptation policy.
    #[error(
        "independent audio devices are unsafe without bounded adaptation: output {output:?}, input {input:?}"
    )]
    IndependentDevicesRejected {
        /// Output device identity.
        output: AudioDeviceIdentity,
        /// Input device identity.
        input: AudioDeviceIdentity,
    },
    /// Transport was not bound to the authoritative output rate.
    #[error("transport rate is {actual} Hz, expected output clock rate {expected} Hz")]
    TransportRateMismatch {
        /// Planned output rate.
        expected: u32,
        /// Current transport rate.
        actual: u32,
    },
    /// Negotiated identities contradicted the profile's explicit intent.
    #[error("declared clock mode {declared} resolved as {actual:?}")]
    DeclaredModeMismatch {
        /// Stable authored policy label.
        declared: &'static str,
        /// Resolved physical relationship.
        actual: DuplexClockMode,
    },
    /// Bounded bridge configuration was invalid.
    #[error(transparent)]
    Bridge(#[from] AsyncBridgeError),
}

/// Long-run difference between cumulative input and output clock progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClockDriftSnapshot {
    /// Output-domain frames in the measurement window.
    pub output_frames: u64,
    /// Input-domain frames in the measurement window.
    pub input_frames: u64,
    /// Input frames beyond the nominal-rate expectation. Negative is slow.
    pub drift_input_frames: f64,
    /// Rate error in parts per million. Positive means input runs fast.
    pub drift_ppm: f64,
}

/// Baseline-relative clock drift meter.
#[derive(Clone, Debug)]
pub struct ClockDriftMeter {
    input_rate_hz: u32,
    output_rate_hz: u32,
    baseline: Option<(u64, u64)>,
}

impl ClockDriftMeter {
    /// Construct from positive nominal clock rates.
    pub fn new(input_rate_hz: u32, output_rate_hz: u32) -> Result<Self, DuplexClockError> {
        let config = AsyncBridgeConfig {
            channels: 1,
            input_rate_hz,
            output_rate_hz,
            tuning: AsyncBridgeTuning::default(),
        }
        .validate()?;
        Ok(Self {
            input_rate_hz: config.input_rate_hz,
            output_rate_hz: config.output_rate_hz,
            baseline: None,
        })
    }

    /// Observe cumulative callback frame clocks.
    ///
    /// The first observation establishes a common epoch. Later observations
    /// return `None` until output time advances, avoiding startup-order skew.
    pub fn observe(
        &mut self,
        input_frame_clock: u64,
        output_frame_clock: u64,
    ) -> Option<ClockDriftSnapshot> {
        let (base_input, base_output) = *self
            .baseline
            .get_or_insert((input_frame_clock, output_frame_clock));
        let input_frames = input_frame_clock.saturating_sub(base_input);
        let output_frames = output_frame_clock.saturating_sub(base_output);
        if output_frames == 0 {
            return None;
        }
        let expected_input_frames =
            output_frames as f64 * f64::from(self.input_rate_hz) / f64::from(self.output_rate_hz);
        let drift_input_frames = input_frames as f64 - expected_input_frames;
        Some(ClockDriftSnapshot {
            output_frames,
            input_frames,
            drift_input_frames,
            drift_ppm: drift_input_frames / expected_input_frames * 1_000_000.0,
        })
    }

    /// Clear the common epoch after a stream restart.
    pub fn reset(&mut self) {
        self.baseline = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AudioChannelRole, AudioSampleFormat};

    fn endpoint(
        direction: AudioDirection,
        backend_device_id: &str,
        rate: u32,
    ) -> PreparedAudioEndpoint {
        PreparedAudioEndpoint {
            direction,
            device: AudioDeviceIdentity {
                backend: "virtual".to_owned(),
                backend_device_id: backend_device_id.to_owned(),
            },
            sample_rate_hz: rate,
            buffer_frames: Some(256),
            sample_format: AudioSampleFormat::F32,
            channels: 2,
            roles: Vec::<AudioChannelRole>::new(),
        }
    }

    #[test]
    fn exact_device_identity_selects_one_duplex_clock() {
        let output = endpoint(AudioDirection::Output, "duplex-1", 48_000);
        let input = endpoint(AudioDirection::Input, "duplex-1", 48_000);
        let plan =
            DuplexClockPlan::resolve(&output, Some(&input), SplitClockPolicy::Reject).unwrap();
        assert_eq!(plan.mode, DuplexClockMode::SharedDevice);
        assert!(plan.bridge_config(2).unwrap().is_none());
    }

    #[test]
    fn nominally_equal_split_devices_are_rejected_by_default() {
        let output = endpoint(AudioDirection::Output, "out-1", 48_000);
        let input = endpoint(AudioDirection::Input, "in-1", 48_000);
        assert!(matches!(
            DuplexClockPlan::resolve(&output, Some(&input), SplitClockPolicy::Reject),
            Err(DuplexClockError::IndependentDevicesRejected { .. })
        ));
    }

    #[test]
    fn bounded_policy_produces_exact_bridge_rates() {
        let output = endpoint(AudioDirection::Output, "out-1", 48_000);
        let input = endpoint(AudioDirection::Input, "in-1", 44_100);
        let plan = DuplexClockPlan::resolve(
            &output,
            Some(&input),
            SplitClockPolicy::BoundedAdaptation(AsyncBridgeTuning::default()),
        )
        .unwrap();
        assert_eq!(plan.mode, DuplexClockMode::IndependentDevices);
        let bridge = plan.bridge_config(6).unwrap().unwrap();
        assert_eq!(bridge.channels, 6);
        assert_eq!(bridge.input_rate_hz, 44_100);
        assert_eq!(bridge.output_rate_hz, 48_000);
    }

    #[test]
    fn shared_device_at_two_rates_is_rejected() {
        let output = endpoint(AudioDirection::Output, "duplex-1", 48_000);
        let input = endpoint(AudioDirection::Input, "duplex-1", 44_100);
        assert!(matches!(
            DuplexClockPlan::resolve(
                &output,
                Some(&input),
                SplitClockPolicy::BoundedAdaptation(AsyncBridgeTuning::default())
            ),
            Err(DuplexClockError::SharedDeviceRateMismatch { .. })
        ));
    }

    #[test]
    fn drift_meter_uses_a_common_epoch_and_nominal_rate_ratio() {
        let mut meter = ClockDriftMeter::new(44_100, 48_000).unwrap();
        assert!(meter.observe(7_000, 9_000).is_none());
        let exact = meter.observe(51_100, 57_000).unwrap();
        assert!(exact.drift_input_frames.abs() < f64::EPSILON);
        assert!(exact.drift_ppm.abs() < f64::EPSILON);

        meter.reset();
        assert!(meter.observe(0, 0).is_none());
        let fast = meter.observe(44_144, 48_000).unwrap();
        assert!((fast.drift_ppm - 997.732_426_303_855).abs() < 1.0e-6);
    }
}
