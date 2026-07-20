//! Audio clip playback: interleaved-PCM voice with start, loop, and
//! warp-aware playhead control.
//!
//! [`ClipPlayer`] holds a reference to an immutable sample buffer
//! and exposes `render(out_l, out_r)` for the audio thread. The
//! player advances its read cursor every block, optionally looping
//! at a configured loop point, and stops cleanly at the end of the
//! buffer when looping is disabled.
//!
//! Sample-rate matching: if the clip's source rate differs from the
//! host audio rate, the player resamples on the fly via a 4-point
//! cubic Hermite interpolator that's cheap to compute (~30 mul-adds
//! per output frame, branch-free) and good enough for music
//! material in the audible band. Higher-quality offline conversion
//! is the responsibility of an authoring tool.
//!
//! Warping: the player exposes a `playback_rate` parameter (0.25..4.0)
//! that scales the read cursor independently of the source sample
//! rate. Setting `playback_rate = 1.0` plays at the clip's natural
//! pitch + tempo; 2.0 doubles tempo + octave; 0.5 halves both. A
//! tempo-preserving warp algorithm (elastique / phase vocoder) is a
//! future addition; today the resampler is rate-coupled.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};

/// Errors raised by [`ClipPlayer`].
#[derive(Debug, thiserror::Error)]
pub enum ClipError {
    /// Sample count was not divisible by channel count.
    #[error("sample count {samples} is not divisible by channels {channels}")]
    UnalignedSamples {
        /// Sample count provided.
        samples: usize,
        /// Channels argument.
        channels: u16,
    },
    /// Channel count was zero or unsupported.
    #[error("unsupported channel count {0}")]
    UnsupportedChannels(u16),
}

/// Shared, immutable audio source. Cheap to clone (Arc inside).
#[derive(Clone, Debug)]
pub struct ClipSource {
    /// Interleaved PCM samples.
    samples: Arc<Vec<f32>>,
    /// Channel count (1 = mono, 2 = stereo).
    channels: u16,
    /// Source sample rate.
    sample_rate: u32,
}

impl ClipSource {
    /// Construct from owned PCM data.
    pub fn new(samples: Vec<f32>, channels: u16, sample_rate: u32) -> Result<Self, ClipError> {
        if channels == 0 || channels > 2 {
            return Err(ClipError::UnsupportedChannels(channels));
        }
        if samples.len() % usize::from(channels) != 0 {
            return Err(ClipError::UnalignedSamples {
                samples: samples.len(),
                channels,
            });
        }
        Ok(Self {
            samples: Arc::new(samples),
            channels,
            sample_rate,
        })
    }

    /// Number of frames (per-channel samples).
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.samples.len() / usize::from(self.channels)
    }

    /// Channel count.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Source sample rate.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Interleaved PCM samples.
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
}

/// One playing clip voice. Lock-free; safe to call `render` from
/// the audio thread while `start`, `stop`, and `set_playback_rate`
/// are issued from the control thread.
pub struct ClipPlayer {
    source: ClipSource,
    /// Host audio sample rate (frames per second). Set at
    /// construction time.
    host_sample_rate: u32,
    /// Playback rate as fixed-point: rate * 1_000_000.
    rate_ppm: AtomicU32,
    /// Sub-sample-accurate read position into the source, as
    /// fixed-point: position_frames * 2^20.
    position_q20: AtomicU64,
    /// `true` while the clip is rolling.
    playing: AtomicBool,
    /// `true` if the clip should loop back to the start when it
    /// reaches the end.
    looping: AtomicBool,
    /// First frame of the loop region; defaults to 0.
    loop_start: AtomicI32,
    /// One-past-last frame of the loop region; defaults to
    /// `frame_count()`.
    loop_end: AtomicI32,
}

impl ClipPlayer {
    /// Construct a player for `source` at `host_sample_rate`.
    /// Playback starts stopped; call [`start`] to begin.
    pub fn new(source: ClipSource, host_sample_rate: u32) -> Self {
        let frames = source.frame_count() as i32;
        Self {
            source,
            host_sample_rate: host_sample_rate.max(1),
            rate_ppm: AtomicU32::new(1_000_000),
            position_q20: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            looping: AtomicBool::new(false),
            loop_start: AtomicI32::new(0),
            loop_end: AtomicI32::new(frames),
        }
    }

