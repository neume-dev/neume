//! Coarse pitch shifter using a small circular buffer with two
//! crossfaded read heads.
//!
//! The classical SuperDirt `coarse` semantic is "step the sample
//! through the buffer every `coarse` samples": a sample-rate-style
//! downsampling whose pitch artefact is the desired effect. We
//! implement the equivalent at standard rate via a granular delay
//! line: two read heads spaced half a grain apart traverse a 200 ms
//! buffer at a speed proportional to the pitch shift, with a Hann
//! window crossfade smoothing the seam.
//!
//! `pitch_shift = 0` is bypass (output equals input). Positive
//! values transpose up by `shift` semitones; negative transposes
//! down. Range `[-24, +24]` semitones (two octaves either way) is
//! musically usable; outside that range the granular artefacts
//! become coarse on their own.

use serde::{Deserialize, Serialize};

const BUFFER_SECONDS: f32 = 0.2;
const GRAIN_SECONDS: f32 = 0.05;

/// Coarse pitch shifter parameters.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoarsePitchParams {
    /// Pitch shift in semitones. Identity at 0.
    pub semitones: f32,
}

impl Default for CoarsePitchParams {
    fn default() -> Self {
        Self { semitones: 0.0 }
    }
}

/// Stereo coarse pitch shifter.
#[derive(Clone, Debug)]
pub struct CoarsePitch {
    params: CoarsePitchParams,
    /// Stereo ring buffer (interleaved left, right).
    buffer: Vec<f32>,
    write_idx: usize,
    /// Read-head positions in samples, fractional.
    read_a: f32,
    read_b: f32,
    grain_samples: f32,
    /// Pitch ratio = 2^(semitones/12).
    rate: f32,
}

impl CoarsePitch {
    /// Construct at the given audio sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let cap = (sample_rate * BUFFER_SECONDS).ceil() as usize * 2;
        let grain = sample_rate * GRAIN_SECONDS;
        let mut s = Self {
            params: CoarsePitchParams::default(),
            buffer: vec![0.0; cap],
            write_idx: 0,
            read_a: 0.0,
            read_b: grain * 0.5,
            grain_samples: grain,
            rate: 1.0,
        };
        s.recompute();
        s
    }

    /// Read-only params.
    #[must_use]
    pub const fn params(&self) -> &CoarsePitchParams {
        &self.params
    }

    /// Update params and recompute the playback rate.
    pub fn set_params(&mut self, p: CoarsePitchParams) {
        self.params = CoarsePitchParams {
            semitones: p.semitones.clamp(-48.0, 48.0),
        };
        self.recompute();
    }

    fn recompute(&mut self) {
        self.rate = 2.0_f32.powf(self.params.semitones / 12.0);
    }

    /// Reset the buffer state.
    pub fn reset(&mut self) {
        for x in &mut self.buffer {
            *x = 0.0;
        }
        self.write_idx = 0;
        self.read_a = 0.0;
        self.read_b = self.grain_samples * 0.5;
    }

    /// Process one stereo sample.
    #[must_use]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        // Bypass at unity.
        if (self.params.semitones).abs() < 1e-6 {
            // Still buffer for state coherence on later non-zero shift.
            let cap = self.buffer.len() / 2;
            self.buffer[self.write_idx * 2] = l;
            self.buffer[self.write_idx * 2 + 1] = r;
            self.write_idx = (self.write_idx + 1) % cap;
            return (l, r);
        }
        let cap = self.buffer.len() / 2;

        // Write input.
        self.buffer[self.write_idx * 2] = l;
        self.buffer[self.write_idx * 2 + 1] = r;
        self.write_idx = (self.write_idx + 1) % cap;

        // Sample at each read head with linear interpolation.
        let (la, ra) = sample_at(&self.buffer, cap, self.read_a);
        let (lb, rb) = sample_at(&self.buffer, cap, self.read_b);

        // Crossfade weights: Hann window.
        let wa = hann(self.read_a / self.grain_samples);
        let wb = hann(self.read_b / self.grain_samples);

        let out_l = la * wa + lb * wb;
        let out_r = ra * wa + rb * wb;

        // Advance read heads at `rate` samples per output sample.
        self.read_a += self.rate;
        self.read_b += self.rate;
        // Wrap to grain length to keep them inside a single grain.
        if self.read_a >= self.grain_samples {
            self.read_a -= self.grain_samples;
        } else if self.read_a < 0.0 {
            self.read_a += self.grain_samples;
        }
        if self.read_b >= self.grain_samples {
            self.read_b -= self.grain_samples;
        } else if self.read_b < 0.0 {
            self.read_b += self.grain_samples;
        }
        (out_l, out_r)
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

fn sample_at(buf: &[f32], cap: usize, pos: f32) -> (f32, f32) {
    let pos = pos.rem_euclid(cap as f32);
    let i0 = pos.floor() as usize % cap;
    let i1 = (i0 + 1) % cap;
    let frac = pos.fract();
    let l = buf[i0 * 2] * (1.0 - frac) + buf[i1 * 2] * frac;
    let r = buf[i0 * 2 + 1] * (1.0 - frac) + buf[i1 * 2 + 1] * frac;
    (l, r)
}

fn hann(t: f32) -> f32 {
    // t in [0, 1] → Hann window value.
    let t = t.clamp(0.0, 1.0);
    0.5 * (1.0 - (2.0 * std::f32::consts::PI * t).cos())
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn zero_shift_is_identity_bypass() {
        let mut cp = CoarsePitch::new(48_000.0);
        let (l, r) = cp.process_stereo(0.42, -0.13);
        assert_eq!(l, 0.42);
        assert_eq!(r, -0.13);
    }

    #[test]
    fn nonzero_shift_engages_pitch_shifter() {
        let mut cp = CoarsePitch::new(48_000.0);
        cp.set_params(CoarsePitchParams { semitones: 12.0 });
        // After feeding many samples, the output is no longer
        // identity: it's pitched up by an octave.
        let mut last = (0.0, 0.0);
        for i in 0..2000 {
            let phase = (i as f32) * 0.001;
            let s = phase.sin();
            last = cp.process_stereo(s, s);
        }
        // Output shouldn't equal the latest input directly.
        let latest_input = (2000.0 * 0.001f32).sin();
        assert!((last.0 - latest_input).abs() > 1e-6);
    }

    #[test]
    fn set_params_clamps_to_reasonable_range() {
        let mut cp = CoarsePitch::new(48_000.0);
        cp.set_params(CoarsePitchParams { semitones: 100.0 });
        assert_eq!(cp.params().semitones, 48.0);
        cp.set_params(CoarsePitchParams { semitones: -100.0 });
        assert_eq!(cp.params().semitones, -48.0);
    }

    #[test]
    fn reset_clears_buffer() {
        let mut cp = CoarsePitch::new(48_000.0);
        cp.set_params(CoarsePitchParams { semitones: 7.0 });
        for _ in 0..100 {
            let _ = cp.process_stereo(0.5, 0.5);
        }
        cp.reset();
        assert_eq!(cp.write_idx, 0);
        assert!(cp.buffer.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn rate_doubles_at_one_octave() {
        let mut cp = CoarsePitch::new(48_000.0);
        cp.set_params(CoarsePitchParams { semitones: 12.0 });
        assert!((cp.rate - 2.0).abs() < 1e-6);
        cp.set_params(CoarsePitchParams { semitones: -12.0 });
        assert!((cp.rate - 0.5).abs() < 1e-6);
    }
}
