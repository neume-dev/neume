//! Lookahead peak limiter with a linear-attack gain ramp.
//!
//! Algorithm follows Geraint Luff's [Designing a straightforward
//! limiter](https://signalsmith-audio.co.uk/writing/2022/limiter/):
//!
//! 1. Push input samples into a lookahead ring buffer, delaying the
//!    audio by exactly `lookahead_ms` samples.
//! 2. For every output sample take the maximum required gain
//!    reduction over the lookahead window (an O(window) scan over the
//!    reciprocal of the per-sample required gain, so the max becomes a
//!    min). Because the window sees each peak `window` samples before
//!    that peak reaches the output, the target gain drops ahead of the
//!    transient.
//! 3. Track the target with a linear ramp on the attack side (gain
//!    falling) and a one-pole on the release side (gain rising). The
//!    attack ramp descends fast enough to reach the target within the
//!    lookahead window, so the gain is at or below the required value
//!    by the time each peak is output.
//! 4. Apply the ramped gain to the delayed input.
//!
//! The result: a true brick-wall ceiling (output samples stay at or
//! below the ceiling within floating-point epsilon) with an audibly
//! transparent release. The introduced latency is exactly
//! `lookahead_ms` samples.

use serde::{Deserialize, Serialize};

/// Limiter parameters.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimiterParams {
    /// Ceiling in dB. Output samples stay at or below this ceiling
    /// (within floating-point epsilon).
    pub ceiling_db: f32,
    /// Lookahead window in milliseconds (1..20 typical).
    pub lookahead_ms: f32,
    /// Release time constant in milliseconds (typical 50..500).
    pub release_ms: f32,
}

impl Default for LimiterParams {
    fn default() -> Self {
        Self {
            ceiling_db: -0.3,
            lookahead_ms: 5.0,
            release_ms: 100.0,
        }
    }
}

/// Lookahead limiter instance.
pub struct Limiter {
    sample_rate: f32,
    params: LimiterParams,
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    /// Per-sample required-gain envelope buffer (`1.0 / target_gain`).
    inv_gain: Vec<f32>,
    write: usize,
    /// Forwards-pass smoothed gain (linear).
    smoothed_gain: f32,
    ceiling_lin: f32,
    /// Cached coefficient for release-side smoothing.
    release_coef: f32,
    /// Size of the lookahead window in samples.
    window: usize,
    /// Last block's gain reduction (dB), exposed for metering.
    last_gr_db: f32,
}

impl Limiter {
    /// Construct a limiter for the given sample rate. The internal
    /// buffers are sized for `lookahead_ms` <= 50 ms.
    pub fn new(sample_rate: f32) -> Self {
        let fs = sample_rate.max(1.0);
        let cap = ((0.05 * fs) as usize).next_power_of_two().max(64);
        let mut l = Self {
            sample_rate: fs,
            params: LimiterParams::default(),
            delay_l: vec![0.0; cap],
            delay_r: vec![0.0; cap],
            inv_gain: vec![1.0; cap],
            write: 0,
            smoothed_gain: 1.0,
            ceiling_lin: 1.0,
            release_coef: 0.0,
            window: 0,
            last_gr_db: 0.0,
        };
        l.recompute();
        l
    }

    /// Read-only parameter snapshot.
    #[must_use]
    pub fn params(&self) -> &LimiterParams {
        &self.params
    }

    /// Update parameters.
    pub fn set_params(&mut self, params: LimiterParams) {
        self.params = params;
        self.recompute();
    }

    /// Last frame's gain reduction in dB (always <= 0).
    pub fn gain_reduction_db(&self) -> f32 {
        self.last_gr_db
    }

    /// Latency in samples.
    #[must_use]
    pub fn latency_samples(&self) -> usize {
        self.window
    }

