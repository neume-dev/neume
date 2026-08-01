//! Callback timing measurement and physical round-trip calibration.
//!
//! Callback timing and loopback calibration are different evidence. Callback
//! observations report the actual buffers and backend timestamp delay seen by
//! each stream. A loopback probe measures the complete physical output to
//! input path. Neither value is inferred from the requested profile alone.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// Maximum number of fixed-storage trials in one round-trip calibration.
pub const MAX_ROUND_TRIP_TRIALS: u8 = 16;

/// Convert CPAL's output callback-to-playback timestamp distance into frames.
#[must_use]
pub fn cpal_output_device_latency_frames(
    info: &cpal::OutputCallbackInfo,
    sample_rate_hz: u32,
) -> Option<f64> {
    let timestamp = info.timestamp();
    timestamp
        .playback
        .duration_since(&timestamp.callback)
        .map(|duration| duration.as_secs_f64() * f64::from(sample_rate_hz))
}

/// Convert CPAL's capture-to-input-callback timestamp distance into frames.
#[must_use]
pub fn cpal_input_device_latency_frames(
    info: &cpal::InputCallbackInfo,
    sample_rate_hz: u32,
) -> Option<f64> {
    let timestamp = info.timestamp();
    timestamp
        .callback
        .duration_since(&timestamp.capture)
        .map(|duration| duration.as_secs_f64() * f64::from(sample_rate_hz))
}

/// One callback observation supplied by a CPAL input or output callback.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallbackLatencyObservation {
    /// Monotonic callback-entry timestamp in nanoseconds.
    pub callback_monotonic_ns: u64,
    /// Actual whole frames delivered in this callback.
    pub callback_frames: u32,
    /// Backend timestamp distance from callback time to capture or playback.
    /// This is `None` when the backend cannot provide a usable timestamp.
    pub device_latency_frames: Option<f64>,
}

/// Measured callback and one-way device latency state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallbackLatencySnapshot {
    /// Number of valid callback observations.
    pub callback_count: u64,
    /// Requested fixed buffer, or `None` for a backend-selected buffer.
    pub requested_buffer_frames: Option<u32>,
    /// Most recently observed callback size.
    pub latest_callback_frames: u32,
    /// Smallest observed callback size.
    pub minimum_callback_frames: u32,
    /// Largest observed callback size.
    pub maximum_callback_frames: u32,
    /// Running mean of actual callback sizes.
    pub mean_callback_frames: f64,
    /// Running mean of monotonic callback periods expressed as frames.
    pub mean_callback_period_frames: Option<f64>,
    /// Largest absolute callback-period error against the preceding buffer.
    pub peak_callback_jitter_frames: f64,
    /// Latest usable backend timestamp latency.
    pub device_latency_frames: Option<f64>,
    /// Best current one-way estimate. Backend evidence wins; otherwise the
    /// observed callback-buffer size is the conservative estimate.
    pub estimated_one_way_frames: f64,
}

#[derive(Debug, Default)]
struct CallbackLatencyTelemetryInner {
    callback_count: AtomicU64,
    requested_buffer_frames: AtomicU32,
    latest_callback_frames: AtomicU32,
    minimum_callback_frames: AtomicU32,
    maximum_callback_frames: AtomicU32,
    mean_callback_frames_bits: AtomicU64,
    has_callback_period: AtomicBool,
    mean_callback_period_frames_bits: AtomicU64,
    peak_callback_jitter_frames_bits: AtomicU64,
    has_device_latency: AtomicBool,
    device_latency_frames_bits: AtomicU64,
    estimated_one_way_frames_bits: AtomicU64,
}

/// Shared lock-free publication point for callback and device latency.
#[derive(Clone, Debug, Default)]
pub struct CallbackLatencyTelemetry {
    inner: Arc<CallbackLatencyTelemetryInner>,
}

