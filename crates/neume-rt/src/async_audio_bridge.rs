//! Bounded adaptation between independent real-time audio clocks.
//!
//! This is a streaming clock-domain bridge. It is intentionally separate from
//! [`crate::ClipPlayer`], whose source has a fixed duration and a user-selected
//! playback rate. Here the source is an unbounded live stream, so buffer fill
//! is the feedback signal and every queue is strictly bounded.

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicU64, AtomicUsize, Ordering};

use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use serde::{Deserialize, Serialize};

/// Control parameters shared by independent-clock bridge instances.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AsyncBridgeTuning {
    /// Total bounded queue capacity in whole frames.
    pub capacity_frames: usize,
    /// Queue fill sought by the correction controller.
    pub target_fill_frames: usize,
    /// Absolute correction limit in parts per million.
    pub max_correction_ppm: u32,
    /// Proportional correction at a one-target-depth fill error.
    pub proportional_gain_ppm: u32,
}

impl Default for AsyncBridgeTuning {
    fn default() -> Self {
        Self {
            capacity_frames: 4_096,
            target_fill_frames: 2_048,
            max_correction_ppm: 2_000,
            proportional_gain_ppm: 4_000,
        }
    }
}

impl AsyncBridgeTuning {
    /// Validate boundedness and controller limits before stream construction.
    pub fn validate(self) -> Result<Self, AsyncBridgeError> {
        if self.capacity_frames < 4 {
            return Err(AsyncBridgeError::InvalidCapacity(self.capacity_frames));
        }
        if self.target_fill_frames < 2
            || self.target_fill_frames > self.capacity_frames.saturating_sub(2)
        {
            return Err(AsyncBridgeError::InvalidTargetFill {
                target: self.target_fill_frames,
                capacity: self.capacity_frames,
            });
        }
        if self.max_correction_ppm == 0 || self.max_correction_ppm > 100_000 {
            return Err(AsyncBridgeError::InvalidCorrectionLimit(
                self.max_correction_ppm,
            ));
        }
        if self.proportional_gain_ppm == 0 || self.proportional_gain_ppm > 1_000_000 {
            return Err(AsyncBridgeError::InvalidProportionalGain(
                self.proportional_gain_ppm,
            ));
        }
        Ok(self)
    }
}

/// Complete immutable configuration for one bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AsyncBridgeConfig {
    /// Interleaved logical channels transported together.
    pub channels: u16,
    /// Nominal source clock rate.
    pub input_rate_hz: u32,
    /// Transport and destination clock rate.
    pub output_rate_hz: u32,
    /// Bounded queue and controller tuning.
    pub tuning: AsyncBridgeTuning,
}

impl AsyncBridgeConfig {
    /// Validate and return a construction-safe configuration.
    pub fn validate(self) -> Result<Self, AsyncBridgeError> {
        if self.channels == 0 {
            return Err(AsyncBridgeError::InvalidChannels(self.channels));
        }
        if self.input_rate_hz == 0 || self.output_rate_hz == 0 {
            return Err(AsyncBridgeError::InvalidSampleRates {
                input: self.input_rate_hz,
                output: self.output_rate_hz,
            });
        }
        self.tuning.validate()?;
        self.tuning
            .capacity_frames
            .checked_mul(usize::from(self.channels))
            .ok_or(AsyncBridgeError::CapacityOverflow)?;
        Ok(self)
    }
}

/// Configuration or block-shape failure at a clock-domain boundary.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AsyncBridgeError {
    /// A bridge must carry at least one logical channel.
    #[error("asynchronous audio bridge channel count must be positive, got {0}")]
    InvalidChannels(u16),
    /// Both nominal rates must be positive.
    #[error(
        "asynchronous audio bridge rates must be positive, got input {input} and output {output}"
    )]
    InvalidSampleRates {
        /// Input rate.
        input: u32,
        /// Output rate.
        output: u32,
    },
    /// The bounded queue cannot retain interpolation state at this capacity.
    #[error("asynchronous audio bridge capacity must be at least four frames, got {0}")]
    InvalidCapacity(usize),
    /// The target must leave room on both sides of the bounded queue.
    #[error("target fill {target} must be within 2..={max} for capacity {capacity}", max = capacity.saturating_sub(2))]
    InvalidTargetFill {
        /// Requested target.
        target: usize,
        /// Queue capacity.
        capacity: usize,
    },
    /// Correction is either disabled or broad enough to hide a bad plan.
    #[error("maximum correction must be within 1..=100000 ppm, got {0}")]
    InvalidCorrectionLimit(u32),
    /// Proportional gain is outside the deliberately bounded controller range.
    #[error("proportional gain must be within 1..=1000000 ppm, got {0}")]
    InvalidProportionalGain(u32),
    /// Frame capacity could not be represented as a sample capacity.
    #[error("asynchronous audio bridge sample capacity overflowed usize")]
    CapacityOverflow,
    /// An interleaved block ended in a partial frame.
    #[error("interleaved block has {samples} samples, not a multiple of {channels} channels")]
    UnalignedBlock {
        /// Supplied samples.
        samples: usize,
        /// Configured channels.
        channels: u16,
    },
}

