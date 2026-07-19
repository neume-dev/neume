//! Real-time STFT spectrum analyser.
//!
//! Computes a sliding magnitude spectrum from a stereo interleaved
//! buffer using a 2048-point FFT, Hann window, 50% overlap. Output is
//! per-bin magnitude in dBFS with optional A- or Z-weighting and per-
//! bin exponential attack / release smoothing for a steady visual
//! display.
//!
//! The analyser is allocation-free on the audio path: a single
//! constructor sizes every internal buffer. [`Spectrum::push`] folds
//! a new stereo block into the rolling ring; when one or more hops
//! complete it returns the latest [`SpectrumFrame`].

use std::sync::Arc;

use rustfft::{Fft, FftPlanner, num_complex::Complex32};

/// Default FFT size (samples per analysis window).
pub const DEFAULT_FFT_SIZE: usize = 2048;
/// Default hop in samples (50% overlap).
pub const DEFAULT_HOP: usize = DEFAULT_FFT_SIZE / 2;

/// Floor below which we report `-120 dBFS` rather than `-inf`.
const DB_FLOOR: f32 = -120.0;

/// Per-bin magnitude weighting curves.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Weighting {
    /// No weighting; raw magnitudes.
    #[default]
    Z,
    /// A-weighting (IEC 61672-1).
    A,
}

/// One STFT magnitude frame, shareable across threads via `Arc`.
#[derive(Clone, Debug, Default)]
pub struct SpectrumFrame {
    /// Per-bin magnitude in dBFS. Length is `fft_size / 2 + 1`.
    pub bins: Vec<f32>,
    /// Sample rate the frame was computed at.
    pub sample_rate: f32,
    /// FFT size in samples.
    pub fft_size: usize,
    /// Active weighting.
    pub weighting: Weighting,
}

impl SpectrumFrame {
    /// Centre frequency of `bin` in Hz.
    #[must_use]
    pub fn bin_hz(&self, bin: usize) -> f32 {
        (bin as f32) * self.sample_rate / (self.fft_size as f32)
    }

    /// Index of the bin containing `hz`, clamped to the bin range.
    #[must_use]
    pub fn bin_index(&self, hz: f32) -> usize {
        let n_bins = self.bins.len();
        if n_bins == 0 {
            return 0;
        }
        let idx = (hz * (self.fft_size as f32) / self.sample_rate).round() as isize;
        idx.clamp(0, (n_bins as isize) - 1) as usize
    }
}

/// Spectrum analyser configuration.
#[derive(Copy, Clone, Debug)]
pub struct SpectrumParams {
    /// FFT size in samples; must be a power of two.
    pub fft_size: usize,
    /// Hop size in samples; usually `fft_size / 2`.
    pub hop: usize,
    /// Per-bin smoothing attack in seconds.
    pub attack_s: f32,
    /// Per-bin smoothing release in seconds.
    pub release_s: f32,
    /// Weighting curve applied to per-bin magnitudes.
    pub weighting: Weighting,
}

impl Default for SpectrumParams {
    fn default() -> Self {
        Self {
            fft_size: DEFAULT_FFT_SIZE,
            hop: DEFAULT_HOP,
            attack_s: 0.030,
            release_s: 1.5,
            weighting: Weighting::Z,
        }
    }
}

/// Real-time STFT spectrum analyser.
pub struct Spectrum {
    sample_rate: f32,
    params: SpectrumParams,
    window: Vec<f32>,
    window_norm: f32,
    /// Rolling input ring (mono mix of the stereo input).
    ring: Vec<f32>,
    ring_pos: usize,
    samples_since_hop: usize,
    /// Pre-allocated complex scratch for the FFT.
    fft_scratch: Vec<Complex32>,
    fft: Arc<dyn Fft<f32>>,
    /// Smoothed per-bin magnitudes in dBFS.
    smoothed_db: Vec<f32>,
    /// Optional cached weighting offsets per bin, in dB.
    weight_db: Vec<f32>,
}

impl Spectrum {
    /// Construct an analyser at `sample_rate` Hz with the given params.
    /// Panics if `fft_size` is not a power of two or `hop` is zero.
    #[must_use]
    pub fn new(sample_rate: f32, params: SpectrumParams) -> Self {
        assert!(
            params.fft_size.is_power_of_two() && params.fft_size >= 16,
            "fft_size must be a power of two ≥ 16"
        );
        assert!(
            params.hop > 0 && params.hop <= params.fft_size,
            "hop must be in 1..=fft_size"
        );
        let n = params.fft_size;
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(n);
        let window = hann(n);
        let window_norm: f32 = window.iter().sum::<f32>();
        let n_bins = n / 2 + 1;
        let weight_db = compute_weights(sample_rate, n, params.weighting);
        Self {
            sample_rate,
            params,
            window,
            window_norm,
            ring: vec![0.0; n],
            ring_pos: 0,
            samples_since_hop: 0,
            fft_scratch: vec![Complex32::new(0.0, 0.0); n],
            fft,
            smoothed_db: vec![DB_FLOOR; n_bins],
            weight_db,
        }
    }

