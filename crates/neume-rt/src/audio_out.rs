//! Real-time audio output via `cpal`.
//!
//! [`AudioSink`] opens the default output device, queries the
//! supported config, and runs a callback that pulls from a
//! per-channel ring buffer. The audio thread never blocks: if the
//! ring is empty it emits silence, advancing the [`Transport`]
//! frame counter regardless.
//!
//! The callback advances the [`Transport`] once per block and then
//! invokes a user-supplied `block_fn`, handing it the resulting
//! [`BlockWindow`]. Because the transport advances first, the window
//! (including the count-in freeze and tempo-map ramps) is the single
//! source of truth for the block; the callback dispatches scheduled
//! events and renders host-side audio against it and never re-derives
//! the tick range.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Sample, SampleFormat, Stream, StreamConfig};

use neume_core::ticks::Ticks;

use crate::audio_catalog::display_name_matches;
use crate::audio_profile::{AudioSampleFormat, PreparedAudioEndpoint};
use crate::{CallbackLatencyMeter, CallbackLatencySnapshot, CallbackLatencyTelemetry};
use neume_engine::transport::Transport;

/// Active audio output stream.
///
/// Dropping the sink stops the underlying cpal stream and joins the
/// driver thread.
pub struct AudioSink {
    /// Held so the cpal stream stays alive.
    stream: Stream,
    /// Output channel count chosen at open time.
    channels: u16,
    /// Output sample rate chosen at open time.
    sample_rate: u32,
    /// Set to `true` to ask the callback to emit silence (handy when
    /// rewiring routing without re-opening the device).
    muted: Arc<AtomicBool>,
    /// Atomic block count for telemetry.
    block_count: Arc<AtomicUsize>,
    /// Lock-free callback deadline and CPU telemetry.
    telemetry: AudioTelemetry,
    /// Actual callback-buffer and backend playback latency.
    latency_telemetry: CallbackLatencyTelemetry,
    /// Set to `true` by the cpal error callback when the output stream
    /// faults. Once set it stays set: the callback that drains the
    /// control-command channel is no longer running, so the control
    /// side reads this before a must-deliver send to avoid enqueueing
    /// into a channel nothing consumes.
    stream_failed: Arc<AtomicBool>,
    /// Control-side transport handle. Preparation does not change it; start
    /// publishes the negotiated rate only after the stream starts successfully.
    transport: Transport,
    /// Whether this prepared stream has been started.
    started: bool,
}

/// One lock-free sample of audio-callback health.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AudioTelemetrySnapshot {
    /// Number of buffer underruns reported by the audio backend.
    pub dropout_count: u64,
    /// Smoothed fraction of each audio block's wall-clock budget used
    /// by the callback, clamped to `[0.0, 1.0]`.
    pub cpu_load: f32,
}

/// Shared lock-free publication point for audio-callback health.
///
/// The callback performs a fixed amount of work per block: two clock
/// reads, scalar arithmetic, one atomic load, and one atomic store.
/// Backend-reported buffer underruns increment one atomic counter.
/// Snapshot readers never lock the callback.
#[derive(Clone, Debug)]
pub struct AudioTelemetry {
    dropout_count: Arc<AtomicU64>,
    cpu_load_bits: Arc<AtomicU32>,
}

impl Default for AudioTelemetry {
    fn default() -> Self {
        Self {
            dropout_count: Arc::new(AtomicU64::new(0)),
            cpu_load_bits: Arc::new(AtomicU32::new(0.0_f32.to_bits())),
        }
    }
}

impl AudioTelemetry {
    /// Read the latest callback-health sample without locking.
    #[must_use]
    pub fn snapshot(&self) -> AudioTelemetrySnapshot {
        AudioTelemetrySnapshot {
            dropout_count: self.dropout_count.load(Ordering::Relaxed),
            cpu_load: f32::from_bits(self.cpu_load_bits.load(Ordering::Relaxed)),
        }
    }

    fn record_dropout(&self) {
        self.dropout_count.fetch_add(1, Ordering::Relaxed);
    }