impl CallbackLatencyTelemetry {
    /// Read the most recent callback-local measurement without blocking it.
    #[must_use]
    pub fn snapshot(&self) -> CallbackLatencySnapshot {
        CallbackLatencySnapshot {
            callback_count: self.inner.callback_count.load(Ordering::Acquire),
            requested_buffer_frames: decode_optional_u32(
                self.inner.requested_buffer_frames.load(Ordering::Relaxed),
            ),
            latest_callback_frames: self.inner.latest_callback_frames.load(Ordering::Relaxed),
            minimum_callback_frames: self.inner.minimum_callback_frames.load(Ordering::Relaxed),
            maximum_callback_frames: self.inner.maximum_callback_frames.load(Ordering::Relaxed),
            mean_callback_frames: f64::from_bits(
                self.inner.mean_callback_frames_bits.load(Ordering::Relaxed),
            ),
            mean_callback_period_frames: self
                .inner
                .has_callback_period
                .load(Ordering::Relaxed)
                .then(|| {
                    f64::from_bits(
                        self.inner
                            .mean_callback_period_frames_bits
                            .load(Ordering::Relaxed),
                    )
                }),
            peak_callback_jitter_frames: f64::from_bits(
                self.inner
                    .peak_callback_jitter_frames_bits
                    .load(Ordering::Relaxed),
            ),
            device_latency_frames: self.inner.has_device_latency.load(Ordering::Relaxed).then(
                || {
                    f64::from_bits(
                        self.inner
                            .device_latency_frames_bits
                            .load(Ordering::Relaxed),
                    )
                },
            ),
            estimated_one_way_frames: f64::from_bits(
                self.inner
                    .estimated_one_way_frames_bits
                    .load(Ordering::Relaxed),
            ),
        }
    }

    fn publish(&self, snapshot: CallbackLatencySnapshot) {
        self.inner.requested_buffer_frames.store(
            encode_optional_u32(snapshot.requested_buffer_frames),
            Ordering::Relaxed,
        );
        self.inner
            .latest_callback_frames
            .store(snapshot.latest_callback_frames, Ordering::Relaxed);
        self.inner
            .minimum_callback_frames
            .store(snapshot.minimum_callback_frames, Ordering::Relaxed);
        self.inner
            .maximum_callback_frames
            .store(snapshot.maximum_callback_frames, Ordering::Relaxed);
        self.inner
            .mean_callback_frames_bits
            .store(snapshot.mean_callback_frames.to_bits(), Ordering::Relaxed);
        if let Some(period) = snapshot.mean_callback_period_frames {
            self.inner
                .mean_callback_period_frames_bits
                .store(period.to_bits(), Ordering::Relaxed);
        }
        self.inner.has_callback_period.store(
            snapshot.mean_callback_period_frames.is_some(),
            Ordering::Relaxed,
        );
        self.inner.peak_callback_jitter_frames_bits.store(
            snapshot.peak_callback_jitter_frames.to_bits(),
            Ordering::Relaxed,
        );
        if let Some(latency) = snapshot.device_latency_frames {
            self.inner
                .device_latency_frames_bits
                .store(latency.to_bits(), Ordering::Relaxed);
        }
        self.inner
            .has_device_latency
            .store(snapshot.device_latency_frames.is_some(), Ordering::Relaxed);
        self.inner.estimated_one_way_frames_bits.store(
            snapshot.estimated_one_way_frames.to_bits(),
            Ordering::Relaxed,
        );
        self.inner
            .callback_count
            .store(snapshot.callback_count, Ordering::Release);
    }
}

fn encode_optional_u32(value: Option<u32>) -> u32 {
    value.unwrap_or(0)
}

fn decode_optional_u32(value: u32) -> Option<u32> {
    (value > 0).then_some(value)
}

/// Allocation-free accumulator for one stream's callback timing.
#[derive(Clone, Debug)]
pub struct CallbackLatencyMeter {
    sample_rate_hz: u32,
    requested_buffer_frames: Option<u32>,
    callback_count: u64,
    latest_callback_frames: u32,
    minimum_callback_frames: u32,
    maximum_callback_frames: u32,
    mean_callback_frames: f64,
    period_count: u64,
    mean_callback_period_frames: f64,
    peak_callback_jitter_frames: f64,
    device_latency_frames: Option<f64>,
    previous_timestamp_ns: Option<u64>,
    previous_callback_frames: u32,
    telemetry: CallbackLatencyTelemetry,
}

impl CallbackLatencyMeter {
    /// Construct a stream meter from the negotiated rate and requested buffer.
    pub fn new(
        sample_rate_hz: u32,
        requested_buffer_frames: Option<u32>,
    ) -> Result<Self, LatencyCalibrationError> {
        Self::with_telemetry(
            sample_rate_hz,
            requested_buffer_frames,
            CallbackLatencyTelemetry::default(),
        )
    }