    /// Underlying clip source.
    #[must_use]
    pub fn source(&self) -> &ClipSource {
        &self.source
    }

    /// Begin playback at frame 0.
    pub fn start(&self) {
        self.position_q20.store(0, Ordering::SeqCst);
        self.playing.store(true, Ordering::SeqCst);
    }

    /// Begin playback at `frame`.
    pub fn start_at(&self, frame: u64) {
        self.position_q20
            .store(frame.saturating_mul(1 << 20), Ordering::SeqCst);
        self.playing.store(true, Ordering::SeqCst);
    }

    /// Stop playback. The position is preserved.
    pub fn stop(&self) {
        self.playing.store(false, Ordering::SeqCst);
    }

    /// `true` if the clip is currently rolling.
    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::SeqCst)
    }

    /// Enable or disable looping.
    pub fn set_looping(&self, looping: bool) {
        self.looping.store(looping, Ordering::SeqCst);
    }

    /// `true` if the clip is currently configured to loop.
    pub fn is_looping(&self) -> bool {
        self.looping.load(Ordering::SeqCst)
    }

    /// Set the loop region as a half-open frame range.
    pub fn set_loop_region(&self, start: u32, end: u32) {
        let frames = self.source.frame_count() as i32;
        let start = (start as i32).clamp(0, frames);
        let end = (end as i32).clamp(start, frames);
        self.loop_start.store(start, Ordering::SeqCst);
        self.loop_end.store(end, Ordering::SeqCst);
    }

    /// Current read-head position in source frames.
    pub fn position_frames(&self) -> u64 {
        self.position_q20.load(Ordering::SeqCst) >> 20
    }

    /// Set playback rate. Clamped to `[0.0625, 16.0]` for stability.
    pub fn set_playback_rate(&self, rate: f64) {
        let rate = rate.clamp(0.0625, 16.0);
        let ppm = (rate * 1_000_000.0).round() as u32;
        self.rate_ppm.store(ppm.max(1), Ordering::SeqCst);
    }

    /// Current playback rate.
    pub fn playback_rate(&self) -> f64 {
        f64::from(self.rate_ppm.load(Ordering::SeqCst)) / 1_000_000.0
    }

    /// Render `out_l.len()` frames into the given stereo output
    /// buffers. The player accumulates into the buffers' existing
    /// content via mix-add so multiple players can share the same
    /// output; callers must zero the buffers before the first
    /// player of the block. Returns the number of *source* frames
    /// consumed.
    pub fn render(&self, out_l: &mut [f32], out_r: &mut [f32]) -> usize {
        debug_assert_eq!(out_l.len(), out_r.len());
        self.render_core(out_l.len(), |i, l, r| {
            out_l[i] += l;
            out_r[i] += r;
        })
    }

    /// Render `out.len() / 2` frames into the interleaved-stereo
    /// buffer `out`, mix-adding into its existing content (callers
    /// zero the buffer before the block's first player). Returns the
    /// number of *source* frames consumed. Companion to [`Self::render`]
    /// for callers whose mix bus is interleaved rather than split into
    /// separate mono channels.
    pub fn render_interleaved(&self, out: &mut [f32]) -> usize {
        let frames = out.len() / 2;
        self.render_core(frames, |i, l, r| {
            out[2 * i] += l;
            out[2 * i + 1] += r;
        })
    }

    /// Shared render kernel. Advances the read cursor over `frames`
    /// output frames, calling `write(frame_index, left, right)` for
    /// each frame that carries source audio. The playhead honors
    /// looping and the configured loop region; a one-shot clip stops
    /// cleanly when the source is exhausted. Returns the number of
    /// *source* frames consumed.
    fn render_core(&self, frames: usize, mut write: impl FnMut(usize, f32, f32)) -> usize {
        if !self.is_playing() {
            return 0;
        }
        let rate = self.playback_rate();
        let src_to_host_ratio =
            (f64::from(self.source.sample_rate) / f64::from(self.host_sample_rate)) * rate;
        // Source-frames-per-host-frame as Q20 fixed point.
        let step_q20 = (src_to_host_ratio * f64::from(1u32 << 20)).round() as u64;

        let mut pos_q20 = self.position_q20.load(Ordering::SeqCst);
        let frame_count = self.source.frame_count();
        let looping = self.is_looping();
        let loop_start = self.loop_start.load(Ordering::SeqCst).max(0) as usize;
        let loop_end_raw = self.loop_end.load(Ordering::SeqCst).max(0) as usize;
        let loop_end = loop_end_raw.min(frame_count);
        let loop_len = loop_end.saturating_sub(loop_start);
        let channels = usize::from(self.source.channels);

        let mut consumed = 0usize;
        for i in 0..frames {
            // Compute integer + fractional position.
            let int_pos = (pos_q20 >> 20) as usize;
            let frac = ((pos_q20 & ((1 << 20) - 1)) as f32) / (1u32 << 20) as f32;

            if int_pos >= frame_count {
                if looping && loop_len > 0 {
                    pos_q20 = (loop_start as u64) << 20;
                    continue;
                }
                self.playing.store(false, Ordering::SeqCst);
                break;
            }

            let (l, r) =
                interpolate_stereo(&self.source.samples, channels, frame_count, int_pos, frac);
            write(i, l, r);
            consumed = consumed.saturating_add(1);

            pos_q20 = pos_q20.saturating_add(step_q20);
            // Loop boundary check on the new position.
            if looping && loop_len > 0 {
                let new_int = (pos_q20 >> 20) as usize;
                if new_int >= loop_end {
                    let overshoot_q20 = pos_q20 - ((loop_end as u64) << 20);
                    pos_q20 =
                        ((loop_start as u64) << 20) + overshoot_q20 % ((loop_len as u64) << 20);
                }
            }
        }
        self.position_q20.store(pos_q20, Ordering::SeqCst);
        consumed
    }
}

