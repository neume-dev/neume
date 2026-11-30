//! Waveshaping saturator with selectable curve and 2x oversampling.
//!
//! Saturation introduces harmonic distortion via a non-linear
//! transfer curve. The curves implemented here are the canonical
//! Ableton-style trio:
//!
//! - `Soft` - `tanh(drive * x) / tanh(drive)`. Pure-odd harmonics,
//!   smooth knee, sounds like a tube or tape stage at moderate
//!   drive.
//! - `Hard` - symmetric hard clip at +/-1 after drive. All odd
//!   harmonics with strong upper content; sounds like a clipping
//!   transistor.
//! - `Analog` - asymmetric polynomial `x - x^3/3 + x^5/5` clamped;
//!   matches the response of a class-A tube biased toward second-
//!   order harmonics.
//!
//! Oversampling: nonlinear waveshapers create aliasing because they
//! generate harmonics above Nyquist. We process at 2x the host
//! sample rate, then decimate with a 31-tap windowed-sinc low-pass
//! at 0.45 * fs. This is the same trade Ableton's Saturator makes
//! when "HQ" is on; cheap enough for a real-time bus device,
//! visibly cleaner than naive single-rate at moderate drive.

use serde::{Deserialize, Serialize};

/// Saturation curve.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    /// `tanh`-based soft saturation.
    Soft,
    /// Symmetric hard clip.
    Hard,
    /// Asymmetric polynomial (class-A tube character).
    Analog,
}

/// Saturator parameters.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SaturatorParams {
    /// Curve to use.
    pub curve: Curve,
    /// Drive in dB. Positive values push the signal harder into the
    /// nonlinearity.
    pub drive_db: f32,
    /// Output trim in dB.
    pub output_db: f32,
    /// `true` to run 2x oversampling; expensive but reduces
    /// aliasing.
    pub oversample: bool,
    /// Dry/wet mix.
    pub mix: f32,
}

impl Default for SaturatorParams {
    fn default() -> Self {
        Self {
            curve: Curve::Soft,
            drive_db: 0.0,
            output_db: 0.0,
            oversample: true,
            mix: 1.0,
        }
    }
}

/// Saturator instance.
pub struct Saturator {
    params: SaturatorParams,
    drive_lin: f32,
    output_lin: f32,
    /// Upsampling FIR state (2x interpolation, 31-tap).
    up_state_l: [f32; FIR_LEN],
    up_state_r: [f32; FIR_LEN],
    /// Downsampling FIR state (matched to up_state).
    down_state_l: [f32; FIR_LEN],
    down_state_r: [f32; FIR_LEN],
}

const FIR_LEN: usize = 31;

impl Saturator {
    /// Construct a saturator with default parameters.
    pub fn new() -> Self {
        let mut s = Self {
            params: SaturatorParams::default(),
            drive_lin: 1.0,
            output_lin: 1.0,
            up_state_l: [0.0; FIR_LEN],
            up_state_r: [0.0; FIR_LEN],
            down_state_l: [0.0; FIR_LEN],
            down_state_r: [0.0; FIR_LEN],
        };
        s.recompute();
        s
    }

    /// Read-only parameter snapshot.
    #[must_use]
    pub fn params(&self) -> &SaturatorParams {
        &self.params
    }

    /// Update parameters.
    pub fn set_params(&mut self, params: SaturatorParams) {
        self.params = params;
        self.recompute();
    }

    fn recompute(&mut self) {
        self.drive_lin = 10f32.powf(self.params.drive_db / 20.0);
        self.output_lin = 10f32.powf(self.params.output_db / 20.0);
    }

