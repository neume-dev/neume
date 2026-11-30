//! Bit-depth and sample-rate reduction (bit-crusher).
//!
//! Two independent degradations applied in series:
//!
//! 1. **Bit-depth quantisation**: each sample is rounded to the
//!    nearest grid of `2^bits` levels in `[-1, +1]`. `bits = 1` gives
//!    one-bit square-wave-style output; `bits = 16` is transparent at
//!    audio-card precision; `bits ∈ [4, 8]` is the classic lo-fi sound.
//! 2. **Sample-rate decimation**: the output is held constant for
//!    `hold_samples = round(sample_rate / decim_rate)` samples, so
//!    `decim_rate = 8000` Hz at 48 kHz produces 6-sample-wide steps,
//!    aliasing the high-frequency content downward (the SuperDirt
//!    `crush` effect operating on full-rate signal).
//!
//! Both degradations are bypassed when their parameter is at the
//! identity (`bits >= 24`, `decim_rate >= sample_rate`).
//!
//! ## SuperDirt mapping
//!
//! Tidal's `# crush n` parameter is the number of bits retained
//! (typical range `4..=16`). Higher `n` is less crushy. This module's
//! `BitCrushParams { bits, decim_rate }` keeps the two axes
//! independent so a downstream transform can map either Tidal's single
//! `crush` knob (sets `bits`, leaves rate alone) or richer two-axis
//! routes (set both from a control pair).

use serde::{Deserialize, Serialize};

/// Bit-crusher parameters.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BitCrushParams {
    /// Bit depth in `[1, 24]`. Identity at 24+.
    pub bits: u8,
    /// Decimation sample rate in Hz. Identity at >= `sample_rate`.
    pub decim_rate: f32,
}

impl Default for BitCrushParams {
    fn default() -> Self {
        Self {
            bits: 24,
            decim_rate: 96_000.0,
        }
    }
}

/// Stateful stereo bit-crusher.
#[derive(Clone, Debug)]
pub struct BitCrush {
    params: BitCrushParams,
    sample_rate: f32,
    /// Held left/right samples between decimation steps.
    held_l: f32,
    held_r: f32,
    /// Sub-sample counter; reset to 0 when we re-sample the input.
    counter: u32,
    /// Hold count derived from `decim_rate` and `sample_rate`.
    hold_samples: u32,
}

impl BitCrush {
    /// Construct a new bit-crusher at the given audio sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            params: BitCrushParams::default(),
            sample_rate,
            held_l: 0.0,
            held_r: 0.0,
            counter: 0,
            hold_samples: 1,
        }
    }

    /// Read-only params.
    #[must_use]
    pub const fn params(&self) -> &BitCrushParams {
        &self.params
    }

    /// Update the parameters and recompute the hold-sample count.
    pub fn set_params(&mut self, p: BitCrushParams) {
        self.params = BitCrushParams {
            bits: p.bits.clamp(1, 24),
            decim_rate: p.decim_rate.max(1.0),
        };
        self.hold_samples = if self.params.decim_rate >= self.sample_rate {
            1
        } else {
            (self.sample_rate / self.params.decim_rate).round().max(1.0) as u32
        };
    }

    /// Reset internal state.
    pub fn reset(&mut self) {
        self.held_l = 0.0;
        self.held_r = 0.0;
        self.counter = 0;
    }

    /// Process one stereo sample.
    #[must_use]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        if self.counter == 0 {
            self.held_l = quantise(l, self.params.bits);
            self.held_r = quantise(r, self.params.bits);
        }
        self.counter = (self.counter + 1) % self.hold_samples;
        (self.held_l, self.held_r)
    }

    /// Process an interleaved stereo buffer in place.
    pub fn process_interleaved(&mut self, buf: &mut [f32]) {
        let mut i = 0;
        while i + 1 < buf.len() {
            let (l, r) = self.process_stereo(buf[i], buf[i + 1]);
            buf[i] = l;
            buf[i + 1] = r;
            i += 2;
        }
    }
}

/// Round `x` to the nearest `2^bits`-level grid in `[-1, +1]`.
#[must_use]
fn quantise(x: f32, bits: u8) -> f32 {
    if bits >= 24 {
        return x;
    }
    let levels = ((1u32 << bits.min(23)) as f32) - 1.0;
    (x * levels).round() / levels
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn quantise_at_one_bit_collapses_to_extremes() {
        // 1 bit: 1 level pair on each side; quantise(0.4, 1) → 0.0,
        // quantise(0.8, 1) → 1.0.
        assert_eq!(quantise(0.0, 1), 0.0);
        assert_eq!(quantise(1.0, 1), 1.0);
        assert_eq!(quantise(-1.0, 1), -1.0);
    }

    #[test]
    fn quantise_at_24_bits_is_identity() {
        for v in [0.001, 0.5, -0.999] {
            assert_eq!(quantise(v, 24), v);
        }
    }

    #[test]
    fn default_params_are_transparent() {
        let mut bc = BitCrush::new(48_000.0);
        let (l, r) = bc.process_stereo(0.123, -0.456);
        assert_eq!(l, 0.123);
        assert_eq!(r, -0.456);
    }

    #[test]
    fn one_bit_crush_squarifies_a_sine_sample() {
        let mut bc = BitCrush::new(48_000.0);
        bc.set_params(BitCrushParams {
            bits: 1,
            decim_rate: 48_000.0,
        });
        let (l, _) = bc.process_stereo(0.6, -0.6);
        assert_eq!(l, 1.0);
    }

    #[test]
    fn decimation_holds_samples_until_next_step() {
        let mut bc = BitCrush::new(48_000.0);
        bc.set_params(BitCrushParams {
            bits: 24,
            decim_rate: 12_000.0, // hold for 4 input samples
        });
        let (l1, _) = bc.process_stereo(0.5, 0.5);
        let (l2, _) = bc.process_stereo(0.0, 0.0); // ignored: held
        let (l3, _) = bc.process_stereo(0.0, 0.0);
        let (l4, _) = bc.process_stereo(0.0, 0.0);
        // After 4 samples the next call re-samples.
        let (l5, _) = bc.process_stereo(0.7, 0.7);
        assert_eq!(l1, 0.5);
        assert_eq!(l2, 0.5);
        assert_eq!(l3, 0.5);
        assert_eq!(l4, 0.5);
        assert_eq!(l5, 0.7);
    }

    #[test]
    fn reset_clears_held_state() {
        let mut bc = BitCrush::new(48_000.0);
        bc.set_params(BitCrushParams {
            bits: 24,
            decim_rate: 100.0,
        });
        let _ = bc.process_stereo(0.5, 0.5);
        bc.reset();
        assert_eq!(bc.held_l, 0.0);
        assert_eq!(bc.held_r, 0.0);
        assert_eq!(bc.counter, 0);
    }
}
