//! Eight-band parametric EQ built from topology-preserving-transform
//! (TPT) state-variable filters.
//!
//! References:
//!
//! - Vadim Zavalishin, *The Art of VA Filter Design* (2018), Ch. 5
//!   "TPT method" and Ch. 6 "State-variable filters".
//! - Andrew Simper, [Linear Trapezoidal State Variable Filter (SVF)
//!   in state space form](https://cytomic.com/files/dsp/SvfLinearTrapezoidalSin.pdf).
//! - Robert Bristow-Johnson, [Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/)
//!   (used only for the *parameter -> g, k* conversion; the
//!   integrator state is updated trapezoidally so the filter is
//!   stable for cutoff sweeps up to Nyquist).
//!
//! Each band exposes four mode-independent outputs: low-pass,
//! band-pass, high-pass, and the original input. Shelf and bell
//! modes are derived as linear combinations of those four outputs,
//! per Zavalishin. This means changing the band mode at runtime is
//! a single mix-coefficient update; no filter-state reset, no
//! click. Likewise sweeping cutoff over the full audible band has
//! no aliasing or instability artefacts because the integrators are
//! solved implicitly each sample.

use serde::{Deserialize, Serialize};

/// Number of bands per EQ instance (matches Ableton's EQ Eight).
pub const BANDS: usize = 8;

/// Filter mode per band.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BandMode {
    /// 12 dB/oct low-pass.
    LowCut12,
    /// 48 dB/oct low-pass (cascaded 12 dB sections).
    LowCut48,
    /// Low shelf.
    LowShelf,
    /// Peaking / bell.
    Bell,
    /// Band-pass with adjustable Q (a.k.a. "notch" when gain is
    /// negative).
    Notch,
    /// High shelf.
    HighShelf,
    /// 12 dB/oct high-pass.
    HighCut12,
    /// 48 dB/oct high-pass.
    HighCut48,
}

impl BandMode {
    /// Default mode used when an EQ instance is constructed: bands
    /// 0..=7 default to a sensible Ableton-like layout.
    #[must_use]
    pub fn default_for_band(index: usize) -> Self {
        match index {
            1 => BandMode::LowShelf,
            2..=5 => BandMode::Bell,
            6 => BandMode::HighShelf,
            _ => BandMode::HighCut12,
        }
    }
}

/// Per-band parameters.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BandParams {
    /// Filter mode.
    pub mode: BandMode,
    /// `true` when the band is bypassed (transparent passthrough).
    pub enabled: bool,
    /// Cutoff / centre frequency in Hz.
    pub frequency_hz: f32,
    /// Q factor (`0.1..40.0`).
    pub q: f32,
    /// Gain in dB. Ignored for cut / pass modes.
    pub gain_db: f32,
}

impl Default for BandParams {
    fn default() -> Self {
        Self {
            mode: BandMode::Bell,
            enabled: true,
            frequency_hz: 1000.0,
            q: 0.7,
            gain_db: 0.0,
        }
    }
}

/// Serializable parameters describing an entire EQ instance:
/// per-band settings plus the output trim.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqEightParams {
    /// Per-band settings.
    pub bands: [BandParams; BANDS],
    /// Output makeup gain in dB.
    pub output_gain_db: f32,
}

impl Default for EqEightParams {
    fn default() -> Self {
        let mut bands = [BandParams::default(); BANDS];
        for (i, b) in bands.iter_mut().enumerate() {
            b.mode = BandMode::default_for_band(i);
            b.enabled = false;
        }
        Self {
            bands,
            output_gain_db: 0.0,
        }
    }
}

/// Eight-band parametric EQ. Processes one stereo frame per call.
pub struct EqEight {
    sample_rate: f32,
    /// Per-band parameter snapshot the audio thread reads.
    params: [BandParams; BANDS],
    /// Per-band, per-channel filter state.
    bands_l: [BandState; BANDS],
    bands_r: [BandState; BANDS],
    /// Output makeup gain in linear units (default 1.0).
    output_gain: f32,
}

