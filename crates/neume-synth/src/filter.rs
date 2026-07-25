//! Topology-preserving state-variable filter (Andrew Simper / Cytomic,
//! "Linear Trapezoidal Integrated State Variable Filter", 2013).
//!
//! One filter instance provides simultaneous low-pass, band-pass, and
//! high-pass taps from the same two state variables. Cutoff is
//! recomputed on every `set` call so the filter tracks per-sample
//! modulation cheaply (a pair of state-store writes plus a few muls).

use serde::{Deserialize, Serialize};

/// Filter response selector.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterMode {
    /// Two-pole low-pass.
    LowPass,
    /// Two-pole band-pass (constant skirt gain).
    BandPass,
    /// Two-pole high-pass.
    HighPass,
}

/// One stereo TPT-SVF (independent state per channel).
#[derive(Clone, Debug)]
pub struct Svf {
    sample_rate: f32,
    ic1eq_l: f32,
    ic2eq_l: f32,
    ic1eq_r: f32,
    ic2eq_r: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}

impl Svf {
    /// Construct a filter at `sample_rate`. Defaults to a fully open
    /// low-pass.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let mut s = Self {
            sample_rate: sample_rate.max(1.0),
            ic1eq_l: 0.0,
            ic2eq_l: 0.0,
            ic1eq_r: 0.0,
            ic2eq_r: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            k: 2.0,
        };
        s.set(20_000.0, 0.5);
        s
    }

    /// Clear filter memory. Use on note-on to avoid transient clicks
    /// when a stolen voice reuses the filter.
    pub fn reset(&mut self) {
        self.ic1eq_l = 0.0;
        self.ic2eq_l = 0.0;
        self.ic1eq_r = 0.0;
        self.ic2eq_r = 0.0;
    }

    /// Set cutoff (Hz) and resonance (`0.0` -> overdamped LP /
    /// Q ~ 0.5, `0.293` -> Butterworth Q ~ 1/sqrt(2), `1.0` ->
    /// self-oscillation). The damping factor `k = 2 - 1.98 *
    /// resonance` is the Andrew Simper TPT-SVF parameterisation;
    /// `Q = 1 / k`, so:
    ///
    /// - resonance = 0.000 -> k = 2.000 -> Q = 0.500 (-6 dB @ fc)
    /// - resonance = 0.293 -> k = 1.420 -> Q ~ 0.704 (-3 dB @ fc)
    /// - resonance = 0.500 -> k = 1.010 -> Q ~ 0.990 (~0 dB @ fc)
    /// - resonance = 1.000 -> k = 0.020 -> Q ~ 50 (near self-osc)
    ///
    /// Presets that want textbook Butterworth at fc should set
    /// `resonance ~= 0.293`. Heavy damping (the default at
    /// `resonance = 0`) is preserved as compatibility behaviour.
    pub fn set(&mut self, cutoff_hz: f32, resonance: f32) {
        let nyq = 0.5 * self.sample_rate;
        let f = cutoff_hz.clamp(20.0, nyq - 100.0);
        let g = (std::f32::consts::PI * f / self.sample_rate).tan();
        let k = 2.0 - 1.98 * resonance.clamp(0.0, 1.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
        self.k = k;
    }

    /// Process one mono sample.
    pub fn process_mono(&mut self, x: f32, mode: FilterMode) -> f32 {
        let (lp, bp, hp, ic1, ic2) = step(
            x,
            self.ic1eq_l,
            self.ic2eq_l,
            self.a1,
            self.a2,
            self.a3,
            self.k,
        );
        self.ic1eq_l = ic1;
        self.ic2eq_l = ic2;
        match mode {
            FilterMode::LowPass => lp,
            FilterMode::BandPass => bp,
            FilterMode::HighPass => hp,
        }
    }

    /// Process one stereo frame.
    pub fn process_stereo(&mut self, l: f32, r: f32, mode: FilterMode) -> (f32, f32) {
        let (lp_l, bp_l, hp_l, i1l, i2l) = step(
            l,
            self.ic1eq_l,
            self.ic2eq_l,
            self.a1,
            self.a2,
            self.a3,
            self.k,
        );
        let (lp_r, bp_r, hp_r, i1r, i2r) = step(
            r,
            self.ic1eq_r,
            self.ic2eq_r,
            self.a1,
            self.a2,
            self.a3,
            self.k,
        );
        self.ic1eq_l = i1l;
        self.ic2eq_l = i2l;
        self.ic1eq_r = i1r;
        self.ic2eq_r = i2r;
        match mode {
            FilterMode::LowPass => (lp_l, lp_r),
            FilterMode::BandPass => (bp_l, bp_r),
            FilterMode::HighPass => (hp_l, hp_r),
        }
    }
}

