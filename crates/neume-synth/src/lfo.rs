//! Low-frequency oscillator. Shares waveform shapes with the audio-rate
//! oscillator; the only differences are the typical frequency range
//! (≲ 20 Hz) and that polyBLEP correction is unnecessary at sub-audio
//! rates.

use serde::{Deserialize, Serialize};

use crate::osc::Waveform;

/// One LFO. Output is in `[-1.0, 1.0]`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lfo {
    sample_rate: f32,
    phase: f32,
}

impl Lfo {
    /// Construct an LFO at `sample_rate`.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            phase: 0.0,
        }
    }

    /// Reset phase to zero (use on note-on for repeatable modulation).
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Advance one sample. `freq` in Hz, `shape` selects waveform.
    pub fn tick(&mut self, freq: f32, shape: Waveform) -> f32 {
        let dt = freq.max(0.0) / self.sample_rate;
        let phase = self.phase;
        let out = match shape {
            Waveform::Sine => (phase * std::f32::consts::TAU).sin(),
            Waveform::Saw => 2.0 * phase - 1.0,
            Waveform::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Waveform::Triangle => {
                if phase < 0.5 {
                    4.0 * phase - 1.0
                } else {
                    3.0 - 4.0 * phase
                }
            }
            Waveform::Noise => {
                // Sample-and-hold style: derive a pseudo-random hop
                // each cycle using the phase as a seed.
                let bits = (phase * 16_777_216.0) as u32;
                ((bits.wrapping_mul(2_654_435_761)) as i32 as f32) / i32::MAX as f32
            }
        };
        let mut next = phase + dt;
        if next >= 1.0 {
            next -= 1.0;
        }
        self.phase = next;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_lfo_completes_one_cycle() {
        let mut lfo = Lfo::new(48_000.0);
        let mut hi = 0.0_f32;
        let mut lo = 0.0_f32;
        for _ in 0..48_000 {
            let v = lfo.tick(1.0, Waveform::Sine);
            hi = hi.max(v);
            lo = lo.min(v);
        }
        assert!(hi > 0.95 && lo < -0.95);
    }
}
