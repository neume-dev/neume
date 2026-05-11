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
//! Stereo linking: the detector consumes the L+R sum so both
//! channels receive identical gain reduction (the standard behavior
//! for a stereo bus compressor). A future `Compressor::set_link`
//! method can expose unlinked / mid-side variants.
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
        // Sum-to-mono detector (standard for stereo-linked bus comp).
        let mono = 0.5 * (l + r);
        match self.params.mode {
            DetectorMode::Peak => mono.abs().max(1e-12),
            DetectorMode::Rms => {
                let x2 = mono * mono;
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
        assert!(c.gain_reduction_db() < -1.0, "got gr {}", c.gain_reduction_db());
        assert!(l.abs() < 0.05, "main reduced but output positive: {l}");
    }
}