#[inline]
fn step(
    x: f32,
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
) -> (f32, f32, f32, f32, f32) {
    let v3 = x - ic2;
    let v1 = a1 * ic1 + a2 * v3;
    let v2 = ic2 + a2 * ic1 + a3 * v3;
    let bp = v1;
    let lp = v2;
    let hp = x - k * v1 - v2;
    let new_ic1 = 2.0 * v1 - ic1;
    let new_ic2 = 2.0 * v2 - ic2;
    (lp, bp, hp, new_ic1, new_ic2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_pass_attenuates_high_freq() {
        let mut s = Svf::new(48_000.0);
        s.set(200.0, 0.0);
        let mut sum_sq = 0.0;
        for i in 0..4_800 {
            let x = ((i as f32) * std::f32::consts::TAU * 8_000.0 / 48_000.0).sin();
            let y = s.process_mono(x, FilterMode::LowPass);
            sum_sq += y * y;
        }
        let rms = (sum_sq / 4_800.0).sqrt();
        assert!(rms < 0.1, "RMS {rms} not attenuated");
    }

    #[test]
    fn high_pass_attenuates_low_freq() {
        let mut s = Svf::new(48_000.0);
        s.set(2_000.0, 0.0);
        let mut sum_sq = 0.0;
        for i in 0..4_800 {
            let x = ((i as f32) * std::f32::consts::TAU * 100.0 / 48_000.0).sin();
            let y = s.process_mono(x, FilterMode::HighPass);
            sum_sq += y * y;
        }
        let rms = (sum_sq / 4_800.0).sqrt();
        assert!(rms < 0.1, "RMS {rms} not attenuated");
    }

    #[test]
    fn passes_signal_in_band() {
        let mut s = Svf::new(48_000.0);
        s.set(1_000.0, 0.0);
        let mut sum_sq = 0.0;
        for i in 0..4_800 {
            let x = ((i as f32) * std::f32::consts::TAU * 200.0 / 48_000.0).sin();
            let y = s.process_mono(x, FilterMode::LowPass);
            sum_sq += y * y;
        }
        let rms = (sum_sq / 4_800.0).sqrt();
        assert!(rms > 0.4, "RMS {rms} should pass unchanged");
    }

    /// RMS of a sine of unit amplitude is 1/sqrt(2). We compute the
    /// gain by dividing the post-filter RMS by that reference. The
    /// first ~10% of samples are skipped so the IIR has settled.
    fn measure_gain(s: &mut Svf, freq: f32, mode: FilterMode) -> f32 {
        let total = 9_600_usize;
        let warmup = 960_usize;
        let mut sum_sq = 0.0;
        for i in 0..total {
            let x = ((i as f32) * std::f32::consts::TAU * freq / 48_000.0).sin();
            let y = s.process_mono(x, mode);
            if i >= warmup {
                sum_sq += y * y;
            }
        }
        let n = (total - warmup) as f32;
        let rms = (sum_sq / n).sqrt();
        rms * std::f32::consts::SQRT_2
    }

    /// At a cutoff near the Nyquist, the LPF should pass mid-band
    /// signals essentially unchanged (within 1 dB).
    #[test]
    fn lowpass_high_cutoff_is_passthrough() {
        let mut s = Svf::new(48_000.0);
        s.set(20_000.0, 0.0);
        let gain = measure_gain(&mut s, 1_000.0, FilterMode::LowPass);
        let gain_db = 20.0 * gain.log10();
        assert!(
            gain_db.abs() < 1.0,
            "passthrough gain should be ~0 dB, got {gain_db} dB"
        );
    }

    /// At cutoff = 200 Hz, a 1 kHz signal is roughly 2.3 octaves above
    /// cutoff. A 12 dB/oct LPF gives about -28 dB asymptotically; we
    /// allow a generous range so the test catches gross drift but
    /// tolerates the transition-band shape near cutoff.
    #[test]
    fn lowpass_low_cutoff_attenuates_high_freq() {
        let mut s = Svf::new(48_000.0);
        s.set(200.0, 0.0);
        let gain = measure_gain(&mut s, 1_000.0, FilterMode::LowPass);
        let gain_db = 20.0 * gain.log10();
        assert!(
            gain_db < -10.0 && gain_db > -40.0,
            "expected strong LPF attenuation, got {gain_db} dB"
        );
    }

    /// A 2nd-order LPF at its cutoff frequency drops by ~3 dB (Q=0.707).
    /// The TPT-SVF here uses k = 2 - 1.98*res so res=0 gives k≈2, i.e.
    /// Q ≈ 0.5, which is more like -6 dB at the cutoff. We pick a
    /// resonance that yields the Butterworth-like Q ≈ 0.707 (k ≈ √2),
    /// i.e. resonance = (2 - √2)/1.98 ≈ 0.2962. Tolerance widened to
    /// ±1.5 dB because the SVF parameterisation is non-textbook.
    #[test]
    fn lowpass_minus_three_db_at_cutoff() {
        let mut s = Svf::new(48_000.0);
        let res = (2.0 - 2.0_f32.sqrt()) / 1.98;
        s.set(1_000.0, res);
        let gain = measure_gain(&mut s, 1_000.0, FilterMode::LowPass);
        let gain_db = 20.0 * gain.log10();
        assert!(
            (gain_db - (-3.0)).abs() < 1.5,
            "expected ~-3 dB at cutoff, got {gain_db} dB"
        );
    }

    /// High resonance pushes the gain at the cutoff well above unity.
    #[test]
    fn resonance_peak_at_cutoff() {
        let mut s = Svf::new(48_000.0);
        s.set(1_000.0, 0.95);
        let gain = measure_gain(&mut s, 1_000.0, FilterMode::LowPass);
        let gain_db = 20.0 * gain.log10();
        assert!(
            gain_db > 6.0,
            "resonant peak should exceed unity, got {gain_db} dB"
        );
    }

    /// Highpass at 1 kHz attenuates a 100 Hz sine sharply.
    #[test]
    fn highpass_attenuates_below_cutoff() {
        let mut s = Svf::new(48_000.0);
        s.set(1_000.0, 0.0);
        let gain = measure_gain(&mut s, 100.0, FilterMode::HighPass);
        let gain_db = 20.0 * gain.log10();
        assert!(
            gain_db < -15.0,
            "HPF should strongly attenuate 100 Hz @ 1 kHz cutoff, got {gain_db} dB"
        );
    }

    /// Exact magnitude of the TPT-SVF high-pass tap at frequency
    /// `freq` for cutoff `fc` and damping `k`. The trapezoidal
    /// integrator maps the analog prototype `H(s) = s^2 / (s^2 + k s +
    /// 1)` onto the digital frequency axis via the prewarp ratio
    /// `r = tan(pi f / fs) / tan(pi fc / fs)`; substituting `s = j r`
    /// gives `|H| = r^2 / sqrt((1 - r^2)^2 + (k r)^2)`.
    fn analytic_highpass_gain(fs: f32, fc: f32, freq: f32, k: f32) -> f32 {
        let g = (std::f32::consts::PI * fc / fs).tan();
        let w = (std::f32::consts::PI * freq / fs).tan();
        let r = w / g;
        let r2 = r * r;
        r2 / ((1.0 - r2).powi(2) + (k * r).powi(2)).sqrt()
    }

    /// High-cutoff high-pass regression (guards RT-07). At cutoff 18
    /// kHz with resonance 0 the damping is `k = 2`, so the high-pass
    /// tap must be `hp = x - 2 bp - lp`. The earlier code reconstructed
    /// the coefficient as `2 - g` where `g = tan(pi fc / fs) ~= 2.41`
    /// at this cutoff, yielding `hp = x + 0.41 bp - lp` and a badly
    /// wrong response. We compare the measured gain of a low sine (deep
    /// stopband) and a high sine (passband above cutoff) against the
    /// exact TPT-SVF magnitude; the buggy coefficient misses both.
    #[test]
    fn highpass_high_cutoff_matches_analytic() {
        let fs = 48_000.0;
        let fc = 18_000.0;
        let k = 2.0; // resonance 0 -> k = 2 - 1.98 * 0

        let mut low = Svf::new(fs);
        low.set(fc, 0.0);
        let g_low = measure_gain(&mut low, 200.0, FilterMode::HighPass);
        let ref_low = analytic_highpass_gain(fs, fc, 200.0, k);
        assert!(
            g_low < 0.05,
            "200 Hz should be deep in the HPF stopband, got {g_low}"
        );
        let low_db = 20.0 * g_low.log10();
        let ref_low_db = 20.0 * ref_low.log10();
        assert!(
            (low_db - ref_low_db).abs() < 3.0,
            "stopband gain {low_db} dB should match analytic {ref_low_db} dB"
        );

        let mut high = Svf::new(fs);
        high.set(fc, 0.0);
        let g_high = measure_gain(&mut high, 22_000.0, FilterMode::HighPass);
        let ref_high = analytic_highpass_gain(fs, fc, 22_000.0, k);
        let high_db = 20.0 * g_high.log10();
        let ref_high_db = 20.0 * ref_high.log10();
        assert!(
            (high_db - ref_high_db).abs() < 1.5,
            "passband gain {high_db} dB should match analytic {ref_high_db} dB (near unity)"
        );
        assert!(
            g_high > 0.7,
            "22 kHz is above the 18 kHz cutoff and should pass near unity, got {g_high}"
        );
    }

    /// Bandpass: gain at the centre exceeds gain in the stopbands.
    #[test]
    fn bandpass_peaks_near_center() {
        let mut center = Svf::new(48_000.0);
        center.set(1_000.0, 0.0);
        let g_center = measure_gain(&mut center, 1_000.0, FilterMode::BandPass);

        let mut low = Svf::new(48_000.0);
        low.set(1_000.0, 0.0);
        let g_low = measure_gain(&mut low, 100.0, FilterMode::BandPass);

        let mut high = Svf::new(48_000.0);
        high.set(1_000.0, 0.0);
        let g_high = measure_gain(&mut high, 10_000.0, FilterMode::BandPass);

        assert!(
            g_center > g_low * 2.0 && g_center > g_high * 2.0,
            "BPF peak={g_center}, low={g_low}, high={g_high}"
        );
    }
}
