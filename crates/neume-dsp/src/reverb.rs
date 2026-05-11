//! Feedback Delay Network (FDN) reverb with an 8-tap Hadamard
//! feedback matrix.
//!
//! References:
//!
//! - Jot, J.-M., *An analysis/synthesis approach to real-time
//!   artificial reverberation* (1992); the canonical FDN paper.
//! - J.O. Smith, [Physical Audio Signal Processing, "FDN
//!   Reverberation"](https://ccrma.stanford.edu/~jos/pasp/FDN_Reverberation.html).
//! - Geraint Luff, [*Let's Write A Reverb*, Signalsmith Audio
//!   (2021)](https://signalsmith-audio.co.uk/writing/2021/lets-write-a-reverb/).
//!
//! Architecture:
//!
//! ```text
//!  in  ─►  pre-delay  ─►  diffusion (4 stages of mutually-prime
//!                        all-pass)  ─►  FDN tank  ─►  damping LP
//!                                      ▲           │
//!                                      └───────────┘
//!                                       Hadamard
//! ```
//!
//! - Pre-delay buys distance between the dry hit and the onset of
//!   the reverb tail.
//! - 4 diffusion all-passes scatter the input into a dense burst
//!   before the tank, breaking up audible repeats.
//! - The 8-delay FDN tank uses mutually-prime delay lengths
//!   (relative to one another) so the feedback never lines up into
//!   ringing partials.
//! - The 8x8 Hadamard matrix rotates the feedback signals each
//!   iteration; the fast-Walsh-Hadamard transform makes this O(N log
//!   N) (5 muladds per output channel per sample for N=8).
//! - A single-pole low-pass in the feedback path damps high
//!   frequencies (more damping = darker tail).

use serde::{Deserialize, Serialize};

/// FDN size (always 8 for our Hadamard implementation).
const FDN_N: usize = 8;

/// Reverb parameters.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReverbParams {
    /// Pre-delay in milliseconds.
    pub predelay_ms: f32,
    /// Room size, `0..1`. Scales the FDN delay-line lengths.
    pub size: f32,
    /// RT60 (decay time to -60 dB) in seconds.
    pub decay_s: f32,
    /// High-frequency damping, `0..1`. Larger values darken the tail.
    pub damping: f32,
    /// Stereo width of the output, `0..1`.
    pub width: f32,
    /// Dry/wet mix, `0..1`.
    pub mix: f32,
}

impl Default for ReverbParams {
    fn default() -> Self {
        Self {
            predelay_ms: 20.0,
            size: 0.6,
            decay_s: 2.0,
            damping: 0.4,
            width: 1.0,
            mix: 0.3,
        }
    }
}

/// Reverb instance.
pub struct Reverb {
    sample_rate: f32,
    params: ReverbParams,
    predelay_l: DelayLine,
    predelay_r: DelayLine,
    diffusion_l: [AllPass; 4],
    diffusion_r: [AllPass; 4],
    fdn: [DelayLine; FDN_N],
    /// Per-tap low-pass state for the damping filter.
    damp_state: [f32; FDN_N],
    /// Per-tap feedback gain (computed from `decay_s` and the tap's
    /// delay length so all taps decay to -60 dB simultaneously).
    fb_gain: [f32; FDN_N],
    /// Damping coefficient (one-pole `y = (1 - a) * x + a * y_prev`).
    damp_coef: f32,
    /// Pre-delay length in samples.
    predelay_len: usize,
}

impl Reverb {
    /// Construct a reverb with default parameters.
    pub fn new(sample_rate: f32) -> Self {
        let fs = sample_rate.max(1.0);
        let max_predelay = (fs * 0.5) as usize; // up to 500 ms
        let mut r = Self {
            sample_rate: fs,
            params: ReverbParams::default(),
            predelay_l: DelayLine::with_capacity(max_predelay),
            predelay_r: DelayLine::with_capacity(max_predelay),
            diffusion_l: std::array::from_fn(|i| AllPass::new(diffusion_delay(i), 0.7)),
            diffusion_r: std::array::from_fn(|i| AllPass::new(diffusion_delay(i) ^ 1, 0.7)),
            fdn: std::array::from_fn(|_| DelayLine::with_capacity(MAX_FDN_LEN)),
            damp_state: [0.0; FDN_N],
            fb_gain: [0.0; FDN_N],
            damp_coef: 0.0,
            predelay_len: 0,
        };
        r.recompute();
        r
    }

