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

    /// Set cutoff (Hz) and resonance (`0.0` ≈ Q=0.5, `1.0` ≈ self-osc).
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
    }

    /// Process one mono sample.
    pub fn process_mono(&mut self, x: f32, mode: FilterMode) -> f32 {
        let (lp, bp, hp, ic1, ic2) = step(x, self.ic1eq_l, self.ic2eq_l, self.a1, self.a2, self.a3);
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
        let (lp_l, bp_l, hp_l, i1l, i2l) =
            step(l, self.ic1eq_l, self.ic2eq_l, self.a1, self.a2, self.a3);
        let (lp_r, bp_r, hp_r, i1r, i2r) =
            step(r, self.ic1eq_r, self.ic2eq_r, self.a1, self.a2, self.a3);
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
fn step(x: f32, ic1: f32, ic2: f32, a1: f32, a2: f32, a3: f32) -> (f32, f32, f32, f32, f32) {
    let v3 = x - ic2;
    let v1 = a1 * ic1 + a2 * v3;
    let v2 = ic2 + a2 * ic1 + a3 * v3;
    let bp = v1;
    let lp = v2;
    let hp = x - (2.0 - (a3 / a2).max(0.0)) * v1 - v2;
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
}