    /// Construct a meter publishing into an existing shared telemetry handle.
    pub fn with_telemetry(
        sample_rate_hz: u32,
        requested_buffer_frames: Option<u32>,
        telemetry: CallbackLatencyTelemetry,
    ) -> Result<Self, LatencyCalibrationError> {
        if sample_rate_hz == 0 {
            return Err(LatencyCalibrationError::InvalidSampleRate(sample_rate_hz));
        }
        if requested_buffer_frames == Some(0) {
            return Err(LatencyCalibrationError::InvalidCallbackFrames(0));
        }
        let meter = Self {
            sample_rate_hz,
            requested_buffer_frames,
            callback_count: 0,
            latest_callback_frames: 0,
            minimum_callback_frames: u32::MAX,
            maximum_callback_frames: 0,
            mean_callback_frames: 0.0,
            period_count: 0,
            mean_callback_period_frames: 0.0,
            peak_callback_jitter_frames: 0.0,
            device_latency_frames: None,
            previous_timestamp_ns: None,
            previous_callback_frames: 0,
            telemetry,
        };
        meter.telemetry.publish(meter.snapshot());
        Ok(meter)
    }

    /// Add one actual callback observation.
    pub fn observe(
        &mut self,
        observation: CallbackLatencyObservation,
    ) -> Result<CallbackLatencySnapshot, LatencyCalibrationError> {
        if observation.callback_frames == 0 {
            return Err(LatencyCalibrationError::InvalidCallbackFrames(0));
        }
        if observation
            .device_latency_frames
            .is_some_and(|frames| !frames.is_finite() || frames < 0.0)
        {
            return Err(LatencyCalibrationError::InvalidDeviceLatency);
        }
        if let Some(previous_ns) = self.previous_timestamp_ns {
            if observation.callback_monotonic_ns <= previous_ns {
                return Err(LatencyCalibrationError::NonMonotonicCallbackTime {
                    previous_ns,
                    actual_ns: observation.callback_monotonic_ns,
                });
            }
            let delta_ns = observation.callback_monotonic_ns - previous_ns;
            let period_frames = delta_ns as f64 * f64::from(self.sample_rate_hz) / 1.0e9;
            self.period_count += 1;
            self.mean_callback_period_frames +=
                (period_frames - self.mean_callback_period_frames) / self.period_count as f64;
            let jitter = (period_frames - f64::from(self.previous_callback_frames)).abs();
            self.peak_callback_jitter_frames = self.peak_callback_jitter_frames.max(jitter);
        }

        self.callback_count += 1;
        self.latest_callback_frames = observation.callback_frames;
        self.minimum_callback_frames = self
            .minimum_callback_frames
            .min(observation.callback_frames);
        self.maximum_callback_frames = self
            .maximum_callback_frames
            .max(observation.callback_frames);
        self.mean_callback_frames += (f64::from(observation.callback_frames)
            - self.mean_callback_frames)
            / self.callback_count as f64;
        if observation.device_latency_frames.is_some() {
            self.device_latency_frames = observation.device_latency_frames;
        }
        self.previous_timestamp_ns = Some(observation.callback_monotonic_ns);
        self.previous_callback_frames = observation.callback_frames;
        let snapshot = self.snapshot();
        self.telemetry.publish(snapshot);
        Ok(snapshot)
    }

    /// Observe one CPAL output callback with its backend playback timestamp.
    pub fn observe_cpal_output(
        &mut self,
        callback_monotonic_ns: u64,
        callback_frames: u32,
        info: &cpal::OutputCallbackInfo,
    ) -> Result<CallbackLatencySnapshot, LatencyCalibrationError> {
        self.observe(CallbackLatencyObservation {
            callback_monotonic_ns,
            callback_frames,
            device_latency_frames: cpal_output_device_latency_frames(info, self.sample_rate_hz),
        })
    }

    /// Observe one CPAL input callback with its backend capture timestamp.
    pub fn observe_cpal_input(
        &mut self,
        callback_monotonic_ns: u64,
        callback_frames: u32,
        info: &cpal::InputCallbackInfo,
    ) -> Result<CallbackLatencySnapshot, LatencyCalibrationError> {
        self.observe(CallbackLatencyObservation {
            callback_monotonic_ns,
            callback_frames,
            device_latency_frames: cpal_input_device_latency_frames(info, self.sample_rate_hz),
        })
    }

