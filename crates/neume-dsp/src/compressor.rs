//! Feedforward compressor with peak / RMS detection, soft knee, and
//! gain-domain attack/release smoothing.
//!
//! Algorithm follows Giannoulis, Massberg, Reiss, *Digital Dynamic
//! Range Compressor Design - A Tutorial and Analysis*, JAES 2012:
//!
//!   1. detector: input signal x[n] -> level estimate L[n], either
//!      |x[n]| (peak) or sqrt(EMA(x^2)) (RMS).
//!   2. log conversion: L_dB = 20 log10(L).
//!   3. static gain-curve: G_dB(L_dB) = soft-knee piecewise function
//!      that returns the desired gain reduction in dB given the
//!      input level in dB.
//!   4. smoothing: branching attack/release one-pole filter in the
//!      dB domain. Attack runs when gain reduction is increasing
//!      (G_dB more negative); release runs when easing back.
//!   5. linearise: g[n] = 10^(G_dB_smoothed / 20).
//!   6. apply: y[n] = g[n] * x[n] * makeup.
//!
//! Stereo linking: the detector combines the two channels with a
//! link function that responds to hard-panned and out-of-phase
//! material - `max(|l|, |r|)` in peak mode and `sqrt((l^2 + r^2) / 2)`
//! in RMS mode - and drives both channels with the same gain
//! reduction (the standard behavior for a stereo bus compressor). A
//! mono sum would let an L-only or `l = -r` signal cancel to near
//! zero and escape compression; the link functions do not. A future
//! `Compressor::set_link` method can expose unlinked / mid-side
//! variants.
//!
//! Sidechain input: [`Compressor::process_frame_with_sidechain`]
//! takes an external `(l, r)` pair to drive the detector while the
//! input flows through the gain stage unmodified. Standard sidechain
//! ducking: route a kick into the sidechain of a bass compressor.

use serde::{Deserialize, Serialize};

/// Detector topology.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectorMode {
    /// Instantaneous absolute peak.
    Peak,
    /// Smoothed RMS with a ~10 ms integration window.
    Rms,
}

/// Compressor parameters.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompressorParams {
    /// Detector mode (peak or RMS).
    pub mode: DetectorMode,
    /// Threshold in dB.
    pub threshold_db: f32,
    /// Compression ratio (`1.0`..`100.0`). Above 20 is effectively
    /// limiting.
    pub ratio: f32,
    /// Knee width in dB. `0.0` is hard knee.
    pub knee_db: f32,
    /// Attack time in ms (time for the gain to fall 90% toward its
    /// target after a step rise above threshold).
    pub attack_ms: f32,
    /// Release time in ms.
    pub release_ms: f32,
    /// Makeup gain in dB applied to the output.
    pub makeup_db: f32,
    /// Dry/wet mix: 0.0 = bypass, 1.0 = fully processed.
    pub mix: f32,
}

impl Default for CompressorParams {
    fn default() -> Self {
        Self {
            mode: DetectorMode::Peak,
            threshold_db: -18.0,
            ratio: 4.0,
            knee_db: 6.0,
            attack_ms: 10.0,
            release_ms: 100.0,
            makeup_db: 0.0,
            mix: 1.0,
        }
    }
}

/// Live compressor state.
pub struct Compressor {
    sample_rate: f32,
    params: CompressorParams,
    /// RMS detector state (mean of squares).
    rms_state: f32,
    /// dB-domain smoothed gain (current gain reduction, dB, <= 0).
    gain_db: f32,
    /// Cached coefficients.
    attack_coef: f32,
    release_coef: f32,
    rms_coef: f32,
    /// Last gain reduction (dB) read by [`Compressor::gain_reduction_db`].
    last_gr_db: f32,
}

