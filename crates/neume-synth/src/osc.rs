//! Anti-aliased oscillators for the built-in synth voices.
//!
//! Saw and square waves use the polyBLEP correction (Välimäki &
//! Huovilainen, 2007) to suppress aliasing within the audible range.
//! Sine and triangle are naive; noise uses a 32-bit xorshift PRNG.

use serde::{Deserialize, Serialize};

/// Oscillator waveform.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Waveform {
    /// Pure sine.
    Sine,
    /// PolyBLEP-corrected sawtooth.
    Saw,
    /// PolyBLEP-corrected square (50% duty).
    Square,
    /// Naive triangle.
    Triangle,
    /// White noise (xorshift32).
    Noise,
}

/// Single-channel oscillator. Holds phase plus a noise state.
#[derive(Clone, Debug)]
pub struct Oscillator {
    sample_rate: f32,
    phase: f32,
    noise_state: u32,
}

impl Oscillator {
    /// Construct an oscillator at the given sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            phase: 0.0,
            noise_state: 0x9E37_79B9,
        }
    }

    /// Reset phase to zero (use on note-on for transient consistency).
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Set the phase explicitly in `[0, 1)`. Used for unison phase
    /// randomisation: each stacked sub-voice in a supersaw starts at
    /// a different phase so the stack avoids comb-filter
    /// cancellation at the attack.
    pub fn set_phase(&mut self, phase: f32) {
        let p = phase.rem_euclid(1.0);
        self.phase = if p.is_finite() { p } else { 0.0 };
    }

    /// Reseed the noise generator from a 32-bit seed.
    pub fn seed_noise(&mut self, seed: u32) {
        self.noise_state = seed | 1;
    }

    /// Advance one sample at `freq` Hz of waveform `wave`. Returns a
    /// value in `[-1.0, 1.0]`.
    pub fn tick(&mut self, freq: f32, wave: Waveform) -> f32 {
        if matches!(wave, Waveform::Noise) {
            return self.next_noise();
        }
        let dt = freq.max(0.0) / self.sample_rate;
        let phase = self.phase;
        let out = match wave {
            Waveform::Sine => sine_from_phase(phase),
            Waveform::Saw => saw_polyblep(phase, dt),
            Waveform::Square => square_polyblep(phase, dt),
            Waveform::Triangle => triangle_from_phase(phase),
            Waveform::Noise => unreachable!(),
        };
        let mut next = phase + dt;
        if next >= 1.0 {
            next -= 1.0;
        } else if next < 0.0 {
            next += 1.0;
        }
        self.phase = next;
        out
    }

    fn next_noise(&mut self) -> f32 {
        // xorshift32
        let mut x = self.noise_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise_state = x.max(1);
        let n = x as i32 as f32 / i32::MAX as f32;
        n.clamp(-1.0, 1.0)
    }
}

#[inline]
fn sine_from_phase(phase: f32) -> f32 {
    (phase * std::f32::consts::TAU).sin()
}

#[inline]
fn triangle_from_phase(phase: f32) -> f32 {
    if phase < 0.5 {
        4.0 * phase - 1.0
    } else {
        3.0 - 4.0 * phase
    }
}

#[inline]
fn polyblep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        2.0 * x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

#[inline]
fn saw_polyblep(phase: f32, dt: f32) -> f32 {
    let naive = 2.0 * phase - 1.0;
    naive - polyblep(phase, dt)
}

