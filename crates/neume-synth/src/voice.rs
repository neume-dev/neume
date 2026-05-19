//! Polyphonic voice container and dispatch.
//!
//! A [`Voice`] is a per-slot record (channel, note, age) plus a
//! [`VoiceKind`] payload that selects the underlying engine:
//!
//! - [`VoiceKind::Subtractive`]: dual oscillators + sub + noise feeding
//!   an amp ADSR, filter ADSR, TPT-SVF, and LFO modulation. This is
//!   the historical default and the only kind that any pre-existing
//!   preset selects.
//! - [`VoiceKind::Wavetable`]: phase-accumulator readout of one of the
//!   band-limited tables in a [`WavetableRegistry`], with the same amp
//!   envelope and filter behaviour as the subtractive voice.
//! - [`VoiceKind::Sample`]: pitch-shifted sample playback against a
//!   clip in a [`SampleRegistry`], with a simple amp envelope.
//!
//! `Voice` itself owns no audio buffers; each kind's `process_block`
//! does the work. Voices are preallocated at construction time and
//! `note_on` rewrites them in-place; the audio thread never allocates.

use crate::env::Adsr;
use crate::filter::{FilterMode, Svf};
use crate::lfo::Lfo;
use crate::osc::{Oscillator, Waveform};
use crate::patch::{Patch, VoiceKindTag};
use crate::sample::{SampleRegistry, SampleVoice};
use crate::wavetable::{WavetableRegistry, WavetableVoice};

/// Convert a MIDI note number to Hz (A4 = 69 = 440 Hz).
#[must_use]
pub fn note_to_hz(note: u8) -> f32 {
    440.0 * 2.0_f32.powf((f32::from(note) - 69.0) / 12.0)
}

/// One slot in the polyphonic voice pool. Engine state lives in
/// [`VoiceKind`]; the wrapper tracks scheduling metadata.
#[derive(Clone, Debug)]
pub struct Voice {
    pub(crate) channel: u8,
    pub(crate) note: u8,
    pub(crate) age: u64,
    kind: VoiceKind,
}

/// Discriminated engine state. A voice picks one engine at note-on
/// based on the patch's [`VoiceKindTag`]; the others stay parked.
#[derive(Clone, Debug)]
pub enum VoiceKind {
    /// Subtractive engine.
    Subtractive(Box<SubtractiveVoice>),
    /// Wavetable engine.
    Wavetable(Box<WavetableVoice>),
    /// Sample-playback engine.
    Sample(Box<SampleVoice>),
}