    /// Process one stereo frame in place.
    #[inline]
    pub fn process_frame(&mut self, left: &mut f32, right: &mut f32) {
        let dry_l = *left;
        let dry_r = *right;
        let (wet_l, wet_r) = if self.params.oversample {
            self.process_oversampled(dry_l, dry_r)
        } else {
            (
                self.shape(dry_l * self.drive_lin) * self.output_lin,
                self.shape(dry_r * self.drive_lin) * self.output_lin,
            )
        };
        let mix = self.params.mix.clamp(0.0, 1.0);
        *left = (1.0 - mix) * dry_l + mix * wet_l;
        *right = (1.0 - mix) * dry_r + mix * wet_r;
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

    fn process_oversampled(&mut self, x_left: f32, x_right: f32) -> (f32, f32) {
        // 2x upsample by inserting zero, then low-pass filter.
        let up_left_even = fir_filter(&mut self.up_state_l, x_left * 2.0);
        let up_left_odd = fir_filter(&mut self.up_state_l, 0.0);
        let up_right_even = fir_filter(&mut self.up_state_r, x_right * 2.0);
        let up_right_odd = fir_filter(&mut self.up_state_r, 0.0);
        // Apply nonlinearity on each oversampled sample.
        let shaped_left_even = self.shape(up_left_even * self.drive_lin);
        let shaped_left_odd = self.shape(up_left_odd * self.drive_lin);
        let shaped_right_even = self.shape(up_right_even * self.drive_lin);
        let shaped_right_odd = self.shape(up_right_odd * self.drive_lin);
        // Decimate via same filter; take every other output.
        let _ = fir_filter(&mut self.down_state_l, shaped_left_even);
        let dec_left = fir_filter(&mut self.down_state_l, shaped_left_odd);
        let _ = fir_filter(&mut self.down_state_r, shaped_right_even);
        let dec_right = fir_filter(&mut self.down_state_r, shaped_right_odd);
        (dec_left * self.output_lin, dec_right * self.output_lin)
    }

    #[inline]
    fn shape(&self, x: f32) -> f32 {
        match self.params.curve {
            Curve::Soft => {
                let drive = self.drive_lin.max(1e-3);
                let denom = drive.tanh().max(1e-6);
                (x).tanh() / denom
            }
            Curve::Hard => x.clamp(-1.0, 1.0),
            Curve::Analog => {
                // Class-A: bias toward second-order harmonics.
                // Output = clip(x - x^3/3 + asymmetric_bias).
                let bias = 0.1;
                let y = x + bias;
                let y3 = y * y * y;
                let y5 = y3 * y * y;
                (y - y3 / 3.0 + y5 / 5.0 - bias).clamp(-1.0, 1.0)
            }
        }
    }
}

impl Default for Saturator {
    fn default() -> Self {
        Self::new()
    }
}

/// 31-tap Kaiser-window FIR low-pass at 0.45 * fs/2, designed
/// offline. The raw design sums to about 1.25, so it is normalized
/// to unit DC gain (`FIR_TAPS`) before use. The same taps are reused
/// for both interpolation and decimation, and unit DC gain keeps the
/// interpolate/shape/decimate cascade amplitude-neutral: a sustained
/// input settles at the single-rate `shape` value rather than an
/// FIR-coloured one.
const FIR_TAPS_RAW: [f32; FIR_LEN] = [
    -0.000_211, 0.000_437, 0.001_298, 0.000_000, -0.003_276, -0.003_226, 0.004_268, 0.011_026,
    0.000_000, -0.020_894, -0.018_852, 0.022_999, 0.057_316, 0.000_000, -0.103_211, -0.099_174,
    0.135_625, 0.388_193, 0.500_000, 0.388_193, 0.135_625, -0.099_174, -0.103_211, 0.000_000,
    0.057_316, 0.022_999, -0.018_852, -0.020_894, 0.000_000, 0.011_026, 0.004_268,
];

/// Scale a tap set so its coefficients sum to exactly 1.0 (unit DC
/// gain).
const fn normalize_to_unit_dc(raw: [f32; FIR_LEN]) -> [f32; FIR_LEN] {
    let mut sum = 0.0;
    let mut i = 0;
    while i < FIR_LEN {
        sum += raw[i];
        i += 1;
    }
    let mut out = raw;
    let mut j = 0;
    while j < FIR_LEN {
        out[j] = raw[j] / sum;
        j += 1;
    }
    out
}

/// Unit-DC-gain interpolation/decimation taps.
const FIR_TAPS: [f32; FIR_LEN] = normalize_to_unit_dc(FIR_TAPS_RAW);

#[inline]
fn fir_filter(state: &mut [f32; FIR_LEN], x: f32) -> f32 {
    // Shift state and convolve.
    let mut last = x;
    for cell in state.iter_mut() {
        std::mem::swap(cell, &mut last);
    }
    let mut acc = 0.0;
    for (i, tap) in FIR_TAPS.iter().enumerate() {
        acc += state[i] * tap;
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypass_at_mix_zero() {
        let mut sat = Saturator::new();
        sat.set_params(SaturatorParams {
            mix: 0.0,
            ..SaturatorParams::default()
        });
        let mut l = 0.4_f32;
        let mut r = -0.7_f32;
        sat.process_frame(&mut l, &mut r);
        assert!((l - 0.4).abs() < 1e-6);
        assert!((r + 0.7).abs() < 1e-6);
    }

    #[test]
    fn hard_clip_clamps_at_unity() {
        let mut sat = Saturator::new();
        sat.set_params(SaturatorParams {
            curve: Curve::Hard,
            drive_db: 12.0,
            oversample: false,
            mix: 1.0,
            output_db: 0.0,
        });
        let mut l = 0.9_f32;
        let mut r = -0.9_f32;
        sat.process_frame(&mut l, &mut r);
        assert!((-1.0 - 1e-6..=1.0 + 1e-6).contains(&l));
        assert!((-1.0 - 1e-6..=1.0 + 1e-6).contains(&r));
    }

    #[test]
    fn soft_clip_increases_rms_then_compresses() {
        let mut sat = Saturator::new();
        sat.set_params(SaturatorParams {
            curve: Curve::Soft,
            drive_db: 18.0,
            oversample: false,
            mix: 1.0,
            ..SaturatorParams::default()
        });
        // Sine at 100 Hz, amplitude 0.1.
        let fs = 48_000.0_f32;
        let mut phase = 0.0_f32;
        let step = 2.0 * std::f32::consts::PI * 100.0 / fs;
        let mut energy_in = 0.0_f32;
        let mut energy_out = 0.0_f32;
        let n = 4_096;
        for _ in 0..n {
            let x = 0.1 * phase.sin();
            phase += step;
            energy_in += x * x;
            let mut l = x;
            let mut r = x;
            sat.process_frame(&mut l, &mut r);
            energy_out += l * l;
        }
        assert!(
            energy_out > energy_in,
            "saturation should add energy: {energy_in} vs {energy_out}"
        );
    }

    /// Soft curve regression: `(x).tanh() / drive_lin.tanh()` (the
    /// formula in `shape`). With drive_db = 0 (drive_lin = 1), no
    /// oversampling, no mix dry, the output should match
    /// `x.tanh() / 1f32.tanh()` within +/-1e-5 across [-2, 2].
    /// Tolerance is tight because there's no FIR in the path.
    #[test]
    fn soft_curve_matches_tanh_formula() {
        let mut sat = Saturator::new();
        sat.set_params(SaturatorParams {
            curve: Curve::Soft,
            drive_db: 0.0,
            output_db: 0.0,
            oversample: false,
            mix: 1.0,
        });
        let denom = 1.0_f32.tanh();
        let mut x = -2.0_f32;
        while x <= 2.0 + 1e-6 {
            let mut l = x;
            let mut r = x;
            sat.process_frame(&mut l, &mut r);
            let want = x.tanh() / denom;
            assert!(
                (l - want).abs() < 1e-5,
                "tanh mismatch at x={x}: got {l}, want {want}"
            );
            x += 0.1;
        }
    }

    /// Hard clip: the output magnitude can never exceed 1.0 even
    /// with absurd drive levels (no oversampling, no mix dry).
    #[test]
    fn hard_clip_bounded_for_any_input() {
        let mut sat = Saturator::new();
        sat.set_params(SaturatorParams {
            curve: Curve::Hard,
            drive_db: 24.0,
            output_db: 0.0,
            oversample: false,
            mix: 1.0,
        });
        for i in -50..=50 {
            let x = i as f32 * 0.2; // -10..10
            let mut l = x;
            let mut r = -x;
            sat.process_frame(&mut l, &mut r);
            assert!(l.abs() <= 1.0 + 1e-6, "hard clip leaked at x={x}: {l}");
            assert!(r.abs() <= 1.0 + 1e-6, "hard clip leaked at x={x}: {r}");
        }
    }

    /// The interpolation/decimation FIR is normalized to unit DC
    /// gain, so the interpolate/shape/decimate cascade is amplitude-
    /// neutral: feeding sustained DC = 0.3 at drive 0 dB settles at
    /// the single-rate `shape` value `tanh(0.3)/tanh(1) ~= 0.382`,
    /// not an FIR-coloured value. Tolerance +/-0.01.
    #[test]
    fn oversampling_dc_steady_state_is_stable() {
        let mut sat = Saturator::new();
        sat.set_params(SaturatorParams {
            curve: Curve::Soft,
            drive_db: 0.0,
            output_db: 0.0,
            oversample: true,
            mix: 1.0,
        });
        let x = 0.3_f32;
        let mut last = 0.0_f32;
        for _ in 0..256 {
            let mut l = x;
            let mut r = x;
            sat.process_frame(&mut l, &mut r);
            last = l;
        }
        let expected_steady = 0.3_f32.tanh() / 1.0_f32.tanh();
        assert!(
            (last - expected_steady).abs() < 0.01,
            "DC steady-state drifted: got {last}, expected ~{expected_steady}"
        );
    }

    /// The normalized interpolation/decimation taps sum to 1.0 within
    /// f32 rounding (unit DC gain).
    #[test]
    fn fir_taps_have_unit_dc_gain() {
        let sum: f32 = FIR_TAPS.iter().sum();
        assert!((sum - 1.0).abs() < 1e-6, "FIR taps sum to {sum}, want 1.0");
    }

    /// `output_db = -6` should halve magnitude. With a tiny signal
    /// in the (nearly) linear region, ratio of out-with vs out-
    /// without trim should be 10^(-6/20) ~= 0.501. Tolerance +/-0.5 dB.
    #[test]
    fn output_db_minus_six_halves_magnitude() {
        let measure = |output_db: f32| -> f32 {
            let mut sat = Saturator::new();
            sat.set_params(SaturatorParams {
                curve: Curve::Soft,
                drive_db: 0.0,
                output_db,
                oversample: false,
                mix: 1.0,
            });
            let mut l = 0.05_f32;
            let mut r = 0.05_f32;
            sat.process_frame(&mut l, &mut r);
            l
        };
        let a = measure(0.0);
        let b = measure(-6.0);
        let ratio_db = 20.0 * (b / a).abs().log10();
        assert!(
            (ratio_db - (-6.0)).abs() < 0.5,
            "output_db trim: ratio_db={ratio_db}"
        );
    }

    /// `mix = 0.5`: output = 0.5*dry + 0.5*wet. Easiest to verify
    /// with a small DC input and no oversampling (no FIR delay).
    #[test]
    fn mix_half_is_average_of_dry_and_wet() {
        let mut sat_wet = Saturator::new();
        sat_wet.set_params(SaturatorParams {
            curve: Curve::Soft,
            drive_db: 6.0,
            output_db: 0.0,
            oversample: false,
            mix: 1.0,
        });
        let mut sat_mix = Saturator::new();
        sat_mix.set_params(SaturatorParams {
            curve: Curve::Soft,
            drive_db: 6.0,
            output_db: 0.0,
            oversample: false,
            mix: 0.5,
        });
        let x = 0.4_f32;
        let mut lw = x;
        let mut rw = x;
        sat_wet.process_frame(&mut lw, &mut rw);
        let mut lm = x;
        let mut rm = x;
        sat_mix.process_frame(&mut lm, &mut rm);
        let want = 0.5 * x + 0.5 * lw;
        assert!(
            (lm - want).abs() < 1e-6,
            "mix=0.5 average failed: got {lm}, want {want}"
        );
    }

    #[test]
    fn oversampling_does_not_blow_up() {
        let mut sat = Saturator::new();
        sat.set_params(SaturatorParams {
            curve: Curve::Soft,
            drive_db: 24.0,
            oversample: true,
            mix: 1.0,
            ..SaturatorParams::default()
        });
        for i in 0..10_000 {
            let x = (i as f32 * 0.01).sin();
            let mut l = x;
            let mut r = x;
            sat.process_frame(&mut l, &mut r);
            assert!(l.is_finite() && r.is_finite());
        }
    }
}