    fn publish_callback_time(&self, elapsed: Duration, frames: u32, sample_rate: u32) {
        if frames == 0 || sample_rate == 0 {
            return;
        }
        let budget_secs = f64::from(frames) / f64::from(sample_rate);
        let instantaneous = (elapsed.as_secs_f64() / budget_secs).clamp(0.0, 1.0) as f32;
        let previous = f32::from_bits(self.cpu_load_bits.load(Ordering::Relaxed));
        let smoothed = previous + 0.125 * (instantaneous - previous);
        self.cpu_load_bits
            .store(smoothed.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }
}

/// The window an audio block covers, computed by
/// [`Transport::advance_block`] before the block callback runs. This is
/// the single source of truth for the block: the half-open tick
/// interval `[start_tick, end_tick)` already honours the count-in
/// freeze (during which `start_tick == end_tick`) and the tempo-map
/// ramps, and the count-in frame span drives the metronome, so the
/// callback never re-derives either from the transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockWindow {
    /// First tick covered by the block (inclusive).
    pub start_tick: Ticks,
    /// One past the last tick covered by the block (exclusive). Equals
    /// `start_tick` when the transport is stopped or frozen during a
    /// count-in.
    pub end_tick: Ticks,
    /// Number of audio frames in the block.
    pub frames: u32,
    /// Count-in frames that had already elapsed before this block. The
    /// count-in metronome scans
    /// `[count_in_elapsed, count_in_elapsed + count_in_frames)` for beat
    /// boundaries.
    pub count_in_elapsed: u64,
    /// Count-in frames this block consumed. Zero outside the count-in.
    pub count_in_frames: u64,
}

/// A callback that fires once per audio block, after the driver has
/// advanced the transport and before the audio callback routes the
/// rendered samples to the device. It receives a caller-owned
/// interleaved-stereo scratch slice of exactly `frames * 2` samples and
/// the [`BlockWindow`] the driver computed, and writes the block's
/// audio into that slice in place. The callback allocates nothing on
/// the audio path: the buffer it fills is owned by the caller and
/// reused across blocks.
pub type BlockFn = Box<dyn FnMut(&mut [f32], BlockWindow) + Send + 'static>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputBlockLayout {
    StereoDefault,
    Physical,
}

/// Failure modes for [`AudioSink`].
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    /// No output device was available.
    #[error("no default output device")]
    NoDevice,
    /// No output device matched the requested name.
    #[error("no output device matched `{name}`")]
    DeviceNotFound {
        /// Requested device-name substring.
        name: String,
    },
    /// The device offered no supported config.
    #[error("no supported output config: {0}")]
    NoConfig(String),
    /// cpal build / play error.
    #[error("cpal: {0}")]
    Cpal(String),
}

impl AudioSink {
    /// Open the default output device and start the callback. The
    /// callback advances `transport` by the block's frame count every
    /// audio buffer, calls `block_fn` with the resulting
    /// [`BlockWindow`] to render audio for the block, then writes the
    /// resulting samples to the device.
    pub fn open(transport: &Transport, block_fn: BlockFn) -> Result<Self, AudioError> {
        Self::open_with_telemetry(transport, block_fn, AudioTelemetry::default())
    }

