//! One polyphonic voice: dual oscillators + sub + noise → amp env →
//! filter (with envelope and LFO modulation) → pan / gain. Pre-allocated
//! at construction time so note-on / note-off / process never touch the
//! heap.

use crate::env::Adsr;
use crate::filter::{FilterMode, Svf};
use crate::lfo::Lfo;
use crate::osc::{Oscillator, Waveform};
use crate::patch::Patch;

/// Tunable internals used by [`Voice::process_block`].
#[derive(Clone, Debug)]
pub struct Voice {
    sample_rate: f32,
    // Activity tracking
    pub(crate) active: bool,
    pub(crate) channel: u8,
    pub(crate) note: u8,
    pub(crate) age: u64,
    // Generators
    osc1: Oscillator,
    osc2: Oscillator,
    sub: Oscillator,
    noise: Oscillator,
    amp_env: Adsr,
    filt_env: Adsr,
    filter: Svf,
    lfo: Lfo,
    // Live patch snapshot (cached so per-sample reads stay branch-free).
    patch: Patch,
    velocity: f32,
    base_freq: f32,
    target_freq: f32,
    current_freq: f32,
    porta_coef: f32,
    pan_l: f32,
    pan_r: f32,
}

impl Voice {
    /// Construct an idle voice at the given host sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            active: false,
            channel: 0,
            note: 0,
            age: 0,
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
        }
    }

    /// `true` if the amp envelope is still producing audible output.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// `true` if the voice is held (pre-release).
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.amp_env.is_held()
    }

    /// Trigger a note. Loads `patch` into the voice and restarts
    /// envelopes; oscillators rephase on retrigger so note onsets are
    /// consistent across stolen voices.
    pub fn note_on(&mut self, channel: u8, note: u8, velocity: u8, patch: &Patch, age: u64) {
        self.channel = channel;
        self.note = note;
        self.age = age;
        self.active = true;
        self.velocity = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        self.patch = patch.clone();

        self.osc1.reset();
        self.osc2.reset();
        self.sub.reset();
        self.noise.seed_noise(u32::from(note).wrapping_mul(2_654_435_761).max(1));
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
        // First note jumps; subsequent retrigger uses portamento.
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

    /// Process `frames` mono frames, mix-adding into stereo
    /// interleaved `out`. `pitch_bend_semi` is the channel-wide pitch
    /// bend in semitones; `mod_wheel` is `[0, 1]`. `channel_gain`
    /// scales the voice for per-channel volume.
    pub fn process_block(
        &mut self,
        out: &mut [f32],
        frames: usize,
        pitch_bend_semi: f32,
        mod_wheel: f32,
        channel_gain: f32,
    ) {
        if !self.active {
            return;
        }
        let p = &self.patch;
        let detune_ratio = cents_to_ratio(p.osc2_detune_cents)
            * 2.0_f32.powi(i32::from(p.osc2_octave));
        let sub_ratio = 0.5_f32; // -1 octave
        let lfo_amount_pitch = p.lfo_to_pitch + mod_wheel * p.mod_to_pitch;
        let lfo_amount_cut = p.lfo_to_cutoff + mod_wheel * p.mod_to_cutoff;

        for f in 0..frames {
            // Portamento.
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

            // Filter.
            let env_f = self.filt_env.tick();
            let cutoff = (p.cutoff_hz
                * 2.0_f32.powf(env_f * p.filt_env_amount + lfo_val * lfo_amount_cut)
                * key_track_ratio(p.key_track, self.note))
                .clamp(20.0, 0.45 * self.sample_rate);
            self.filter.set(cutoff, p.resonance);
            s = self.filter.process_mono(s, p.filter_mode);

            // Amp.
            let env_a = self.amp_env.tick();
            let amp_lfo = 1.0 + lfo_val * p.lfo_to_amp;
            let amp = env_a * self.velocity * p.gain * channel_gain * amp_lfo;
            let v = s * amp;
            out[2 * f] += v * self.pan_l;
            out[2 * f + 1] += v * self.pan_r;
        }

        if !self.amp_env.is_active() {
            self.active = false;
        }
    }

    /// Return the patch's reverb-send level so the host can mix into
    /// the global send bus.
    #[must_use]
    pub fn reverb_send(&self) -> f32 {
        self.patch.reverb_send
    }

    /// Filter mode currently in use (for diagnostics / future routing).
    #[must_use]
    pub fn filter_mode(&self) -> FilterMode {
        self.patch.filter_mode
    }
}

/// Convert a MIDI note number to Hz (A4 = 69 = 440 Hz).
#[must_use]
pub fn note_to_hz(note: u8) -> f32 {
    440.0 * 2.0_f32.powf((f32::from(note) - 69.0) / 12.0)
}

#[inline]
fn cents_to_ratio(cents: f32) -> f32 {
    2.0_f32.powf(cents / 1200.0)
}

#[inline]
fn key_track_ratio(amount: f32, note: u8) -> f32 {
    // amount 0.0 = no tracking, 1.0 = filter follows pitch one-for-one.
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
mod tests {
    use super::*;

    #[test]
    fn note_to_hz_a4() {
        let f = note_to_hz(69);
        assert!((f - 440.0).abs() < 0.001);
    }

    #[test]
    fn idle_voice_emits_silence() {
        let mut v = Voice::new(48_000.0);
        let mut out = vec![0.0_f32; 256];
        v.process_block(&mut out, 128, 0.0, 0.0, 1.0);
        assert!(out.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn note_on_produces_output() {
        let mut v = Voice::new(48_000.0);
        let patch = Patch::default();
        v.note_on(0, 60, 100, &patch, 0);
        let mut out = vec![0.0_f32; 1024];
        v.process_block(&mut out, 512, 0.0, 0.0, 1.0);
        let energy: f32 = out.iter().map(|s| s * s).sum();
        assert!(energy > 0.0, "voice produced no audio");
    }

    #[test]
    fn note_off_releases_to_silence() {
        let mut v = Voice::new(48_000.0);
        let mut patch = Patch::default();
        patch.amp_env.release = 0.005;
        v.note_on(0, 60, 100, &patch, 0);
        let mut out = vec![0.0_f32; 4096];
        v.process_block(&mut out, 256, 0.0, 0.0, 1.0);
        v.note_off();
        for _ in 0..16 {
            out.fill(0.0);
            v.process_block(&mut out, 256, 0.0, 0.0, 1.0);
        }
        assert!(!v.is_active(), "voice should be idle after release");
    }
}