    /// Read the current measurement state.
    #[must_use]
    pub fn snapshot(&self) -> CallbackLatencySnapshot {
        let observed_fallback = f64::from(self.latest_callback_frames);
        CallbackLatencySnapshot {
            callback_count: self.callback_count,
            requested_buffer_frames: self.requested_buffer_frames,
            latest_callback_frames: self.latest_callback_frames,
            minimum_callback_frames: if self.callback_count == 0 {
                0
            } else {
                self.minimum_callback_frames
            },
            maximum_callback_frames: self.maximum_callback_frames,
            mean_callback_frames: self.mean_callback_frames,
            mean_callback_period_frames: (self.period_count > 0)
                .then_some(self.mean_callback_period_frames),
            peak_callback_jitter_frames: self.peak_callback_jitter_frames,
            device_latency_frames: self.device_latency_frames,
            estimated_one_way_frames: self.device_latency_frames.unwrap_or(observed_fallback),
        }
    }

    /// Clone the control-side telemetry reader for this callback-local meter.
    #[must_use]
    pub fn telemetry(&self) -> CallbackLatencyTelemetry {
        self.telemetry.clone()
    }

    /// Reset observations after a stream restart without changing its plan.
    pub fn reset(&mut self) {
        self.callback_count = 0;
        self.latest_callback_frames = 0;
        self.minimum_callback_frames = u32::MAX;
        self.maximum_callback_frames = 0;
        self.mean_callback_frames = 0.0;
        self.period_count = 0;
        self.mean_callback_period_frames = 0.0;
        self.peak_callback_jitter_frames = 0.0;
        self.device_latency_frames = None;
        self.previous_timestamp_ns = None;
        self.previous_callback_frames = 0;
        self.telemetry.publish(self.snapshot());
    }
}

/// Fixed-storage calibration configuration.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundTripCalibrationConfig {
    /// Input clock rate used to express the result in seconds.
    pub sample_rate_hz: u32,
    /// Absolute sample threshold identifying a returned probe.
    pub detection_threshold: f32,
    /// Trials required before publishing the median.
    pub required_trials: u8,
    /// Maximum accepted physical round-trip in input frames.
    pub maximum_round_trip_frames: u32,
}

impl RoundTripCalibrationConfig {
    /// Validate the probe detector and fixed trial storage.
    pub fn validate(self) -> Result<Self, LatencyCalibrationError> {
        if self.sample_rate_hz == 0 {
            return Err(LatencyCalibrationError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        if !self.detection_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.detection_threshold)
            || self.detection_threshold == 0.0
        {
            return Err(LatencyCalibrationError::InvalidDetectionThreshold(
                self.detection_threshold,
            ));
        }
        if self.required_trials == 0 || self.required_trials > MAX_ROUND_TRIP_TRIALS {
            return Err(LatencyCalibrationError::InvalidTrialCount(
                self.required_trials,
            ));
        }
        if self.maximum_round_trip_frames == 0 {
            return Err(LatencyCalibrationError::InvalidMaximumRoundTrip(0));
        }
        Ok(self)
    }
}

/// One detected physical loopback probe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundTripTrial {
    /// Output transport frame at which the probe was emitted.
    pub output_frame: u64,
    /// Input frame clock sampled at the same emission boundary.
    pub input_frame_at_emission: u64,
    /// Input frame at which the returned probe was detected.
    pub detected_input_frame: u64,
    /// Complete physical path latency in input frames.
    pub round_trip_frames: u32,
}

/// Robust fixed-trial round-trip result.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundTripCalibration {
    /// Trials represented by this result.
    pub trials: u8,
    /// Smallest observed round trip.
    pub minimum_frames: u32,
    /// Median observed round trip.
    pub median_frames: u32,
    /// Largest observed round trip.
    pub maximum_frames: u32,
    /// Median round trip in seconds at the input clock rate.
    pub median_seconds: f64,
}

#[derive(Clone, Copy, Debug)]
struct ArmedProbe {
    output_frame: u64,
    input_frame_at_emission: u64,
}

/// Allocation-free detector for a physical output-to-input probe.
pub struct RoundTripCalibrator {
    config: RoundTripCalibrationConfig,
    armed: Option<ArmedProbe>,
    trials: [u32; MAX_ROUND_TRIP_TRIALS as usize],
    completed_trials: u8,
    last_trial: Option<RoundTripTrial>,
}