    /// Open the default output device using a caller-owned telemetry
    /// publisher. Sharing the publisher across device changes keeps the
    /// dropout count monotonic for the lifetime of a higher-level runtime.
    pub fn open_with_telemetry(
        transport: &Transport,
        block_fn: BlockFn,
        telemetry: AudioTelemetry,
    ) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or(AudioError::NoDevice)?;
        Self::open_on_device(&device, transport, block_fn, telemetry)
    }

    /// Open the cpal output device whose name contains `device_name`
    /// (case-insensitive substring match) on the supplied host.
    ///
    /// Returns [`AudioError::DeviceNotFound`] if no enumerated device's
    /// name (or description, when available) contains `device_name`.
    /// Pass an empty string to match the first available device.
    pub fn open_with_device(
        host: &cpal::Host,
        device_name: &str,
        transport: &Transport,
        block_fn: BlockFn,
    ) -> Result<Self, AudioError> {
        Self::open_with_device_and_telemetry(
            host,
            device_name,
            transport,
            block_fn,
            AudioTelemetry::default(),
        )
    }

    /// Open a named output device while publishing into an existing
    /// telemetry stream.
    pub fn open_with_device_and_telemetry(
        host: &cpal::Host,
        device_name: &str,
        transport: &Transport,
        block_fn: BlockFn,
        telemetry: AudioTelemetry,
    ) -> Result<Self, AudioError> {
        let device = host
            .output_devices()
            .map_err(|e| AudioError::Cpal(e.to_string()))?
            .find(|d| {
                d.description()
                    .is_ok_and(|description| display_name_matches(description.name(), device_name))
            })
            .ok_or_else(|| AudioError::DeviceNotFound {
                name: device_name.to_owned(),
            })?;
        Self::open_on_device(&device, transport, block_fn, telemetry)
    }

    /// Build an output stream from a negotiated endpoint without playing it.
    ///
    /// This method resolves the persistent backend device ID again and checks
    /// every selected configuration field against CPAL immediately before
    /// construction. Prepare input and output first, then call [`start`](Self::start)
    /// on both only after every preparation succeeds.
    pub fn prepare_from_plan(
        endpoint: &PreparedAudioEndpoint,
        transport: &Transport,
        block_fn: BlockFn,
        telemetry: AudioTelemetry,
    ) -> Result<Self, AudioError> {
        if endpoint.direction != crate::AudioDirection::Output {
            return Err(AudioError::NoConfig(
                "prepared endpoint is not an output".to_owned(),
            ));
        }
        let device = find_prepared_device(endpoint)?;
        let (config, format) = prepared_output_config(&device, endpoint)?;
        Self::build_on_device(&device, &config, format, transport, block_fn, telemetry)
    }

    /// Build a mapped output stream whose callback receives the negotiated
    /// physical interleaved layout instead of a stereo scratch buffer.
    ///
    /// This is the explicit multichannel path. The callback must clear every
    /// unmapped hardware channel and write exactly `endpoint.channels`
    /// interleaved channels. The ordinary [`Self::prepare_from_plan`] path
    /// retains the stereo front-pair and mono fold-down policy.
    pub fn prepare_mapped_from_plan(
        endpoint: &PreparedAudioEndpoint,
        transport: &Transport,
        block_fn: BlockFn,
        telemetry: AudioTelemetry,
    ) -> Result<Self, AudioError> {
        if endpoint.direction != crate::AudioDirection::Output {
            return Err(AudioError::NoConfig(
                "prepared endpoint is not an output".to_owned(),
            ));
        }
        let device = find_prepared_device(endpoint)?;
        let (config, format) = prepared_output_config(&device, endpoint)?;
        Self::build_on_device_with_layout(
            &device,
            &config,
            format,
            transport,
            block_fn,
            telemetry,
            OutputBlockLayout::Physical,
        )
    }

    /// Open a callback on an already-resolved cpal device.
    fn open_on_device(
        device: &cpal::Device,
        transport: &Transport,
        block_fn: BlockFn,
        telemetry: AudioTelemetry,
    ) -> Result<Self, AudioError> {
        let supported = device
            .default_output_config()
            .map_err(|e| AudioError::NoConfig(e.to_string()))?;
        let format = supported.sample_format();
        let config = supported.config();

        let mut sink =
            Self::build_on_device(device, &config, format, transport, block_fn, telemetry)?;
        sink.start()?;
        Ok(sink)
    }

    fn build_on_device(
        device: &cpal::Device,
        config: &StreamConfig,
        format: SampleFormat,
        transport: &Transport,
        block_fn: BlockFn,
        telemetry: AudioTelemetry,
    ) -> Result<Self, AudioError> {
        Self::build_on_device_with_layout(
            device,
            config,
            format,
            transport,
            block_fn,
            telemetry,
            OutputBlockLayout::StereoDefault,
        )
    }

    fn build_on_device_with_layout(
        device: &cpal::Device,
        config: &StreamConfig,
        format: SampleFormat,
        transport: &Transport,
        mut block_fn: BlockFn,
        telemetry: AudioTelemetry,
        layout: OutputBlockLayout,
    ) -> Result<Self, AudioError> {
        let sample_rate = config.sample_rate;
        let channels = config.channels;

        let muted = Arc::new(AtomicBool::new(false));
        let block_count = Arc::new(AtomicUsize::new(0));
        let stream_failed = Arc::new(AtomicBool::new(false));
        let muted_cb = muted.clone();
        let block_count_cb = block_count.clone();
        let telemetry_cb = telemetry.clone();
        let transport_cb = transport.clone();
        let channels_usize = usize::from(channels);
        let requested_buffer_frames = match config.buffer_size {
            BufferSize::Fixed(frames) => Some(frames),
            BufferSize::Default => None,
        };
        let latency_telemetry = CallbackLatencyTelemetry::default();
        let latency_telemetry_cb = latency_telemetry.clone();
        let callback_epoch = Instant::now();
        let mut latency_meter = CallbackLatencyMeter::with_telemetry(
            sample_rate,
            requested_buffer_frames,
            latency_telemetry_cb,
        )
        .map_err(|error| AudioError::NoConfig(error.to_string()))?;

        // The error callback flags the stream as dead so the control
        // side stops enqueueing commands nothing will drain. It is a
        // `move` closure capturing its own flag clone; each `match` arm
        // below moves it into exactly one `build_output_stream` call.
        let stream_failed_err = stream_failed.clone();
        let telemetry_err = telemetry.clone();
        let err_fn = move |err: cpal::StreamError| {
            note_stream_error(&err, &stream_failed_err, &telemetry_err);
        };

        let stream = match format {
            SampleFormat::F32 => {
                // Reused interleaved-stereo scratch for non-stereo
                // device layouts. A stereo-f32 device fills `buf`
                // directly with no intermediate buffer.
                let mut scratch: Vec<f32> = Vec::new();
                device
                    .build_output_stream(
                        config,
                        move |buf: &mut [f32], info| {
                            let callback_started = Instant::now();
                            let block_frames = (buf.len() / channels_usize) as u32;
                            let callback_ns = u64::try_from(callback_epoch.elapsed().as_nanos())
                                .unwrap_or(u64::MAX);
                            let _ =
                                latency_meter.observe_cpal_output(callback_ns, block_frames, info);
                            let adv = transport_cb.advance_block(block_frames);
                            let window = BlockWindow {
                                start_tick: adv.start,
                                end_tick: adv.end,
                                frames: block_frames,
                                count_in_elapsed: adv.count_in_elapsed,
                                count_in_frames: adv.count_in_frames,
                            };
                            if layout == OutputBlockLayout::Physical
                                || channels_usize == SYNTH_CHANNELS
                            {
                                block_fn(buf, window);
                                if muted_cb.load(Ordering::Relaxed) {
                                    for s in &mut *buf {
                                        *s = 0.0;
                                    }
                                }
                            } else {
                                let need = block_frames as usize * SYNTH_CHANNELS;
                                if scratch.len() < need {
                                    scratch.resize(need, 0.0);
                                }
                                block_fn(&mut scratch[..need], window);
                                write_block(buf, &scratch[..need], channels_usize, &muted_cb);
                            }
                            block_count_cb.fetch_add(1, Ordering::Relaxed);
                            telemetry_cb.publish_callback_time(
                                callback_started.elapsed(),
                                block_frames,
                                sample_rate,
                            );
                        },
                        err_fn,
                        None,
                    )
                    .map_err(|e| AudioError::Cpal(e.to_string()))?
            }
            SampleFormat::I16 => {
                let mut scratch: Vec<f32> = Vec::new();
                device
                    .build_output_stream(
                        config,
                        move |buf: &mut [i16], info| {
                            let callback_started = Instant::now();
                            let block_frames = (buf.len() / channels_usize) as u32;
                            let callback_ns = u64::try_from(callback_epoch.elapsed().as_nanos())
                                .unwrap_or(u64::MAX);
                            let _ =
                                latency_meter.observe_cpal_output(callback_ns, block_frames, info);
                            let adv = transport_cb.advance_block(block_frames);
                            let window = BlockWindow {
                                start_tick: adv.start,
                                end_tick: adv.end,
                                frames: block_frames,
                                count_in_elapsed: adv.count_in_elapsed,
                                count_in_frames: adv.count_in_frames,
                            };
                            let render_channels = if layout == OutputBlockLayout::Physical {
                                channels_usize
                            } else {
                                SYNTH_CHANNELS
                            };
                            let need = block_frames as usize * render_channels;
                            if scratch.len() < need {
                                scratch.resize(need, 0.0);
                            }
                            block_fn(&mut scratch[..need], window);
                            if layout == OutputBlockLayout::Physical {
                                write_physical_block_into::<i16>(buf, &scratch[..need], &muted_cb);
                            } else {
                                write_block_into::<i16>(
                                    buf,
                                    &scratch[..need],
                                    channels_usize,
                                    &muted_cb,
                                );
                            }
                            block_count_cb.fetch_add(1, Ordering::Relaxed);
                            telemetry_cb.publish_callback_time(
                                callback_started.elapsed(),
                                block_frames,
                                sample_rate,
                            );
                        },
                        err_fn,
                        None,
                    )
                    .map_err(|e| AudioError::Cpal(e.to_string()))?
            }
            SampleFormat::U16 => {
                let mut scratch: Vec<f32> = Vec::new();
                device
                    .build_output_stream(
                        config,
                        move |buf: &mut [u16], info| {
                            let callback_started = Instant::now();
                            let block_frames = (buf.len() / channels_usize) as u32;
                            let callback_ns = u64::try_from(callback_epoch.elapsed().as_nanos())
                                .unwrap_or(u64::MAX);
                            let _ =
                                latency_meter.observe_cpal_output(callback_ns, block_frames, info);
                            let adv = transport_cb.advance_block(block_frames);
                            let window = BlockWindow {
                                start_tick: adv.start,
                                end_tick: adv.end,
                                frames: block_frames,
                                count_in_elapsed: adv.count_in_elapsed,
                                count_in_frames: adv.count_in_frames,
                            };
                            let render_channels = if layout == OutputBlockLayout::Physical {
                                channels_usize
                            } else {
                                SYNTH_CHANNELS
                            };
                            let need = block_frames as usize * render_channels;
                            if scratch.len() < need {
                                scratch.resize(need, 0.0);
                            }
                            block_fn(&mut scratch[..need], window);
                            if layout == OutputBlockLayout::Physical {
                                write_physical_block_into::<u16>(buf, &scratch[..need], &muted_cb);
                            } else {
                                write_block_into::<u16>(
                                    buf,
                                    &scratch[..need],
                                    channels_usize,
                                    &muted_cb,
                                );
                            }
                            block_count_cb.fetch_add(1, Ordering::Relaxed);
                            telemetry_cb.publish_callback_time(
                                callback_started.elapsed(),
                                block_frames,
                                sample_rate,
                            );
                        },
                        err_fn,
                        None,
                    )
                    .map_err(|e| AudioError::Cpal(e.to_string()))?
            }
            other => {
                return Err(AudioError::NoConfig(format!(
                    "unsupported format {other:?}"
                )));
            }
        };

        Ok(Self {
            stream,
            channels,
            sample_rate,
            muted,
            block_count,
            telemetry,
            latency_telemetry,
            stream_failed,
            transport: transport.clone(),
            started: false,
        })
    }

    /// Start a successfully prepared output stream.
    pub fn start(&mut self) -> Result<(), AudioError> {
        if !self.started {
            self.stream
                .play()
                .map_err(|error| AudioError::Cpal(error.to_string()))?;
            self.transport.set_sample_rate(self.sample_rate);
            self.started = true;
        }
        Ok(())
    }

    /// Pause a started stream. Prepared streams remain prepared and can be
    /// started again.
    pub fn pause(&mut self) -> Result<(), AudioError> {
        if self.started {
            self.stream
                .pause()
                .map_err(|error| AudioError::Cpal(error.to_string()))?;
            self.started = false;
        }
        Ok(())
    }

    /// Number of output channels.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Output sample rate.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// `true` if the callback is currently emitting silence.
    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::SeqCst)
    }

    /// Toggle the mute flag.
    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::SeqCst);
    }

    /// Number of audio blocks the callback has processed.
    pub fn block_count(&self) -> usize {
        self.block_count.load(Ordering::Relaxed)
    }

    /// Lock-free audio-callback telemetry.
    #[must_use]
    pub fn telemetry(&self) -> AudioTelemetry {
        self.telemetry.clone()
    }

    /// Sample callback health without locking.
    #[must_use]
    pub fn telemetry_snapshot(&self) -> AudioTelemetrySnapshot {
        self.telemetry.snapshot()
    }

    /// Lock-free callback and backend playback latency telemetry.
    #[must_use]
    pub fn latency_telemetry(&self) -> CallbackLatencyTelemetry {
        self.latency_telemetry.clone()
    }

    /// Latest callback and backend playback latency measurement.
    #[must_use]
    pub fn latency_snapshot(&self) -> CallbackLatencySnapshot {
        self.latency_telemetry.snapshot()
    }

    /// `true` once the cpal error callback has fired for this stream.
    /// A failed stream no longer runs the block callback, so it no
    /// longer drains the control-command channel; the control side
    /// checks this before a must-deliver send.
    pub fn stream_failed(&self) -> bool {
        self.stream_failed.load(Ordering::SeqCst)
    }

    /// Shared handle to the stream-failed flag, exposed so the control
    /// side can observe a faulted stream without polling through the
    /// sink. The cpal error callback is the only writer in production.
    #[must_use]
    pub fn stream_failed_flag(&self) -> Arc<AtomicBool> {
        self.stream_failed.clone()
    }
}