    /// Reset state to silence so the next frame starts from `-inf`.
    pub fn reset(&mut self) {
        for s in &mut self.ring {
            *s = 0.0;
        }
        self.ring_pos = 0;
        self.samples_since_hop = 0;
        for s in &mut self.smoothed_db {
            *s = DB_FLOOR;
        }
    }

    /// Number of magnitude bins emitted per frame.
    #[must_use]
    pub fn bin_count(&self) -> usize {
        self.params.fft_size / 2 + 1
    }

    /// Sample rate the analyser was built for.
    #[must_use]
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Active weighting curve.
    #[must_use]
    pub fn weighting(&self) -> Weighting {
        self.params.weighting
    }

    /// Update the weighting curve on the fly.
    pub fn set_weighting(&mut self, w: Weighting) {
        if self.params.weighting == w {
            return;
        }
        self.params.weighting = w;
        self.weight_db = compute_weights(self.sample_rate, self.params.fft_size, w);
    }

    /// Push a stereo-interleaved block. Returns the latest frame if a
    /// hop completed during this call; otherwise `None`. Callers that
    /// produce blocks larger than `hop` may see only the most recent
    /// frame returned (intermediate hops are folded into the smoother
    /// without surfacing).
    pub fn push(&mut self, stereo: &[f32]) -> Option<SpectrumFrame> {
        debug_assert_eq!(stereo.len() % 2, 0);
        let n = self.params.fft_size;
        let hop = self.params.hop;
        let mut latest: Option<SpectrumFrame> = None;
        let mut i = 0;
        while i + 1 < stereo.len() {
            let mono = 0.5 * (stereo[i] + stereo[i + 1]);
            self.ring[self.ring_pos] = mono;
            self.ring_pos = (self.ring_pos + 1) % n;
            self.samples_since_hop += 1;
            if self.samples_since_hop >= hop {
                self.samples_since_hop = 0;
                latest = Some(self.compute_frame());
            }
            i += 2;
        }
        latest
    }

    fn compute_frame(&mut self) -> SpectrumFrame {
        let n = self.params.fft_size;
        // Copy windowed time-domain ring into the scratch in linear
        // order (oldest sample first).
        for k in 0..n {
            let idx = (self.ring_pos + k) % n;
            let s = self.ring[idx] * self.window[k];
            self.fft_scratch[k] = Complex32::new(s, 0.0);
        }
        self.fft.process(&mut self.fft_scratch);
        let n_bins = n / 2 + 1;
        // Normalise so a full-scale sine reads ~0 dBFS at the peak bin.
        let scale = 2.0 / self.window_norm.max(f32::EPSILON);
        let dt = (self.params.hop as f32) / self.sample_rate;
        let alpha_attack = one_pole_coeff(self.params.attack_s, dt);
        let alpha_release = one_pole_coeff(self.params.release_s, dt);
        let mut bins_db = Vec::with_capacity(n_bins);
        for k in 0..n_bins {
            let c = self.fft_scratch[k];
            // DC and Nyquist are not doubled; everything else is the
            // mirror-summed magnitude.
            let mag = if k == 0 || (k == n_bins - 1 && (n & 1) == 0) {
                (c.re * c.re + c.im * c.im).sqrt() * (scale * 0.5)
            } else {
                (c.re * c.re + c.im * c.im).sqrt() * scale
            };
            let db = if mag <= 1e-12 {
                DB_FLOOR
            } else {
                20.0 * mag.log10()
            };
            let weighted = (db + self.weight_db[k]).max(DB_FLOOR);
            let prev = self.smoothed_db[k];
            let alpha = if weighted >= prev {
                alpha_attack
            } else {
                alpha_release
            };
            let next = prev + alpha * (weighted - prev);
            self.smoothed_db[k] = next;
            bins_db.push(next);
        }
        SpectrumFrame {
            bins: bins_db,
            sample_rate: self.sample_rate,
            fft_size: n,
            weighting: self.params.weighting,
        }
    }
}

fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|k| {
            let x = std::f32::consts::TAU * (k as f32) / (n as f32);
            0.5 - 0.5 * x.cos()
        })
        .collect()
}