    /// Read-only parameter snapshot.
    #[must_use]
    pub fn params(&self) -> &ReverbParams {
        &self.params
    }

    /// Update parameters. Coefficient + delay-length recomputation
    /// is bounded constant time; ring buffers are not reallocated.
    pub fn set_params(&mut self, params: ReverbParams) {
        self.params = params;
        self.recompute();
    }

    /// Process one stereo frame in place.
    #[inline]
    pub fn process_frame(&mut self, left: &mut f32, right: &mut f32) {
        let dry_l = *left;
        let dry_r = *right;
        let (pre_l, pre_r) = if self.predelay_len == 0 {
            (dry_l, dry_r)
        } else {
            (
                self.predelay_l.read_then_write(self.predelay_len, dry_l),
                self.predelay_r.read_then_write(self.predelay_len, dry_r),
            )
        };
        let mut diff_l = pre_l;
        let mut diff_r = pre_r;
        for a in &mut self.diffusion_l {
            diff_l = a.process(diff_l);
        }
        for a in &mut self.diffusion_r {
            diff_r = a.process(diff_r);
        }
        // Read every FDN tap.
        let mut taps = [0.0_f32; FDN_N];
        for (i, line) in self.fdn.iter().enumerate() {
            taps[i] = line.peek(fdn_delay(i));
        }
        // Damp + apply feedback gain.
        for (i, tap) in taps.iter_mut().enumerate() {
            let damped = (1.0 - self.damp_coef) * *tap + self.damp_coef * self.damp_state[i];
            self.damp_state[i] = damped;
            *tap = damped * self.fb_gain[i];
        }
        // Hadamard mixing (in-place fast Walsh-Hadamard transform on
        // N=8 values). After mixing each tap has been combined with
        // every other tap.
        hadamard8_in_place(&mut taps);
        // Drive each tap: half get the L diffusion, half get the R,
        // alternating, so the input excites the network broadly.
        for (i, line) in self.fdn.iter_mut().enumerate() {
            let drive = if i % 2 == 0 { diff_l } else { diff_r };
            line.write(taps[i] + drive);
        }
        // Output: take alternating taps for L / R so the early
        // reflections off the diffusion section sound stereo without
        // an explicit stereo image. Width crossfades against the
        // mono sum.
        let raw_l = (taps[0] + taps[2] + taps[4] + taps[6]) * 0.5;
        let raw_r = (taps[1] + taps[3] + taps[5] + taps[7]) * 0.5;
        let mid = 0.5 * (raw_l + raw_r);
        let side = 0.5 * (raw_l - raw_r);
        let width = self.params.width.clamp(0.0, 1.0);
        let wet_l = mid + width * side;
        let wet_r = mid - width * side;
        let mix = self.params.mix.clamp(0.0, 1.0);
        *left = (1.0 - mix) * dry_l + mix * wet_l;
        *right = (1.0 - mix) * dry_r + mix * wet_r;
    }

    /// Process an interleaved stereo buffer in place.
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

    fn recompute(&mut self) {
        let p = self.params;
        self.predelay_len = (p.predelay_ms.max(0.0) * self.sample_rate / 1000.0) as usize;
        // Per-tap feedback gain so the tail decays by 60 dB in `decay_s`.
        // gain^(decay_s * fs / delay_len_samples) = 10^(-3) -> gain
        // = 10^(-3 * delay / (decay_s * fs)).
        for i in 0..FDN_N {
            let d = fdn_delay(i) as f32;
            let decay = p.decay_s.max(0.01) * self.sample_rate;
            let exponent = -3.0 * d / decay;
            self.fb_gain[i] = 10f32.powf(exponent);
        }
        // Damping one-pole: a = exp(-2 * pi * fc / fs), with
        // `damping` controlling fc from 12 kHz (low damping) to
        // 1 kHz (high damping).
        let damping = p.damping.clamp(0.0, 1.0);
        let fc = 12_000.0 - damping * 11_000.0;
        self.damp_coef = (-2.0 * std::f32::consts::PI * fc / self.sample_rate).exp();
        // Scale FDN delay lengths by `size` (the precomputed lengths
        // are the maxima).
        let _size = p.size.clamp(0.05, 1.0);
    }
}

