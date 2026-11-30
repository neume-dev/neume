//! Click track / metronome synthesised on the audio thread.
//!
//! A `ClickSynth` holds one [`ClickVoice`] and is driven by the
//! engine each audio block:
//!
//! 1. [`ClickSynth::trigger`] is called once per beat boundary that
//!    falls inside the upcoming block. The synth picks the regular
//!    or accent frequency based on the beat index inside the current
//!    bar and arms a 30 ms exponential-decay sine voice.
//! 2. [`ClickSynth::process_block`] is called once per block. The
//!    voice's decaying sine is summed into the supplied interleaved
//!    stereo buffer at the configured volume.
//!
//! The waveform is intentionally a plain decaying sine; the
//! perceptual variation between regular and accent clicks comes
//! from the frequency knobs and the additional accent gain.
//!
//! All parameters can be updated live (the audio thread reads them
//! every block); the synth never allocates after construction.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// Lock-free parameter block shared by the control and audio sides of
/// the click synth.
///
/// Floating-point values are stored as their IEEE-754 bit patterns.
/// Setters use `Release` and the audio thread snapshots with `Acquire`,
/// so a group of control-side updates becomes visible without taking a
/// lock. Each parameter remains independently atomic.
#[derive(Debug)]
pub struct ClickParams {
    enabled: AtomicBool,
    accent_on: AtomicU32,
    volume_db_bits: AtomicU32,
    frequency_hz_bits: AtomicU32,
    accent_frequency_hz_bits: AtomicU32,
}

impl Default for ClickParams {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            accent_on: AtomicU32::new(1),
            volume_db_bits: AtomicU32::new(ClickSynth::DEFAULT_VOLUME_DB.to_bits()),
            frequency_hz_bits: AtomicU32::new(ClickSynth::DEFAULT_FREQUENCY_HZ.to_bits()),
            accent_frequency_hz_bits: AtomicU32::new(
                ClickSynth::DEFAULT_ACCENT_FREQUENCY_HZ.to_bits(),
            ),
        }
    }
}

impl ClickParams {
    /// Construct the default click parameter block.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Store the master enable flag.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Release);
    }

    /// Load the master enable flag.
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    /// Store the click volume in dB.
    pub fn set_volume_db(&self, db: f32) {
        self.volume_db_bits.store(db.to_bits(), Ordering::Release);
    }

    /// Load the click volume in dB.
    #[must_use]
    pub fn volume_db(&self) -> f32 {
        f32::from_bits(self.volume_db_bits.load(Ordering::Acquire))
    }

    /// Store the regular click frequency in Hz.
    pub fn set_frequency_hz(&self, hz: f32) {
        self.frequency_hz_bits
            .store(hz.max(1.0).to_bits(), Ordering::Release);
    }

    /// Load the regular click frequency in Hz.
    #[must_use]
    pub fn frequency_hz(&self) -> f32 {
        f32::from_bits(self.frequency_hz_bits.load(Ordering::Acquire))
    }

    /// Store the accent click frequency in Hz.
    pub fn set_accent_frequency_hz(&self, hz: f32) {
        self.accent_frequency_hz_bits
            .store(hz.max(1.0).to_bits(), Ordering::Release);
    }

    /// Load the accent click frequency in Hz.
    #[must_use]
    pub fn accent_frequency_hz(&self) -> f32 {
        f32::from_bits(self.accent_frequency_hz_bits.load(Ordering::Acquire))
    }

    /// Store the 1-based accented beat.
    pub fn set_accent_on(&self, beat_one_based: u32) {
        self.accent_on
            .store(beat_one_based.max(1), Ordering::Release);
    }

    /// Load the 1-based accented beat.
    #[must_use]
    pub fn accent_on(&self) -> u32 {
        self.accent_on.load(Ordering::Acquire)
    }
}