impl Voice {
    /// Construct an idle subtractive-kind voice. The kind is rewritten
    /// on `note_on` to match the patch.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            channel: 0,
            note: 0,
            age: 0,
            kind: VoiceKind::Subtractive(Box::new(SubtractiveVoice::new(sample_rate))),
        }
    }

    /// MIDI channel the voice was triggered on.
    #[must_use]
    pub fn channel(&self) -> u8 {
        self.channel
    }

    /// MIDI note number currently held.
    #[must_use]
    pub fn note(&self) -> u8 {
        self.note
    }

    /// Trigger-order sequence number (used by the voice-stealing
    /// allocator in `synth.rs`).
    #[must_use]
    pub fn age(&self) -> u64 {
        self.age
    }

    /// Which engine is currently parked or playing in this slot.
    #[must_use]
    pub fn kind(&self) -> &VoiceKind {
        &self.kind
    }

    /// `true` while the engine is still producing output.
    #[must_use]
    pub fn is_active(&self) -> bool {
        match &self.kind {
            VoiceKind::Subtractive(v) => v.is_active(),
            VoiceKind::Wavetable(v) => v.is_active(),
            VoiceKind::Sample(v) => v.is_active(),
        }
    }

    /// `true` while the voice's gate is held.
    #[must_use]
    pub fn is_held(&self) -> bool {
        match &self.kind {
            VoiceKind::Subtractive(v) => v.is_held(),
            VoiceKind::Wavetable(v) => v.is_held(),
            VoiceKind::Sample(v) => v.is_held(),
        }
    }

    /// Reverb-send level from the live patch.
    #[must_use]
    pub fn reverb_send(&self) -> f32 {
        match &self.kind {
            VoiceKind::Subtractive(v) => v.reverb_send(),
            VoiceKind::Wavetable(v) => v.reverb_send(),
            VoiceKind::Sample(v) => v.reverb_send(),
        }
    }

    /// Trigger a note. Picks the engine implied by `patch.voice_kind`,
    /// rewriting the [`VoiceKind`] in-place if needed, and forwards
    /// to that engine's note-on.
    #[allow(clippy::too_many_arguments)]
    pub fn note_on(
        &mut self,
        channel: u8,
        key: u8,
        velocity: u8,
        patch: &Patch,
        age: u64,
        wavetables: &WavetableRegistry,
        samples: &SampleRegistry,
    ) {
        self.channel = channel;
        self.note = key;
        self.age = age;
        let sr = self.sample_rate();
        match patch.voice_kind {
            VoiceKindTag::Subtractive => {
                let v = self.ensure_subtractive(sr);
                v.note_on(channel, key, velocity, patch, age);
            }
            VoiceKindTag::Wavetable => {
                let v = self.ensure_wavetable(sr);
                v.note_on(key, velocity, patch, wavetables);
            }
            VoiceKindTag::Sample => {
                let v = self.ensure_sample(sr);
                v.note_on(key, velocity, patch, samples);
            }
        }
    }

    /// Release the gate on whichever engine is live.
    pub fn note_off(&mut self) {
        match &mut self.kind {
            VoiceKind::Subtractive(v) => v.note_off(),
            VoiceKind::Wavetable(v) => v.note_off(),
            VoiceKind::Sample(v) => v.note_off(),
        }
    }

    /// Dispatch one block of stereo frames into `out`.
    ///
    /// `channel_pan` (in `[-1.0, 1.0]`) is composed with the patch's
    /// declared pan in the subtractive path so that MIDI CC#10
    /// reaches tonal voices at audio rate. Wavetable and Sample
    /// voices currently honor only the trigger-time pan; widening
    /// them to read live channel-pan is a follow-up.
    pub fn process_block(
        &mut self,
        out: &mut [f32],
        frames: usize,
        pitch_bend_semi: f32,
        mod_wheel: f32,
        channel_gain: f32,
        channel_pan: f32,
    ) {
        match &mut self.kind {
            VoiceKind::Subtractive(v) => {
                v.process_block(
                    out,
                    frames,
                    pitch_bend_semi,
                    mod_wheel,
                    channel_gain,
                    channel_pan,
                );
            }
            VoiceKind::Wavetable(v) => {
                v.process_block(out, frames, pitch_bend_semi, mod_wheel, channel_gain);
            }
            VoiceKind::Sample(v) => {
                v.process_block(out, frames, pitch_bend_semi, mod_wheel, channel_gain);
            }
        }
    }

    fn sample_rate(&self) -> f32 {
        match &self.kind {
            VoiceKind::Subtractive(v) => v.sample_rate,
            VoiceKind::Wavetable(v) => v.sample_rate(),
            VoiceKind::Sample(v) => v.sample_rate(),
        }
    }

    fn ensure_subtractive(&mut self, sr: f32) -> &mut SubtractiveVoice {
        if !matches!(self.kind, VoiceKind::Subtractive(_)) {
            self.kind = VoiceKind::Subtractive(Box::new(SubtractiveVoice::new(sr)));
        }
        match &mut self.kind {
            VoiceKind::Subtractive(v) => v,
            _ => unreachable!(),
        }
    }

    fn ensure_wavetable(&mut self, sr: f32) -> &mut WavetableVoice {
        if !matches!(self.kind, VoiceKind::Wavetable(_)) {
            self.kind = VoiceKind::Wavetable(Box::new(WavetableVoice::new(sr)));
        }
        match &mut self.kind {
            VoiceKind::Wavetable(v) => v,
            _ => unreachable!(),
        }
    }

    fn ensure_sample(&mut self, sr: f32) -> &mut SampleVoice {
        if !matches!(self.kind, VoiceKind::Sample(_)) {
            self.kind = VoiceKind::Sample(Box::new(SampleVoice::new(sr)));
        }
        match &mut self.kind {
            VoiceKind::Sample(v) => v,
            _ => unreachable!(),
        }
    }
}