/// 4-point cubic Hermite interpolation for one channel.
///
/// `int_pos` is the integer source-frame index, `frac` is the
/// fractional offset in `[0, 1)`. Returns the interpolated sample.
#[inline]
#[must_use]
pub fn hermite4(y_prev: f32, y0: f32, y1: f32, y2: f32, frac: f32) -> f32 {
    // Catmull-Rom variant of Hermite; standard 4-tap formulation.
    let c0 = y0;
    let c1 = 0.5 * (y1 - y_prev);
    let c2 = y_prev - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - y_prev) + 1.5 * (y0 - y1);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

/// Hermite-interpolate a mono buffer at fractional position `pos`.
///
/// Returns silence when `samples` is empty. Out-of-range `pos` clamps
/// to the buffer endpoints. Kept callable from sibling crates (notably
/// `neume_synth::sample`) so the sample voice is bit-compatible with
/// the clip player.
#[inline]
#[must_use]
pub fn hermite_step(samples: &[f32], pos: f64) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let last = samples.len().saturating_sub(1);
    let int_pos = (pos.floor() as i64).max(0) as usize;
    let int_pos = int_pos.min(last);
    let frac = (pos - pos.floor()) as f32;
    let prev = samples[int_pos.saturating_sub(1)];
    let y0 = samples[int_pos];
    let y1 = samples[(int_pos + 1).min(last)];
    let y2 = samples[(int_pos + 2).min(last)];
    hermite4(prev, y0, y1, y2, frac)
}

fn interpolate_stereo(
    samples: &[f32],
    channels: usize,
    frame_count: usize,
    int_pos: usize,
    frac: f32,
) -> (f32, f32) {
    if channels == 1 {
        let s = mono_hermite(samples, frame_count, int_pos, frac);
        (s, s)
    } else {
        let l = stereo_hermite(samples, frame_count, int_pos, frac, 0);
        let r = stereo_hermite(samples, frame_count, int_pos, frac, 1);
        (l, r)
    }
}

fn mono_hermite(samples: &[f32], frame_count: usize, int_pos: usize, frac: f32) -> f32 {
    let prev = samples[int_pos.saturating_sub(1)];
    let y0 = samples[int_pos];
    let y1 = samples[(int_pos + 1).min(frame_count.saturating_sub(1))];
    let y2 = samples[(int_pos + 2).min(frame_count.saturating_sub(1))];
    hermite4(prev, y0, y1, y2, frac)
}