fn find_prepared_device(endpoint: &PreparedAudioEndpoint) -> Result<cpal::Device, AudioError> {
    let host_id = cpal::available_hosts()
        .into_iter()
        .find(|host_id| host_id.to_string() == endpoint.device.backend)
        .ok_or_else(|| AudioError::DeviceNotFound {
            name: endpoint.device.backend.clone(),
        })?;
    let host = cpal::host_from_id(host_id).map_err(|error| AudioError::Cpal(error.to_string()))?;
    host.output_devices()
        .map_err(|error| AudioError::Cpal(error.to_string()))?
        .find(|device| {
            device
                .id()
                .is_ok_and(|id| id.to_string() == endpoint.device.backend_device_id)
        })
        .ok_or_else(|| AudioError::DeviceNotFound {
            name: format!(
                "{}:{}",
                endpoint.device.backend, endpoint.device.backend_device_id
            ),
        })
}

fn prepared_output_config(
    device: &cpal::Device,
    endpoint: &PreparedAudioEndpoint,
) -> Result<(StreamConfig, SampleFormat), AudioError> {
    let format = cpal_format(endpoint.sample_format);
    let supported = device
        .supported_output_configs()
        .map_err(|error| AudioError::NoConfig(error.to_string()))?
        .any(|range| {
            range.channels() == endpoint.channels
                && range.sample_format() == format
                && (range.min_sample_rate()..=range.max_sample_rate())
                    .contains(&endpoint.sample_rate_hz)
                && endpoint
                    .buffer_frames
                    .is_none_or(|frames| match range.buffer_size() {
                        cpal::SupportedBufferSize::Range { min, max } => {
                            (*min..=*max).contains(&frames)
                        }
                        cpal::SupportedBufferSize::Unknown => false,
                    })
        });
    if !supported {
        return Err(AudioError::NoConfig(
            "prepared output configuration drifted".to_owned(),
        ));
    }
    Ok((
        StreamConfig {
            channels: endpoint.channels,
            sample_rate: endpoint.sample_rate_hz,
            buffer_size: endpoint
                .buffer_frames
                .map_or(BufferSize::Default, BufferSize::Fixed),
        },
        format,
    ))
}