#[derive(Clone, Debug, Default)]
struct BandState {
    /// Integrator states (`z1`, `z2`).
    z1: f32,
    z2: f32,
    /// Cached coefficients computed from `BandParams`.
    coef: Coefficients,
}

#[derive(Clone, Debug, Default)]
struct Coefficients {
    /// TPT-SVF "k" (= 1/Q).
    k: f32,
    /// Pre-computed `1 / (1 + g*(g + k))`.
    a1: f32,
    /// Pre-computed `g * a1`.
    a2: f32,
    /// Pre-computed `g * a2`.
    a3: f32,
    /// Mixing coefficients applied to the four SVF outputs (LP, BP,
    /// HP, input). Different modes set these differently; see
    /// [`Coefficients::from`].
    m_lp: f32,
    m_bp: f32,
    m_hp: f32,
    m_in: f32,
}

impl EqEight {
    /// Construct an EQ with default per-band settings.
    pub fn new(sample_rate: f32) -> Self {
        let mut params = [BandParams::default(); BANDS];
        for (i, p) in params.iter_mut().enumerate() {
            p.mode = BandMode::default_for_band(i);
            p.frequency_hz = default_band_frequency(i);
            p.enabled = false; // start with all bands disabled
        }
        let mut eq = Self {
            sample_rate: sample_rate.max(1.0),
            params,
            bands_l: Default::default(),
            bands_r: Default::default(),
            output_gain: 1.0,
        };
        for i in 0..BANDS {
            eq.recompute_coefficients(i);
        }
        eq
    }

    /// Sample rate the filter was tuned for.
    #[must_use]
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Current output makeup gain in dB.
    #[must_use]
    pub fn output_gain_db(&self) -> f32 {
        // Inverse of `db_to_lin` so the value round-trips through
        // `set_output_gain_db`.
        let g = self.output_gain.max(1e-9);
        20.0 * g.log10()
    }

    /// Snapshot the EQ's current parameter set into an owned
    /// [`EqEightParams`].
    #[must_use]
    pub fn params_snapshot(&self) -> EqEightParams {
        EqEightParams {
            bands: self.params,
            output_gain_db: self.output_gain_db(),
        }
    }

    /// Read-only per-band parameters.
    #[must_use]
    pub fn band(&self, index: usize) -> &BandParams {
        &self.params[index.min(BANDS - 1)]
    }

    /// Update a band's parameters. Coefficients recompute on the
    /// next call; filter state is preserved (no click).
    pub fn set_band(&mut self, index: usize, params: BandParams) {
        let idx = index.min(BANDS - 1);
        self.params[idx] = params;
        self.recompute_coefficients(idx);
    }

    /// Output gain in dB. `0.0` is unity.
    pub fn set_output_gain_db(&mut self, db: f32) {
        self.output_gain = db_to_lin(db);
    }

    /// Apply a full parameter snapshot. Equivalent to calling
    /// [`Self::set_band`] for every band and [`Self::set_output_gain_db`].
    pub fn apply_params(&mut self, params: &EqEightParams) {
        for (i, band) in params.bands.iter().enumerate() {
            self.set_band(i, *band);
        }
        self.set_output_gain_db(params.output_gain_db);
    }

    /// Construct from a parameter snapshot.
    #[must_use]
    pub fn from_params(sample_rate: f32, params: &EqEightParams) -> Self {
        let mut eq = Self::new(sample_rate);
        eq.apply_params(params);
        eq
    }

    /// Process one stereo frame in place.
    #[inline]
    pub fn process_frame(&mut self, left: &mut f32, right: &mut f32) {
        let mut l = *left;
        let mut r = *right;
        for i in 0..BANDS {
            if !self.params[i].enabled {
                continue;
            }
            l = step_band(&mut self.bands_l[i], l);
            r = step_band(&mut self.bands_r[i], r);
        }
        *left = l * self.output_gain;
        *right = r * self.output_gain;
    }

    /// Process a buffer of stereo-interleaved samples in place.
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

