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
}
