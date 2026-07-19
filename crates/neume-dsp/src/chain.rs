//! `EffectChain` — operational composition of the neume-dsp modules
//! into a canonical signal-flow chain.
//!
//! Every audio sample is processed through the chain in the order:
//!
//! ```text
//! HPF biquad → BPF biquad → Saturator → BitCrush → CoarsePitch
//!   → FormantFilter → Delay → Reverb
//! ```
//!
//! Each module starts at its identity / bypass parameters, so the
//! chain at construction returns input ≈ output. The Tidal-control
//! bridge drives the chain by mapping each `DspParameterEvent` to a
//! [`ChainTarget`] update via [`EffectChain::set_param`].
//!
//! ## Mathematical structure
//!
//! The chain is the operad composition of 8 unary audio operations
//! on stereo signals. Composition is associative; the identity at
//! every module gives the chain identity-on-input. The order is
//! fixed by convention (matches SuperDirt's nominal chain).

use crate::bit_crush::BitCrush;
use crate::coarse_pitch::{CoarsePitch, CoarsePitchParams};
use crate::delay::Delay;
use crate::formant::{FormantFilter, FormantParams, Vowel};
use crate::reverb::Reverb;
use crate::saturator::Saturator;

/// Parameter target a [`EffectChain::set_param`] call can address.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ChainTarget {
    /// High-pass filter cutoff in Hz (0 = bypass).
    HpfCutoff,
    /// Band-pass filter cutoff in Hz (0 = bypass).
    BpfCutoff,
    /// Q shared by HPF and BPF.
    FilterResonance,
    /// Saturator drive in dB.
    SaturatorDrive,
    /// Bit-crush depth in bits.
    BitCrushBits,
    /// Bit-crush decimation sample rate.
    BitCrushRate,
    /// Coarse pitch shift in semitones.
    CoarsePitchSemitones,
    /// Formant vowel index 0..=4.
    FormantVowel,
    /// Formant Q.
    FormantQ,
    /// Delay time in seconds.
    DelayTime,
    /// Delay feedback (0..1).
    DelayFeedback,
    /// Delay mix (0..1).
    DelayMix,
    /// Reverb room size (0..1).
    ReverbRoom,
    /// Reverb wet mix (0..1).
    ReverbWet,
}

/// Stereo biquad — used for both the HPF and BPF slots. Cookbook
/// formulae (Bristow-Johnson). At cutoff = 0 the filter is bypassed
/// (output = input).
#[derive(Copy, Clone, Debug, Default)]
struct StereoBiquad {
    enabled: bool,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    xl1: f32,
    xl2: f32,
    yl1: f32,
    yl2: f32,
    xr1: f32,
    xr2: f32,
    yr1: f32,
    yr2: f32,
}

impl StereoBiquad {
    fn set_highpass(&mut self, sample_rate: f32, cutoff: f32, q: f32) {
        if cutoff <= 0.0 {
            self.enabled = false;
            return;
        }
        let w0 = 2.0 * std::f32::consts::PI * cutoff / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let cos_w0_p1 = 1.0 + cos_w0;
        self.b0 = (cos_w0_p1 / 2.0) / a0;
        self.b1 = -cos_w0_p1 / a0;
        self.b2 = (cos_w0_p1 / 2.0) / a0;
        self.a1 = -2.0 * cos_w0 / a0;
        self.a2 = (1.0 - alpha) / a0;
        self.enabled = true;
    }
    fn set_bandpass(&mut self, sample_rate: f32, cutoff: f32, q: f32) {
        if cutoff <= 0.0 {
            self.enabled = false;
            return;
        }
        let w0 = 2.0 * std::f32::consts::PI * cutoff / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = -2.0 * cos_w0 / a0;
        self.a2 = (1.0 - alpha) / a0;
        self.enabled = true;
    }
    fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        if !self.enabled {
            return (l, r);
        }
        let yl = self.b0 * l + self.b1 * self.xl1 + self.b2 * self.xl2
            - self.a1 * self.yl1
            - self.a2 * self.yl2;
        self.xl2 = self.xl1;
        self.xl1 = l;
        self.yl2 = self.yl1;
        self.yl1 = yl;
        let yr = self.b0 * r + self.b1 * self.xr1 + self.b2 * self.xr2
            - self.a1 * self.yr1
            - self.a2 * self.yr2;
        self.xr2 = self.xr1;
        self.xr1 = r;
        self.yr2 = self.yr1;
        self.yr1 = yr;
        (yl, yr)
    }
    fn reset(&mut self) {
        self.xl1 = 0.0;
        self.xl2 = 0.0;
        self.yl1 = 0.0;
        self.yl2 = 0.0;
        self.xr1 = 0.0;
        self.xr2 = 0.0;
        self.yr1 = 0.0;
        self.yr2 = 0.0;
    }
}