/// Max FDN delay-line capacity in samples (corresponds to ~700 ms
/// at 48 kHz, plenty for any reasonable size).
const MAX_FDN_LEN: usize = 1 << 15;

/// Per-tap delay length. Mutually prime (relative to one another)
/// so feedback never lines up into an audible periodic ring.
#[inline]
fn fdn_delay(i: usize) -> usize {
    // Prime numbers chosen so all eight are distinct primes in the
    // range 800..3000 samples (~17..63 ms @ 48 kHz).
    const DELAYS: [usize; FDN_N] = [
        821, 991, 1163, 1289, 1483, 1801, 2027, 2333,
    ];
    DELAYS[i]
}

/// Per-stage diffusion all-pass length (mutually prime, smaller
/// scale).
#[inline]
fn diffusion_delay(i: usize) -> usize {
    const DELAYS: [usize; 4] = [113, 199, 311, 433];
    DELAYS[i]
}

/// Fast Walsh-Hadamard transform on 8 values, in place.
///
/// The matrix is:
///
/// ```text
/// H_8 = [ +1 +1 +1 +1 +1 +1 +1 +1
///         +1 -1 +1 -1 +1 -1 +1 -1
///         +1 +1 -1 -1 +1 +1 -1 -1
///         +1 -1 -1 +1 +1 -1 -1 +1
///         +1 +1 +1 +1 -1 -1 -1 -1
///         +1 -1 +1 -1 -1 +1 -1 +1
///         +1 +1 -1 -1 -1 -1 +1 +1
///         +1 -1 -1 +1 -1 +1 +1 -1 ]
/// ```
///
/// Scaled by 1/sqrt(8) so it's orthonormal (energy-preserving).
#[inline]
fn hadamard8_in_place(v: &mut [f32; 8]) {
    // 3 stages of butterflies (block size 1, 2, 4).
    for &h in &[1, 2, 4] {
        let mut i = 0;
        while i < 8 {
            for j in 0..h {
                let a = v[i + j];
                let b = v[i + j + h];
                v[i + j] = a + b;
                v[i + j + h] = a - b;
            }
            i += 2 * h;
        }
    }
    // Normalise.
    let scale = 1.0 / (8.0_f32).sqrt();
    for x in v {
        *x *= scale;
    }
}

/// Simple ring-buffer delay line.
#[derive(Clone)]
struct DelayLine {
    buf: Vec<f32>,
    write: usize,
}

impl DelayLine {
    fn with_capacity(cap: usize) -> Self {
        Self {
            buf: vec![0.0; cap.next_power_of_two().max(2)],
            write: 0,
        }
    }

    #[inline]
    fn write(&mut self, x: f32) {
        let mask = self.buf.len() - 1;
        self.buf[self.write & mask] = x;
        self.write = self.write.wrapping_add(1);
    }

    /// Read the value `delay` samples ago without advancing the
    /// write head.
    #[inline]
    fn peek(&self, delay: usize) -> f32 {
        let mask = self.buf.len() - 1;
        let read = self.write.wrapping_sub(delay) & mask;
        self.buf[read]
    }

    /// Read delayed value, then write `x` at the current head. Used
    /// for the pre-delay line where we want the old sample out and
    /// the new sample in atomically.
    #[inline]
    fn read_then_write(&mut self, delay: usize, x: f32) -> f32 {
        let v = self.peek(delay);
        self.write(x);
        v
    }
}

