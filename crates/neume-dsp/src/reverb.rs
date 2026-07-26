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
    /// Per-tap FDN read length in samples (the maximum lengths from
    /// `fdn_delay` scaled by `size`).
    fdn_len: [usize; FDN_N],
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
            fdn_len: [1; FDN_N],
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
            taps[i] = line.peek(self.fdn_len[i]);
        }
        // Damp + apply feedback gain. Flush the recursive damping
        // state to zero once it decays into the denormal range so a
        // silent-input tail does not stall the FPU on denormals.
        for (i, tap) in taps.iter_mut().enumerate() {
            let damped = (1.0 - self.damp_coef) * *tap + self.damp_coef * self.damp_state[i];
            self.damp_state[i] = crate::flush_denormal(damped);
            *tap = self.damp_state[i] * self.fb_gain[i];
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
        // Scale the FDN read lengths by `size` (the precomputed lengths
        // from `fdn_delay` are the maxima at `size == 1.0`). Clamp to a
        // valid read range within the ring capacity.
        let size = p.size.clamp(0.05, 1.0);
        for i in 0..FDN_N {
            let scaled = ((fdn_delay(i) as f32) * size).round() as usize;
            self.fdn_len[i] = scaled.clamp(1, MAX_FDN_LEN);
        }
        // Per-tap feedback gain so the tail decays by 60 dB in `decay_s`.
        // gain^(decay_s * fs / delay_len_samples) = 10^(-3) -> gain
        // = 10^(-3 * delay / (decay_s * fs)). Derived from the scaled
        // read length so shorter rooms recirculate faster without
        // changing the RT60.
        for i in 0..FDN_N {
            let d = self.fdn_len[i] as f32;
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
    const DELAYS: [usize; FDN_N] = [821, 991, 1163, 1289, 1483, 1801, 2027, 2333];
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
#[allow(clippy::float_cmp)]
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
        assert!(
            peak_second_half < peak_first_half * 0.5,
            "first={peak_first_half}, second={peak_second_half}"
        );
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
    fn silent_tail_does_not_denormal() {
        // Excite the tank with an impulse, then run a long stretch of
        // silence with a short decay so the tail sinks all the way
        // through the denormal band. At no sample may any recursive
        // damping state land in the denormal range (which would stall
        // the FPU on the audio thread): the flush snaps it to exactly
        // zero instead. By the end of the run the whole tail is zero.
        let mut rv = Reverb::new(48_000.0);
        rv.set_params(ReverbParams {
            predelay_ms: 0.0,
            decay_s: 0.1,
            mix: 1.0,
            ..ReverbParams::default()
        });
        let mut l = 1.0_f32;
        let mut r = 1.0_f32;
        rv.process_frame(&mut l, &mut r);
        for _ in 0..(48_000 * 2) {
            let mut ll = 0.0_f32;
            let mut rr = 0.0_f32;
            rv.process_frame(&mut ll, &mut rr);
            // Every recursive state is either exactly zero or a normal
            // float (>= f32::MIN_POSITIVE); none sits in the denormal
            // band (0, f32::MIN_POSITIVE).
            for &s in &rv.damp_state {
                assert!(
                    s == 0.0 || s.abs() >= f32::MIN_POSITIVE,
                    "denormal damp state leaked: {s:e}"
                );
            }
        }
        // With the short decay the flush drove the tail to silence.
        for &s in &rv.damp_state {
            assert_eq!(s, 0.0, "tail state not flushed to zero: {s:e}");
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
            assert!(
                (v[i] - v0[i]).abs() < 1e-5,
                "i={i}: got {} expected {}",
                v[i],
                v0[i]
            );
        }
    }

    fn db_of(linear: f32) -> f32 {
        20.0 * linear.abs().max(1e-12).log10()
    }

    /// Render the stereo impulse response of `rv` for `n` frames.
    /// Returns (left, right) Vec<f32>.
    fn impulse_response(rv: &mut Reverb, n: usize) -> (Vec<f32>, Vec<f32>) {
        let mut ls = Vec::with_capacity(n);
        let mut rs = Vec::with_capacity(n);
        let mut l = 1.0_f32;
        let mut r = 1.0_f32;
        rv.process_frame(&mut l, &mut r);
        ls.push(l);
        rs.push(r);
        for _ in 1..n {
            let mut ll = 0.0_f32;
            let mut rr = 0.0_f32;
            rv.process_frame(&mut ll, &mut rr);
            ls.push(ll);
            rs.push(rr);
        }
        (ls, rs)
    }

    #[test]
    fn impulse_rt60_matches_configured_decay() {
        // Feed an impulse, measure RT60 from the envelope, expect it
        // to be within +/- 25% of the configured decay_s.
        let decay_s = 1.0_f32;
        let mut rv = Reverb::new(48_000.0);
        rv.set_params(ReverbParams {
            predelay_ms: 0.0,
            size: 0.6,
            decay_s,
            damping: 0.0,
            width: 1.0,
            mix: 1.0,
        });
        let n = 48_000 * 5; // 5 seconds
        let (ls, rs) = impulse_response(&mut rv, n);
        // Envelope: moving max over 100 ms (4800 sample) windows on
        // |L| + |R| sum (mono envelope).
        let win = 4_800_usize;
        let mut env = Vec::with_capacity(n / win);
        for chunk_start in (0..n).step_by(win) {
            let end = (chunk_start + win).min(n);
            let m = ls[chunk_start..end]
                .iter()
                .zip(rs[chunk_start..end].iter())
                .map(|(a, b)| a.abs().max(b.abs()))
                .fold(0.0_f32, f32::max);
            env.push(m);
        }
        let peak = env.iter().copied().fold(0.0_f32, f32::max);
        assert!(peak > 1e-6, "no impulse response, peak = {peak}");
        // Find first window where envelope falls 60 dB below peak.
        let target = peak * 10f32.powf(-60.0 / 20.0);
        let mut rt60_window: Option<usize> = None;
        for (i, &v) in env.iter().enumerate() {
            if v < target {
                rt60_window = Some(i);
                break;
            }
        }
        let rt60_window = rt60_window.expect("envelope never reached -60 dB");
        let rt60_s = (rt60_window * win) as f32 / 48_000.0;
        // within +/- 25% of decay_s
        let ratio = rt60_s / decay_s;
        assert!(
            (0.75..=1.25).contains(&ratio),
            "RT60 = {rt60_s} s, expected ~{decay_s} s (ratio {ratio})"
        );
    }

    #[test]
    fn size_changes_tail_behavior() {
        // At equal decay_s, a smaller room has shorter FDN delays, so
        // its reflections arrive and recirculate sooner: the early
        // energy centroid lands earlier. With the `size` parameter
        // discarded the two impulse responses would be identical.
        fn render(size: f32) -> (Vec<f32>, Vec<f32>) {
            let mut rv = Reverb::new(48_000.0);
            rv.set_params(ReverbParams {
                predelay_ms: 0.0,
                size,
                decay_s: 1.5,
                damping: 0.2,
                width: 1.0,
                mix: 1.0,
            });
            impulse_response(&mut rv, 48_000)
        }
        // Energy-weighted time centroid over the first `win` samples.
        fn centroid(ls: &[f32], rs: &[f32], win: usize) -> f64 {
            let mut num = 0.0_f64;
            let mut den = 0.0_f64;
            for n in 0..win {
                let e = f64::from(ls[n]) * f64::from(ls[n]) + f64::from(rs[n]) * f64::from(rs[n]);
                num += (n as f64) * e;
                den += e;
            }
            num / den.max(1e-30)
        }
        let (small_l, small_r) = render(0.3);
        let (large_l, large_r) = render(1.0);

        // The responses must actually differ (size is wired in).
        let max_diff = small_l
            .iter()
            .zip(large_l.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_diff > 1e-3,
            "size had no audible effect: max_diff = {max_diff}"
        );

        // Energy-weighted time centroid over the first 100 ms window.
        let win = 4_800; // 100 ms
        let c_small = centroid(&small_l, &small_r, win);
        let c_large = centroid(&large_l, &large_r, win);
        // A margin of 100 samples (~2 ms) is well beyond any rounding
        // noise; the measured shift is ~200 samples.
        assert!(
            c_small + 100.0 < c_large,
            "smaller room should build up earlier: c_small = {c_small}, c_large = {c_large}"
        );
    }

    #[test]
    fn predelay_silences_initial_window() {
        // predelay_ms = 50 -> first 50 ms (post-impulse) should be
        // essentially silent. Tolerance: < -60 dBFS (linear < 1e-3).
        let mut rv = Reverb::new(48_000.0);
        rv.set_params(ReverbParams {
            predelay_ms: 50.0,
            size: 0.6,
            decay_s: 1.0,
            damping: 0.4,
            width: 1.0,
            mix: 1.0,
        });
        // Feed impulse, then 50 ms minus a small guard.
        let mut l = 1.0_f32;
        let mut r = 1.0_f32;
        rv.process_frame(&mut l, &mut r);
        // Skip the first sample (impulse instant); the wet-only output
        // at that moment is zero anyway since the FDN hasn't yet seen it.
        let frames_50ms = (50.0 * 48.0) as usize; // 2400
        // Use a generous guard: check only the first 40 ms, since the
        // pre-delay rounds to integer samples and the exact boundary
        // is implementation-defined.
        let guard = (40.0 * 48.0) as usize;
        for i in 0..guard {
            let mut ll = 0.0_f32;
            let mut rr = 0.0_f32;
            rv.process_frame(&mut ll, &mut rr);
            // within -60 dBFS
            assert!(
                ll.abs() < 1e-3 && rr.abs() < 1e-3,
                "leaked at frame {i}: l={ll} r={rr}"
            );
        }
        let _ = frames_50ms;
    }

    #[test]
    fn mix_zero_is_dry_passthrough() {
        // mix = 0 -> output is exactly the input.
        let mut rv = Reverb::new(48_000.0);
        rv.set_params(ReverbParams {
            mix: 0.0,
            ..ReverbParams::default()
        });
        // Try a small handful of sample values; output must equal input.
        // within 1e-6 (floating-point).
        let cases: &[(f32, f32)] = &[(0.5, -0.3), (1.0, 1.0), (-0.7, 0.25)];
        for &(li, ri) in cases {
            let mut l = li;
            let mut r = ri;
            rv.process_frame(&mut l, &mut r);
            assert!((l - li).abs() < 1e-6, "l drift: {l} vs {li}");
            assert!((r - ri).abs() < 1e-6, "r drift: {r} vs {ri}");
        }
    }

    #[test]
    fn mix_one_is_wet_only() {
        // mix = 1: output contains no dry component. Verify by feeding
        // an impulse and confirming that at sample 0 the output is the
        // diffusion's response (not the input value 1.0 unmodified).
        // Specifically, |y[0] - 1.0| must be > 0.5 (the dry would force
        // output to exactly 1.0; any non-trivial wet path differs).
        let mut rv = Reverb::new(48_000.0);
        rv.set_params(ReverbParams {
            predelay_ms: 0.0,
            size: 0.6,
            decay_s: 1.0,
            damping: 0.4,
            width: 1.0,
            mix: 1.0,
        });
        let mut l = 1.0_f32;
        let mut r = 1.0_f32;
        rv.process_frame(&mut l, &mut r);
        // The wet-only sample 0 should not equal the dry 1.0; document
        // tolerance of >= 0.5 absolute difference.
        assert!(
            (l - 1.0).abs() > 0.5 || (r - 1.0).abs() > 0.5,
            "mix=1 output equals dry: l={l} r={r}"
        );
    }

    #[test]
    fn impulse_response_total_energy_is_bounded() {
        // The IR of a stable FDN has finite L2 energy (sum |y[n]|^2 <
        // infinity). Verify by computing energy over a long render
        // and checking the value is a finite, bounded scalar.
        let mut rv = Reverb::new(48_000.0);
        rv.set_params(ReverbParams {
            predelay_ms: 0.0,
            size: 0.6,
            decay_s: 1.5,
            damping: 0.4,
            width: 1.0,
            mix: 1.0,
        });
        let n = 48_000 * 6; // 6 s, well past 3x decay
        let (ls, rs) = impulse_response(&mut rv, n);
        let energy: f64 = ls
            .iter()
            .zip(rs.iter())
            .map(|(a, b)| f64::from(*a) * f64::from(*a) + f64::from(*b) * f64::from(*b))
            .sum();
        // Documented bound: energy is finite (< 1e6 is a generous
        // ceiling; a unit impulse through a -60 dB tail should be O(N)
        // with N small).
        assert!(energy.is_finite(), "energy non-finite: {energy}");
        assert!(energy < 1.0e6, "energy too large (unstable?): {energy}");
        let _ = db_of(0.0);
    }

    #[test]
    fn stereo_decorrelation_left_differs_from_right() {
        // Mono impulse in: left and right outputs should differ
        // (otherwise the reverb has no stereo image). We compute the
        // normalised cross-correlation over the first ~1 s and assert
        // it's strictly less than 1.0.
        let mut rv = Reverb::new(48_000.0);
        rv.set_params(ReverbParams {
            predelay_ms: 0.0,
            size: 0.6,
            decay_s: 1.0,
            damping: 0.2,
            width: 1.0,
            mix: 1.0,
        });
        let n = 48_000;
        let (ls, rs) = impulse_response(&mut rv, n);
        let dot: f64 = ls
            .iter()
            .zip(rs.iter())
            .map(|(a, b)| f64::from(*a) * f64::from(*b))
            .sum();
        let nl: f64 = ls.iter().map(|a| f64::from(*a) * f64::from(*a)).sum();
        let nr: f64 = rs.iter().map(|a| f64::from(*a) * f64::from(*a)).sum();
        let denom = (nl * nr).sqrt().max(1e-30);
        let xcorr = dot / denom;
        // within (-1, 1) strict; with decorrelation we want xcorr < 0.99.
        assert!(xcorr < 0.99, "L/R too similar: xcorr = {xcorr}");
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