/// Result of one non-blocking producer write.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BridgePushResult {
    /// Whole frames accepted into the bounded queue.
    pub accepted_frames: usize,
    /// Whole newest frames dropped because the queue was full.
    pub dropped_frames: usize,
}

/// Lock-free bridge counters and current controller state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AsyncBridgeSnapshot {
    /// Whole input frames accepted into the queue.
    pub accepted_input_frames: u64,
    /// Whole output frames requested from the consumer.
    pub output_frames: u64,
    /// Newest input frames rejected at the bounded capacity.
    pub overrun_frames: u64,
    /// Output frames silenced after a running bridge exhausted input.
    pub underrun_frames: u64,
    /// Queue fill sampled at the most recent output block.
    pub fill_frames: usize,
    /// Current source-rate correction in parts per million.
    pub correction_ppm: i32,
}

#[derive(Debug, Default)]
struct AsyncBridgeTelemetryInner {
    accepted_input_frames: AtomicU64,
    output_frames: AtomicU64,
    overrun_frames: AtomicU64,
    underrun_frames: AtomicU64,
    fill_frames: AtomicUsize,
    correction_ppm: AtomicI32,
}

/// Shared lock-free publication point for bridge state.
#[derive(Clone, Debug, Default)]
pub struct AsyncBridgeTelemetry {
    inner: Arc<AsyncBridgeTelemetryInner>,
}

impl AsyncBridgeTelemetry {
    /// Read a coherent-enough diagnostic snapshot without blocking callbacks.
    #[must_use]
    pub fn snapshot(&self) -> AsyncBridgeSnapshot {
        AsyncBridgeSnapshot {
            accepted_input_frames: self.inner.accepted_input_frames.load(Ordering::Relaxed),
            output_frames: self.inner.output_frames.load(Ordering::Relaxed),
            overrun_frames: self.inner.overrun_frames.load(Ordering::Relaxed),
            underrun_frames: self.inner.underrun_frames.load(Ordering::Relaxed),
            fill_frames: self.inner.fill_frames.load(Ordering::Relaxed),
            correction_ppm: self.inner.correction_ppm.load(Ordering::Relaxed),
        }
    }
}

/// Input-callback half of a bounded asynchronous bridge.
pub struct AsyncBridgeProducer {
    inner: HeapProd<f32>,
    channels: u16,
    telemetry: AsyncBridgeTelemetry,
}

impl AsyncBridgeProducer {
    /// Push whole interleaved frames without blocking or allocating.
    pub fn push_interleaved(
        &mut self,
        input: &[f32],
    ) -> Result<BridgePushResult, AsyncBridgeError> {
        let channels = usize::from(self.channels);
        if !input.len().is_multiple_of(channels) {
            return Err(AsyncBridgeError::UnalignedBlock {
                samples: input.len(),
                channels: self.channels,
            });
        }
        let mut result = BridgePushResult::default();
        for frame in input.chunks_exact(channels) {
            if self.inner.vacant_len() < channels {
                result.dropped_frames += 1;
                continue;
            }
            for sample in frame {
                let pushed = self.inner.try_push(*sample);
                debug_assert!(pushed.is_ok());
            }
            result.accepted_frames += 1;
        }
        self.telemetry
            .inner
            .accepted_input_frames
            .fetch_add(result.accepted_frames as u64, Ordering::Relaxed);
        self.telemetry
            .inner
            .overrun_frames
            .fetch_add(result.dropped_frames as u64, Ordering::Relaxed);
        Ok(result)
    }

    /// Logical interleaved channel count accepted by this producer.
    #[must_use]
    pub const fn channels(&self) -> u16 {
        self.channels
    }
}