fn cpal_format(format: AudioSampleFormat) -> SampleFormat {
    match format {
        AudioSampleFormat::F32 => SampleFormat::F32,
        AudioSampleFormat::I16 => SampleFormat::I16,
        AudioSampleFormat::U16 => SampleFormat::U16,
    }
}

/// Publish a cpal stream error through the existing shared fault and
/// dropout facts. Split from the closure so the callback contract is
/// unit-testable without provoking a real device fault.
fn note_stream_error(
    err: &cpal::StreamError,
    stream_failed: &AtomicBool,
    telemetry: &AudioTelemetry,
) {
    if matches!(err, cpal::StreamError::BufferUnderrun) {
        telemetry.record_dropout();
    } else {
        stream_failed.store(true, Ordering::SeqCst);
    }
}

impl Drop for AudioSink {
    fn drop(&mut self) {
        let _ = self.stream.pause();
    }
}

/// The synth (and any user `block_fn`) renders interleaved stereo.
/// When the host device exposes more channels (5.1, 7.1, aggregate
/// devices, etc.) we route stereo to the front pair and leave the
/// rest silent. Mono devices receive an L/R mixdown.
const SYNTH_CHANNELS: usize = 2;

fn write_block(buf: &mut [f32], samples: &[f32], channels: usize, muted: &Arc<AtomicBool>) {
    if muted.load(Ordering::Relaxed) {
        for s in &mut *buf {
            *s = 0.0;
        }
        return;
    }
    let frames = buf.len().checked_div(channels).unwrap_or(0);
    for f in 0..frames {
        let src_base = f * SYNTH_CHANNELS;
        let dst_base = f * channels;
        let l = samples.get(src_base).copied().unwrap_or(0.0);
        let r = samples.get(src_base + 1).copied().unwrap_or(l);
        match channels {
            0 => {}
            1 => buf[dst_base] = 0.5 * (l + r),
            _ => {
                buf[dst_base] = l;
                buf[dst_base + 1] = r;
                for c in 2..channels {
                    buf[dst_base + c] = 0.0;
                }
            }
        }
    }
}