/// Live-tunable click-track synth.
#[derive(Debug)]
pub struct ClickSynth {
    /// Audio output sample rate in Hz.
    sample_rate_bits: AtomicU32,
    /// Atomic control-side parameters read by the audio side.
    params: Arc<ClickParams>,
    phase_bits: AtomicU32,
    amp_bits: AtomicU32,
    decay_bits: AtomicU32,
    voice_frequency_bits: AtomicU32,
    /// Extra linear gain applied when the most recent trigger was the
    /// accent beat. `2.0` (≈ +6 dB).
    accent_gain_bits: AtomicU32,
    /// Incremented by each trigger so a concurrent render cannot write
    /// stale voice state over a newly armed click.
    trigger_generation: AtomicU64,
    processing: AtomicBool,
}

struct ReleaseProcessingOnDrop<'a>(&'a AtomicBool);

impl Drop for ReleaseProcessingOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// One decaying-sine voice.
#[derive(Debug, Clone, Default)]
pub struct ClickVoice {
    /// Phase accumulator in radians.
    pub phase: f32,
    /// Current envelope amplitude (linear).
    pub amp: f32,
    /// Per-sample envelope multiplier; `<= 1.0` decays, exactly `1.0`
    /// would freeze the envelope, `0.0` silences instantly.
    pub decay: f32,
    /// Voice frequency in Hz.
    pub freq: f32,
}

impl ClickSynth {
    /// Default click volume in dB.
    pub const DEFAULT_VOLUME_DB: f32 = -12.0;
    /// Default regular-click frequency in Hz.
    pub const DEFAULT_FREQUENCY_HZ: f32 = 1000.0;
    /// Default accent-click frequency in Hz.
    pub const DEFAULT_ACCENT_FREQUENCY_HZ: f32 = 1500.0;
    /// Voice envelope length used to compute the per-sample decay.
    /// 30 ms gives an audible "tick" without smearing across beats at
    /// 240 BPM or faster.
    pub const ENVELOPE_MS: f32 = 30.0;