/// Output-callback half of a bounded asynchronous bridge.
pub struct AsyncBridgeConsumer {
    inner: HeapCons<f32>,
    config: AsyncBridgeConfig,
    telemetry: AsyncBridgeTelemetry,
    current: Vec<f32>,
    next: Vec<f32>,
    phase: f64,
    running: bool,
}

impl AsyncBridgeConsumer {
    /// Logical interleaved channel count rendered by this consumer.
    #[must_use]
    pub const fn channels(&self) -> u16 {
        self.config.channels
    }

    /// Render destination-clock frames without blocking or allocating.
    ///
    /// Before the target prefill is reached, output is silent and is not
    /// counted as an underrun. Once running, an exhausted source is counted,
    /// silenced, and returned to the bounded prefill state.
    pub fn render_interleaved(&mut self, output: &mut [f32]) -> Result<(), AsyncBridgeError> {
        let channels = usize::from(self.config.channels);
        if !output.len().is_multiple_of(channels) {
            return Err(AsyncBridgeError::UnalignedBlock {
                samples: output.len(),
                channels: self.config.channels,
            });
        }
        output.fill(0.0);
        let requested_frames = output.len() / channels;
        self.telemetry
            .inner
            .output_frames
            .fetch_add(requested_frames as u64, Ordering::Relaxed);

        let fill_frames = self.inner.occupied_len() / channels;
        self.telemetry
            .inner
            .fill_frames
            .store(fill_frames, Ordering::Relaxed);
        if !self.running {
            self.telemetry
                .inner
                .correction_ppm
                .store(0, Ordering::Relaxed);
            if fill_frames < self.config.tuning.target_fill_frames || !self.prime() {
                return Ok(());
            }
            self.running = true;
        }

        let correction_ppm = self.correction_ppm(fill_frames);
        self.telemetry
            .inner
            .correction_ppm
            .store(correction_ppm, Ordering::Relaxed);
        let nominal_step =
            f64::from(self.config.input_rate_hz) / f64::from(self.config.output_rate_hz);
        let step = nominal_step * (1.0 + f64::from(correction_ppm) * 1.0e-6);

        for (frame_index, frame) in output.chunks_exact_mut(channels).enumerate() {
            while self.phase >= 1.0 {
                if !self.advance_source_frame() {
                    let missing = requested_frames - frame_index;
                    self.telemetry
                        .inner
                        .underrun_frames
                        .fetch_add(missing as u64, Ordering::Relaxed);
                    self.running = false;
                    self.phase = 0.0;
                    return Ok(());
                }
                self.phase -= 1.0;
            }
            for (channel, sample) in frame.iter_mut().enumerate() {
                *sample = self.current[channel]
                    + (self.next[channel] - self.current[channel]) * self.phase as f32;
            }
            self.phase += step;
        }
        Ok(())
    }

    /// Current queue fill in whole frames.
    #[must_use]
    pub fn fill_frames(&self) -> usize {
        self.inner.occupied_len() / usize::from(self.config.channels)
    }

    fn correction_ppm(&self, fill_frames: usize) -> i32 {
        let target = self.config.tuning.target_fill_frames as f64;
        let error = fill_frames as f64 - target;
        let raw = error / target * f64::from(self.config.tuning.proportional_gain_ppm);
        let limit = f64::from(self.config.tuning.max_correction_ppm);
        raw.round().clamp(-limit, limit) as i32
    }

    fn prime(&mut self) -> bool {
        if self.inner.occupied_len() < usize::from(self.config.channels) * 2 {
            return false;
        }
        Self::pop_frame(&mut self.inner, &mut self.current)
            && Self::pop_frame(&mut self.inner, &mut self.next)
    }

    fn advance_source_frame(&mut self) -> bool {
        self.current.copy_from_slice(&self.next);
        Self::pop_frame(&mut self.inner, &mut self.next)
    }

    fn pop_frame(inner: &mut HeapCons<f32>, frame: &mut [f32]) -> bool {
        if inner.occupied_len() < frame.len() {
            return false;
        }
        for sample in frame {
            *sample = inner.try_pop().expect("whole frame checked above");
        }
        true
    }
}

/// Construct the callback halves and their shared telemetry.
pub fn bounded_async_audio_bridge(
    config: AsyncBridgeConfig,
) -> Result<
    (
        AsyncBridgeProducer,
        AsyncBridgeConsumer,
        AsyncBridgeTelemetry,
    ),
    AsyncBridgeError,