impl WavetableVoice {
    /// Sample rate used to build per-block phase increments.
    #[must_use]
    pub fn sample_rate(&self) -> f32 {
        self.sr()
    }
}

impl SampleVoice {
    /// Host sample rate (used to compute the source-to-host rate at
    /// trigger time).
    #[must_use]
    pub fn sample_rate(&self) -> f32 {
        self.sr()
    }
}

/// Subtractive-synth voice: dual oscillators + sub + noise → amp env →
/// filter (with envelope and LFO modulation) → pan / gain.
#[derive(Clone, Debug)]
pub struct SubtractiveVoice {
    pub(crate) sample_rate: f32,
    osc1: Oscillator,
    osc2: Oscillator,
    sub: Oscillator,
    noise: Oscillator,
    amp_env: Adsr,
    filt_env: Adsr,
    filter: Svf,
    lfo: Lfo,
    patch: Patch,
    velocity: f32,
    base_freq: f32,
    target_freq: f32,
    current_freq: f32,
    porta_coef: f32,
    pan_l: f32,
    pan_r: f32,
    note: u8,
}

impl SubtractiveVoice {
    /// Construct an idle voice at the given host sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            osc1: Oscillator::new(sample_rate),
            osc2: Oscillator::new(sample_rate),
            sub: Oscillator::new(sample_rate),
            noise: Oscillator::new(sample_rate),
            amp_env: Adsr::new(sample_rate),
            filt_env: Adsr::new(sample_rate),
            filter: Svf::new(sample_rate),
            lfo: Lfo::new(sample_rate),
            patch: Patch::default(),
            velocity: 1.0,
            base_freq: 440.0,
            target_freq: 440.0,
            current_freq: 440.0,
            porta_coef: 1.0,
            pan_l: std::f32::consts::FRAC_1_SQRT_2,
            pan_r: std::f32::consts::FRAC_1_SQRT_2,
            note: 0,
        }
    }

    /// `true` if the amp envelope is still producing audible output.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.amp_env.is_active()
    }

    /// `true` if the voice is held (pre-release).
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.amp_env.is_held()
    }

    /// Trigger a note.
    pub fn note_on(&mut self, _channel: u8, note: u8, velocity: u8, patch: &Patch, _age: u64) {
        self.note = note;
        self.velocity = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        self.patch = patch.clone();

        self.osc1.reset();
        self.osc2.reset();
        self.sub.reset();
        self.noise
            .seed_noise(u32::from(note).wrapping_mul(2_654_435_761).max(1));
        self.lfo.reset();

        self.amp_env.set_params(self.patch.amp_env);
        self.filt_env.set_params(self.patch.filt_env);
        self.amp_env.gate_on();
        self.filt_env.gate_on();
        self.filter.reset();

        let pan = self.patch.pan.clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.pan_l = theta.cos();
        self.pan_r = theta.sin();

        let f = note_to_hz(note);
        self.base_freq = f;
        self.target_freq = f;
        if !self.amp_env.is_active() || self.patch.portamento <= 0.0 {
            self.current_freq = f;
        }
        self.porta_coef = porta_coef(self.patch.portamento, self.sample_rate);
    }

    /// Release the gate.
    pub fn note_off(&mut self) {
        self.amp_env.gate_off();
        self.filt_env.gate_off();
    }

    /// Mix-add `frames` stereo frames of output into `out`.
    /// `channel_pan` in the closed range `[-1.0, 1.0]` composes with
    /// the patch's declared pan: the per-block effective pan is
    /// `(patch.pan + channel_pan)` clamped to that range. This is
    /// the runtime pathway for MIDI CC#10 (channel pan) to reach
    /// tonal-voice rendering, in addition to the per-note pan set
    /// at trigger time.
    pub fn process_block(
        &mut self,
        out: &mut [f32],
        frames: usize,
        pitch_bend_semi: f32,
        mod_wheel: f32,
        channel_gain: f32,
        channel_pan: f32,
    ) {
        if !self.is_active() {
            return;
        }
        // Recompute the equal-power pan factors each block so live
        // CC#10 changes take effect at the next render boundary.
        let pan = (self.patch.pan + channel_pan).clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.pan_l = theta.cos();
        self.pan_r = theta.sin();
        let p = &self.patch;
        let detune_ratio =
            cents_to_ratio(p.osc2_detune_cents) * 2.0_f32.powi(i32::from(p.osc2_octave));
        let sub_ratio = 0.5_f32;
        let lfo_amount_pitch = p.lfo_to_pitch + mod_wheel * p.mod_to_pitch;
        let lfo_amount_cut = p.lfo_to_cutoff + mod_wheel * p.mod_to_cutoff;

        for f in 0..frames {
            self.current_freq += (self.target_freq - self.current_freq) * self.porta_coef;
            let bent = self.current_freq * 2.0_f32.powf(pitch_bend_semi / 12.0);
            let lfo_val = self.lfo.tick(p.lfo_freq_hz, p.lfo_shape);
            let pitch_mod = 2.0_f32.powf(lfo_val * lfo_amount_pitch / 12.0);
            let freq1 = bent * pitch_mod;
            let freq2 = freq1 * detune_ratio;
            let freq_sub = freq1 * sub_ratio;

            let o1 = self.osc1.tick(freq1, p.osc1_wave) * p.osc1_level;
            let o2 = self.osc2.tick(freq2, p.osc2_wave) * p.osc2_level;
            let su = self.sub.tick(freq_sub, p.sub_wave) * p.sub_level;
            let no = self.noise.tick(0.0, Waveform::Noise) * p.noise_level;
            let mut s = o1 + o2 + su + no;

            let env_f = self.filt_env.tick();
            let cutoff = (p.cutoff_hz
                * 2.0_f32.powf(env_f * p.filt_env_amount + lfo_val * lfo_amount_cut)
                * key_track_ratio(p.key_track, self.note))
                .clamp(20.0, 0.45 * self.sample_rate);
            self.filter.set(cutoff, p.resonance);
            s = self.filter.process_mono(s, p.filter_mode);

            let env_a = self.amp_env.tick();
            let amp_lfo = 1.0 + lfo_val * p.lfo_to_amp;
            let amp = env_a * self.velocity * p.gain * channel_gain * amp_lfo;
            let v = s * amp;
            out[2 * f] += v * self.pan_l;
            out[2 * f + 1] += v * self.pan_r;
        }
    }

    /// Reverb-send level from the patch.
    #[must_use]
    pub fn reverb_send(&self) -> f32 {
        self.patch.reverb_send
    }

    /// Filter mode currently in use.
    #[must_use]
    pub fn filter_mode(&self) -> FilterMode {
        self.patch.filter_mode
    }
}