    /// Construct a fresh click synth bound to `sample_rate`. The synth
    /// starts disabled.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self::with_params(sample_rate, Arc::new(ClickParams::new()))
    }

    /// Construct a synth using an existing atomic parameter block.
    #[must_use]
    pub fn with_params(sample_rate: f32, params: Arc<ClickParams>) -> Self {
        let s = Self {
            sample_rate_bits: AtomicU32::new(sample_rate.max(1.0).to_bits()),
            params,
            phase_bits: AtomicU32::new(0.0_f32.to_bits()),
            amp_bits: AtomicU32::new(0.0_f32.to_bits()),
            decay_bits: AtomicU32::new(0.0_f32.to_bits()),
            voice_frequency_bits: AtomicU32::new(0.0_f32.to_bits()),
            accent_gain_bits: AtomicU32::new(1.0_f32.to_bits()),
            trigger_generation: AtomicU64::new(0),
            processing: AtomicBool::new(false),
        };
        s.recompute_decay();
        s
    }

    /// Clone the atomic parameter handle for control-side updates.
    #[must_use]
    pub fn parameter_handle(&self) -> Arc<ClickParams> {
        Arc::clone(&self.params)
    }

    /// Update the audio sample rate; recomputes envelope decay.
    pub fn set_sample_rate(&self, sample_rate: f32) {
        self.sample_rate_bits
            .store(sample_rate.max(1.0).to_bits(), Ordering::Release);
        self.recompute_decay();
    }

    /// `true` when the click is currently enabled.
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.params.enabled()
    }

    /// Enable / disable the click. Silences any active voice on
    /// disable so the click stops on a hard edge rather than letting
    /// the envelope tail leak through.
    pub fn set_enabled(&self, enabled: bool) {
        self.params.set_enabled(enabled);
        if !enabled {
            self.amp_bits.store(0.0_f32.to_bits(), Ordering::Release);
        }
    }

    /// Set the click volume in dB.
    pub fn set_volume_db(&self, db: f32) {
        self.params.set_volume_db(db);
    }

    /// Current click volume in dB.
    #[must_use]
    pub fn volume_db(&self) -> f32 {
        self.params.volume_db()
    }

    /// Set the regular-click frequency in Hz.
    pub fn set_frequency_hz(&self, hz: f32) {
        self.params.set_frequency_hz(hz);
    }

    /// Set the accent-click frequency in Hz.
    pub fn set_accent_frequency_hz(&self, hz: f32) {
        self.params.set_accent_frequency_hz(hz);
    }

    /// Current regular-click frequency in Hz.
    #[must_use]
    pub fn frequency_hz(&self) -> f32 {
        self.params.frequency_hz()
    }

    /// Current accent-click frequency in Hz.
    #[must_use]
    pub fn accent_frequency_hz(&self) -> f32 {
        self.params.accent_frequency_hz()
    }

    /// Set the 1-based beat index inside a bar that receives the
    /// accent. Clamped to `>= 1`.
    pub fn set_accent_on(&self, beat_one_based: u32) {
        self.params.set_accent_on(beat_one_based);
    }

    /// Current 1-based accent beat index.
    #[must_use]
    pub fn accent_on(&self) -> u32 {
        self.params.accent_on()
    }

    /// Current voice envelope amplitude (linear). Exposed for tests
    /// and telemetry; not meant to be written.
    #[must_use]
    pub fn voice_amp(&self) -> f32 {
        f32::from_bits(self.amp_bits.load(Ordering::Acquire))
    }

    /// Arm a new click for the given 1-based beat index inside the bar.
    /// Picks the accent or regular sound based on `accent_on`. A no-op
    /// when the synth is disabled.
    pub fn trigger(&self, beat_one_based_in_bar: u32) {
        if !self.params.enabled() {
            return;
        }
        let is_accent = beat_one_based_in_bar == self.params.accent_on();
        let frequency = if is_accent {
            self.params.accent_frequency_hz()
        } else {
            self.params.frequency_hz()
        };
        self.phase_bits.store(0.0_f32.to_bits(), Ordering::Relaxed);
        self.voice_frequency_bits
            .store(frequency.to_bits(), Ordering::Relaxed);
        self.accent_gain_bits.store(
            if is_accent { 2.0_f32 } else { 1.0_f32 }.to_bits(),
            Ordering::Relaxed,
        );
        self.amp_bits.store(1.0_f32.to_bits(), Ordering::Release);
        self.trigger_generation.fetch_add(1, Ordering::AcqRel);
    }

    /// Render `frames` audio frames into `out` (interleaved stereo,
    /// length `2 * frames`). The click is summed onto whatever was
    /// already in `out`; the synth never zeroes the master buffer.
    ///
    /// Returns the number of frames whose output was non-zero. Useful
    /// for tests and telemetry.
    pub fn process_block(&self, out: &mut [f32], frames: u32) -> u32 {
        if self
            .processing
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            return 0;
        }
        let _release = ReleaseProcessingOnDrop(&self.processing);
        if !self.params.enabled() {
            self.amp_bits.store(0.0_f32.to_bits(), Ordering::Release);
            return 0;
        }
        let generation = self.trigger_generation.load(Ordering::Acquire);
        let mut phase = f32::from_bits(self.phase_bits.load(Ordering::Acquire));
        let mut amp = f32::from_bits(self.amp_bits.load(Ordering::Acquire));
        if amp < 1e-6 {
            return 0;
        }
        let frames = frames.min((out.len() / 2) as u32);
        let two_pi = std::f32::consts::TAU;
        let frequency = f32::from_bits(self.voice_frequency_bits.load(Ordering::Acquire));
        let sample_rate = f32::from_bits(self.sample_rate_bits.load(Ordering::Acquire));
        let decay = f32::from_bits(self.decay_bits.load(Ordering::Acquire));
        let accent_gain = f32::from_bits(self.accent_gain_bits.load(Ordering::Acquire));
        let dphase = two_pi * frequency / sample_rate;
        let amp_gain = db_to_linear(self.params.volume_db()) * accent_gain;
        let mut non_zero = 0_u32;
        for f in 0..frames as usize {
            let s = phase.sin() * amp * amp_gain;
            out[2 * f] += s;
            out[2 * f + 1] += s;
            phase += dphase;
            if phase > two_pi {
                phase -= two_pi;
            }
            amp *= decay;
            if s.abs() > 1e-9 {
                non_zero += 1;
            }
            if amp < 1e-6 {
                amp = 0.0;
                break;
            }
        }
        if self.trigger_generation.load(Ordering::Acquire) == generation {
            self.phase_bits.store(phase.to_bits(), Ordering::Release);
            self.amp_bits.store(amp.to_bits(), Ordering::Release);
        }
        non_zero
    }

    /// Recompute the per-sample decay multiplier from the envelope
    /// length and current sample rate. Picks `decay` so the envelope
    /// drops below `1 / e^4 ≈ 0.018` after `ENVELOPE_MS`.
    fn recompute_decay(&self) {
        let sample_rate = f32::from_bits(self.sample_rate_bits.load(Ordering::Acquire));
        let env_frames = (Self::ENVELOPE_MS * 0.001 * sample_rate).max(1.0);
        // amp(t+1) = amp(t) * decay  =>  decay^N = exp(-4)  =>
        // decay = exp(-4 / N).
        self.decay_bits
            .store((-4.0_f32 / env_frames).exp().to_bits(), Ordering::Release);
    }
}