impl RoundTripCalibrator {
    /// Construct a detector with bounded fixed trial storage.
    pub fn new(config: RoundTripCalibrationConfig) -> Result<Self, LatencyCalibrationError> {
        Ok(Self {
            config: config.validate()?,
            armed: None,
            trials: [0; MAX_ROUND_TRIP_TRIALS as usize],
            completed_trials: 0,
            last_trial: None,
        })
    }

    /// Arm one probe using simultaneous output and input clock snapshots.
    pub fn arm_probe(
        &mut self,
        output_frame: u64,
        input_frame_at_emission: u64,
    ) -> Result<(), LatencyCalibrationError> {
        if self.armed.is_some() {
            return Err(LatencyCalibrationError::ProbeAlreadyArmed);
        }
        if self.completed_trials >= self.config.required_trials {
            return Err(LatencyCalibrationError::CalibrationComplete);
        }
        self.armed = Some(ArmedProbe {
            output_frame,
            input_frame_at_emission,
        });
        Ok(())
    }

    /// Arm and write a full-scale probe into the first frame of an output
    /// block. The caller supplies simultaneous output and input clock
    /// snapshots, then physically loops this channel back to the detector.
    pub fn arm_and_write_probe(
        &mut self,
        output_frame: u64,
        input_frame_at_emission: u64,
        output: &mut [f32],
        channels: u16,
        channel: u16,
    ) -> Result<(), LatencyCalibrationError> {
        if channels == 0 || channel >= channels {
            return Err(LatencyCalibrationError::InvalidProbeChannel { channel, channels });
        }
        let channels_usize = usize::from(channels);
        if output.is_empty() {
            return Err(LatencyCalibrationError::EmptyProbeBlock);
        }
        if !output.len().is_multiple_of(channels_usize) {
            return Err(LatencyCalibrationError::UnalignedProbeBlock {
                samples: output.len(),
                channels,
            });
        }
        self.arm_probe(output_frame, input_frame_at_emission)?;
        output[usize::from(channel)] = 1.0;
        Ok(())
    }

    /// Search one interleaved input block for the armed probe.
    ///
    /// Returns the aggregate calibration only when the configured trial count
    /// is complete. [`Self::last_trial`] exposes each individual detection.
    pub fn observe_input_block(
        &mut self,
        first_input_frame: u64,
        input: &[f32],
        channels: u16,
        channel: u16,
    ) -> Result<Option<RoundTripCalibration>, LatencyCalibrationError> {
        if channels == 0 || channel >= channels {
            return Err(LatencyCalibrationError::InvalidProbeChannel { channel, channels });
        }
        let channels_usize = usize::from(channels);
        if !input.len().is_multiple_of(channels_usize) {
            return Err(LatencyCalibrationError::UnalignedProbeBlock {
                samples: input.len(),
                channels,
            });
        }
        let Some(armed) = self.armed else {
            return Ok(None);
        };

        for (offset, frame) in input.chunks_exact(channels_usize).enumerate() {
            let detected_input_frame = first_input_frame.saturating_add(offset as u64);
            if detected_input_frame < armed.input_frame_at_emission {
                continue;
            }
            let elapsed = detected_input_frame - armed.input_frame_at_emission;
            if elapsed > u64::from(self.config.maximum_round_trip_frames) {
                self.armed = None;
                return Err(LatencyCalibrationError::ProbeExpired {
                    maximum_frames: self.config.maximum_round_trip_frames,
                });
            }
            if frame[usize::from(channel)].abs() >= self.config.detection_threshold {
                let round_trip_frames = elapsed as u32;
                let trial = RoundTripTrial {
                    output_frame: armed.output_frame,
                    input_frame_at_emission: armed.input_frame_at_emission,
                    detected_input_frame,
                    round_trip_frames,
                };
                self.trials[usize::from(self.completed_trials)] = round_trip_frames;
                self.completed_trials += 1;
                self.last_trial = Some(trial);
                self.armed = None;
                return Ok(self.completed().then(|| self.result()));
            }
        }

        let block_end = first_input_frame.saturating_add((input.len() / channels_usize) as u64);
        if block_end.saturating_sub(armed.input_frame_at_emission)
            > u64::from(self.config.maximum_round_trip_frames)
        {
            self.armed = None;
            return Err(LatencyCalibrationError::ProbeExpired {
                maximum_frames: self.config.maximum_round_trip_frames,
            });
        }
        Ok(None)
    }

