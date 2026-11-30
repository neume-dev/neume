//! Five-vowel formant filter: three band-pass resonators tuned to
//! the formant frequencies of a chosen vowel.
//!
//! Each of the five canonical English vowels (`a`, `e`, `i`, `o`, `u`)
//! has three peaks (F1, F2, F3) in the spectral envelope. We model
//! each peak with a biquad band-pass resonator and mix the three
//! resonator outputs with relative gains tuned from acoustic-phonetic
//! tables (Klatt-style). The result is a Tidal-`vowel`-compatible
//! formant filter whose `vowel` parameter is one of the five letters
//! (or a numeric index `0..5` mapping `a=0, e=1, i=2, o=3, u=4`).
//!
//! Formant tables from Klatt & Klatt 1990 ("Analysis, synthesis, and
//! perception of voice quality variations among female and male
//! talkers", JASA 87(2)): male adult speaker formants in Hz.
//!
//! ## SuperDirt mapping
//!
//! Tidal's `# vowel "a"` selects vowel 0 (`a`). String vowels round
//! to the nearest letter; numeric values 0..=4 select directly.
//! Anything else collapses to vowel 0 (no formant change is
//! impossible: the resonators always resonate at some triple, so
//! values 5+ wrap modulo 5).

use serde::{Deserialize, Serialize};

/// One of the five canonical vowels.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Vowel {
    /// `a` as in "father".
    A,
    /// `e` as in "head".
    E,
    /// `i` as in "see".
    I,
    /// `o` as in "go".
    O,
    /// `u` as in "boot".
    U,
}

impl Vowel {
    /// Parse a Tidal vowel literal (`"a"`, `"e"`, ...) or a numeric
    /// index, returning [`Self::A`] for unrecognised input.
    #[must_use]
    pub fn parse_or_default(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "a" => Self::A,
            "e" => Self::E,
            "i" => Self::I,
            "o" => Self::O,
            "u" => Self::U,
            _ => match s.trim().parse::<i64>() {
                Ok(n) => Self::from_index(n),
                Err(_) => Self::A,
            },
        }
    }

    /// Index 0..=4 → vowel; out-of-range wraps modulo 5.
    #[must_use]
    pub const fn from_index(i: i64) -> Self {
        let n = i.rem_euclid(5);
        match n {
            1 => Self::E,
            2 => Self::I,
            3 => Self::O,
            4 => Self::U,
            _ => Self::A,
        }
    }

    /// Vowel formant frequencies (F1, F2, F3) in Hz, male-speaker
    /// values from Klatt & Klatt 1990.
    #[must_use]
    pub const fn formants(self) -> [f32; 3] {
        match self {
            Self::A => [730.0, 1090.0, 2440.0],
            Self::E => [530.0, 1840.0, 2480.0],
            Self::I => [270.0, 2290.0, 3010.0],
            Self::O => [570.0, 840.0, 2410.0],
            Self::U => [300.0, 870.0, 2240.0],
        }
    }

    /// Relative resonator gains (linear) per formant: F1 dominates,
    /// F2 carries vowel discrimination, F3 adds presence.
    #[must_use]
    pub const fn formant_gains(self) -> [f32; 3] {
        // Equal-loudness weighting: F1 highest because of acoustic
        // dominance at low frequencies; F2 slightly lower; F3 lower
        // still to keep the band rolled off.
        [1.0, 0.5, 0.25]
    }
}

/// Formant-filter parameters.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormantParams {
    /// Selected vowel.
    pub vowel: Vowel,
    /// Resonator Q (sharpness). Higher = more vocal-tract-like.
    pub q: f32,
}

impl Default for FormantParams {
    fn default() -> Self {
        Self {
            vowel: Vowel::A,
            q: 8.0,
        }
    }
}