#[inline]
fn cents_to_ratio(cents: f32) -> f32 {
    2.0_f32.powf(cents / 1200.0)
}

#[inline]
fn key_track_ratio(amount: f32, note: u8) -> f32 {
    2.0_f32.powf(amount * (f32::from(note) - 60.0) / 12.0)
}

#[inline]
fn porta_coef(seconds: f32, sample_rate: f32) -> f32 {
    if seconds <= 0.0 {
        return 1.0;
    }
    let samples = (seconds * sample_rate).max(1.0);
    1.0 - (-5.0 / samples).exp()
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::env::AdsrParams;

    fn empty_wt() -> WavetableRegistry {
        WavetableRegistry::default_set()
    }

    fn empty_smp() -> SampleRegistry {
        SampleRegistry::default_set()
    }

    #[test]
    fn note_to_hz_a4() {
        let f = note_to_hz(69);
        assert!((f - 440.0).abs() < 0.001);
    }

    #[test]
    fn idle_voice_emits_silence() {
        let mut v = Voice::new(48_000.0);
        let mut out = vec![0.0_f32; 256];
        v.process_block(&mut out, 128, 0.0, 0.0, 1.0, 0.0);
        assert!(out.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn subtractive_note_on_produces_output() {
        let mut v = Voice::new(48_000.0);
        let patch = Patch::default();
        v.note_on(0, 60, 100, &patch, 0, &empty_wt(), &empty_smp());
        let mut out = vec![0.0_f32; 1024];
        v.process_block(&mut out, 512, 0.0, 0.0, 1.0, 0.0);
        let energy: f32 = out.iter().map(|s| s * s).sum();
        assert!(energy > 0.0);
    }

    fn mono_from_stereo(buf: &[f32]) -> Vec<f32> {
        buf.chunks_exact(2).map(|c| (c[0] + c[1]) * 0.5).collect()
    }

    fn clean_patch() -> Patch {
        Patch {
            osc1_wave: Waveform::Sine,
            osc1_level: 1.0,
            osc2_level: 0.0,
            sub_level: 0.0,
            noise_level: 0.0,
            cutoff_hz: 18_000.0,
            resonance: 0.0,
            filt_env_amount: 0.0,
            key_track: 0.0,
            amp_env: AdsrParams {
                attack: 0.001,
                hold: 0.0,
                decay: 0.0,
                sustain: 1.0,
                release: 0.1,
            },
            filt_env: AdsrParams {
                attack: 0.0,
                hold: 0.0,
                decay: 0.0,
                sustain: 1.0,
                release: 0.1,
            },
            gain: 1.0,
            pan: 0.0,
            lfo_to_pitch: 0.0,
            lfo_to_amp: 0.0,
            lfo_to_cutoff: 0.0,
            mod_to_pitch: 0.0,
            mod_to_cutoff: 0.0,
            ..Patch::default()
        }
    }

    fn estimate_freq_zc(samples: &[f32], sample_rate: f32) -> f32 {
        let mut crossings = 0_usize;
        for w in samples.windows(2) {
            let (a, b) = (w[0], w[1]);
            if (a <= 0.0 && b > 0.0) || (a >= 0.0 && b < 0.0) {
                crossings += 1;
            }
        }
        let cycles = crossings as f32 / 2.0;
        cycles * sample_rate / samples.len() as f32
    }

    fn rms(samples: &[f32]) -> f32 {
        let sq: f32 = samples.iter().map(|s| s * s).sum();
        (sq / samples.len() as f32).sqrt()
    }

    fn goertzel(samples: &[f32], target_hz: f32, sample_rate: f32) -> f32 {
        let n = samples.len() as f32;
        let k = target_hz * n / sample_rate;
        let omega = std::f32::consts::TAU * k / n;
        let coeff = 2.0 * omega.cos();
        let mut s1 = 0.0_f32;
        let mut s2 = 0.0_f32;
        for &x in samples {
            let s0 = x + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        (s1 * s1 + s2 * s2 - coeff * s1 * s2).abs().sqrt()
    }

    #[test]
    fn note_on_triggers_envelope_attack() {
        let mut v = Voice::new(48_000.0);
        let mut patch = clean_patch();
        patch.amp_env.attack = 0.020;
        v.note_on(0, 60, 100, &patch, 0, &empty_wt(), &empty_smp());
        let mut out = vec![0.0_f32; 2 * 1_024];
        v.process_block(&mut out, 1_024, 0.0, 0.0, 1.0, 0.0);

        let mono = mono_from_stereo(&out);
        let head_rms = rms(&mono[..32]);
        let tail_rms = rms(&mono[768..]);
        assert!(
            tail_rms > head_rms * 3.0,
            "envelope should rise: head={head_rms}, tail={tail_rms}"
        );
    }

    #[test]
    fn pitch_follows_midi_note() {
        let mut v = Voice::new(48_000.0);
        let patch = clean_patch();
        v.note_on(0, 69, 100, &patch, 0, &empty_wt(), &empty_smp());
        let mut warmup = vec![0.0_f32; 2 * 1_024];
        v.process_block(&mut warmup, 1_024, 0.0, 0.0, 1.0, 0.0);
        let mut out = vec![0.0_f32; 2 * 4_800];
        v.process_block(&mut out, 4_800, 0.0, 0.0, 1.0, 0.0);
        let mono = mono_from_stereo(&out);
        let est = estimate_freq_zc(&mono, 48_000.0);
        assert!((est - 440.0).abs() < 5.0, "expected ~440 Hz, got {est}");
    }

    #[test]
    fn velocity_scales_output() {
        let render = |vel: u8| -> f32 {
            let mut v = Voice::new(48_000.0);
            let patch = clean_patch();
            v.note_on(0, 60, vel, &patch, 0, &empty_wt(), &empty_smp());
            let mut warm = vec![0.0_f32; 2 * 2_048];
            v.process_block(&mut warm, 2_048, 0.0, 0.0, 1.0, 0.0);
            let mut out = vec![0.0_f32; 2 * 4_800];
            v.process_block(&mut out, 4_800, 0.0, 0.0, 1.0, 0.0);
            rms(&mono_from_stereo(&out))
        };
        let a = render(64);
        let b = render(127);
        let ratio_db = 20.0 * (b / a).log10();
        assert!((ratio_db - 6.0).abs() < 2.0, "got {ratio_db} dB");
    }

    #[test]
    fn filter_cutoff_removes_high_frequencies() {
        let render_with_cutoff = |cutoff: f32| -> f32 {
            let mut v = Voice::new(48_000.0);
            let mut patch = clean_patch();
            patch.osc1_wave = Waveform::Saw;
            patch.cutoff_hz = cutoff;
            v.note_on(0, 60, 100, &patch, 0, &empty_wt(), &empty_smp());
            let mut warm = vec![0.0_f32; 2 * 2_048];
            v.process_block(&mut warm, 2_048, 0.0, 0.0, 1.0, 0.0);
            let mut out = vec![0.0_f32; 2 * 8_192];
            v.process_block(&mut out, 8_192, 0.0, 0.0, 1.0, 0.0);
            let mono = mono_from_stereo(&out);
            goertzel(&mono, 6_000.0, 48_000.0)
        };
        let open = render_with_cutoff(18_000.0);
        let closed = render_with_cutoff(200.0);
        assert!(open > closed * 5.0, "open={open}, closed={closed}");
    }

    #[test]
    fn pitch_bend_semitones_raises_frequency() {
        let mut v = Voice::new(48_000.0);
        let patch = clean_patch();
        v.note_on(0, 69, 100, &patch, 0, &empty_wt(), &empty_smp());
        let mut warm = vec![0.0_f32; 2 * 1_024];
        v.process_block(&mut warm, 1_024, 2.0, 0.0, 1.0, 0.0);
        let mut out = vec![0.0_f32; 2 * 4_800];
        v.process_block(&mut out, 4_800, 2.0, 0.0, 1.0, 0.0);
        let mono = mono_from_stereo(&out);
        let est = estimate_freq_zc(&mono, 48_000.0);
        let expected = 440.0 * 2.0_f32.powf(2.0 / 12.0);
        assert!((est - expected).abs() < 6.0, "got {est}");
    }

    #[test]
    fn note_off_releases_to_silence() {
        let mut v = Voice::new(48_000.0);
        let mut patch = Patch::default();
        patch.amp_env.release = 0.005;
        v.note_on(0, 60, 100, &patch, 0, &empty_wt(), &empty_smp());
        let mut out = vec![0.0_f32; 4096];
        v.process_block(&mut out, 256, 0.0, 0.0, 1.0, 0.0);
        v.note_off();
        for _ in 0..16 {
            out.fill(0.0);
            v.process_block(&mut out, 256, 0.0, 0.0, 1.0, 0.0);
        }
        assert!(!v.is_active());
    }

    #[test]
    fn voice_kind_switches_to_wavetable() {
        let mut v = Voice::new(48_000.0);
        let mut patch = Patch::default();
        patch.voice_kind = VoiceKindTag::Wavetable;
        patch.wavetable_id = 0;
        v.note_on(0, 60, 100, &patch, 0, &empty_wt(), &empty_smp());
        assert!(matches!(v.kind(), VoiceKind::Wavetable(_)));
        assert!(v.is_active());
    }

    #[test]
    fn voice_kind_switches_to_sample() {
        let mut v = Voice::new(48_000.0);
        let mut patch = Patch::default();
        patch.voice_kind = VoiceKindTag::Sample;
        patch.sample_clip_id = 0;
        v.note_on(0, 60, 100, &patch, 0, &empty_wt(), &empty_smp());
        assert!(matches!(v.kind(), VoiceKind::Sample(_)));
    }
}