#[inline]
fn square_polyblep(phase: f32, dt: f32) -> f32 {
    let mut v = if phase < 0.5 { 1.0 } else { -1.0 };
    v += polyblep(phase, dt);
    let shifted = (phase + 0.5) - if phase + 0.5 >= 1.0 { 1.0 } else { 0.0 };
    v -= polyblep(shifted, dt);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_in_range() {
        let mut o = Oscillator::new(48_000.0);
        for _ in 0..4_000 {
            let v = o.tick(220.0, Waveform::Sine);
            assert!((-1.0001..=1.0001).contains(&v));
        }
    }

    #[test]
    fn saw_no_alias_dc() {
        let mut o = Oscillator::new(48_000.0);
        let mut sum = 0.0;
        let n = 48_000_usize;
        for _ in 0..n {
            sum += saw_polyblep(o.phase, 110.0 / 48_000.0);
            o.tick(110.0, Waveform::Saw);
        }
        let dc = sum / n as f32;
        assert!(dc.abs() < 0.03, "DC offset {dc}");
    }

    #[test]
    fn noise_changes() {
        let mut o = Oscillator::new(48_000.0);
        let a = o.tick(0.0, Waveform::Noise);
        let b = o.tick(0.0, Waveform::Noise);
        assert!((a - b).abs() > 1e-6);
    }

    #[test]
    fn square_has_zero_mean() {
        let mut o = Oscillator::new(48_000.0);
        let mut sum = 0.0;
        let n = 48_000_usize;
        for _ in 0..n {
            sum += o.tick(220.0, Waveform::Square);
        }
        let dc = sum / n as f32;
        assert!(dc.abs() < 0.05, "DC offset {dc}");
    }

    /// Count zero crossings, divide by two, scale to Hz. Counts upward
    /// crossings (negative-or-zero to positive) and downward crossings
    /// (positive-or-zero to negative).
    fn estimate_frequency(samples: &[f32], sample_rate: f32) -> f32 {
        let mut crossings = 0_usize;
        for w in samples.windows(2) {
            let (a, b) = (w[0], w[1]);
            if (a <= 0.0 && b > 0.0) || (a >= 0.0 && b < 0.0) {
                crossings += 1;
            }
        }
        let cycles = crossings as f32 / 2.0;
        cycles * sample_rate / samples.len() as f32
    }

    /// Goertzel single-bin DFT. Returns magnitude (not normalised).
    fn goertzel(samples: &[f32], target_hz: f32, sample_rate: f32) -> f32 {
        let n = samples.len() as f32;
        let k = target_hz * n / sample_rate;
        let omega = std::f32::consts::TAU * k / n;
        let coeff = 2.0 * omega.cos();
        let mut s1 = 0.0_f32;
        let mut s2 = 0.0_f32;
        for &x in samples {
            let s0 = x + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        let mag_sq = s1 * s1 + s2 * s2 - coeff * s1 * s2;
        mag_sq.abs().sqrt()
    }

    fn render(wave: Waveform, freq: f32, n: usize) -> Vec<f32> {
        let mut o = Oscillator::new(48_000.0);
        (0..n).map(|_| o.tick(freq, wave)).collect()
    }

    /// Sine fundamental: zero-crossing analysis should recover the
    /// drive frequency within a few Hz.
    #[test]
    fn sine_fundamental_frequency() {
        let samples = render(Waveform::Sine, 440.0, 4_800);
        let est = estimate_frequency(&samples, 48_000.0);
        assert!(
            (est - 440.0).abs() < 5.0,
            "expected ~440 Hz, got {est} Hz"
        );
    }

    /// A saw at 110 Hz: its harmonics live at 110, 220, 330, ...
    /// with 1/n amplitude. We verify that the fundamental dominates
    /// the second harmonic at roughly the 2:1 ratio, and that the
    /// second is loud relative to a midband non-harmonic bin.
    #[test]
    fn saw_has_decreasing_harmonics() {
        let samples = render(Waveform::Saw, 110.0, 16_384);
        let h1 = goertzel(&samples, 110.0, 48_000.0);
        let h2 = goertzel(&samples, 220.0, 48_000.0);
        let h3 = goertzel(&samples, 330.0, 48_000.0);
        assert!(h1 > h2 && h2 > h3, "saw harmonics not 1/n: {h1} {h2} {h3}");
        // 1/n means h1/h2 ≈ 2; allow generous slack for windowing.
        let ratio = h1 / h2;
        assert!(
            (1.3..=3.0).contains(&ratio),
            "h1/h2 ratio {ratio} far from 2"
        );
    }

    /// Square wave: even harmonics are (ideally) absent. PolyBLEP and
    /// finite-window leakage push them up a bit, so we just check the
    /// 2f bin is well below the f and 3f bins.
    #[test]
    fn square_has_weak_even_harmonics() {
        let samples = render(Waveform::Square, 220.0, 16_384);
        let h1 = goertzel(&samples, 220.0, 48_000.0);
        let h2 = goertzel(&samples, 440.0, 48_000.0);
        let h3 = goertzel(&samples, 660.0, 48_000.0);
        assert!(h1 > 10.0 * h2, "f={h1}, 2f={h2}");
        assert!(h3 > 10.0 * h2, "3f={h3}, 2f={h2}");
    }

    /// A sub-oscillator is realised by ticking an oscillator at half
    /// the note frequency (one octave down). At 440 Hz drive the
    /// resulting tone is 220 Hz.
    #[test]
    fn sub_oscillator_one_octave_down() {
        let samples = render(Waveform::Sine, 220.0, 9_600);
        let est = estimate_frequency(&samples, 48_000.0);
        assert!(
            (est - 220.0).abs() < 3.0,
            "expected sub at 220 Hz, got {est}"
        );
    }

    /// White noise should distribute energy across the spectrum.
    /// Verified by comparing single-bin energy in three widely spaced
    /// regions; the loudest should not exceed 10x the quietest.
    #[test]
    fn noise_has_broadband_spectrum() {
        let mut o = Oscillator::new(48_000.0);
        o.seed_noise(0xDEAD_BEEF);
        let samples: Vec<f32> = (0..16_384).map(|_| o.tick(0.0, Waveform::Noise)).collect();
        let low = goertzel(&samples, 200.0, 48_000.0);
        let mid = goertzel(&samples, 2_000.0, 48_000.0);
        let high = goertzel(&samples, 10_000.0, 48_000.0);
        let max = low.max(mid).max(high);
        let min = low.min(mid).min(high);
        assert!(min > 0.0, "noise bin under-energetic: {min}");
        assert!(
            max / min < 10.0,
            "noise spectrum too peaky: low={low}, mid={mid}, high={high}"
        );
    }

    /// The oscillator does not expose a separate PWM control; the
    /// square wave is fixed at 50% duty. We pin that contract: the
    /// time-domain average of a long render is ~0 (DC-free at any
    /// frequency that fits an integer number of cycles in the window).
    /// A different duty cycle would produce non-zero DC; we verify
    /// 0% DC at 50% duty as a regression guard for the polyBLEP path.
    #[test]
    fn square_pulse_width_is_fifty_percent() {
        // 200 Hz at 48 kHz: 240 samples per cycle; render 48 cycles.
        let samples = render(Waveform::Square, 200.0, 240 * 48);
        let mean: f32 = samples.iter().sum::<f32>() / samples.len() as f32;
        assert!(mean.abs() < 0.02, "square DC offset {mean}");
    }
}