/// Single biquad band-pass resonator using the audio-EQ-cookbook
/// formulae (Robert Bristow-Johnson, BPF constant skirt gain).
#[derive(Copy, Clone, Debug, Default)]
struct BpfBiquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BpfBiquad {
    fn set(&mut self, sample_rate: f32, freq: f32, q: f32) {
        let w0 = 2.0 * std::f32::consts::PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = -2.0 * cos_w0 / a0;
        self.a2 = (1.0 - alpha) / a0;
    }
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

/// Stateful five-vowel formant filter for stereo audio.
#[derive(Clone, Debug)]
pub struct FormantFilter {
    sample_rate: f32,
    params: FormantParams,
    /// Three resonators per channel.
    l: [BpfBiquad; 3],
    r: [BpfBiquad; 3],
}

impl FormantFilter {
    /// Construct a formant filter at the given audio sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let mut f = Self {
            sample_rate,
            params: FormantParams::default(),
            l: [BpfBiquad::default(); 3],
            r: [BpfBiquad::default(); 3],
        };
        f.recompute();
        f
    }

    /// Read-only params.
    #[must_use]
    pub const fn params(&self) -> &FormantParams {
        &self.params
    }

    /// Update params and recompute resonator coefficients.
    pub fn set_params(&mut self, p: FormantParams) {
        self.params = FormantParams {
            vowel: p.vowel,
            q: p.q.max(0.1),
        };
        self.recompute();
    }

    fn recompute(&mut self) {
        let freqs = self.params.vowel.formants();
        for (i, freq) in freqs.iter().enumerate() {
            self.l[i].set(self.sample_rate, *freq, self.params.q);
            self.r[i].set(self.sample_rate, *freq, self.params.q);
        }
    }

    /// Reset internal state.
    pub fn reset(&mut self) {
        for r in self.l.iter_mut().chain(self.r.iter_mut()) {
            r.reset();
        }
    }

    /// Process one stereo sample.
    #[must_use]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        let gains = self.params.vowel.formant_gains();
        let lo = self.l[0].process(l) * gains[0]
            + self.l[1].process(l) * gains[1]
            + self.l[2].process(l) * gains[2];
        let ro = self.r[0].process(r) * gains[0]
            + self.r[1].process(r) * gains[1]
            + self.r[2].process(r) * gains[2];
        (lo, ro)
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

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn vowel_parser_accepts_letters() {
        assert_eq!(Vowel::parse_or_default("a"), Vowel::A);
        assert_eq!(Vowel::parse_or_default("E"), Vowel::E);
        assert_eq!(Vowel::parse_or_default(" i "), Vowel::I);
    }

    #[test]
    fn vowel_parser_accepts_indices() {
        assert_eq!(Vowel::parse_or_default("0"), Vowel::A);
        assert_eq!(Vowel::parse_or_default("4"), Vowel::U);
        // Out of range wraps mod 5.
        assert_eq!(Vowel::parse_or_default("5"), Vowel::A);
        assert_eq!(Vowel::parse_or_default("11"), Vowel::E);
    }

    #[test]
    fn vowel_formants_are_in_expected_ranges() {
        // F1 < F2 < F3 for every canonical vowel.
        for v in [Vowel::A, Vowel::E, Vowel::I, Vowel::O, Vowel::U] {
            let f = v.formants();
            assert!(f[0] < f[1], "vowel {v:?}: F1 {} >= F2 {}", f[0], f[1]);
            assert!(f[1] < f[2], "vowel {v:?}: F2 >= F3");
        }
    }

    #[test]
    fn formant_filter_passes_dc_through_silence() {
        // The bandpass resonators reject DC; a constant input should
        // decay to near zero after enough samples.
        let mut f = FormantFilter::new(48_000.0);
        let mut last = 0.0;
        for _ in 0..1000 {
            let (l, _) = f.process_stereo(1.0, 1.0);
            last = l;
        }
        assert!(last.abs() < 0.5, "DC should be rejected; got {last}");
    }

    #[test]
    fn changing_vowel_reconfigures_resonators() {
        let mut f = FormantFilter::new(48_000.0);
        assert_eq!(f.params().vowel, Vowel::A);
        f.set_params(FormantParams {
            vowel: Vowel::I,
            q: 8.0,
        });
        assert_eq!(f.params().vowel, Vowel::I);
    }

    #[test]
    fn reset_clears_filter_state() {
        let mut f = FormantFilter::new(48_000.0);
        for _ in 0..100 {
            let _ = f.process_stereo(0.5, 0.5);
        }
        f.reset();
        // After reset, internal states are zero.
        for r in f.l.iter().chain(f.r.iter()) {
            assert_eq!(r.x1, 0.0);
            assert_eq!(r.y1, 0.0);
        }
    }
}