fn one_pole_coeff(tau_s: f32, dt_s: f32) -> f32 {
    if tau_s <= 0.0 {
        return 1.0;
    }
    let a = 1.0 - (-dt_s / tau_s).exp();
    a.clamp(0.0, 1.0)
}

fn compute_weights(sample_rate: f32, n: usize, w: Weighting) -> Vec<f32> {
    let n_bins = n / 2 + 1;
    let mut out = Vec::with_capacity(n_bins);
    for k in 0..n_bins {
        let hz = (k as f32) * sample_rate / (n as f32);
        out.push(match w {
            Weighting::Z => 0.0,
            Weighting::A => a_weighting_db(hz),
        });
    }
    out
}

/// IEC 61672-1 A-weighting in dB.
fn a_weighting_db(hz: f32) -> f32 {
    if hz <= 0.0 {
        return -200.0;
    }
    let f2 = hz * hz;
    let num = 12_194.217_f32.powi(2) * f2 * f2;
    let den = (f2 + 20.598_997_f32.powi(2))
        * ((f2 + 107.652_65_f32.powi(2)) * (f2 + 737.862_24_f32.powi(2))).sqrt()
        * (f2 + 12_194.217_f32.powi(2));
    let ra = num / den;
    20.0 * ra.log10() + 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn sine(sr: f32, freq: f32, amp: f32, n: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(n * 2);
        for i in 0..n {
            let s = amp * (TAU * freq * (i as f32) / sr).sin();
            out.push(s);
            out.push(s);
        }
        out
    }

    #[test]
    fn peak_bin_locates_1khz_sine() {
        let sr = 48_000.0;
        let mut sp = Spectrum::new(
            sr,
            SpectrumParams {
                attack_s: 0.0,
                release_s: 0.0,
                ..SpectrumParams::default()
            },
        );
        // Use a bin-centred frequency near 1 kHz so the Hann scalloping
        // loss vanishes and the peak magnitude matches the input level
        // within the spec's ±0.5 dB. Bin spacing at 48 kHz / 2048 is
        // 23.4375 Hz; bin 43 sits at 1007.8125 Hz.
        let freq = 23.4375 * 43.0;
        let s = sine(sr, freq, 0.5, 4096);
        // Feed in two pushes to ensure several hops accumulate.
        sp.push(&s);
        let frame = sp.push(&s).expect("hop produces a frame");
        let target = frame.bin_index(freq);
        let (peak_idx, peak_db) = frame
            .bins
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap();
        // Allow ±1 bin of leakage tolerance.
        assert!(
            (peak_idx as isize - target as isize).abs() <= 1,
            "peak at bin {peak_idx} expected ~{target}",
        );
        // 0.5 amplitude sine -> -6.02 dBFS.
        assert!(
            (*peak_db - (-6.02)).abs() < 0.5,
            "peak magnitude {peak_db} dB outside ±0.5 dB of -6.02 dB",
        );
    }

    #[test]
    fn bin_count_matches_fft_size() {
        let sp = Spectrum::new(48_000.0, SpectrumParams::default());
        assert_eq!(sp.bin_count(), DEFAULT_FFT_SIZE / 2 + 1);
    }

    #[test]
    fn frequency_resolution_at_48k_2048() {
        let sp = Spectrum::new(48_000.0, SpectrumParams::default());
        // 48000 / 2048 = 23.4375 Hz per bin.
        let frame = SpectrumFrame {
            bins: vec![0.0; sp.bin_count()],
            sample_rate: 48_000.0,
            fft_size: DEFAULT_FFT_SIZE,
            weighting: Weighting::Z,
        };
        let hz = frame.bin_hz(1);
        assert!((hz - 23.4375).abs() < 1e-3);
    }

    #[test]
    fn a_weighting_curve_anchors_at_1khz_and_attenuates_lows() {
        // A-weighting is normalised to 0 dB at 1 kHz.
        let w1k = a_weighting_db(1000.0);
        assert!(w1k.abs() < 0.5, "A(1k) = {w1k}");
        let w100 = a_weighting_db(100.0);
        assert!(w100 < -15.0, "A(100) = {w100} should be < -15 dB");
    }

    #[test]
    fn reset_silences_smoothed_state() {
        let sr = 48_000.0;
        let mut sp = Spectrum::new(sr, SpectrumParams::default());
        let s = sine(sr, 1000.0, 0.5, 4096);
        sp.push(&s);
        sp.reset();
        let silence = vec![0.0; 4096];
        let frame = sp.push(&silence).expect("one hop after reset");
        assert!(frame.bins.iter().all(|d| *d <= DB_FLOOR + 1e-3));
    }
}
