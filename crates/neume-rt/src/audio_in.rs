//! Real-time audio input via `cpal`, with a lock-free ring buffer
//! drained by a loop recorder.
//!
//! Architecture:
//!
//! ```text
//!  audio input thread (cpal):
//!     input buffer ─▶ AudioInput::push  ──┐
//!                                          │ ring buffer
//!                                          ▼
//!                                LoopRecorder::drain  ─▶ Vec<f32>
//!                                          │
//!                                          ▼
//!                                ClipSource (finalised)
//! ```
//!
//! Both halves are real-time-safe (no locking, no allocation per
//! sample). The recorder may run on the audio thread (drained
//! synchronously each block) or on a control thread that polls at
//! some interval, the ring buffer handles either consumer.
//!
//! The input callback pushes whole interleaved frames atomically: a
//! frame is written only when the entire frame fits in the ring, so a
//! full ring drops complete newest frames and the interleaved channel
//! phase never slips. Dropped frames are counted in an overflow
//! counter ([`AudioInput::dropped_frames`]) so callers can surface
//! take truncation instead of losing it silently. The frame clock
//! advances only by the frames actually pushed. [`LoopRecorder::start`]
//! drains any pre-arm audio still in the ring before arming so stale
//! samples buffered since the previous stop do not leak into the take.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Sample, SampleFormat, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use crate::clip_player::{ClipError, ClipSource};
use crate::{AudioDirection, AudioSampleFormat, PreparedAudioEndpoint};

/// Errors raised by audio input setup.
#[derive(Debug, thiserror::Error)]
pub enum AudioInError {
    /// No default input device was available.
    #[error("no default input device")]
    NoDevice,
    /// The device offered no supported config.
    #[error("no supported input config: {0}")]
    NoConfig(String),
    /// cpal build / play error.
    #[error("cpal: {0}")]
    Cpal(String),
    /// Clip-source construction failed during recorder finalise.
    #[error(transparent)]
    Clip(#[from] ClipError),
}

/// Open audio input stream + write side of the ring buffer.
pub struct AudioInput {
    stream: Stream,
    channels: u16,
    sample_rate: u32,
    /// Total frames the callback has consumed since open. Read by
    /// the recorder for tempo / loop-grid math.
    frame_clock: Arc<AtomicUsize>,
    /// Whole frames dropped because the ring was full when they
    /// arrived. Read by callers to detect take truncation.
    dropped_frames: Arc<AtomicUsize>,
    started: bool,
}

impl AudioInput {
    /// Open the default input device. The callback pushes whole
    /// interleaved frames into the shared ring buffer; if the ring is
    /// full the newest frames are dropped in whole so the input never
    /// blocks and the channel phase is preserved.
    ///
    /// Returns the input handle plus the consumer end of the ring;
    /// pass the consumer to [`LoopRecorder::new`].
    pub fn open(buffer_frames: usize) -> Result<(Self, RingConsumer), AudioInError> {
        let host = cpal::default_host();
        let device = host.default_input_device().ok_or(AudioInError::NoDevice)?;
        let supported = device
            .default_input_config()
            .map_err(|e| AudioInError::NoConfig(e.to_string()))?;
        let format = supported.sample_format();
        let config = supported.config();

        let (mut input, consumer) = Self::build_on_device(&device, &config, format, buffer_frames)?;
        input.start()?;
        Ok((input, consumer))
    }

    /// Build an input stream from a negotiated endpoint without playing it.
    ///
    /// Persistent identity and every selected configuration field are checked
    /// immediately before construction. A caller can therefore prepare input
    /// and output as one unit, discard both on any error, and only then start
    /// transport-facing callbacks.
    pub fn prepare_from_plan(
        endpoint: &PreparedAudioEndpoint,
        buffer_frames: usize,
    ) -> Result<(Self, RingConsumer), AudioInError> {
        if endpoint.direction != AudioDirection::Input {
            return Err(AudioInError::NoConfig(
                "prepared endpoint is not an input".to_owned(),
            ));
        }
        let device = find_prepared_device(endpoint)?;
        let (config, format) = prepared_input_config(&device, endpoint)?;
        Self::build_on_device(&device, &config, format, buffer_frames)
    }