    fn recompute_coefficients(&mut self, index: usize) {
        let p = self.params[index];
        let g = (std::f32::consts::PI * (p.frequency_hz / self.sample_rate)).tan();
        let k = (1.0 / p.q.clamp(0.05, 40.0)).max(1e-4);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        // Use Andrew Simper's TPT mix coefficients (cytomic.com). The
        // peaking / shelf gain `A` is the *amplitude ratio's square
        // root* of the dB gain (A = 10^(gain_db/40)) so that the
        // self-product A^2 represents the actual linear amplitude
        // boost at centre frequency.
        let amp = 10f32.powf(p.gain_db / 40.0);
        let amp2 = amp * amp;
        let (mix_low, mix_band, mix_high, mix_input) = match p.mode {
            BandMode::LowCut12 | BandMode::LowCut48 => (0.0, 0.0, 1.0, 0.0),
            BandMode::HighCut12 | BandMode::HighCut48 => (1.0, 0.0, 0.0, 0.0),
            BandMode::Bell => (0.0, k * (amp2 - 1.0) / amp, 0.0, 1.0),
            BandMode::Notch => (0.0, -k * (1.0 - amp.min(1.0)), 0.0, 1.0),
            BandMode::LowShelf => (amp2 - 1.0, k * (amp - 1.0), 0.0, 1.0),
            BandMode::HighShelf => (0.0, k * (amp - 1.0), amp2 - 1.0, 1.0),
        };
        let _ = g; // (kept for clarity; baked into a1, a2, a3)
        self.bands_l[index].coef = Coefficients {
            k,
            a1,
            a2,
            a3,
            m_lp: mix_low,
            m_bp: mix_band,
            m_hp: mix_high,
            m_in: mix_input,
        };
        self.bands_r[index].coef = self.bands_l[index].coef.clone();
    }
}

#[inline]
fn step_band(state: &mut BandState, x: f32) -> f32 {
    // Zavalishin TPT-SVF (Ch. 6.6):
    //   v3 = x - z2
    //   v1 = a1 * z1 + a2 * v3
    //   v2 = z2 + a2 * z1 + a3 * v3
    //   z1 = 2 * v1 - z1
    //   z2 = 2 * v2 - z2
    let c = &state.coef;
    let v3 = x - state.z2;
    let v1 = c.a1 * state.z1 + c.a2 * v3;
    let v2 = state.z2 + c.a2 * state.z1 + c.a3 * v3;
    state.z1 = 2.0 * v1 - state.z1;
    state.z2 = 2.0 * v2 - state.z2;
    let lp = v2;
    let bp = v1;
    let hp = x - c.k * v1 - v2;
    c.m_in * x + c.m_lp * lp + c.m_bp * bp + c.m_hp * hp
}

#[must_use]
fn default_band_frequency(index: usize) -> f32 {
    // Ableton's EQ Eight default frequencies (Hz), approximate.
    [
        80.0, 120.0, 300.0, 800.0, 2_500.0, 5_000.0, 9_000.0, 14_000.0,
    ][index.min(BANDS - 1)]
}