fn write_block_into<T>(buf: &mut [T], samples: &[f32], channels: usize, muted: &Arc<AtomicBool>)
where
    T: Sample + cpal::FromSample<f32>,
{
    if muted.load(Ordering::Relaxed) {
        for s in &mut *buf {
            *s = T::from_sample(0.0);
        }
        return;
    }
    let frames = buf.len().checked_div(channels).unwrap_or(0);
    for f in 0..frames {
        let src_base = f * SYNTH_CHANNELS;
        let dst_base = f * channels;
        let l = samples.get(src_base).copied().unwrap_or(0.0);
        let r = samples.get(src_base + 1).copied().unwrap_or(l);
        match channels {
            0 => {}
            1 => buf[dst_base] = T::from_sample(0.5 * (l + r)),
            _ => {
                buf[dst_base] = T::from_sample(l);
                buf[dst_base + 1] = T::from_sample(r);
                for c in 2..channels {
                    buf[dst_base + c] = T::from_sample(0.0);
                }
            }
        }
    }
}

fn write_physical_block_into<T>(buf: &mut [T], samples: &[f32], muted: &Arc<AtomicBool>)
where
    T: Sample + cpal::FromSample<f32>,
{
    if muted.load(Ordering::Relaxed) {
        buf.fill(T::from_sample(0.0));
        return;
    }
    for (destination, source) in buf.iter_mut().zip(samples) {
        *destination = T::from_sample(*source);
    }
    for destination in buf.iter_mut().skip(samples.len()) {
        *destination = T::from_sample(0.0);
    }
}