    fn build_on_device(
        device: &cpal::Device,
        config: &StreamConfig,
        format: SampleFormat,
        buffer_frames: usize,
    ) -> Result<(Self, RingConsumer), AudioInError> {
        let sample_rate = config.sample_rate;
        let channels = config.channels;

        let channels_usize = usize::from(channels);
        let ring = HeapRb::<f32>::new(buffer_frames * channels_usize * 4);
        let (mut prod, cons) = ring.split();
        let frame_clock = Arc::new(AtomicUsize::new(0));
        let frame_clock_cb = frame_clock.clone();
        let dropped_frames = Arc::new(AtomicUsize::new(0));
        let dropped_frames_cb = dropped_frames.clone();
        let err_fn = |err| eprintln!("neume audio input error: {err}");

        let stream = match format {
            SampleFormat::F32 => device
                .build_input_stream(
                    config,
                    move |buf: &[f32], _| {
                        push_block(
                            &mut prod,
                            buf,
                            &frame_clock_cb,
                            &dropped_frames_cb,
                            channels_usize,
                        );
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| AudioInError::Cpal(e.to_string()))?,
            SampleFormat::I16 => device
                .build_input_stream(
                    config,
                    move |buf: &[i16], _| {
                        push_block_from::<i16>(
                            &mut prod,
                            buf,
                            &frame_clock_cb,
                            &dropped_frames_cb,
                            channels_usize,
                        );
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| AudioInError::Cpal(e.to_string()))?,
            SampleFormat::U16 => device
                .build_input_stream(
                    config,
                    move |buf: &[u16], _| {
                        push_block_from::<u16>(
                            &mut prod,
                            buf,
                            &frame_clock_cb,
                            &dropped_frames_cb,
                            channels_usize,
                        );
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| AudioInError::Cpal(e.to_string()))?,
            other => return Err(AudioInError::NoConfig(format!("unsupported {other:?}"))),
        };
        Ok((
            Self {
                stream,
                channels,
                sample_rate,
                frame_clock,
                dropped_frames,
                started: false,
            },
            RingConsumer {
                inner: cons,
                channels,
            },
        ))
    }

    /// Start a successfully prepared input stream.
    pub fn start(&mut self) -> Result<(), AudioInError> {
        if !self.started {
            self.stream
                .play()
                .map_err(|error| AudioInError::Cpal(error.to_string()))?;
            self.started = true;
        }
        Ok(())
    }

    /// Pause a started input while retaining the prepared stream and ring.
    pub fn pause(&mut self) -> Result<(), AudioInError> {
        if self.started {
            self.stream
                .pause()
                .map_err(|error| AudioInError::Cpal(error.to_string()))?;
            self.started = false;
        }
        Ok(())
    }

    /// Input channel count.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Input sample rate.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Frames consumed by the input callback since open.
    #[must_use]
    pub fn frame_clock(&self) -> usize {
        self.frame_clock.load(Ordering::Relaxed)
    }

    /// Whole frames dropped since open because the ring was full when
    /// they arrived. A non-zero value means a take was truncated.
    #[must_use]
    pub fn dropped_frames(&self) -> usize {
        self.dropped_frames.load(Ordering::Relaxed)
    }
}

fn find_prepared_device(endpoint: &PreparedAudioEndpoint) -> Result<cpal::Device, AudioInError> {
    let host_id = cpal::available_hosts()
        .into_iter()
        .find(|host_id| host_id.to_string() == endpoint.device.backend)
        .ok_or(AudioInError::NoDevice)?;
    let host =
        cpal::host_from_id(host_id).map_err(|error| AudioInError::Cpal(error.to_string()))?;
    host.input_devices()
        .map_err(|error| AudioInError::Cpal(error.to_string()))?
        .find(|device| {
            device
                .id()
                .is_ok_and(|id| id.to_string() == endpoint.device.backend_device_id)
        })
        .ok_or(AudioInError::NoDevice)
}

fn prepared_input_config(
    device: &cpal::Device,
    endpoint: &PreparedAudioEndpoint,
) -> Result<(StreamConfig, SampleFormat), AudioInError> {
    let format = cpal_format(endpoint.sample_format);
    let supported = device
        .supported_input_configs()
        .map_err(|error| AudioInError::NoConfig(error.to_string()))?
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
        return Err(AudioInError::NoConfig(
            "prepared input configuration drifted".to_owned(),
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

impl Drop for AudioInput {
    fn drop(&mut self) {
        let _ = self.stream.pause();
    }
}

fn push_block(
    prod: &mut HeapProd<f32>,
    buf: &[f32],
    clock: &Arc<AtomicUsize>,
    dropped: &Arc<AtomicUsize>,
    channels: usize,
) {
    if channels == 0 {
        return;
    }
    let mut pushed_frames = 0usize;
    let mut dropped_frames = 0usize;
    for frame in buf.chunks_exact(channels) {
        if prod.vacant_len() >= channels {
            for &s in frame {
                let _ = prod.try_push(s);
            }
            pushed_frames += 1;
        } else {
            dropped_frames += 1;
        }
    }
    if pushed_frames > 0 {
        clock.fetch_add(pushed_frames, Ordering::Relaxed);
    }
    if dropped_frames > 0 {
        dropped.fetch_add(dropped_frames, Ordering::Relaxed);
    }
}

fn push_block_from<T: Sample + cpal::FromSample<f32>>(
    prod: &mut HeapProd<f32>,
    buf: &[T],
    clock: &Arc<AtomicUsize>,
    dropped: &Arc<AtomicUsize>,
    channels: usize,
) where
    f32: cpal::FromSample<T>,
{
    if channels == 0 {
        return;
    }
    let mut pushed_frames = 0usize;
    let mut dropped_frames = 0usize;
    for frame in buf.chunks_exact(channels) {
        if prod.vacant_len() >= channels {
            for &s in frame {
                let f: f32 = s.to_sample();
                let _ = prod.try_push(f);
            }
            pushed_frames += 1;
        } else {
            dropped_frames += 1;
        }
    }
    if pushed_frames > 0 {
        clock.fetch_add(pushed_frames, Ordering::Relaxed);
    }
    if dropped_frames > 0 {
        dropped.fetch_add(dropped_frames, Ordering::Relaxed);
    }
}

/// Consumer end of the audio-input ring buffer.
pub struct RingConsumer {
    inner: HeapCons<f32>,
    channels: u16,
}

impl RingConsumer {
    /// Channel count of the source.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Drain up to `max` samples into `out`. Returns the number of
    /// samples actually moved.
    pub fn drain_into(&mut self, out: &mut Vec<f32>, max: usize) -> usize {
        let mut moved = 0;
        while moved < max {
            match self.inner.try_pop() {
                Some(s) => {
                    out.push(s);
                    moved += 1;
                }
                None => break,
            }
        }
        moved
    }

    /// Sample-count currently available to read.
    #[must_use]
    pub fn occupied(&self) -> usize {
        self.inner.occupied_len()
    }

    /// Discard everything currently buffered in the ring. Returns the
    /// number of samples dropped.
    pub fn clear(&mut self) -> usize {
        self.inner.clear()
    }
}

/// Loop recorder. Pulls samples from a `RingConsumer` while
/// recording is enabled, accumulates them into an internal Vec, and
/// finalises into a `ClipSource` on `stop`.
pub struct LoopRecorder {
    consumer: RingConsumer,
    sample_rate: u32,
    samples: Vec<f32>,
    recording: AtomicBool,
}

impl LoopRecorder {
    /// Construct a recorder bound to the given consumer and
    /// source sample rate.
    #[must_use]
    pub fn new(consumer: RingConsumer, sample_rate: u32) -> Self {
        Self {
            consumer,
            sample_rate,
            samples: Vec::new(),
            recording: AtomicBool::new(false),
        }
    }

    /// `true` if currently recording.
    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::SeqCst)
    }

    /// Begin recording. Clears any previously-buffered samples and
    /// drains stale pre-arm audio still sitting in the ring since the
    /// last stop so it does not prepend into the take.
    pub fn start(&mut self) {
        self.samples.clear();
        self.consumer.clear();
        self.recording.store(true, Ordering::SeqCst);
    }

    /// Drain whatever the input has buffered into the recorder. Call
    /// periodically (each audio block or each UI tick); the recorder
    /// holds the buffer until [`stop`] is called.
    pub fn pump(&mut self) -> usize {
        if !self.is_recording() {
            return 0;
        }
        let available = self.consumer.occupied();
        self.consumer.drain_into(&mut self.samples, available)
    }

    /// Stop recording and finalise into a `ClipSource`. The
    /// recorder's internal buffer is consumed.
    pub fn stop(&mut self) -> Result<ClipSource, AudioInError> {
        self.recording.store(false, Ordering::SeqCst);
        let samples = std::mem::take(&mut self.samples);
        let channels = self.consumer.channels;
        let source = ClipSource::new(samples, channels, self.sample_rate)?;
        Ok(source)
    }

    /// Frames currently buffered in the recorder.
    pub fn buffered_frames(&self) -> usize {
        self.samples.len() / usize::from(self.consumer.channels.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_ring(channels: u16) -> (HeapProd<f32>, RingConsumer) {
        let ring = HeapRb::<f32>::new(2048);
        let (prod, cons) = ring.split();
        (
            prod,
            RingConsumer {
                inner: cons,
                channels,
            },
        )
    }

    #[test]
    fn ring_consumer_drains_what_was_pushed() {
        let (mut prod, mut cons) = fake_ring(1);
        for i in 0..16 {
            let _ = prod.try_push(i as f32);
        }
        assert_eq!(cons.occupied(), 16);
        let mut out = Vec::new();
        let moved = cons.drain_into(&mut out, 100);
        assert_eq!(moved, 16);
        assert_eq!(out.len(), 16);
        assert!((out[3] - 3.0).abs() < 1e-9);
    }

    #[test]
    fn recorder_finalises_into_clip_source() {
        let (mut prod, cons) = fake_ring(1);
        let mut rec = LoopRecorder::new(cons, 48_000);
        rec.start();
        for i in 0..480 {
            let _ = prod.try_push((i as f32) * 0.001);
        }
        let got = rec.pump();
        assert!(got >= 400);
        let src = rec.stop().unwrap();
        assert_eq!(src.sample_rate(), 48_000);
        assert_eq!(src.channels(), 1);
        assert!(src.frame_count() >= 400);
    }

    #[test]
    fn recorder_pump_no_op_when_stopped() {
        let (_prod, cons) = fake_ring(1);
        let mut rec = LoopRecorder::new(cons, 48_000);
        // Not started.
        assert_eq!(rec.pump(), 0);
    }

    #[test]
    fn recorder_clears_on_restart() {
        let (mut prod, cons) = fake_ring(1);
        let mut rec = LoopRecorder::new(cons, 48_000);
        rec.start();
        for i in 0..10 {
            let _ = prod.try_push(i as f32);
        }
        rec.pump();
        assert_eq!(rec.buffered_frames(), 10);
        rec.start();
        // After a second `start` the buffer is reset.
        assert_eq!(rec.buffered_frames(), 0);
    }

    #[test]
    fn ring_consumer_reports_channels() {
        let (_prod, cons) = fake_ring(2);
        assert_eq!(cons.channels(), 2);
    }

    #[test]
    fn ring_consumer_drain_respects_max() {
        let (mut prod, mut cons) = fake_ring(1);
        for i in 0..50 {
            let _ = prod.try_push(i as f32);
        }
        let mut out = Vec::new();
        let moved = cons.drain_into(&mut out, 10);
        assert_eq!(moved, 10);
        assert_eq!(out.len(), 10);
        // 40 samples remain in the ring.
        assert_eq!(cons.occupied(), 40);
    }

    #[test]
    fn recorder_pump_returns_zero_when_no_input() {
        let (_prod, cons) = fake_ring(1);
        let mut rec = LoopRecorder::new(cons, 48_000);
        rec.start();
        assert_eq!(rec.pump(), 0);
        assert_eq!(rec.buffered_frames(), 0);
    }

    #[test]
    fn recorder_pump_multiple_calls_accumulate() {
        let (mut prod, cons) = fake_ring(1);
        let mut rec = LoopRecorder::new(cons, 48_000);
        rec.start();
        for i in 0..20 {
            let _ = prod.try_push(i as f32);
        }
        rec.pump();
        for i in 20..50 {
            let _ = prod.try_push(i as f32);
        }
        rec.pump();
        assert_eq!(rec.buffered_frames(), 50);
    }

    #[test]
    fn clip_source_from_stop_has_expected_metadata() {
        // 2-channel ring; push 1000 samples = 500 frames.
        let (mut prod, cons) = fake_ring(2);
        let mut rec = LoopRecorder::new(cons, 44_100);
        rec.start();
        for i in 0..1000 {
            let _ = prod.try_push(i as f32);
        }
        rec.pump();
        let src = rec.stop().unwrap();
        assert_eq!(src.sample_rate(), 44_100);
        assert_eq!(src.channels(), 2);
        // 1000 samples / 2 channels = 500 frames.
        assert_eq!(src.frame_count(), 500);
    }

    #[test]
    fn recorder_is_recording_state_machine() {
        let (_prod, cons) = fake_ring(1);
        let mut rec = LoopRecorder::new(cons, 48_000);
        assert!(!rec.is_recording());
        rec.start();
        assert!(rec.is_recording());
        let _ = rec.stop().unwrap();
        assert!(!rec.is_recording());
    }

    #[test]
    fn audio_in_error_variants_construct_and_display() {
        let e = AudioInError::NoDevice;
        assert!(e.to_string().contains("no default input"));
        let e = AudioInError::NoConfig("bad".into());
        assert!(e.to_string().contains("bad"));
        let e = AudioInError::Cpal("oops".into());
        assert!(e.to_string().contains("oops"));
    }

    #[test]
    fn push_block_drops_whole_frames_and_preserves_phase() {
        // Stereo, ring that holds four whole frames plus one stray
        // slot. Pushing six frames must land four whole frames and
        // drop two, never a half frame.
        let channels = 2;
        let ring = HeapRb::<f32>::new(9);
        let (mut prod, cons) = ring.split();
        let clock = Arc::new(AtomicUsize::new(0));
        let dropped = Arc::new(AtomicUsize::new(0));
        let buf: Vec<f32> = (0..12).map(|i| i as f32).collect();
        push_block(&mut prod, &buf, &clock, &dropped, channels);
        // Occupied length is a whole number of frames: no phase slip.
        assert_eq!(cons.occupied_len() % channels, 0);
        assert_eq!(cons.occupied_len(), 8);
        // Clock advanced by frames actually pushed (4), not by the
        // full block (6).
        assert_eq!(clock.load(Ordering::Relaxed), 4);
        // The two frames that did not fit are counted as dropped.
        assert_eq!(dropped.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn push_block_clock_does_not_over_count_on_overflow() {
        let channels = 1;
        let ring = HeapRb::<f32>::new(4);
        let (mut prod, _cons) = ring.split();
        let clock = Arc::new(AtomicUsize::new(0));
        let dropped = Arc::new(AtomicUsize::new(0));
        let buf: Vec<f32> = (0..10).map(|i| i as f32).collect();
        push_block(&mut prod, &buf, &clock, &dropped, channels);
        // Only four frames fit; the clock reflects only those.
        assert_eq!(clock.load(Ordering::Relaxed), 4);
        assert_eq!(dropped.load(Ordering::Relaxed), 6);
    }

    #[test]
    fn push_block_from_preserves_frame_integrity() {
        let channels = 2;
        let ring = HeapRb::<f32>::new(9);
        let (mut prod, cons) = ring.split();
        let clock = Arc::new(AtomicUsize::new(0));
        let dropped = Arc::new(AtomicUsize::new(0));
        let buf: Vec<i16> = (0..12).map(|i| (i * 1000) as i16).collect();
        push_block_from::<i16>(&mut prod, &buf, &clock, &dropped, channels);
        assert_eq!(cons.occupied_len() % channels, 0);
        assert_eq!(
            clock.load(Ordering::Relaxed),
            cons.occupied_len() / channels
        );
        assert!(dropped.load(Ordering::Relaxed) > 0);
    }

    #[test]
    fn recorder_start_drains_pre_arm_audio() {
        let (mut prod, cons) = fake_ring(1);
        // Pre-arm audio buffered in the ring since a previous stop.
        for i in 0..10 {
            let _ = prod.try_push(i as f32);
        }
        let mut rec = LoopRecorder::new(cons, 48_000);
        rec.start();
        // Only audio arriving after the arm point.
        for i in 100..105 {
            let _ = prod.try_push(i as f32);
        }
        rec.pump();
        let src = rec.stop().unwrap();
        // The 10 stale pre-arm samples were drained; only the 5
        // post-arm samples land in the take.
        assert_eq!(src.frame_count(), 5);
    }

    /// Live integration test: opens the default input device, records
    /// for 50 ms, finalises. Skipped in CI where there's no audio
    /// hardware (the input device call fails).
    #[test]
    #[ignore = "requires a real audio input device; skipped in CI"]
    fn open_default_input_and_record_briefly() {
        let Ok((input, cons)) = AudioInput::open(8192) else {
            return;
        };
        let sample_rate = input.sample_rate();
        let mut rec = LoopRecorder::new(cons, sample_rate);
        rec.start();
        std::thread::sleep(std::time::Duration::from_millis(50));
        rec.pump();
        let src = rec.stop().unwrap();
        assert!(src.frame_count() > 0);
    }
}