fn stereo_hermite(
    samples: &[f32],
    frame_count: usize,
    int_pos: usize,
    frac: f32,
    channel: usize,
) -> f32 {
    let last = frame_count.saturating_sub(1);
    let prev = samples[int_pos.saturating_sub(1) * 2 + channel];
    let y0 = samples[int_pos * 2 + channel];
    let y1 = samples[(int_pos + 1).min(last) * 2 + channel];
    let y2 = samples[(int_pos + 2).min(last) * 2 + channel];
    hermite4(prev, y0, y1, y2, frac)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_construction_round_trip() {
        let src = ClipSource::new(vec![0.0; 200], 2, 48_000).unwrap();
        assert_eq!(src.frame_count(), 100);
        assert_eq!(src.channels(), 2);
        assert_eq!(src.sample_rate(), 48_000);
    }

    #[test]
    fn source_rejects_misaligned_samples() {
        let err = ClipSource::new(vec![0.0; 9], 2, 48_000).unwrap_err();
        assert!(matches!(err, ClipError::UnalignedSamples { .. }));
    }

    #[test]
    fn source_rejects_zero_channels() {
        let err = ClipSource::new(vec![], 0, 48_000).unwrap_err();
        assert!(matches!(err, ClipError::UnsupportedChannels(0)));
    }

    #[test]
    fn player_default_stopped() {
        let src = ClipSource::new(vec![0.5; 100], 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        assert!(!p.is_playing());
        let mut l = [0.0; 16];
        let mut r = [0.0; 16];
        let n = p.render(&mut l, &mut r);
        assert_eq!(n, 0);
        assert!(l.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn player_renders_mono_then_stops() {
        let src = ClipSource::new(vec![0.5; 8], 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.start();
        let mut l = [0.0; 16];
        let mut r = [0.0; 16];
        let n = p.render(&mut l, &mut r);
        // We have 8 source frames; consumed should be 8 (the rest
        // of the block stays silent because looping is off and we
        // ran out of source).
        assert_eq!(n, 8);
        assert!(!p.is_playing(), "player should have auto-stopped");
        // First 8 frames are ~0.5 (Hermite over a constant signal
        // returns the constant), last 8 are silent.
        for s in &l[..8] {
            assert!((s - 0.5).abs() < 0.01, "got {s}");
        }
        for s in &l[8..] {
            assert!(s.abs() < 0.01, "got {s}");
        }
    }

    #[test]
    fn player_loops_when_enabled() {
        let src = ClipSource::new(vec![0.25; 4], 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.set_looping(true);
        p.start();
        let mut l = [0.0; 12];
        let mut r = [0.0; 12];
        let _ = p.render(&mut l, &mut r);
        assert!(p.is_playing(), "looping player should not auto-stop");
        // All frames should be ~0.25.
        for s in &l {
            assert!((s - 0.25).abs() < 0.01, "got {s}");
        }
    }

    #[test]
    fn player_resamples_when_rate_doubled() {
        // 48 kHz source at 96 kHz host rate -> playback_rate 0.5
        // gives same effective consumption per output frame. To
        // verify resampling we drive the same 8-sample mono source
        // at a host sample rate of 24 kHz and expect 16 frames out
        // before stopping (since 8 source / 0.5 = 16).
        let src = ClipSource::new(vec![0.3; 8], 1, 24_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.start();
        let mut l = [0.0; 24];
        let mut r = [0.0; 24];
        let _ = p.render(&mut l, &mut r);
        // Last frames should be silent (we ran out of source).
        let trailing_zeros = l.iter().rev().take_while(|s| s.abs() < 0.001).count();
        assert!(
            trailing_zeros >= 4,
            "expected trailing silence, got {trailing_zeros}"
        );
    }

    #[test]
    fn player_set_playback_rate_clamped() {
        let src = ClipSource::new(vec![0.0; 4], 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.set_playback_rate(100.0);
        assert!((p.playback_rate() - 16.0).abs() < 1e-6);
        p.set_playback_rate(0.0);
        assert!((p.playback_rate() - 0.0625).abs() < 1e-6);
    }

    /// Build a 48-sample 1 kHz sine at 48 kHz.
    fn sine_48k_1khz() -> Vec<f32> {
        let mut v = Vec::with_capacity(48);
        for i in 0..48 {
            let t = i as f32 / 48_000.0;
            v.push((2.0 * std::f32::consts::PI * 1_000.0 * t).sin());
        }
        v
    }

    #[test]
    fn hermite_identity_resampling_48k_to_48k() {
        // 48 kHz -> 48 kHz at rate 1.0 means step_q20 == 1.0, so we
        // sample the source at every integer index. Hermite at frac=0
        // must return the exact source sample (c0 = y0).
        let samples = sine_48k_1khz();
        let src = ClipSource::new(samples.clone(), 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.start();
        let mut out_l = vec![0.0f32; 48];
        let mut out_r = vec![0.0f32; 48];
        let n = p.render(&mut out_l, &mut out_r);
        assert_eq!(n, 48);
        for (i, (got, want)) in out_l.iter().zip(samples.iter()).enumerate() {
            assert!(
                (got - want).abs() < 1e-6,
                "frame {i}: got {got}, want {want}"
            );
            assert!((out_r[i] - want).abs() < 1e-6);
        }
    }

    #[test]
    fn hermite_decimation_48k_to_24k_matches_reference() {
        // playback rate 2.0 -> step_q20 = 2.0; output frames sit at
        // source positions 0, 2, 4, ... so frac is always 0 and each
        // output sample equals the source sample at the same integer
        // position (Hermite c0 term).
        let samples = sine_48k_1khz();
        let src = ClipSource::new(samples.clone(), 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.set_playback_rate(2.0);
        p.start();
        let mut out_l = vec![0.0f32; 24];
        let mut out_r = vec![0.0f32; 24];
        let _ = p.render(&mut out_l, &mut out_r);
        for k in 0..24 {
            let want = samples[2 * k];
            assert!(
                (out_l[k] - want).abs() < 1e-4,
                "k={k}: got {}, want {}",
                out_l[k],
                want
            );
        }

        // Now drive a non-integer step: rate 1.5 -> frac advances
        // by 0.5 each step. Hand-compute the second sample.
        let p = ClipPlayer::new(ClipSource::new(samples.clone(), 1, 48_000).unwrap(), 48_000);
        p.set_playback_rate(1.5);
        p.start();
        let mut out_l = vec![0.0f32; 4];
        let mut out_r = vec![0.0f32; 4];
        let _ = p.render(&mut out_l, &mut out_r);
        // frame 1 is at source position 1.5 -> int 1, frac 0.5.
        // y_prev = s[0], y0 = s[1], y1 = s[2], y2 = s[3]
        let want_1 = hermite4(samples[0], samples[1], samples[2], samples[3], 0.5);
        assert!(
            (out_l[1] - want_1).abs() < 1e-4,
            "got {}, want {}",
            out_l[1],
            want_1
        );
        // frame 0 is exact source[0].
        assert!((out_l[0] - samples[0]).abs() < 1e-4);
    }

    #[test]
    fn hermite_upsampling_rate_half_yields_double_length() {
        // rate 0.5 -> step_q20 = 0.5; 8 source frames yield 16 output
        // frames before exhaustion. Even output frames sit on integer
        // positions (frac 0) and equal source samples.
        let samples: Vec<f32> = (0..8).map(|i| (i as f32) * 0.1).collect();
        let src = ClipSource::new(samples.clone(), 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.set_playback_rate(0.5);
        p.start();
        let mut out_l = vec![0.0f32; 32];
        let mut out_r = vec![0.0f32; 32];
        let _ = p.render(&mut out_l, &mut out_r);
        for k in 0..8 {
            assert!(
                (out_l[2 * k] - samples[k]).abs() < 1e-4,
                "even k={k} got {} want {}",
                out_l[2 * k],
                samples[k]
            );
        }
        // After 16 output frames we ran out of source.
        let trailing = out_l[16..].iter().filter(|s| s.abs() < 1e-6).count();
        assert!(trailing >= 8);
    }

    #[test]
    fn mono_upmix_to_stereo() {
        let samples: Vec<f32> = (0..16).map(|i| (i as f32) * 0.05).collect();
        let src = ClipSource::new(samples, 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.start();
        let mut out_l = vec![0.0f32; 16];
        let mut out_r = vec![0.0f32; 16];
        let _ = p.render(&mut out_l, &mut out_r);
        for i in 0..16 {
            assert!(
                (out_l[i] - out_r[i]).abs() < 1e-9,
                "mono upmix mismatch at {i}"
            );
        }
    }

    #[test]
    fn stereo_passthrough_keeps_channels_separate() {
        // Interleaved [L0, R0, L1, R1, ...] with L != R.
        let mut samples = Vec::with_capacity(16);
        for i in 0..8 {
            samples.push(0.1 * i as f32); // L
            samples.push(-0.1 * i as f32); // R
        }
        let src = ClipSource::new(samples.clone(), 2, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.start();
        let mut out_l = vec![0.0f32; 8];
        let mut out_r = vec![0.0f32; 8];
        let _ = p.render(&mut out_l, &mut out_r);
        for i in 0..8 {
            assert!(
                (out_l[i] - 0.1 * i as f32).abs() < 1e-5,
                "L[{i}] = {}",
                out_l[i]
            );
            assert!(
                (out_r[i] + 0.1 * i as f32).abs() < 1e-5,
                "R[{i}] = {}",
                out_r[i]
            );
        }
    }

    #[test]
    fn loop_boundary_continuous() {
        // A clip that's exactly one period of a low sine; loop point
        // wraps cleanly so the output remains smooth across the loop.
        let mut samples = Vec::with_capacity(32);
        for i in 0..32 {
            let phase = (i as f32 / 32.0) * 2.0 * std::f32::consts::PI;
            samples.push(phase.sin());
        }
        let src = ClipSource::new(samples, 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.set_looping(true);
        p.start();
        let mut out_l = vec![0.0f32; 96]; // ~3 loop iterations
        let mut out_r = vec![0.0f32; 96];
        let _ = p.render(&mut out_l, &mut out_r);
        assert!(p.is_playing(), "looping should keep playing");
        // Adjacent-sample diff should never exceed a reasonable
        // bound. For 32-sample sine, max step is ~sin(2pi/32) ~ 0.2.
        for w in out_l.windows(2) {
            let d = (w[1] - w[0]).abs();
            assert!(d < 0.3, "discontinuity {d} at loop boundary");
        }
    }

    #[test]
    fn render_interleaved_matches_split_channel_render() {
        // The interleaved helper must produce the same per-frame stereo
        // samples the split-channel `render` writes, so a caller with an
        // interleaved mix bus gets identical audio.
        let mut samples = Vec::with_capacity(24);
        for i in 0..12 {
            samples.push(0.1 * i as f32); // L
            samples.push(-0.05 * i as f32); // R
        }
        let split = ClipPlayer::new(ClipSource::new(samples.clone(), 2, 48_000).unwrap(), 48_000);
        split.start();
        let mut ol = vec![0.0f32; 12];
        let mut or = vec![0.0f32; 12];
        let n_split = split.render(&mut ol, &mut or);

        let inter = ClipPlayer::new(ClipSource::new(samples, 2, 48_000).unwrap(), 48_000);
        inter.start();
        let mut out = vec![0.0f32; 24];
        let n_inter = inter.render_interleaved(&mut out);

        assert_eq!(n_split, n_inter);
        for i in 0..12 {
            assert!((out[2 * i] - ol[i]).abs() < 1e-9, "L mismatch at {i}");
            assert!((out[2 * i + 1] - or[i]).abs() < 1e-9, "R mismatch at {i}");
        }
    }

    #[test]
    fn render_interleaved_loops_past_clip_length() {
        // A looping clip keeps producing audio after its natural length
        // elapses, so an interleaved mix bus stays non-silent across the
        // loop boundary.
        let src = ClipSource::new(vec![0.4; 8], 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.set_looping(true);
        p.start();
        let mut out = vec![0.0f32; 48]; // 24 frames, three loop iterations
        let _ = p.render_interleaved(&mut out);
        assert!(p.is_playing(), "looping clip should not auto-stop");
        // Every rendered frame past the 8-frame clip length is still the
        // clip's constant value.
        for (i, s) in out.iter().enumerate() {
            assert!((s - 0.4).abs() < 0.01, "frame {i} silent: {s}");
        }
    }

    #[test]
    fn playhead_past_end_one_shot_is_silent() {
        let src = ClipSource::new(vec![0.5; 4], 1, 48_000).unwrap();
        let p = ClipPlayer::new(src, 48_000);
        p.start();
        let mut out_l = vec![0.0f32; 16];
        let mut out_r = vec![0.0f32; 16];
        let _ = p.render(&mut out_l, &mut out_r);
        // Player auto-stopped; render again into a fresh buffer.
        assert!(!p.is_playing());
        let mut left = vec![0.0f32; 16];
        let mut right = vec![0.0f32; 16];
        let n = p.render(&mut left, &mut right);
        assert_eq!(n, 0);
        assert!(left.iter().all(|s| *s == 0.0));
        assert!(right.iter().all(|s| *s == 0.0));
    }
}