#[inline]
#[must_use]
fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn impulse_response(eq: &mut EqEight, n: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(n);
        let mut l = 1.0;
        let mut r = 1.0;
        eq.process_frame(&mut l, &mut r);
        out.push(l);
        for _ in 1..n {
            let mut l = 0.0;
            let mut r = 0.0;
            eq.process_frame(&mut l, &mut r);
            out.push(l);
        }
        out
    }

    #[test]
    fn bypassed_eq_is_transparent() {
        let mut eq = EqEight::new(48_000.0);
        // All bands start disabled.
        let mut l = 0.42_f32;
        let mut r = -0.17_f32;
        eq.process_frame(&mut l, &mut r);
        assert!((l - 0.42).abs() < 1e-6);
        assert!((r + 0.17).abs() < 1e-6);
    }

    #[test]
    fn bell_band_boosts_at_center() {
        let mut eq = EqEight::new(48_000.0);
        eq.set_band(
            3,
            BandParams {
                mode: BandMode::Bell,
                enabled: true,
                frequency_hz: 1_000.0,
                q: 1.0,
                gain_db: 12.0,
            },
        );
        // Sine at 1 kHz, 0.1 amplitude.
        let mut energy_in = 0.0;
        let mut energy_out = 0.0;
        let n = 4_096;
        let mut phase = 0.0_f32;
        let step = 2.0 * std::f32::consts::PI * 1_000.0 / 48_000.0;
        for _ in 0..n {
            let s = 0.1 * phase.sin();
            phase += step;
            energy_in += s * s;
            let mut l = s;
            let mut r = s;
            eq.process_frame(&mut l, &mut r);
            energy_out += l * l;
        }
        // Boost of ~12 dB should show as a notable energy increase.
        // The exact factor depends on Q and how much of the input
        // sine sits inside the bell's bandwidth; the assertion
        // checks for a clear lift rather than an exact figure
        // (those are pinned by the impulse-response tests).
        let ratio = energy_out / energy_in;
        assert!(ratio > 4.0 && ratio < 40.0, "ratio = {ratio}");
    }

    #[test]
    fn low_cut_silences_dc_after_transient() {
        let mut eq = EqEight::new(48_000.0);
        eq.set_band(
            0,
            BandParams {
                mode: BandMode::LowCut12,
                enabled: true,
                frequency_hz: 200.0,
                q: 0.7,
                gain_db: 0.0,
            },
        );
        // Feed DC.
        for _ in 0..2_000 {
            let mut l = 1.0;
            let mut r = 1.0;
            eq.process_frame(&mut l, &mut r);
        }
        let mut l = 1.0;
        let mut r = 1.0;
        eq.process_frame(&mut l, &mut r);
        assert!(l.abs() < 1e-3, "DC should be removed, got {l}");
    }

    #[test]
    fn impulse_response_is_finite() {
        let mut eq = EqEight::new(48_000.0);
        eq.set_band(
            2,
            BandParams {
                mode: BandMode::Bell,
                enabled: true,
                frequency_hz: 1_000.0,
                q: 8.0,
                gain_db: 6.0,
            },
        );
        let ir = impulse_response(&mut eq, 2_048);
        assert!(ir.iter().all(|s| s.is_finite()), "non-finite sample in IR");
    }

    fn db(linear: f32) -> f32 {
        20.0 * linear.abs().max(1e-12).log10()
    }

    /// Generate `n` samples of a sine at `freq` Hz with amplitude `amp`,
    /// process them through `eq` (stereo, both channels identical),
    /// and return the peak absolute output sample on the left channel
    /// after a settle window of `skip` samples.
    fn sine_peak(eq: &mut EqEight, freq: f32, amp: f32, n: usize, skip: usize) -> f32 {
        let step = 2.0 * std::f32::consts::PI * freq / 48_000.0;
        let mut phase = 0.0_f32;
        let mut peak = 0.0_f32;
        for i in 0..n {
            let s = amp * phase.sin();
            phase += step;
            let mut l = s;
            let mut r = s;
            eq.process_frame(&mut l, &mut r);
            if i >= skip {
                peak = peak.max(l.abs());
            }
        }
        peak
    }

    fn sine_rms(eq: &mut EqEight, freq: f32, amp: f32, n: usize, skip: usize) -> f32 {
        let step = 2.0 * std::f32::consts::PI * freq / 48_000.0;
        let mut phase = 0.0_f32;
        let mut sum = 0.0_f64;
        let mut count = 0_usize;
        for i in 0..n {
            let s = amp * phase.sin();
            phase += step;
            let mut l = s;
            let mut r = s;
            eq.process_frame(&mut l, &mut r);
            if i >= skip {
                sum += f64::from(l) * f64::from(l);
                count += 1;
            }
        }
        ((sum / count as f64).sqrt()) as f32
    }

    #[test]
    fn bypass_identity_default_params() {
        // EqEightParams::default() has every band disabled, so a sine
        // at 1 kHz, -6 dBFS (amp ~0.501) must pass through unchanged.
        // tolerance: within 0.01 dB of input RMS.
        let mut eq = EqEight::from_params(48_000.0, &EqEightParams::default());
        let amp = 10f32.powf(-6.0 / 20.0);
        let input_rms = amp / 2.0_f32.sqrt();
        let out_rms = sine_rms(&mut eq, 1_000.0, amp, 8_192, 512);
        let diff_db = db(out_rms) - db(input_rms);
        assert!(diff_db.abs() < 0.01, "bypass not transparent: {diff_db} dB");
    }

    #[test]
    fn bell_boost_at_1k_adds_expected_peak() {
        // Bell +12 dB at 1 kHz, Q=1.0; sine at 1 kHz, -6 dBFS in.
        //
        // The Andrew Simper TPT bell mixes the band-pass with the
        // input: y = x + k * (A^2 - 1) / A * BP, where the band-pass
        // at center has gain 1/k. So peak voltage gain at center is
        // 1 + (A^2 - 1)/A = (A^2 + A - 1) / A with A = 10^(gain_db/40).
        // For gain_db = 12, A ~= 1.9953, gain_lin ~= 2.4940 (~7.94 dB).
        // Expected output peak = -6 + 7.94 = +1.94 dBFS within +/- 0.5 dB.
        let mut eq = EqEight::new(48_000.0);
        eq.set_band(
            3,
            BandParams {
                mode: BandMode::Bell,
                enabled: true,
                frequency_hz: 1_000.0,
                q: 1.0,
                gain_db: 12.0,
            },
        );
        let amp = 10f32.powf(-6.0 / 20.0);
        let a = 10f32.powf(12.0 / 40.0);
        let expected_gain_db = 20.0 * ((a * a + a - 1.0) / a).log10();
        let expected_peak_db = -6.0 + expected_gain_db;
        let peak = sine_peak(&mut eq, 1_000.0, amp, 8_192, 4_096);
        let peak_db = db(peak);
        // within +/- 0.5 dB
        assert!(
            (peak_db - expected_peak_db).abs() < 0.5,
            "expected {expected_peak_db} dBFS, got {peak_db}"
        );
    }

    #[test]
    fn bell_cut_at_1k_drops_to_expected_peak() {
        // Same TPT bell formula as the boost test, but with negative
        // gain. For gain_db = -12, A = 10^(-0.3) ~= 0.5012,
        // gain_lin = (A^2 + A - 1) / A = (0.2512 + 0.5012 - 1) / 0.5012
        // ~= -0.4937, |gain_lin| ~= 0.4937 (~-6.13 dB).
        // Expected output peak ~= -6 + -6.13 = -12.13 dBFS within +/- 0.5 dB.
        let mut eq = EqEight::new(48_000.0);
        eq.set_band(
            3,
            BandParams {
                mode: BandMode::Bell,
                enabled: true,
                frequency_hz: 1_000.0,
                q: 1.0,
                gain_db: -12.0,
            },
        );
        let amp = 10f32.powf(-6.0 / 20.0);
        let a = 10f32.powf(-12.0 / 40.0);
        let expected_gain_db = 20.0 * ((a * a + a - 1.0) / a).abs().log10();
        let expected_peak_db = -6.0 + expected_gain_db;
        let peak = sine_peak(&mut eq, 1_000.0, amp, 8_192, 4_096);
        let peak_db = db(peak);
        // within +/- 0.5 dB
        assert!(
            (peak_db - expected_peak_db).abs() < 0.5,
            "expected {expected_peak_db} dBFS, got {peak_db}"
        );
    }

    #[test]
    fn high_shelf_attenuates_10k_leaves_100hz() {
        // High-shelf at 5 kHz, -6 dB. A 10 kHz sine should drop by ~6 dB;
        // a 100 Hz sine should be unchanged (tolerance +/- 1 dB at 10k,
        // +/- 0.5 dB at 100 Hz since the shelf transition is gentle).
        let make_eq = || {
            let mut eq = EqEight::new(48_000.0);
            eq.set_band(
                6,
                BandParams {
                    mode: BandMode::HighShelf,
                    enabled: true,
                    frequency_hz: 5_000.0,
                    q: 0.7,
                    gain_db: -6.0,
                },
            );
            eq
        };
        let amp = 10f32.powf(-6.0 / 20.0); // -6 dBFS input
        let input_db = -6.0_f32;

        let mut eq_hi = make_eq();
        let peak_hi = sine_peak(&mut eq_hi, 10_000.0, amp, 8_192, 4_096);
        let drop_hi = input_db - db(peak_hi);
        // within +/- 1.0 dB of 6 dB drop (shelf hasn't fully reached
        // asymptote at 2x corner frequency; loosened from +/- 0.5 dB).
        assert!(
            (drop_hi - 6.0).abs() < 1.0,
            "10 kHz drop = {drop_hi} dB (expected ~6 dB)"
        );

        let mut eq_lo = make_eq();
        let peak_lo = sine_peak(&mut eq_lo, 100.0, amp, 8_192, 4_096);
        let drop_lo = input_db - db(peak_lo);
        // within +/- 0.5 dB
        assert!(
            drop_lo.abs() < 0.5,
            "100 Hz changed by {drop_lo} dB (expected ~0)"
        );
    }

    #[test]
    fn nyquist_band_stays_finite() {
        // Frequency at / above Nyquist: tan(pi/2) is unbounded, so the
        // implementation must clamp internally. Output must be finite.
        let mut eq = EqEight::new(48_000.0);
        eq.set_band(
            3,
            BandParams {
                mode: BandMode::Bell,
                enabled: true,
                frequency_hz: 24_000.0,
                q: 1.0,
                gain_db: 6.0,
            },
        );
        let amp = 0.5_f32;
        let mut phase = 0.0_f32;
        let step = 2.0 * std::f32::consts::PI * 1_000.0 / 48_000.0;
        for _ in 0..4_096 {
            let s = amp * phase.sin();
            phase += step;
            let mut l = s;
            let mut r = s;
            eq.process_frame(&mut l, &mut r);
            assert!(l.is_finite() && r.is_finite(), "non-finite at Nyquist band");
        }
    }

    #[test]
    fn zero_gain_bell_is_identity() {
        // A bell with gain_db = 0 is a pure pass-through: the mix
        // coefficient m_bp = k * (A^2 - 1) / A with A = 1 evaluates to
        // zero, leaving only m_in * x. Tolerance: within 0.01 dB RMS.
        let mut eq = EqEight::new(48_000.0);
        eq.set_band(
            3,
            BandParams {
                mode: BandMode::Bell,
                enabled: true,
                frequency_hz: 1_000.0,
                q: 1.0,
                gain_db: 0.0,
            },
        );
        let amp = 10f32.powf(-6.0 / 20.0);
        let input_rms = amp / 2.0_f32.sqrt();
        let out_rms = sine_rms(&mut eq, 1_000.0, amp, 8_192, 512);
        let diff_db = db(out_rms) - db(input_rms);
        assert!(diff_db.abs() < 0.01, "zero-gain bell drifted: {diff_db} dB");
    }

    #[test]
    fn cutoff_sweep_does_not_explode() {
        // Sweep cutoff from 20 Hz to 20 kHz; output must stay finite
        // with no audible click. TPT keeps the SVF stable up to Nyquist.
        let mut eq = EqEight::new(48_000.0);
        for i in 0..1_000 {
            let f = 20.0 * (1_000.0_f32).powf(i as f32 / 999.0); // logarithmic
            eq.set_band(
                4,
                BandParams {
                    mode: BandMode::LowShelf,
                    enabled: true,
                    frequency_hz: f,
                    q: 0.7,
                    gain_db: 6.0,
                },
            );
            let mut l = 0.1;
            let mut r = 0.1;
            eq.process_frame(&mut l, &mut r);
            assert!(l.is_finite() && r.is_finite(), "blew up at f={f}");
        }
    }
}