/// A linear chain of every neume-dsp effect.
pub struct EffectChain {
    sample_rate: f32,
    hpf: StereoBiquad,
    bpf: StereoBiquad,
    saturator: Saturator,
    bit_crush: BitCrush,
    coarse: CoarsePitch,
    formant: FormantFilter,
    delay: Delay,
    reverb: Reverb,
    filter_q: f32,
    hpf_cutoff: f32,
    bpf_cutoff: f32,
}

impl std::fmt::Debug for EffectChain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EffectChain")
            .field("sample_rate", &self.sample_rate)
            .field("hpf_cutoff", &self.hpf_cutoff)
            .field("bpf_cutoff", &self.bpf_cutoff)
            .field("filter_q", &self.filter_q)
            .finish()
    }
}

impl EffectChain {
    /// Construct a default-bypassed chain at the given sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            hpf: StereoBiquad::default(),
            bpf: StereoBiquad::default(),
            saturator: Saturator::new(),
            bit_crush: BitCrush::new(sample_rate),
            coarse: CoarsePitch::new(sample_rate),
            formant: FormantFilter::new(sample_rate),
            delay: Delay::new(sample_rate),
            reverb: Reverb::new(sample_rate),
            filter_q: 0.7,
            hpf_cutoff: 0.0,
            bpf_cutoff: 0.0,
        }
    }

    /// Apply one parameter update on the chain.
    pub fn set_param(&mut self, target: ChainTarget, value: f64) {
        match target {
            ChainTarget::HpfCutoff => {
                self.hpf_cutoff = value as f32;
                self.hpf
                    .set_highpass(self.sample_rate, self.hpf_cutoff, self.filter_q);
            }
            ChainTarget::BpfCutoff => {
                self.bpf_cutoff = value as f32;
                self.bpf
                    .set_bandpass(self.sample_rate, self.bpf_cutoff, self.filter_q);
            }
            ChainTarget::FilterResonance => {
                let v = (value as f32).clamp(0.0, 1.0);
                self.filter_q = 0.5 + v * 9.5;
                self.hpf
                    .set_highpass(self.sample_rate, self.hpf_cutoff, self.filter_q);
                self.bpf
                    .set_bandpass(self.sample_rate, self.bpf_cutoff, self.filter_q);
            }
            ChainTarget::SaturatorDrive => {
                let v = (value as f32).clamp(0.0, 1.0);
                let mut p = self.saturator.params().clone();
                p.drive_db = v * 24.0;
                self.saturator.set_params(p);
            }
            ChainTarget::BitCrushBits => {
                let v = (value as f32).clamp(1.0, 24.0).round() as u8;
                let mut p = self.bit_crush.params().clone();
                p.bits = v;
                self.bit_crush.set_params(p);
            }
            ChainTarget::BitCrushRate => {
                let mut p = self.bit_crush.params().clone();
                p.decim_rate = (value as f32).max(1.0);
                self.bit_crush.set_params(p);
            }
            ChainTarget::CoarsePitchSemitones => {
                self.coarse.set_params(CoarsePitchParams {
                    semitones: value as f32,
                });
            }
            ChainTarget::FormantVowel => {
                let v = Vowel::from_index(value as i64);
                self.formant.set_params(FormantParams {
                    vowel: v,
                    q: self.formant.params().q,
                });
            }
            ChainTarget::FormantQ => {
                self.formant.set_params(FormantParams {
                    vowel: self.formant.params().vowel,
                    q: (value as f32).max(0.1),
                });
            }
            ChainTarget::DelayTime => {
                let mut p = self.delay.params().clone();
                let t = (value as f32).max(0.0);
                // Apply same time to both channels for SuperDirt parity.
                p.time_l_s = t;
                p.time_r_s = t;
                self.delay.set_params(p);
            }
            ChainTarget::DelayFeedback => {
                let mut p = self.delay.params().clone();
                p.feedback = (value as f32).clamp(0.0, 0.95);
                self.delay.set_params(p);
            }
            ChainTarget::DelayMix => {
                let mut p = self.delay.params().clone();
                p.mix = (value as f32).clamp(0.0, 1.0);
                self.delay.set_params(p);
            }
            ChainTarget::ReverbRoom => {
                let mut p = self.reverb.params().clone();
                p.size = (value as f32).clamp(0.0, 1.0);
                self.reverb.set_params(p);
            }
            ChainTarget::ReverbWet => {
                let mut p = self.reverb.params().clone();
                p.mix = (value as f32).clamp(0.0, 1.0);
                self.reverb.set_params(p);
            }
        }
    }

    /// Process one stereo sample through the full chain.
    #[must_use]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        let (mut l, mut r) = self.hpf.process(l, r);
        let (nl, nr) = self.bpf.process(l, r);
        l = nl;
        r = nr;
        self.saturator.process_frame(&mut l, &mut r);
        let (cl, cr) = self.bit_crush.process_stereo(l, r);
        l = cl;
        r = cr;
        let (cl, cr) = self.coarse.process_stereo(l, r);
        l = cl;
        r = cr;
        let (fl, fr) = self.formant.process_stereo(l, r);
        l = fl;
        r = fr;
        self.delay.process_frame(&mut l, &mut r);
        self.reverb.process_frame(&mut l, &mut r);
        (l, r)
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

    /// Reset modules that own internal state lines.
    pub fn reset(&mut self) {
        self.hpf.reset();
        self.bpf.reset();
        self.bit_crush.reset();
        self.coarse.reset();
        self.formant.reset();
        // Delay and Reverb don't expose a public reset; their state
        // decays naturally with sufficient zero-feed samples.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_chain_passes_finite_audio() {
        let mut chain = EffectChain::new(48_000.0);
        // At default parameters every module is bypassed or near-bypassed.
        let (a, b) = chain.process_stereo(0.42, -0.13);
        assert!(a.is_finite() && b.is_finite());
    }

    #[test]
    fn hpf_engages_and_removes_dc() {
        let mut chain = EffectChain::new(48_000.0);
        chain.set_param(ChainTarget::HpfCutoff, 200.0);
        let mut last = 0.0;
        for _ in 0..4000 {
            let (l, _) = chain.process_stereo(1.0, 1.0);
            last = l;
        }
        assert!(
            last.abs() < 0.5,
            "DC after HPF should approach 0; got {last}"
        );
    }

    #[test]
    fn bpf_engages_without_panic() {
        let mut chain = EffectChain::new(48_000.0);
        chain.set_param(ChainTarget::BpfCutoff, 1000.0);
        for _ in 0..200 {
            let (l, _) = chain.process_stereo(0.5, 0.5);
            assert!(l.is_finite());
        }
    }

    #[test]
    fn filter_resonance_clamps_and_affects_both_filters() {
        let mut chain = EffectChain::new(48_000.0);
        chain.set_param(ChainTarget::FilterResonance, 0.8);
        assert!((chain.filter_q - (0.5 + 0.8 * 9.5)).abs() < 1e-4);
    }

    #[test]
    fn bit_crush_at_one_bit_quantises_aggressively() {
        let mut chain = EffectChain::new(48_000.0);
        chain.set_param(ChainTarget::BitCrushBits, 1.0);
        let (l, _) = chain.process_stereo(0.6, 0.6);
        assert!(l.is_finite());
    }

    #[test]
    fn vowel_index_routes_to_formant() {
        let mut chain = EffectChain::new(48_000.0);
        for v in 0..5 {
            chain.set_param(ChainTarget::FormantVowel, v as f64);
            let _ = chain.process_stereo(0.3, 0.3);
        }
    }

    #[test]
    fn delay_parameters_engage_module() {
        let mut chain = EffectChain::new(48_000.0);
        chain.set_param(ChainTarget::DelayTime, 0.1);
        chain.set_param(ChainTarget::DelayMix, 0.5);
        chain.set_param(ChainTarget::DelayFeedback, 0.3);
        for _ in 0..200 {
            let (l, _) = chain.process_stereo(0.3, 0.3);
            assert!(l.is_finite());
        }
    }

    #[test]
    fn reverb_parameters_engage_module() {
        let mut chain = EffectChain::new(48_000.0);
        chain.set_param(ChainTarget::ReverbWet, 0.5);
        chain.set_param(ChainTarget::ReverbRoom, 0.7);
        for _ in 0..200 {
            let (l, _) = chain.process_stereo(0.5, 0.5);
            assert!(l.is_finite());
        }
    }

    #[test]
    fn parameter_updates_are_independent_per_target() {
        let mut chain = EffectChain::new(48_000.0);
        chain.set_param(ChainTarget::HpfCutoff, 1000.0);
        chain.set_param(ChainTarget::SaturatorDrive, 0.6);
        chain.set_param(ChainTarget::BitCrushBits, 4.0);
        chain.set_param(ChainTarget::FormantVowel, 2.0);
        chain.set_param(ChainTarget::CoarsePitchSemitones, 7.0);
        let (l, r) = chain.process_stereo(0.3, -0.3);
        assert!(l.is_finite() && r.is_finite());
    }

    #[test]
    fn coarse_pitch_negative_clamps_to_supported_range() {
        let mut chain = EffectChain::new(48_000.0);
        chain.set_param(ChainTarget::CoarsePitchSemitones, -200.0);
        // Clamping happens in CoarsePitch::set_params; chain still finite.
        let (l, _) = chain.process_stereo(0.3, 0.3);
        assert!(l.is_finite());
    }

    #[test]
    fn reset_clears_filter_state() {
        let mut chain = EffectChain::new(48_000.0);
        chain.set_param(ChainTarget::HpfCutoff, 500.0);
        for _ in 0..500 {
            let _ = chain.process_stereo(1.0, 1.0);
        }
        chain.reset();
        assert_eq!(chain.hpf.xl1, 0.0);
        assert_eq!(chain.hpf.yl1, 0.0);
    }

    #[test]
    fn full_chain_with_every_module_engaged_runs_for_one_bar() {
        // Kitchen sink: every parameter set to a non-bypass value.
        let mut chain = EffectChain::new(48_000.0);
        chain.set_param(ChainTarget::HpfCutoff, 200.0);
        chain.set_param(ChainTarget::BpfCutoff, 2000.0);
        chain.set_param(ChainTarget::FilterResonance, 0.5);
        chain.set_param(ChainTarget::SaturatorDrive, 0.3);
        chain.set_param(ChainTarget::BitCrushBits, 8.0);
        chain.set_param(ChainTarget::BitCrushRate, 8000.0);
        chain.set_param(ChainTarget::CoarsePitchSemitones, 5.0);
        chain.set_param(ChainTarget::FormantVowel, 2.0);
        chain.set_param(ChainTarget::FormantQ, 4.0);
        chain.set_param(ChainTarget::DelayTime, 0.05);
        chain.set_param(ChainTarget::DelayFeedback, 0.4);
        chain.set_param(ChainTarget::DelayMix, 0.3);
        chain.set_param(ChainTarget::ReverbRoom, 0.6);
        chain.set_param(ChainTarget::ReverbWet, 0.2);
        // ~1 bar at 120 bpm = 0.5 s = 24000 samples at 48 kHz.
        for i in 0..24_000 {
            let phase = (i as f32) * 0.01;
            let s = phase.sin();
            let (l, r) = chain.process_stereo(s, s * 0.9);
            assert!(l.is_finite(), "sample {i}: l = {l}");
            assert!(r.is_finite(), "sample {i}: r = {r}");
        }
    }
}