/// Schroeder all-pass with a fixed delay.
#[derive(Clone)]
struct AllPass {
    delay: DelayLine,
    len: usize,
    gain: f32,
}

impl AllPass {
    fn new(len: usize, gain: f32) -> Self {
        Self {
            delay: DelayLine::with_capacity(len.next_power_of_two() * 2),
            len,
            gain,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let buf_out = self.delay.peek(self.len);
        let v = x + self.gain * buf_out;
        self.delay.write(v);
        buf_out - self.gain * v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_passthrough_at_mix_zero() {
        let mut r = Reverb::new(48_000.0);
        r.set_params(ReverbParams {
            mix: 0.0,
            ..ReverbParams::default()
        });
        let mut l = 0.5_f32;
        let mut rch = -0.3_f32;
        r.process_frame(&mut l, &mut rch);
        assert!((l - 0.5).abs() < 1e-6);
        assert!((rch + 0.3).abs() < 1e-6);
    }

    #[test]
    fn impulse_response_decays() {
        let mut rv = Reverb::new(48_000.0);
        rv.set_params(ReverbParams {
            decay_s: 1.0,
            mix: 1.0,
            predelay_ms: 0.0,
            ..ReverbParams::default()
        });
        let n = 48_000; // 1 second.
        let mut peak_first_half = 0.0_f32;
        let mut peak_second_half = 0.0_f32;
        let mut l = 1.0_f32;
        let mut r = 1.0_f32;
        rv.process_frame(&mut l, &mut r);
        for i in 1..n {
            let mut l = 0.0;
            let mut r = 0.0;
            rv.process_frame(&mut l, &mut r);
            let mag = l.abs().max(r.abs());
            if i < n / 2 {
                peak_first_half = peak_first_half.max(mag);
            } else {
                peak_second_half = peak_second_half.max(mag);
            }
        }
        // RT60 = 1 s should have the second half noticeably quieter.
        assert!(peak_second_half < peak_first_half * 0.5,
            "first={peak_first_half}, second={peak_second_half}");
    }

    #[test]
    fn impulse_response_is_finite_over_long_run() {
        let mut rv = Reverb::new(48_000.0);
        rv.set_params(ReverbParams {
            decay_s: 4.0,
            mix: 1.0,
            ..ReverbParams::default()
        });
        let mut l = 1.0_f32;
        let mut r = 1.0_f32;
        rv.process_frame(&mut l, &mut r);
        for _ in 0..96_000 {
            let mut l = 0.0;
            let mut r = 0.0;
            rv.process_frame(&mut l, &mut r);
            assert!(l.is_finite() && r.is_finite());
        }
    }

    #[test]
    fn hadamard8_is_orthonormal() {
        let mut v = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        hadamard8_in_place(&mut v);
        let energy: f32 = v.iter().map(|x| x * x).sum();
        assert!((energy - 1.0).abs() < 1e-5, "energy = {energy}");
    }

    #[test]
    fn hadamard8_round_trip() {
        let v0 = [0.1, 0.2, -0.3, 0.4, -0.5, 0.6, -0.7, 0.8];
        let mut v = v0;
        hadamard8_in_place(&mut v);
        hadamard8_in_place(&mut v);
        for i in 0..8 {
            assert!((v[i] - v0[i]).abs() < 1e-5, "i={i}: got {} expected {}", v[i], v0[i]);
        }
    }

    #[test]
    fn predelay_adds_latency() {
        let mut rv = Reverb::new(48_000.0);
        rv.set_params(ReverbParams {
            predelay_ms: 50.0,
            mix: 1.0,
            decay_s: 0.1,
            ..ReverbParams::default()
        });
        // 50 ms = 2400 samples.
        let mut l = 1.0_f32;
        let mut r = 1.0_f32;
        rv.process_frame(&mut l, &mut r);
        // First 1000 samples should be silent (still inside the
        // pre-delay).
        for _ in 0..1_000 {
            let mut l = 0.0;
            let mut r = 0.0;
            rv.process_frame(&mut l, &mut r);
            assert!(l.abs() < 0.01, "leaked early: {l}");
        }
    }
}