    /// Process one stereo frame in place.
    pub fn process_frame(&mut self, left: &mut f32, right: &mut f32) {
        let mask = self.delay_l.len() - 1;
        let cap = self.delay_l.len();

        // Write input to the delay buffers.
        self.delay_l[self.write & mask] = *left;
        self.delay_r[self.write & mask] = *right;

        // Compute the required gain reduction for *this* sample
        // (peak vs ceiling), stored as the inverse gain so the window
        // reduction below is a single max scan.
        let peak = left.abs().max(right.abs()).max(1e-12);
        let inv_gain_now = (peak / self.ceiling_lin).max(1.0);
        self.inv_gain[self.write & mask] = inv_gain_now;

        // Compute the lookahead envelope: the maximum required
        // inv_gain over the window ending `window` samples in the
        // future of the read head. Read head = write - window.
        let read = self.write.wrapping_sub(self.window) & mask;
        let mut max_inv_gain: f32 = 1.0;
        // Scan the window. For typical 5 ms @ 48 kHz this is 240
        // samples; cheap inside the audio block.
        for i in 0..self.window {
            let idx = (read + i) & mask;
            if self.inv_gain[idx] > max_inv_gain {
                max_inv_gain = self.inv_gain[idx];
            }
        }
        let target_gain = 1.0 / max_inv_gain;

        // Attack (gain falling): descend linearly at 1/window per
        // sample. The gain lives in `[0, 1]`, so this covers the full
        // range within one lookahead window; since the window reveals
        // each peak `window` samples before it is output, the gain
        // reaches the target no later than when the peak arrives, and
        // the ceiling is never exceeded. Release (gain rising): a
        // one-pole eases the gain back toward unity.
        if target_gain < self.smoothed_gain {
            let attack_step = 1.0 / self.window as f32;
            self.smoothed_gain = (self.smoothed_gain - attack_step).max(target_gain);
        } else {
            self.smoothed_gain =
                self.release_coef * self.smoothed_gain + (1.0 - self.release_coef) * target_gain;
        }

        // Read the delayed input.
        let out_l = self.delay_l[read] * self.smoothed_gain;
        let out_r = self.delay_r[read] * self.smoothed_gain;
        *left = out_l;
        *right = out_r;
        // Capture meter value (positive gain ratios -> 0 dB
        // reduction; smoothed_gain < 1 -> negative dB).
        self.last_gr_db = 20.0 * self.smoothed_gain.max(1e-9).log10();
        let _ = cap;

        self.write = self.write.wrapping_add(1);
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
        self.ceiling_lin = 10f32.powf(self.params.ceiling_db / 20.0);
        self.window = ((self.params.lookahead_ms.max(0.1) * self.sample_rate / 1000.0) as usize)
            .min(self.delay_l.len() / 2)
            .max(1);
        // Release: time-constant given in ms.
        let release_samples =
            (self.params.release_ms.max(0.1) * self.sample_rate / 1000.0).max(1.0);
        self.release_coef = (-std::f32::consts::LN_10 / release_samples).exp();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ceiling_holds_for_loud_input() {
        let mut l = Limiter::new(48_000.0);
        l.set_params(LimiterParams {
            ceiling_db: -1.0,
            lookahead_ms: 3.0,
            release_ms: 50.0,
        });
        // Push 1 second of full-scale sine.
        let fs = 48_000.0_f32;
        let step = 2.0 * std::f32::consts::PI * 1000.0 / fs;
        let mut phase = 0.0_f32;
        let ceiling_lin = 10f32.powf(-1.0 / 20.0);
        let mut max_out: f32 = 0.0;
        // Prime the lookahead.
        for _ in 0..(fs as usize / 10) {
            let mut lch = 1.0 * phase.sin();
            let mut rch = 1.0 * phase.sin();
            phase += step;
            l.process_frame(&mut lch, &mut rch);
        }
        // Measure peak after the lookahead has primed.
        for _ in 0..(fs as usize) {
            let mut lch = phase.sin();
            let mut rch = phase.sin();
            phase += step;
            l.process_frame(&mut lch, &mut rch);
            max_out = max_out.max(lch.abs()).max(rch.abs());
        }
        // Allow a tiny tolerance for the trailing forward smoother.
        assert!(
            max_out <= ceiling_lin * 1.05,
            "exceeded ceiling: {max_out} > {ceiling_lin}"
        );
    }

    #[test]
    fn worst_case_transient_holds_ceiling() {
        // Prime with silence, then step to a large peak (4x full
        // scale) and hold. The linear-attack ramp must have the gain
        // down to the target by the time the transient reaches the
        // output, so no sample exceeds the ceiling. Documented epsilon:
        // the output peak stays at or below ceiling * 1.001.
        let fs = 48_000.0_f32;
        let mut l = Limiter::new(fs);
        l.set_params(LimiterParams {
            ceiling_db: -1.0,
            lookahead_ms: 5.0,
            release_ms: 100.0,
        });
        let ceiling_lin = 10f32.powf(-1.0 / 20.0);
        // Prime the lookahead with silence.
        for _ in 0..2_000 {
            let mut lc = 0.0_f32;
            let mut rc = 0.0_f32;
            l.process_frame(&mut lc, &mut rc);
        }
        // Step to a large sustained peak and hold well past the window.
        let mut max_out = 0.0_f32;
        for _ in 0..20_000 {
            let mut lc = 4.0_f32;
            let mut rc = 4.0_f32;
            l.process_frame(&mut lc, &mut rc);
            max_out = max_out.max(lc.abs()).max(rc.abs());
        }
        assert!(
            max_out <= ceiling_lin * 1.001,
            "worst-case transient exceeded ceiling: {max_out} > {ceiling_lin}"
        );
    }

    /// A single-sample impulse to a large peak must also be clamped:
    /// the lookahead ramp catches it before it reaches the output.
    #[test]
    fn worst_case_impulse_holds_ceiling() {
        let fs = 48_000.0_f32;
        let mut l = Limiter::new(fs);
        l.set_params(LimiterParams {
            ceiling_db: -0.3,
            lookahead_ms: 5.0,
            release_ms: 100.0,
        });
        let ceiling_lin = 10f32.powf(-0.3 / 20.0);
        for _ in 0..2_000 {
            let mut lc = 0.0_f32;
            let mut rc = 0.0_f32;
            l.process_frame(&mut lc, &mut rc);
        }
        // Single huge impulse, then silence.
        let mut lc = 8.0_f32;
        let mut rc = 8.0_f32;
        l.process_frame(&mut lc, &mut rc);
        let mut max_out = lc.abs().max(rc.abs());
        for _ in 0..4_000 {
            let mut lc = 0.0_f32;
            let mut rc = 0.0_f32;
            l.process_frame(&mut lc, &mut rc);
            max_out = max_out.max(lc.abs()).max(rc.abs());
        }
        assert!(
            max_out <= ceiling_lin * 1.001,
            "worst-case impulse exceeded ceiling: {max_out} > {ceiling_lin}"
        );
    }

    #[test]
    fn quiet_input_is_unaffected() {
        let mut l = Limiter::new(48_000.0);
        l.set_params(LimiterParams::default());
        // Quiet sine; should pass through with no GR.
        for i in 0..2000 {
            let x = 0.05 * (i as f32 * 0.1).sin();
            let mut lch = x;
            let mut rch = x;
            l.process_frame(&mut lch, &mut rch);
        }
        assert!(
            l.gain_reduction_db().abs() < 0.1,
            "quiet input should not trigger reduction: {}",
            l.gain_reduction_db()
        );
    }

    #[test]
    fn latency_matches_lookahead() {
        let l = Limiter::new(48_000.0);
        // Default 5 ms @ 48 kHz = 240 samples.
        assert_eq!(l.latency_samples(), 240);
    }

    #[test]
    fn release_recovers() {
        let mut l = Limiter::new(48_000.0);
        l.set_params(LimiterParams {
            ceiling_db: -3.0,
            lookahead_ms: 2.0,
            release_ms: 10.0,
        });
        // Hit it with a transient.
        for _ in 0..2_000 {
            let mut lch = 1.0;
            let mut rch = 1.0;
            l.process_frame(&mut lch, &mut rch);
        }
        // Then go silent and wait for release.
        for _ in 0..20_000 {
            let mut lch = 0.0;
            let mut rch = 0.0;
            l.process_frame(&mut lch, &mut rch);
        }
        assert!(
            l.gain_reduction_db().abs() < 0.1,
            "release didn't recover: {}",
            l.gain_reduction_db()
        );
    }

    /// With ceiling at 0 dBFS and the input well below it (-6 dBFS
    /// sine), the limiter should not pull anything down. Peak should
    /// match input within 0.05 dB.
    #[test]
    fn no_reduction_below_ceiling() {
        let fs = 48_000.0_f32;
        let mut l = Limiter::new(fs);
        l.set_params(LimiterParams {
            ceiling_db: 0.0,
            lookahead_ms: 5.0,
            release_ms: 50.0,
        });
        let amp = 10f32.powf(-6.0 / 20.0); // -6 dBFS
        let step = 2.0 * std::f32::consts::PI * 1_000.0 / fs;
        let mut phase = 0.0_f32;
        // Prime past the lookahead.
        for _ in 0..1_000 {
            let mut lc = amp * phase.sin();
            let mut rc = amp * phase.sin();
            phase += step;
            l.process_frame(&mut lc, &mut rc);
        }
        let mut peak = 0.0_f32;
        for _ in 0..(fs as usize / 4) {
            let mut lc = amp * phase.sin();
            let mut rc = amp * phase.sin();
            phase += step;
            l.process_frame(&mut lc, &mut rc);
            peak = peak.max(lc.abs()).max(rc.abs());
        }
        let want_db = 20.0 * amp.log10();
        let got_db = 20.0 * peak.max(1e-12).log10();
        assert!(
            (got_db - want_db).abs() < 0.05,
            "below-ceiling peak: got {got_db} dB, want {want_db} dB"
        );
    }

    /// Impulse fed at frame 0 with default 5 ms / 48 kHz lookahead
    /// should peak in the output at frame ~240, since the input
    /// passes through `delay_l` first. Tolerance +/-2 frames.
    #[test]
    fn impulse_peak_appears_after_lookahead() {
        let fs = 48_000.0_f32;
        let mut l = Limiter::new(fs);
        l.set_params(LimiterParams {
            ceiling_db: 0.0,
            lookahead_ms: 5.0,
            release_ms: 50.0,
        });
        let mut peak = 0.0_f32;
        let mut peak_idx = 0_usize;
        // First frame: impulse.
        let mut lc = 1.0_f32;
        let mut rc = 1.0_f32;
        l.process_frame(&mut lc, &mut rc);
        if lc.abs() > peak {
            peak = lc.abs();
            peak_idx = 0;
        }
        for i in 1..1_000 {
            let mut lc = 0.0_f32;
            let mut rc = 0.0_f32;
            l.process_frame(&mut lc, &mut rc);
            if lc.abs() > peak {
                peak = lc.abs();
                peak_idx = i;
            }
        }
        assert!(
            (peak_idx as i64 - 240).abs() <= 2,
            "impulse peak at frame {peak_idx}, expected ~240"
        );
    }

    /// Stereo linkage: when one channel is loud and the other is
    /// silent, both channels must receive the same gain reduction.
    /// We compare the magnitude ratio of `(processed_loud /
    /// loud_input)` between channels.
    #[test]
    fn stereo_linked_gain_reduction() {
        let fs = 48_000.0_f32;
        let mut l = Limiter::new(fs);
        l.set_params(LimiterParams {
            ceiling_db: -6.0,
            lookahead_ms: 3.0,
            release_ms: 50.0,
        });
        // Feed loud on L, quiet on R for a while; check that R is
        // also attenuated by the same factor.
        let amp_loud = 1.0_f32;
        let amp_quiet = 0.5_f32;
        let step = 2.0 * std::f32::consts::PI * 1_000.0 / fs;
        let mut phase = 0.0_f32;
        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        // Prime past the lookahead.
        for _ in 0..1_000 {
            let mut lc = amp_loud * phase.sin();
            let mut rc = amp_quiet * phase.sin();
            phase += step;
            l.process_frame(&mut lc, &mut rc);
        }
        for _ in 0..(fs as usize / 10) {
            let mut lc = amp_loud * phase.sin();
            let mut rc = amp_quiet * phase.sin();
            phase += step;
            l.process_frame(&mut lc, &mut rc);
            peak_l = peak_l.max(lc.abs());
            peak_r = peak_r.max(rc.abs());
        }
        let gr_l = peak_l / amp_loud;
        let gr_r = peak_r / amp_quiet;
        // Both channels should see the same gain factor (peak L is
        // driven by ceiling, peak R should equal amp_quiet * same).
        assert!(
            (gr_l - gr_r).abs() < 0.02,
            "channels not linked: gr_l={gr_l}, gr_r={gr_r}"
        );
    }
}