> {
    let config = config.validate()?;
    let channels = usize::from(config.channels);
    let ring = HeapRb::<f32>::new(config.tuning.capacity_frames * channels);
    let (producer, consumer) = ring.split();
    let telemetry = AsyncBridgeTelemetry::default();
    Ok((
        AsyncBridgeProducer {
            inner: producer,
            channels: config.channels,
            telemetry: telemetry.clone(),
        },
        AsyncBridgeConsumer {
            inner: consumer,
            config,
            telemetry: telemetry.clone(),
            current: vec![0.0; channels],
            next: vec![0.0; channels],
            phase: 0.0,
            running: false,
        },
        telemetry,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> AsyncBridgeConfig {
        AsyncBridgeConfig {
            channels: 2,
            input_rate_hz: 48_000,
            output_rate_hz: 48_000,
            tuning: AsyncBridgeTuning {
                capacity_frames: 1_024,
                target_fill_frames: 512,
                max_correction_ppm: 2_000,
                proportional_gain_ppm: 4_000,
            },
        }
    }

    #[test]
    fn rejects_unbounded_or_partial_shapes() {
        let mut invalid = config();
        invalid.tuning.target_fill_frames = invalid.tuning.capacity_frames;
        assert!(bounded_async_audio_bridge(invalid).is_err());

        let (mut producer, mut consumer, _) = bounded_async_audio_bridge(config()).unwrap();
        assert!(producer.push_interleaved(&[0.0]).is_err());
        assert!(consumer.render_interleaved(&mut [0.0; 3]).is_err());
    }

    #[test]
    fn waits_for_bounded_prefill_without_claiming_an_underrun() {
        let (mut producer, mut consumer, telemetry) = bounded_async_audio_bridge(config()).unwrap();
        producer.push_interleaved(&vec![1.0; 256 * 2]).unwrap();
        let mut output = vec![9.0; 128 * 2];
        consumer.render_interleaved(&mut output).unwrap();
        assert!(output.iter().all(|sample| *sample == 0.0));
        assert_eq!(telemetry.snapshot().underrun_frames, 0);
    }

    #[test]
    fn preserves_channel_order_after_prefill() {
        let mut bridge_config = config();
        bridge_config.tuning.target_fill_frames = 8;
        let (mut producer, mut consumer, _) = bounded_async_audio_bridge(bridge_config).unwrap();
        let input = (0..16)
            .flat_map(|frame| [frame as f32, -(frame as f32)])
            .collect::<Vec<_>>();
        producer.push_interleaved(&input).unwrap();
        let mut output = [0.0; 8];
        consumer.render_interleaved(&mut output).unwrap();
        for frame in output.chunks_exact(2) {
            assert!((frame[0] + frame[1]).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn synthetic_mismatched_clock_remains_bounded_for_ten_minutes() {
        let mut bridge_config = config();
        bridge_config.channels = 1;
        bridge_config.tuning.capacity_frames = 2_048;
        bridge_config.tuning.target_fill_frames = 1_024;
        let (mut producer, mut consumer, telemetry) =
            bounded_async_audio_bridge(bridge_config).unwrap();

        let prefill = vec![0.25; bridge_config.tuning.target_fill_frames];
        producer.push_interleaved(&prefill).unwrap();
        let block_frames = 240usize;
        let blocks = 10 * 60 * 48_000 / block_frames;
        let actual_input_per_output = 1.0005_f64;
        let mut source_phase = 0.0_f64;
        let mut input = Vec::with_capacity(block_frames + 1);
        let mut output = vec![0.0; block_frames];

        for _ in 0..blocks {
            source_phase += block_frames as f64 * actual_input_per_output;
            let generated_frames = source_phase.floor() as usize;
            source_phase -= generated_frames as f64;
            input.clear();
            input.resize(generated_frames, 0.25);
            let pushed = producer.push_interleaved(&input).unwrap();
            assert_eq!(pushed.dropped_frames, 0);
            consumer.render_interleaved(&mut output).unwrap();
            assert!(consumer.fill_frames() < bridge_config.tuning.capacity_frames);
        }

        let snapshot = telemetry.snapshot();
        assert_eq!(snapshot.overrun_frames, 0);
        assert_eq!(snapshot.underrun_frames, 0);
        assert!(
            snapshot
                .fill_frames
                .abs_diff(bridge_config.tuning.target_fill_frames)
                < 512
        );
        assert!((300..=700).contains(&snapshot.correction_ppm));
    }
}