impl Compressor {
    /// Construct a compressor with default parameters.
    pub fn new(sample_rate: f32) -> Self {
        let mut c = Self {
            sample_rate: sample_rate.max(1.0),
            params: CompressorParams::default(),
            rms_state: 1e-12,
            gain_db: 0.0,
            attack_coef: 0.0,
            release_coef: 0.0,
            rms_coef: 0.0,
            last_gr_db: 0.0,
        };
        c.recompute_coefficients();
        c
    }

    /// Read-only parameter snapshot.
    #[must_use]
    pub fn params(&self) -> &CompressorParams {
        &self.params
    }

    /// Update parameters. Coefficient recomputation is O(1).
    pub fn set_params(&mut self, params: CompressorParams) {
        self.params = params;
        self.recompute_coefficients();
    }

    /// Last frame's gain reduction in dB (always <= 0).
    pub fn gain_reduction_db(&self) -> f32 {
        self.last_gr_db
    }

    /// Process one stereo frame in place.
    #[inline]
    pub fn process_frame(&mut self, left: &mut f32, right: &mut f32) {
        let detector = self.detector_level(*left, *right);
        self.process_with_detector(left, right, detector);
    }

    /// Process one stereo frame using an external sidechain pair
    /// for the detector.
    #[inline]
    pub fn process_frame_with_sidechain(
        &mut self,
        left: &mut f32,
        right: &mut f32,
        sidechain_l: f32,
        sidechain_r: f32,
    ) {
        let detector = self.detector_level(sidechain_l, sidechain_r);
        self.process_with_detector(left, right, detector);
    }

    /// Process an interleaved stereo buffer in place.
    pub fn process_buffer(&mut self, interleaved: &mut [f32]) {
        debug_assert_eq!(interleaved.len() % 2, 0);
        let mut i = 0;
        while i + 1 < interleaved.len() {
            let (mut l, mut r) = (interleaved[i], interleaved[i + 1]);
            self.process_frame(&mut l, &mut r);
            interleaved[i] = l;
            interleaved[i + 1] = r;
            i += 2;
        }
    }

    fn detector_level(&mut self, l: f32, r: f32) -> f32 {
        // Stereo-link detector. Both link functions respond to
        // hard-panned and out-of-phase content that a mono sum would
        // cancel: peak takes the louder channel, RMS takes the
        // per-channel energy mean.
        match self.params.mode {
            DetectorMode::Peak => l.abs().max(r.abs()).max(1e-12),
            DetectorMode::Rms => {
                let x2 = 0.5 * (l * l + r * r);
                self.rms_state = self.rms_coef * self.rms_state + (1.0 - self.rms_coef) * x2;
                self.rms_state.max(1e-12).sqrt()
            }
        }
    }

    #[inline]
    fn process_with_detector(&mut self, left: &mut f32, right: &mut f32, detector: f32) {
        let level_db = 20.0 * detector.log10();
        let target_gr_db = soft_knee_curve(
            level_db,
            self.params.threshold_db,
            self.params.ratio,
            self.params.knee_db,
        );
        let coef = if target_gr_db < self.gain_db {
            self.attack_coef
        } else {
            self.release_coef
        };
        self.gain_db = coef * self.gain_db + (1.0 - coef) * target_gr_db;
        self.last_gr_db = self.gain_db;
        let lin = db_to_lin(self.gain_db + self.params.makeup_db);
        let dry_l = *left;
        let dry_r = *right;
        let wet_l = lin * dry_l;
        let wet_r = lin * dry_r;
        let mix = self.params.mix.clamp(0.0, 1.0);
        *left = (1.0 - mix) * dry_l + mix * wet_l;
        *right = (1.0 - mix) * dry_r + mix * wet_r;
    }

    fn recompute_coefficients(&mut self) {
        // Convert (90% to target in `ms` ms) into a one-pole
        // coefficient: alpha = exp(-ln(10) / (ms * fs / 1000)).
        let fs = self.sample_rate;
        let attack_samples = (self.params.attack_ms.max(0.01) * fs / 1000.0).max(1.0);
        let release_samples = (self.params.release_ms.max(0.01) * fs / 1000.0).max(1.0);
        self.attack_coef = (-std::f32::consts::LN_10 / attack_samples).exp();
        self.release_coef = (-std::f32::consts::LN_10 / release_samples).exp();
        // RMS window ~10 ms.
        let rms_samples = (10.0 * fs / 1000.0).max(1.0);
        self.rms_coef = (-1.0 / rms_samples).exp();
    }
}