    /// Most recently detected trial.
    #[must_use]
    pub fn last_trial(&self) -> Option<RoundTripTrial> {
        self.last_trial
    }

    /// Whether the configured number of trials has completed.
    #[must_use]
    pub fn completed(&self) -> bool {
        self.completed_trials == self.config.required_trials
    }

    /// Clear trials and any armed probe for a fresh calibration.
    pub fn reset(&mut self) {
        self.armed = None;
        self.trials.fill(0);
        self.completed_trials = 0;
        self.last_trial = None;
    }

    fn result(&self) -> RoundTripCalibration {
        let trial_count = usize::from(self.completed_trials);
        let mut sorted = self.trials;
        sorted[..trial_count].sort_unstable();
        let median_frames = if trial_count.is_multiple_of(2) {
            let lower = u64::from(sorted[trial_count / 2 - 1]);
            let upper = u64::from(sorted[trial_count / 2]);
            lower.midpoint(upper) as u32
        } else {
            sorted[trial_count / 2]
        };
        RoundTripCalibration {
            trials: self.completed_trials,
            minimum_frames: sorted[0],
            median_frames,
            maximum_frames: sorted[trial_count - 1],
            median_seconds: f64::from(median_frames) / f64::from(self.config.sample_rate_hz),
        }
    }
}