/// A `BlockFn` that always renders silence. Used by sessions that
/// only want to drive MIDI / OSC; the audio thread still ticks the
/// transport.
#[must_use]
pub fn silent_block_fn() -> BlockFn {
    Box::new(|buf: &mut [f32], _window: BlockWindow| {
        for s in buf.iter_mut() {
            *s = 0.0;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_block_fn_zeros_provided_slice() {
        let mut f = silent_block_fn();
        let mut buf = vec![0.123_f32; 128];
        f(
            &mut buf,
            BlockWindow {
                start_tick: 0,
                end_tick: 0,
                frames: 64,
                count_in_elapsed: 0,
                count_in_frames: 0,
            },
        );
        assert!(buf.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn write_block_mono_mixes_left_and_right() {
        // 2-frame stereo source [L0=0.5, R0=-0.5, L1=1.0, R1=0.0]
        // mixed down to mono should yield [0.0, 0.5].
        let samples = vec![0.5, -0.5, 1.0, 0.0];
        let mut out = vec![0.0_f32; 2];
        let muted = Arc::new(AtomicBool::new(false));
        write_block(&mut out, &samples, 1, &muted);
        assert!((out[0] - 0.0).abs() < 1e-6);
        assert!((out[1] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn write_block_stereo_passthrough() {
        let samples = vec![0.25_f32, -0.25, 0.75, -0.75];
        let mut out = vec![0.0_f32; 4];
        let muted = Arc::new(AtomicBool::new(false));
        write_block(&mut out, &samples, 2, &muted);
        assert_eq!(out, vec![0.25, -0.25, 0.75, -0.75]);
    }

    #[test]
    fn write_block_quad_zero_pads_rear_channels() {
        // Mono input promoted to L/R, with the remaining two channels
        // silent. Source is interleaved stereo (only L populated).
        let samples = vec![0.5_f32, 0.5, 1.0, 1.0];
        let mut out = vec![0.0_f32; 8];
        let muted = Arc::new(AtomicBool::new(false));
        write_block(&mut out, &samples, 4, &muted);
        assert_eq!(out, vec![0.5, 0.5, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn write_block_when_muted_zeros_destination() {
        let samples = vec![0.9_f32, -0.9, 0.9, -0.9];
        let mut out = vec![0.123_f32; 4];
        let muted = Arc::new(AtomicBool::new(true));
        write_block(&mut out, &samples, 2, &muted);
        assert!(out.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn write_block_falls_back_to_left_when_right_missing() {
        // One-sample mono source [0.42]; with channels=2 the right
        // copy falls back to the left value.
        let samples = vec![0.42_f32];
        let mut out = vec![0.0_f32; 2];
        let muted = Arc::new(AtomicBool::new(false));
        write_block(&mut out, &samples, 2, &muted);
        assert!((out[0] - 0.42).abs() < 1e-6);
        assert!((out[1] - 0.42).abs() < 1e-6);
    }

    #[test]
    fn write_block_into_i16_round_trips() {
        let samples = vec![1.0_f32, -1.0, 0.0, 0.5];
        let mut out = vec![0_i16; 4];
        let muted = Arc::new(AtomicBool::new(false));
        write_block_into::<i16>(&mut out, &samples, 2, &muted);
        // f32 1.0 -> i16::MAX, -1.0 -> i16::MIN; 0.0 -> 0.
        assert_eq!(out[0], i16::MAX);
        assert_eq!(out[1], i16::MIN);
        assert_eq!(out[2], 0);
        assert!(out[3] > 0);
    }

    #[test]
    fn mapped_integer_output_preserves_every_physical_channel() {
        let muted = Arc::new(AtomicBool::new(false));
        let samples = [-1.0, -0.5, 0.0, 0.25, 0.5, 0.75, 1.0, 0.125];
        let mut out = [0_i16; 8];
        write_physical_block_into(&mut out, &samples, &muted);
        for (converted, source) in out.iter().zip(samples) {
            let round_trip: f32 = converted.to_sample();
            assert!((round_trip - source).abs() < 0.000_1);
        }
    }

    #[test]
    fn note_stream_error_latches_stream_failed_flag() {
        // The error callback must set the shared flag so the control
        // side can detect a dead stream. `DeviceNotAvailable` is a
        // unit variant we can synthesize without a real fault.
        let flag = AtomicBool::new(false);
        let telemetry = AudioTelemetry::default();
        assert!(!flag.load(Ordering::SeqCst));
        note_stream_error(&cpal::StreamError::DeviceNotAvailable, &flag, &telemetry);
        assert!(
            flag.load(Ordering::SeqCst),
            "err_fn must latch the stream-failed flag"
        );
        assert_eq!(telemetry.snapshot().dropout_count, 0);
    }

    #[test]
    fn buffer_underruns_increment_monotonically_without_killing_stream() {
        let flag = AtomicBool::new(false);
        let telemetry = AudioTelemetry::default();

        let mut previous = telemetry.snapshot().dropout_count;
        for expected in 1..=3 {
            note_stream_error(&cpal::StreamError::BufferUnderrun, &flag, &telemetry);
            let current = telemetry.snapshot().dropout_count;
            assert_eq!(current, expected);
            assert!(current >= previous);
            previous = current;
        }
        assert!(
            !flag.load(Ordering::SeqCst),
            "a recoverable underrun must not mark the stream dead"
        );
    }

    #[test]
    fn output_stream_error_callback_contains_no_output_or_formatting() {
        let source = include_str!("audio_out.rs");
        let callback = source
            .split_once("fn note_stream_error")
            .expect("output stream error callback exists")
            .1
            .split_once("\n}\n")
            .expect("output stream error callback has a bounded body")
            .0;
        for forbidden in [
            "print",
            "format",
            "to_string",
            "write",
            "dbg!",
            "stderr",
            "stdout",
            "std::io",
            "tracing",
            "log::",
        ] {
            assert!(
                !callback.contains(forbidden),
                "output error callback contains forbidden output or formatting token `{forbidden}`"
            );
        }
    }

    #[test]
    fn callback_cpu_publication_is_bounded_and_lock_free() {
        let telemetry = AudioTelemetry::default();
        telemetry.publish_callback_time(Duration::from_millis(1), 480, 48_000);
        let light = telemetry.snapshot().cpu_load;
        assert!(light > 0.0);
        assert!(light < 1.0);

        for _ in 0..64 {
            telemetry.publish_callback_time(Duration::from_secs(1), 48, 48_000);
        }
        let overloaded = telemetry.snapshot().cpu_load;
        assert!((0.0..=1.0).contains(&overloaded));
        assert!(overloaded > light);

        telemetry.publish_callback_time(Duration::ZERO, 0, 0);
        assert_eq!(
            telemetry.snapshot().cpu_load.to_bits(),
            overloaded.to_bits()
        );
    }

    #[test]
    fn sustained_mixed_callback_telemetry_remains_bounded_and_monotonic() {
        let flag = AtomicBool::new(false);
        let telemetry = AudioTelemetry::default();
        let mut expected_dropouts = 0_u64;
        let mut previous_dropouts = 0_u64;

        for block in 0..4_096_u32 {
            let callback_time = if block.is_multiple_of(257) {
                expected_dropouts += 1;
                note_stream_error(&cpal::StreamError::BufferUnderrun, &flag, &telemetry);
                Duration::from_millis(8)
            } else if block.is_multiple_of(17) {
                Duration::from_micros(900)
            } else {
                Duration::from_micros(240)
            };
            telemetry.publish_callback_time(callback_time, 256, 48_000);
            let snapshot = telemetry.snapshot();
            assert!(
                snapshot.dropout_count >= previous_dropouts,
                "dropout telemetry must never move backward"
            );
            assert!(
                snapshot.cpu_load.is_finite() && (0.0..=1.0).contains(&snapshot.cpu_load),
                "callback CPU telemetry must stay finite and bounded"
            );
            previous_dropouts = snapshot.dropout_count;
        }

        let snapshot = telemetry.snapshot();
        assert_eq!(snapshot.dropout_count, expected_dropouts);
        assert!(snapshot.cpu_load > 0.0);
        assert!(
            !flag.load(Ordering::SeqCst),
            "recoverable mixed-workload underruns must not kill the stream"
        );
    }

    #[test]
    fn audio_error_variants_construct_and_display() {
        let e = AudioError::NoDevice;
        assert!(e.to_string().contains("no default output"));
        let e = AudioError::NoConfig("bad rate".into());
        assert!(e.to_string().contains("bad rate"));
        let e = AudioError::Cpal("oops".into());
        assert!(e.to_string().contains("oops"));
        let e = AudioError::DeviceNotFound {
            name: "ghost".into(),
        };
        assert!(e.to_string().contains("ghost"));
    }

    /// Asking for a device name that no enumerated cpal device matches
    /// must surface as `AudioError::DeviceNotFound { name }` so the
    /// runtime can report a clean error instead of silently picking a
    /// default. This relies on cpal enumerating at least one host on
    /// the test machine but does not require any real output device:
    /// when `output_devices()` is empty, `find` still returns `None`
    /// and we get the same error.
    #[test]
    fn open_with_device_rejects_unknown_name() {
        let host = cpal::default_host();
        let t = Transport::new();
        let result = AudioSink::open_with_device(
            &host,
            "DOES_NOT_EXIST_xyz_neume_test_marker",
            &t,
            silent_block_fn(),
        );
        let Err(err) = result else {
            panic!("opening an unknown device must error");
        };
        assert!(
            matches!(err, AudioError::DeviceNotFound { ref name } if name.contains("DOES_NOT_EXIST_xyz")),
            "unexpected error: {err:?}"
        );
    }

    /// Live integration: opens the default output device, runs one
    /// audio block, and verifies the per-block callback counter
    /// advances. Skipped in CI where no output device exists.
    #[test]
    #[ignore = "requires cpal-accessible output device; skipped in CI"]
    fn open_default_output_and_run_one_block() {
        let t = Transport::new();
        let Ok(sink) = AudioSink::open(&t, silent_block_fn()) else {
            return;
        };
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(sink.channels() >= 1);
        assert!(sink.sample_rate() > 0);
        // The callback should have run at least once.
        assert!(sink.block_count() > 0);
        // Mute toggling round-trips.
        sink.set_muted(true);
        assert!(sink.is_muted());
        sink.set_muted(false);
        assert!(!sink.is_muted());
    }
}
