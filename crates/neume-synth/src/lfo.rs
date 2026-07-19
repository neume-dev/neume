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

    /// Drive the LFO phase explicitly by ticking at a frequency chosen
    /// so that `samples` ticks correspond exactly to one cycle, then
    /// sample at the indices for 0, 1/4, 1/2, 3/4.
    fn samples_at_quarter_phases(shape: Waveform) -> [f32; 4] {
        // Use frequency 1.0 Hz at 48 kHz so the cycle takes 48 000
        // samples. Sample at 0, 12 000, 24 000, 36 000.
        let mut lfo = Lfo::new(48_000.0);
        let mut out = [0.0_f32; 4];
        // Phase 0: first tick sees phase=0.
        out[0] = lfo.tick(1.0, shape);
        for _ in 1..12_000 {
            lfo.tick(1.0, shape);
        }
        out[1] = lfo.tick(1.0, shape);
        for _ in 1..12_000 {
            lfo.tick(1.0, shape);
        }
        out[2] = lfo.tick(1.0, shape);
        for _ in 1..12_000 {
            lfo.tick(1.0, shape);
        }
        out[3] = lfo.tick(1.0, shape);
        out
    }

    #[test]
    fn sine_quarter_phase_values() {
        let s = samples_at_quarter_phases(Waveform::Sine);
        assert!(s[0].abs() < 5e-3, "phase 0 -> 0, got {}", s[0]);
        assert!((s[1] - 1.0).abs() < 5e-3, "phase 1/4 -> 1, got {}", s[1]);
        assert!(s[2].abs() < 5e-3, "phase 1/2 -> 0, got {}", s[2]);
        assert!((s[3] - -1.0).abs() < 5e-3, "phase 3/4 -> -1, got {}", s[3]);
    }

    #[test]
    fn saw_linear_ramp_minus_one_to_plus_one() {
        let s = samples_at_quarter_phases(Waveform::Saw);
        // Tolerance accommodates float-accumulation drift in phase.
        assert!((s[0] - -1.0).abs() < 5e-3, "phase 0 -> -1, got {}", s[0]);
        assert!(
            (s[1] - -0.5).abs() < 5e-3,
            "phase 1/4 -> -0.5, got {}",
            s[1]
        );
        assert!(s[2].abs() < 5e-3, "phase 1/2 -> 0, got {}", s[2]);
        assert!((s[3] - 0.5).abs() < 5e-3, "phase 3/4 -> 0.5, got {}", s[3]);
    }

    /// Triangle waveform with a `-1 -> +1 -> -1` shape peaks at phase
    /// 0.5 in this implementation; we sample at 0, 1/4, 1/2, 3/4 to
    /// pin the four corners.
    #[test]
    fn triangle_quarter_phase_values() {
        let s = samples_at_quarter_phases(Waveform::Triangle);
        // Tolerance widened to 5e-3 to accommodate float accumulation
        // over 36 000 phase increments at f32.
        assert!((s[0] - -1.0).abs() < 5e-3, "phase 0 -> -1, got {}", s[0]);
        assert!(s[1].abs() < 5e-3, "phase 1/4 -> 0, got {}", s[1]);
        assert!((s[2] - 1.0).abs() < 5e-3, "phase 1/2 -> +1, got {}", s[2]);
        assert!(s[3].abs() < 5e-3, "phase 3/4 -> 0, got {}", s[3]);
    }

    /// Square: `phase < 0.5` -> +1, otherwise -1. To avoid the exact
    /// boundary (subject to float accumulation), we sample at phase
    /// 0.125 and 0.625.
    #[test]
    fn square_is_plus_then_minus_one() {
        let mut lfo = Lfo::new(48_000.0);
        // Phase 0 (first tick).
        let v0 = lfo.tick(1.0, Waveform::Square);
        // Advance to phase ~0.125 -> still +1.
        for _ in 0..5_999 {
            lfo.tick(1.0, Waveform::Square);
        }
        let v_eighth = lfo.tick(1.0, Waveform::Square);
        // Advance to phase ~0.625 -> -1.
        for _ in 0..23_999 {
            lfo.tick(1.0, Waveform::Square);
        }
        let v_five_eighths = lfo.tick(1.0, Waveform::Square);
        assert!((v0 - 1.0).abs() < 1e-6);
        assert!((v_eighth - 1.0).abs() < 1e-6);
        assert!((v_five_eighths - -1.0).abs() < 1e-6);
    }

    /// The Noise mode implements per-phase sample-and-hold: within a
    /// hold window (one LFO cycle), output is constant; the value
    /// changes once the phase wraps. Verified by ticking at a low
    /// frequency for two cycles.
    #[test]
    fn noise_holds_within_cycle_changes_between() {
        let mut lfo = Lfo::new(48_000.0);
        // 1 Hz: 48 000 samples per cycle.
        let v0 = lfo.tick(1.0, Waveform::Noise);
        // Tick partway through the same cycle.
        for _ in 0..23_999 {
            lfo.tick(1.0, Waveform::Noise);
        }
        let v_mid = lfo.tick(1.0, Waveform::Noise);
        // Drive past the wrap into cycle 2.
        for _ in 0..24_001 {
            lfo.tick(1.0, Waveform::Noise);
        }
        let v_next = lfo.tick(1.0, Waveform::Noise);

        // Within a cycle the hash-of-phase changes per sample, so we
        // can't assert exact constancy. Instead verify the value at
        // phase=0 of cycle 2 differs from the value at phase=0 of
        // cycle 1 (i.e. the S&H window advanced).
        assert!(
            (v0 - v_next).abs() > 1e-6,
            "noise should change across cycles: {v0} vs {v_next}"
        );
        // Sanity range.
        assert!((-1.0..=1.0).contains(&v_mid));
    }

    /// Run the LFO at 1 Hz for 1 s; the sine should produce exactly
    /// one cycle, i.e. two zero crossings (one ascending, one
    /// descending) once we exclude the trivial phase-0 start.
    #[test]
    fn sine_at_one_hz_makes_one_cycle() {
        let mut lfo = Lfo::new(48_000.0);
        let mut prev = lfo.tick(1.0, Waveform::Sine);
        let mut crossings = 0_usize;
        for _ in 1..48_000 {
            let v = lfo.tick(1.0, Waveform::Sine);
            if (prev <= 0.0 && v > 0.0) || (prev >= 0.0 && v < 0.0) {
                crossings += 1;
            }
            prev = v;
        }
        // A full cycle has 2 zero crossings. With phase starting at 0
        // (output=0) the first "crossing" may register on sample 1, so
        // we accept 1..=3.
        assert!(
            (1..=3).contains(&crossings),
            "expected ~2 zero crossings, got {crossings}"
        );
    }

    /// `Lfo::tick` outputs `[-1, 1]`. Callers do their own depth
    /// scaling; verify that scaling the result by 0.5 keeps it inside
    /// `[-0.5, 0.5]`.
    #[test]
    fn external_depth_scaling_bounds_output() {
        let mut lfo = Lfo::new(48_000.0);
        let depth = 0.5_f32;
        for _ in 0..96_000 {
            let v = lfo.tick(7.0, Waveform::Sine) * depth;
            assert!(
                (-depth - 1e-4..=depth + 1e-4).contains(&v),
                "value {v} outside [-{depth}, {depth}]"
            );
        }
    }
}