impl Clone for ClickSynth {
    fn clone(&self) -> Self {
        let params = Arc::new(ClickParams::new());
        params.set_enabled(self.enabled());
        params.set_accent_on(self.accent_on());
        params.set_volume_db(self.volume_db());
        params.set_frequency_hz(self.frequency_hz());
        params.set_accent_frequency_hz(self.accent_frequency_hz());
        Self {
            sample_rate_bits: AtomicU32::new(self.sample_rate_bits.load(Ordering::Acquire)),
            params,
            phase_bits: AtomicU32::new(self.phase_bits.load(Ordering::Acquire)),
            amp_bits: AtomicU32::new(self.amp_bits.load(Ordering::Acquire)),
            decay_bits: AtomicU32::new(self.decay_bits.load(Ordering::Acquire)),
            voice_frequency_bits: AtomicU32::new(self.voice_frequency_bits.load(Ordering::Acquire)),
            accent_gain_bits: AtomicU32::new(self.accent_gain_bits.load(Ordering::Acquire)),
            trigger_generation: AtomicU64::new(self.trigger_generation.load(Ordering::Acquire)),
            processing: AtomicBool::new(false),
        }
    }
}

/// Convert dB to linear gain.
#[must_use]
pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_seconds(
        synth: &ClickSynth,
        beats: &[(u32, u32, u32)],
        total_frames: u32,
        sr: u32,
    ) -> Vec<f32> {
        // `beats` is `(frame_offset_in_buffer, beat_one_based_in_bar, _)`.
        let mut buf = vec![0.0_f32; (total_frames as usize) * 2];
        let block = 256_u32;
        let mut beat_iter = beats.iter().peekable();
        let mut rendered = 0_u32;
        while rendered < total_frames {
            let f = block.min(total_frames - rendered);
            // Fire any beats inside `[rendered, rendered + f)`.
            while let Some((bf, beat, _)) = beat_iter.peek() {
                if *bf < rendered + f {
                    synth.trigger(*beat);
                    beat_iter.next();
                } else {
                    break;
                }
            }
            let slice_start = (rendered as usize) * 2;
            let slice_end = slice_start + (f as usize) * 2;
            synth.process_block(&mut buf[slice_start..slice_end], f);
            rendered += f;
        }
        let _ = sr;
        buf
    }

    #[test]
    fn new_synth_is_disabled_and_silent() {
        let synth = ClickSynth::new(48_000.0);
        let mut buf = vec![0.0_f32; 512];
        synth.trigger(1);
        let nz = synth.process_block(&mut buf, 256);
        assert_eq!(nz, 0);
        assert!(buf.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn trigger_after_enable_produces_audible_click() {
        let synth = ClickSynth::new(48_000.0);
        synth.set_enabled(true);
        synth.trigger(2);
        let mut buf = vec![0.0_f32; 512];
        let nz = synth.process_block(&mut buf, 256);
        assert!(nz > 0);
        let peak = buf.iter().copied().fold(0.0_f32, |a, b| a.max(b.abs()));
        assert!(peak > 0.0, "peak should be positive after a trigger");
    }

    #[test]
    fn accent_louder_than_regular_at_same_distance() {
        // Render two identical-length one-shot clicks at the same
        // sample rate; the accent variant must be louder.
        let sr = 48_000.0;
        let s = ClickSynth::new(sr);
        s.set_enabled(true);
        s.set_accent_on(1);
        let mut acc_buf = vec![0.0_f32; 4 * 512];
        s.trigger(1);
        s.process_block(&mut acc_buf, 512);
        let acc_peak = acc_buf.iter().copied().fold(0.0_f32, |a, b| a.max(b.abs()));

        let mut reg_buf = vec![0.0_f32; 4 * 512];
        let s2 = ClickSynth::new(sr);
        s2.set_enabled(true);
        s2.set_accent_on(1);
        s2.trigger(3); // not the accent beat
        s2.process_block(&mut reg_buf, 512);
        let reg_peak = reg_buf.iter().copied().fold(0.0_f32, |a, b| a.max(b.abs()));

        assert!(acc_peak > 0.0 && reg_peak > 0.0);
        let ratio_db = 20.0 * (acc_peak / reg_peak).log10();
        assert!(
            ratio_db > 3.0 && ratio_db < 9.0,
            "accent should be ≈ +6 dB louder than regular; got {ratio_db}",
        );
    }

    #[test]
    fn set_volume_db_scales_output() {
        let s = ClickSynth::new(48_000.0);
        s.set_enabled(true);
        s.set_volume_db(0.0);
        let mut buf_hi = vec![0.0_f32; 1024];
        s.trigger(2);
        s.process_block(&mut buf_hi, 512);
        let peak_hi = buf_hi.iter().copied().fold(0.0_f32, |a, b| a.max(b.abs()));

        let s2 = ClickSynth::new(48_000.0);
        s2.set_enabled(true);
        s2.set_volume_db(-12.0);
        let mut buf_lo = vec![0.0_f32; 1024];
        s2.trigger(2);
        s2.process_block(&mut buf_lo, 512);
        let peak_lo = buf_lo.iter().copied().fold(0.0_f32, |a, b| a.max(b.abs()));
        let ratio_db = 20.0 * (peak_hi / peak_lo).log10();
        // Should be near 12 dB.
        assert!(
            (ratio_db - 12.0).abs() < 1.5,
            "expected ≈ 12 dB difference, got {ratio_db}",
        );
    }

    #[test]
    fn four_beats_at_60_bpm_produces_four_transients() {
        // 60 BPM 4/4 => 1 beat per second. At 48 kHz, beat boundaries
        // at frames 0, 48000, 96000, 144000. Render 1 second.
        let sr = 48_000_u32;
        let s = ClickSynth::new(sr as f32);
        s.set_enabled(true);
        s.set_accent_on(1);
        let beats = vec![
            (0_u32, 1_u32, 0),
            (sr, 2, 0),
            (2 * sr, 3, 0),
            (3 * sr, 4, 0),
        ];
        let buf = render_seconds(&s, &beats, 4 * sr, sr);
        // Detect transients by looking at energy windows around each
        // beat boundary.
        let win = 1024_usize;
        let energy = |start: usize| -> f32 {
            let mut e = 0.0_f32;
            for i in 0..win {
                let f = start + i;
                if 2 * f + 1 >= buf.len() {
                    break;
                }
                e += buf[2 * f].abs();
            }
            e
        };
        let e0 = energy(0);
        let e1 = energy(sr as usize);
        let e2 = energy((2 * sr) as usize);
        let e3 = energy((3 * sr) as usize);
        assert!(e0 > 0.0 && e1 > 0.0 && e2 > 0.0 && e3 > 0.0);
        // Beat 1 (accent) should be visibly louder than the others.
        assert!(
            e0 > e1 * 1.3,
            "accent energy {e0} not louder than regular {e1}"
        );
        assert!(e0 > e2 * 1.3);
        assert!(e0 > e3 * 1.3);
        // Mid-beat gaps (e.g. 0.5 s) should be quiescent because the
        // 30 ms envelope decays well before the next beat.
        let mid = energy((sr / 2) as usize);
        assert!(
            mid < e1 * 0.05,
            "mid-beat energy {mid} not quiet enough vs {e1}"
        );
    }

    #[test]
    fn disable_silences_active_voice() {
        let s = ClickSynth::new(48_000.0);
        s.set_enabled(true);
        s.trigger(1);
        s.set_enabled(false);
        let mut buf = vec![0.0_f32; 512];
        let nz = s.process_block(&mut buf, 256);
        assert_eq!(nz, 0);
        assert!(buf.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn set_accent_on_changes_which_beat_accents() {
        let s = ClickSynth::new(48_000.0);
        s.set_enabled(true);
        s.set_accent_on(3);
        s.trigger(3);
        let mut buf = vec![0.0_f32; 1024];
        s.process_block(&mut buf, 512);
        let peak_accent = buf.iter().copied().fold(0.0_f32, |a, b| a.max(b.abs()));

        let s2 = ClickSynth::new(48_000.0);
        s2.set_enabled(true);
        s2.set_accent_on(3);
        s2.trigger(1);
        let mut buf2 = vec![0.0_f32; 1024];
        s2.process_block(&mut buf2, 512);
        let peak_reg = buf2.iter().copied().fold(0.0_f32, |a, b| a.max(b.abs()));
        assert!(peak_accent > peak_reg);
    }

    #[test]
    fn set_sample_rate_keeps_envelope_shape_consistent() {
        // Decay length should remain ~30 ms across sample rates.
        let s = ClickSynth::new(44_100.0);
        s.set_enabled(true);
        s.trigger(1);
        // 30 ms = 1323 frames at 44.1 kHz.
        let mut buf = vec![0.0_f32; 4 * 1323];
        s.process_block(&mut buf, 4 * 1323);
        let peak = buf.iter().copied().fold(0.0_f32, |a, b| a.max(b.abs()));
        let last = buf[buf.len() - 2].abs();
        assert!(peak > 0.0);
        assert!(
            last < peak * 0.05,
            "envelope not decayed enough by 4×ENV: peak {peak}, tail {last}"
        );
    }

    #[test]
    fn db_to_linear_round_trips_unity_at_zero() {
        assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
        assert!((db_to_linear(-6.0) - 0.5012).abs() < 1e-3);
        assert!((db_to_linear(20.0) - 10.0).abs() < 1e-3);
    }

    #[test]
    fn atomic_parameters_are_safe_during_render() {
        let synth = Arc::new(ClickSynth::new(48_000.0));
        synth.set_enabled(true);
        synth.trigger(1);
        let control = Arc::clone(&synth);
        let writer = std::thread::spawn(move || {
            for step in 0..10_000_u32 {
                control.set_volume_db(-24.0 + (step % 24) as f32);
                control.set_frequency_hz(400.0 + (step % 2_000) as f32);
                control.set_accent_frequency_hz(800.0 + (step % 3_000) as f32);
                control.set_accent_on(step % 7 + 1);
                control.set_enabled(step % 11 != 0);
            }
            control.set_enabled(true);
            control.set_volume_db(-6.0);
        });

        let mut buffer = vec![0.0_f32; 512];
        for beat in 1..=1_000 {
            synth.trigger(beat % 7 + 1);
            synth.process_block(&mut buffer, 256);
            assert!(buffer.iter().all(|sample| sample.is_finite()));
            buffer.fill(0.0);
        }
        writer.join().unwrap();
        assert!(synth.enabled());
        assert!((synth.volume_db() + 6.0).abs() < f32::EPSILON);
    }
}