/// Latency calibration configuration or observation failure.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum LatencyCalibrationError {
    /// A sample rate must be positive.
    #[error("latency measurement sample rate must be positive, got {0}")]
    InvalidSampleRate(u32),
    /// A callback must contain at least one frame.
    #[error("callback frame count must be positive, got {0}")]
    InvalidCallbackFrames(u32),
    /// Backend timestamp latency must be finite and non-negative.
    #[error("backend device latency must be finite and non-negative")]
    InvalidDeviceLatency,
    /// Monotonic callback time moved backward or repeated.
    #[error("callback timestamp {actual_ns} ns did not follow {previous_ns} ns")]
    NonMonotonicCallbackTime {
        /// Previous timestamp.
        previous_ns: u64,
        /// Rejected timestamp.
        actual_ns: u64,
    },
    /// Probe threshold must be normalized and positive.
    #[error("probe detection threshold must be finite and within (0, 1], got {0}")]
    InvalidDetectionThreshold(f32),
    /// Trial count exceeded fixed calibration storage.
    #[error("round-trip trials must be within 1..={MAX_ROUND_TRIP_TRIALS}, got {0}")]
    InvalidTrialCount(u8),
    /// The detector needs a finite search window.
    #[error("maximum round-trip frames must be positive, got {0}")]
    InvalidMaximumRoundTrip(u32),
    /// A second probe cannot replace one still being measured.
    #[error("a round-trip probe is already armed")]
    ProbeAlreadyArmed,
    /// Completed trials must be reset before another probe.
    #[error("round-trip calibration is already complete")]
    CalibrationComplete,
    /// Probe input channel was outside the interleaved block.
    #[error("probe channel {channel} is outside {channels} input channels")]
    InvalidProbeChannel {
        /// Selected channel.
        channel: u16,
        /// Available channels.
        channels: u16,
    },
    /// A probe needs at least one output frame.
    #[error("round-trip probe output block is empty")]
    EmptyProbeBlock,
    /// Probe block ended with a partial frame.
    #[error("probe block has {samples} samples, not a multiple of {channels} channels")]
    UnalignedProbeBlock {
        /// Supplied samples.
        samples: usize,
        /// Available channels.
        channels: u16,
    },
    /// The probe did not return within the configured physical path bound.
    #[error("round-trip probe exceeded {maximum_frames} input frames")]
    ProbeExpired {
        /// Configured search bound.
        maximum_frames: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callback_meter_reports_actual_variable_buffers_and_backend_latency() {
        let mut meter = CallbackLatencyMeter::new(48_000, Some(256)).unwrap();
        let telemetry = meter.telemetry();
        meter
            .observe(CallbackLatencyObservation {
                callback_monotonic_ns: 1_000_000_000,
                callback_frames: 240,
                device_latency_frames: None,
            })
            .unwrap();
        let snapshot = meter
            .observe(CallbackLatencyObservation {
                callback_monotonic_ns: 1_005_000_000,
                callback_frames: 256,
                device_latency_frames: Some(384.5),
            })
            .unwrap();
        assert_eq!(snapshot.requested_buffer_frames, Some(256));
        assert_eq!(snapshot.minimum_callback_frames, 240);
        assert_eq!(snapshot.maximum_callback_frames, 256);
        assert!(
            snapshot
                .mean_callback_period_frames
                .is_some_and(|frames| (frames - 240.0).abs() < f64::EPSILON)
        );
        assert_eq!(snapshot.device_latency_frames, Some(384.5));
        assert!((snapshot.estimated_one_way_frames - 384.5).abs() < f64::EPSILON);
        assert_eq!(telemetry.snapshot(), snapshot);
    }

    #[test]
    fn cpal_timestamp_helpers_report_capture_and_playback_distance() {
        let callback = cpal::StreamInstant::new(10, 0);
        let output_info = cpal::OutputCallbackInfo::new(cpal::OutputStreamTimestamp {
            callback,
            playback: callback.add(std::time::Duration::from_millis(8)).unwrap(),
        });
        let input_info = cpal::InputCallbackInfo::new(cpal::InputStreamTimestamp {
            callback,
            capture: callback.sub(std::time::Duration::from_millis(6)).unwrap(),
        });
        assert!(
            cpal_output_device_latency_frames(&output_info, 48_000)
                .is_some_and(|frames| (frames - 384.0).abs() < f64::EPSILON)
        );
        assert!(
            cpal_input_device_latency_frames(&input_info, 48_000)
                .is_some_and(|frames| (frames - 288.0).abs() < f64::EPSILON)
        );
    }

    mod synthetic_loopback {
        use super::*;

        fn config(required_trials: u8) -> RoundTripCalibrationConfig {
            RoundTripCalibrationConfig {
                sample_rate_hz: 48_000,
                detection_threshold: 0.75,
                required_trials,
                maximum_round_trip_frames: 2_048,
            }
        }

        #[test]
        fn measures_round_trip_frames_across_callback_boundaries() {
            let mut calibrator = RoundTripCalibrator::new(config(5)).unwrap();
            let delays = [385_u32, 384, 386, 383, 384];
            let mut complete = None;
            for (trial, delay) in delays.into_iter().enumerate() {
                let epoch = trial as u64 * 10_000;
                calibrator.arm_probe(epoch, epoch + 100).unwrap();
                let first_block = vec![0.0; 256 * 2];
                assert!(
                    calibrator
                        .observe_input_block(epoch + 100, &first_block, 2, 1)
                        .unwrap()
                        .is_none()
                );
                let mut second_block = vec![0.0; 256 * 2];
                let offset = usize::try_from(delay - 256).unwrap();
                second_block[offset * 2 + 1] = 1.0;
                complete = calibrator
                    .observe_input_block(epoch + 356, &second_block, 2, 1)
                    .unwrap();
                assert_eq!(calibrator.last_trial().unwrap().round_trip_frames, delay);
            }

            let result = complete.unwrap();
            assert_eq!(result.trials, 5);
            assert_eq!(result.minimum_frames, 383);
            assert_eq!(result.median_frames, 384);
            assert_eq!(result.maximum_frames, 386);
            assert!((result.median_seconds - 0.008).abs() < f64::EPSILON);
        }

        #[test]
        fn probe_writer_arms_and_targets_one_physical_channel() {
            let mut calibrator = RoundTripCalibrator::new(config(1)).unwrap();
            let mut output = [0.0; 8];
            calibrator
                .arm_and_write_probe(12, 20, &mut output, 4, 2)
                .unwrap();
            assert!(output.iter().enumerate().all(|(index, sample)| {
                let expected = if index == 2 { 1.0 } else { 0.0 };
                (*sample - expected).abs() < f32::EPSILON
            }));
            assert!(matches!(
                calibrator.arm_probe(13, 21),
                Err(LatencyCalibrationError::ProbeAlreadyArmed)
            ));
        }

        #[test]
        fn missing_probe_expires_at_a_declared_bound() {
            let mut calibrator = RoundTripCalibrator::new(config(1)).unwrap();
            calibrator.arm_probe(0, 0).unwrap();
            let silence = vec![0.0; 2_049];
            assert!(matches!(
                calibrator.observe_input_block(0, &silence, 1, 0),
                Err(LatencyCalibrationError::ProbeExpired { .. })
            ));
        }
    }
}