/// Soft-knee compressor static gain curve (returns gain reduction
/// in dB, always <= 0). Follows Giannoulis et al. eq. (4):
///
/// - below `T - W/2`: no reduction.
/// - above `T + W/2`: (1 - 1/ratio) * (x - T) below the input.
/// - inside the knee: smooth quadratic transition.
#[must_use]
fn soft_knee_curve(input_db: f32, threshold_db: f32, ratio: f32, knee_db: f32) -> f32 {
    let r = ratio.max(1.0);
    let above = input_db - threshold_db;
    let half_knee = knee_db.max(0.0) * 0.5;
    if above <= -half_knee {
        0.0
    } else if above >= half_knee {
        -(above - above / r)
    } else {
        // Quadratic interpolation, smooth at both ends.
        let kn = knee_db.max(1e-6);
        let factor = (above + half_knee) * (above + half_knee) / (2.0 * kn);
        -(1.0 - 1.0 / r) * factor
    }
}

#[inline]
#[must_use]
fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[cfg(test)]
fn loop_target(c: &mut Compressor, target: f32, n: usize) {
    for _ in 0..n {
        let mut l = target;
        let mut r = target;
        c.process_frame(&mut l, &mut r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypass_passthrough_at_mix_zero() {
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            mix: 0.0,
            ..CompressorParams::default()
        });
        let mut l = 0.5_f32;
        let mut r = -0.3_f32;
        c.process_frame(&mut l, &mut r);
        assert!((l - 0.5).abs() < 1e-6);
        assert!((r + 0.3).abs() < 1e-6);
    }

    #[test]
    fn below_threshold_is_transparent() {
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            threshold_db: -6.0,
            ratio: 10.0,
            knee_db: 0.0,
            attack_ms: 1.0,
            release_ms: 50.0,
            ..CompressorParams::default()
        });
        // Quiet signal: ~-30 dB.
        for _ in 0..5_000 {
            let mut l = 0.03_f32;
            let mut r = 0.03_f32;
            c.process_frame(&mut l, &mut r);
        }
        let mut l = 0.03_f32;
        let mut r = 0.03_f32;
        c.process_frame(&mut l, &mut r);
        assert!((l - 0.03).abs() < 1e-3, "got {l}");
    }

    #[test]
    fn above_threshold_reduces_gain() {
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            mode: DetectorMode::Peak,
            threshold_db: -12.0,
            ratio: 4.0,
            knee_db: 0.0,
            attack_ms: 1.0,
            release_ms: 50.0,
            makeup_db: 0.0,
            mix: 1.0,
        });
        // Loud sustained signal. Run for a long time to reach steady state.
        let target = 0.5_f32; // -6 dB.
        let mut l;
        let mut r;
        loop_target(&mut c, target, 10_000);
        l = target;
        r = target;
        c.process_frame(&mut l, &mut r);
        // Steady state: input -6 dB, threshold -12 dB. Above by 6 dB.
        // With 4:1, reduction = 6 - 6/4 = 4.5 dB. Output = -10.5 dB.
        let out_db = 20.0 * l.abs().log10();
        assert!(out_db < -8.5 && out_db > -12.5, "out = {out_db} dB");
        // And the gain-reduction meter should report close to -4.5.
        let gr = c.gain_reduction_db();
        assert!(gr < -3.0 && gr > -6.0, "gr = {gr}");
    }

    #[test]
    fn release_recovers_to_zero() {
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            threshold_db: -6.0,
            ratio: 4.0,
            knee_db: 0.0,
            attack_ms: 1.0,
            release_ms: 5.0,
            ..CompressorParams::default()
        });
        // Drive the compressor hard.
        for _ in 0..2_000 {
            let mut l = 0.9_f32;
            let mut r = 0.9_f32;
            c.process_frame(&mut l, &mut r);
        }
        // Then go silent and wait for release.
        for _ in 0..10_000 {
            let mut l = 0.0_f32;
            let mut r = 0.0_f32;
            c.process_frame(&mut l, &mut r);
        }
        assert!(c.gain_reduction_db().abs() < 0.1);
    }

    fn db_of(linear: f32) -> f32 {
        20.0 * linear.abs().max(1e-12).log10()
    }

    /// Drive a sustained sine at `freq` Hz, amplitude `amp`, for `n`
    /// frames; return the peak |output| over the last `tail` frames.
    fn run_sine_peak_tail(
        comp: &mut Compressor,
        freq: f32,
        amp: f32,
        frames: usize,
        tail: usize,
    ) -> f32 {
        let step = 2.0 * std::f32::consts::PI * freq / 48_000.0;
        let mut phase = 0.0_f32;
        let mut peak = 0.0_f32;
        for i in 0..frames {
            let sample = amp * phase.sin();
            phase += step;
            let mut left = sample;
            let mut right = sample;
            comp.process_frame(&mut left, &mut right);
            if i + tail >= frames {
                peak = peak.max(left.abs());
            }
        }
        peak
    }

    #[test]
    fn threshold_above_signal_is_transparent() {
        // threshold = +10 dB (well above any sub-unity signal); 4:1.
        // A -6 dBFS sine should pass through within 0.05 dB.
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            mode: DetectorMode::Peak,
            threshold_db: 10.0,
            ratio: 4.0,
            knee_db: 0.0,
            attack_ms: 1.0,
            release_ms: 100.0,
            makeup_db: 0.0,
            mix: 1.0,
        });
        let amp = 10f32.powf(-6.0 / 20.0);
        // Run long enough to settle, then sample peak in the last 2048.
        let peak = run_sine_peak_tail(&mut c, 1_000.0, amp, 8_192, 2_048);
        // input peak = amp; tolerance within +/- 0.05 dB
        let diff_db = db_of(peak) - db_of(amp);
        assert!(
            diff_db.abs() < 0.05,
            "leaked GR below threshold: {diff_db} dB"
        );
    }

    #[test]
    fn steady_state_reduction_matches_curve() {
        // threshold -20 dB, ratio 4:1, attack 1 ms, release 100 ms.
        // Sine at -10 dBFS peak. Detector sees the peak (10 dB over
        // threshold). Hard knee output = threshold + over/ratio
        // = -20 + 10/4 = -17.5 dBFS. Tolerance: +/- 1 dB.
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            mode: DetectorMode::Peak,
            threshold_db: -20.0,
            ratio: 4.0,
            knee_db: 0.0,
            attack_ms: 1.0,
            release_ms: 100.0,
            makeup_db: 0.0,
            mix: 1.0,
        });
        let amp = 10f32.powf(-10.0 / 20.0); // -10 dBFS peak
        // Run for ~0.5 s so envelope reaches steady state, then peak
        // over the last 4096 frames.
        let peak = run_sine_peak_tail(&mut c, 1_000.0, amp, 24_000, 4_096);
        let out_db = db_of(peak);
        // within +/- 1.0 dB of -17.5 dBFS
        assert!(
            (out_db + 17.5).abs() < 1.0,
            "expected -17.5 dBFS, got {out_db}"
        );
    }

    #[test]
    fn hard_knee_gain_reduction_equals_over_over_ratio() {
        // Hard knee (knee_db = 0): for input 6 dB above threshold and
        // ratio R, the static curve gives reduction = 6 - 6/R dB.
        // With R = 4, expected GR = -4.5 dB. Tolerance: +/- 0.5 dB.
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            mode: DetectorMode::Peak,
            threshold_db: -12.0,
            ratio: 4.0,
            knee_db: 0.0,
            attack_ms: 0.5,
            release_ms: 50.0,
            makeup_db: 0.0,
            mix: 1.0,
        });
        // Drive a DC-like sustained tone at -6 dBFS (6 dB above
        // threshold). Use a sine, take the peak in the final frames.
        let amp = 10f32.powf(-6.0 / 20.0);
        let _peak = run_sine_peak_tail(&mut c, 1_000.0, amp, 24_000, 4_096);
        let gr = c.gain_reduction_db();
        // Expected -4.5 within +/- 0.5 dB
        assert!((gr + 4.5).abs() < 0.5, "gr = {gr}, expected ~-4.5 dB");
    }

    #[test]
    fn makeup_gain_adds_directly_to_output() {
        // Same setup as `steady_state_reduction_matches_curve` but
        // with makeup_db = 3.0; output peak should be 3 dB higher
        // than without makeup. Tolerance: +/- 0.3 dB.
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            mode: DetectorMode::Peak,
            threshold_db: -20.0,
            ratio: 4.0,
            knee_db: 0.0,
            attack_ms: 1.0,
            release_ms: 100.0,
            makeup_db: 3.0,
            mix: 1.0,
        });
        let amp = 10f32.powf(-10.0 / 20.0);
        let peak = run_sine_peak_tail(&mut c, 1_000.0, amp, 24_000, 4_096);
        let out_db = db_of(peak);
        // Expected -17.5 + 3 = -14.5 dBFS within +/- 1.0 dB
        assert!(
            (out_db + 14.5).abs() < 1.0,
            "expected -14.5 dBFS, got {out_db}"
        );
    }

    #[test]
    fn release_envelope_follows_time_constant() {
        // After a loud sustained signal stops, the GR envelope returns
        // toward 0 with the configured release. The internal smoother
        // is one-pole with coefficient exp(-ln(10) / (release_ms * fs / 1000)),
        // so after `release_ms` of silence the envelope's distance to
        // zero is multiplied by 10^-1 (a 90% decay). Tolerance: the
        // envelope at t = release_ms must lie between 1% and 25% of
        // the pre-release magnitude (wide because the curve approaches
        // 0 in dB-space, not linear-amplitude space).
        let release_ms = 50.0_f32;
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            mode: DetectorMode::Peak,
            threshold_db: -20.0,
            ratio: 4.0,
            knee_db: 0.0,
            attack_ms: 0.5,
            release_ms,
            makeup_db: 0.0,
            mix: 1.0,
        });
        // Drive hard so envelope reaches steady state.
        for _ in 0..24_000 {
            let mut l = 0.7_f32;
            let mut r = 0.7_f32;
            c.process_frame(&mut l, &mut r);
        }
        let gr0 = c.gain_reduction_db();
        assert!(gr0 < -5.0, "should have substantial GR, got {gr0}");
        // Now go silent for exactly `release_ms` worth of samples.
        let n = (release_ms * 48.0) as usize; // fs/1000 = 48
        for _ in 0..n {
            let mut l = 0.0_f32;
            let mut r = 0.0_f32;
            c.process_frame(&mut l, &mut r);
        }
        let gr_t = c.gain_reduction_db();
        // Documented one-pole: alpha = exp(-ln(10) / (release_ms * fs/1000)),
        // so gr_t / gr0 = alpha^n = exp(-ln(10)) = 0.1. Tolerance: the
        // ratio must lie in [0.05, 0.20] (within +/- 6 dB of 0.1).
        let ratio = gr_t / gr0;
        assert!(
            (0.05..=0.20).contains(&ratio),
            "ratio = {ratio} (gr0={gr0}, gr_t={gr_t})"
        );
    }

    #[test]
    fn stereo_linked_gain_reduction_is_identical() {
        // L = loud, R = silent. The stereo-link detector drives both
        // channels with the same linear gain reduction. We verify by
        // feeding L loud / R silent and comparing the resulting GR
        // meter value against the ratio output / input for the loud
        // channel.
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            mode: DetectorMode::Peak,
            threshold_db: -20.0,
            ratio: 4.0,
            knee_db: 0.0,
            attack_ms: 1.0,
            release_ms: 100.0,
            makeup_db: 0.0,
            mix: 1.0,
        });
        // Drive to steady state.
        let amp = 0.5_f32;
        for _ in 0..16_000 {
            let mut l = amp;
            let mut r = 0.0_f32;
            c.process_frame(&mut l, &mut r);
        }
        // Snapshot: with R = 0 going in, R out must still be 0 (linked
        // gain is multiplicative, 0 * g = 0). The peak-link detector
        // reads max(|L|, 0) = |L|, so the loud channel drives reduction.
        let mut l_in = amp;
        let mut r_in = 0.0_f32;
        let l_orig = l_in;
        c.process_frame(&mut l_in, &mut r_in);
        let gr = c.gain_reduction_db();
        assert!(gr < -1.0, "should have GR; got {gr}");
        // Both channels share the same linear gain: r_in == 0 because
        // input was 0. The "linked" property is that the L-channel
        // gain matches what the detector reports.
        let expected_lin = db_of(l_in) - db_of(l_orig);
        // within +/- 0.1 dB
        assert!(
            (expected_lin - gr).abs() < 0.1,
            "L gain {expected_lin} dB != reported GR {gr} dB"
        );
        assert!(r_in.abs() < 1e-12, "silent R drifted: {r_in}");
    }

    #[test]
    fn hard_panned_left_signal_is_compressed() {
        // A signal hard-panned to L (R silent) sits at -6 dBFS on L.
        // The peak-link detector sees -6 dB and compresses against the
        // -9 dB threshold. A mono-sum detector would see -12 dB, below
        // the threshold, and apply essentially no reduction.
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            mode: DetectorMode::Peak,
            threshold_db: -9.0,
            ratio: 4.0,
            knee_db: 0.0,
            attack_ms: 1.0,
            release_ms: 100.0,
            makeup_db: 0.0,
            mix: 1.0,
        });
        let amp = 10f32.powf(-6.0 / 20.0); // -6 dBFS
        let step = 2.0 * std::f32::consts::PI * 1_000.0 / 48_000.0;
        let mut phase = 0.0_f32;
        // Track the strongest reduction seen at steady state.
        let mut strongest_gr = 0.0_f32;
        for i in 0..16_000 {
            let s = amp * phase.sin();
            phase += step;
            let mut l = s;
            let mut r = 0.0_f32;
            c.process_frame(&mut l, &mut r);
            if i >= 8_000 {
                strongest_gr = strongest_gr.min(c.gain_reduction_db());
            }
        }
        assert!(
            strongest_gr < -0.5,
            "hard-panned L signal was not compressed: gr = {strongest_gr}"
        );
    }

    #[test]
    fn sidechain_drives_reduction_without_affecting_pass_signal_level() {
        let mut c = Compressor::new(48_000.0);
        c.set_params(CompressorParams {
            threshold_db: -12.0,
            ratio: 8.0,
            knee_db: 0.0,
            attack_ms: 1.0,
            release_ms: 100.0,
            mix: 1.0,
            makeup_db: 0.0,
            ..CompressorParams::default()
        });
        // Quiet main signal, loud sidechain -> reduction.
        for _ in 0..5_000 {
            let mut l = 0.05_f32;
            let mut r = 0.05_f32;
            c.process_frame_with_sidechain(&mut l, &mut r, 0.8, 0.8);
        }
        let mut l = 0.05_f32;
        let mut r = 0.05_f32;
        c.process_frame_with_sidechain(&mut l, &mut r, 0.8, 0.8);
        assert!(
            c.gain_reduction_db() < -1.0,
            "got gr {}",
            c.gain_reduction_db()
        );
        assert!(l.abs() < 0.05, "main reduced but output positive: {l}");
    }
}
