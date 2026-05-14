//! Synthesised drum kit. Each drum is a single-shot voice with a tiny
//! envelope/oscillator/noise mix tuned to its role. No samples are
//! loaded; every drum is generated from first principles so the synth
//! has zero runtime dependencies.

use crate::filter::{FilterMode, Svf};
use crate::osc::{Oscillator, Waveform};

/// GM-style drum role.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DrumKind {
    /// 808-style sub-thump kick.
    Kick,
    /// Body + noise snare.
    Snare,
    /// Stacked-noise clap.
    Clap,
    /// Short closed hi-hat.
    HatClosed,
    /// Long open hi-hat.
    HatOpen,
    /// Bright cymbal swell.
    Crash,
    /// Sustained metallic ride.
    Ride,
    /// Pitched body tom.
    TomLow,
    /// Pitched body tom.
    TomMid,
    /// Pitched body tom.
    TomHigh,
    /// Short FM percussion blip.
    Perc,
    /// Cowbell (FM-pair tonal).
    Cowbell,
}

/// Resolve a MIDI note number to a drum role, following the General
/// MIDI percussion key map. Unknown notes fall back to [`DrumKind::Perc`].
#[must_use]
pub fn gm_map(note: u8) -> DrumKind {
    match note {
        35 | 36 => DrumKind::Kick,
        38 | 40 => DrumKind::Snare,
        39 => DrumKind::Clap,
        41 | 43 => DrumKind::TomLow,
        45 | 47 => DrumKind::TomMid,
        48 | 50 => DrumKind::TomHigh,
        42 | 44 => DrumKind::HatClosed,
        46 => DrumKind::HatOpen,
        49 | 57 => DrumKind::Crash,
        51 | 59 => DrumKind::Ride,
        56 => DrumKind::Cowbell,
        // 37 (side stick) and all unmapped notes route to the generic
        // perc voice.
        _ => DrumKind::Perc,
    }
}

/// One drum voice. Triggered with [`trigger`]; runs until the envelope
/// expires.
#[derive(Clone, Debug)]
pub struct DrumVoice {
    sample_rate: f32,
    pub(crate) active: bool,
    pub(crate) age: u64,
    kind: DrumKind,
    velocity: f32,
    pan_l: f32,
    pan_r: f32,
    amp: f32,
    amp_coef: f32,
    pitch: f32,
    pitch_coef: f32,
    osc1: Oscillator,
    osc2: Oscillator,
    noise: Oscillator,
    filter: Svf,
    filter_mode: FilterMode,
    noise_level: f32,
    body_level: f32,
    osc2_level: f32,
    osc2_ratio: f32,
    osc2_decay: f32,
    osc2_amp: f32,
}

impl DrumVoice {
    /// Construct an idle drum voice at the given sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            active: false,
            age: 0,
            kind: DrumKind::Perc,
            velocity: 1.0,
            pan_l: std::f32::consts::FRAC_1_SQRT_2,
            pan_r: std::f32::consts::FRAC_1_SQRT_2,
            amp: 0.0,
            amp_coef: 0.0,
            pitch: 0.0,
            pitch_coef: 0.0,
            osc1: Oscillator::new(sample_rate),
            osc2: Oscillator::new(sample_rate),
            noise: Oscillator::new(sample_rate),
            filter: Svf::new(sample_rate),
            filter_mode: FilterMode::LowPass,
            noise_level: 0.0,
            body_level: 0.0,
            osc2_level: 0.0,
            osc2_ratio: 1.0,
            osc2_decay: 0.0,
            osc2_amp: 0.0,
        }
    }

    /// `true` if the voice is still producing audible output.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Trigger this voice with the configuration for `kind`. `pan` is
    /// in `[-1, 1]`.
    pub fn trigger(&mut self, kind: DrumKind, velocity: u8, pan: f32, age: u64) {
        self.active = true;
        self.age = age;
        self.kind = kind;
        self.velocity = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        let pan = pan.clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.pan_l = theta.cos();
        self.pan_r = theta.sin();
        self.osc1.reset();
        self.osc2.reset();
        self.noise.seed_noise(0x52A8_0F92u32.wrapping_mul(age as u32).max(1));
        self.filter.reset();

        let sr = self.sample_rate;
        match kind {
            DrumKind::Kick => {
                self.amp = 1.0;
                self.amp_coef = decay_coef(0.35, sr);
                self.pitch = 150.0;
                self.pitch_coef = decay_coef(0.05, sr);
                self.body_level = 0.95;
                self.noise_level = 0.05;
                self.osc2_level = 0.4; // click
                self.osc2_ratio = 6.0;
                self.osc2_decay = decay_coef(0.012, sr);
                self.osc2_amp = 1.0;
                self.filter_mode = FilterMode::LowPass;
                self.filter.set(4_000.0, 0.0);
            }
            DrumKind::Snare => {
                self.amp = 1.0;
                self.amp_coef = decay_coef(0.18, sr);
                self.pitch = 200.0;
                self.pitch_coef = decay_coef(0.04, sr);
                self.body_level = 0.55;
                self.noise_level = 0.85;
                self.osc2_level = 0.0;
                self.osc2_decay = 0.0;
                self.osc2_amp = 0.0;
                self.osc2_ratio = 1.0;
                self.filter_mode = FilterMode::HighPass;
                self.filter.set(900.0, 0.2);
            }
            DrumKind::Clap => {
                self.amp = 1.0;
                self.amp_coef = decay_coef(0.12, sr);
                self.pitch = 0.0;
                self.pitch_coef = 0.0;
                self.body_level = 0.0;
                self.noise_level = 1.0;
                self.osc2_level = 0.0;
                self.osc2_decay = 0.0;
                self.osc2_amp = 0.0;
                self.osc2_ratio = 1.0;
                self.filter_mode = FilterMode::BandPass;
                self.filter.set(1_200.0, 0.5);
            }
            DrumKind::HatClosed => {
                self.amp = 1.0;
                self.amp_coef = decay_coef(0.04, sr);
                self.pitch = 0.0;
                self.pitch_coef = 0.0;
                self.body_level = 0.0;
                self.noise_level = 1.0;
                self.osc2_level = 0.3;
                self.osc2_decay = decay_coef(0.03, sr);
                self.osc2_amp = 1.0;
                self.osc2_ratio = 12.0;
                self.filter_mode = FilterMode::HighPass;
                self.filter.set(7_000.0, 0.4);
            }
            DrumKind::HatOpen => {
                self.amp = 1.0;
                self.amp_coef = decay_coef(0.35, sr);
                self.pitch = 0.0;
                self.pitch_coef = 0.0;
                self.body_level = 0.0;
                self.noise_level = 1.0;
                self.osc2_level = 0.3;
                self.osc2_decay = decay_coef(0.3, sr);
                self.osc2_amp = 1.0;
                self.osc2_ratio = 9.0;
                self.filter_mode = FilterMode::HighPass;
                self.filter.set(6_500.0, 0.3);
            }
            DrumKind::Crash => {
                self.amp = 1.0;
                self.amp_coef = decay_coef(1.2, sr);
                self.pitch = 0.0;
                self.pitch_coef = 0.0;
                self.body_level = 0.0;
                self.noise_level = 0.9;
                self.osc2_level = 0.6;
                self.osc2_decay = decay_coef(1.0, sr);
                self.osc2_amp = 1.0;
                self.osc2_ratio = 11.0;
                self.filter_mode = FilterMode::HighPass;
                self.filter.set(5_000.0, 0.2);
            }
            DrumKind::Ride => {
                self.amp = 1.0;
                self.amp_coef = decay_coef(0.9, sr);
                self.pitch = 0.0;
                self.pitch_coef = 0.0;
                self.body_level = 0.0;
                self.noise_level = 0.4;
                self.osc2_level = 0.7;
                self.osc2_decay = decay_coef(0.8, sr);
                self.osc2_amp = 1.0;
                self.osc2_ratio = 7.5;
                self.filter_mode = FilterMode::HighPass;
                self.filter.set(4_500.0, 0.25);
            }
            DrumKind::TomLow | DrumKind::TomMid | DrumKind::TomHigh => {
                let base = match kind {
                    DrumKind::TomLow => 110.0,
                    DrumKind::TomMid => 165.0,
                    _ => 240.0,
                };
                self.amp = 1.0;
                self.amp_coef = decay_coef(0.4, sr);
                self.pitch = base * 1.5;
                self.pitch_coef = decay_coef(0.08, sr);
                self.body_level = 0.9;
                self.noise_level = 0.1;
                self.osc2_level = 0.0;
                self.osc2_decay = 0.0;
                self.osc2_amp = 0.0;
                self.osc2_ratio = 1.0;
                self.filter_mode = FilterMode::LowPass;
                self.filter.set(2_800.0, 0.05);
            }
            DrumKind::Perc => {
                self.amp = 1.0;
                self.amp_coef = decay_coef(0.06, sr);
                self.pitch = 800.0;
                self.pitch_coef = decay_coef(0.02, sr);
                self.body_level = 0.7;
                self.noise_level = 0.25;
                self.osc2_level = 0.0;
                self.osc2_decay = 0.0;
                self.osc2_amp = 0.0;
                self.osc2_ratio = 1.0;
                self.filter_mode = FilterMode::BandPass;
                self.filter.set(2_500.0, 0.2);
            }
            DrumKind::Cowbell => {
                self.amp = 1.0;
                self.amp_coef = decay_coef(0.18, sr);
                self.pitch = 587.0;
                self.pitch_coef = 0.0;
                self.body_level = 0.6;
                self.noise_level = 0.0;
                self.osc2_level = 0.6;
                self.osc2_decay = decay_coef(0.18, sr);
                self.osc2_amp = 1.0;
                self.osc2_ratio = 1.5;
                self.filter_mode = FilterMode::BandPass;
                self.filter.set(900.0, 0.3);
            }
        }
    }

    /// Mix-add `frames` frames into `out` (stereo interleaved).
    pub fn process_block(&mut self, out: &mut [f32], frames: usize, channel_gain: f32) {
        if !self.active {
            return;
        }
        for f in 0..frames {
            self.pitch *= 1.0 - self.pitch_coef;
            let p = self.pitch.max(20.0);
            let body = self.osc1.tick(p, Waveform::Sine) * self.body_level;
            let n = self.noise.tick(0.0, Waveform::Noise) * self.noise_level;
            let click = if self.osc2_level > 0.0 {
                self.osc2_amp *= 1.0 - self.osc2_decay;
                self.osc2.tick(p * self.osc2_ratio, Waveform::Square)
                    * self.osc2_level
                    * self.osc2_amp
            } else {
                0.0
            };
            let s = body + n + click;
            let filtered = self.filter.process_mono(s, self.filter_mode);
            let env = self.amp;
            self.amp *= 1.0 - self.amp_coef;
            let v = filtered * env * self.velocity * channel_gain;
            out[2 * f] += v * self.pan_l;
            out[2 * f + 1] += v * self.pan_r;
        }
        if self.amp < 1e-4 {
            self.active = false;
        }
    }
}

#[inline]
fn decay_coef(seconds: f32, sample_rate: f32) -> f32 {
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
    fn gm_kick_maps_to_kick() {
        assert_eq!(gm_map(36), DrumKind::Kick);
        assert_eq!(gm_map(35), DrumKind::Kick);
    }

    #[test]
    fn unknown_note_falls_back_to_perc() {
        assert_eq!(gm_map(120), DrumKind::Perc);
    }

    #[test]
    fn triggered_kick_produces_output() {
        let mut d = DrumVoice::new(48_000.0);
        d.trigger(DrumKind::Kick, 100, 0.0, 1);
        let mut buf = vec![0.0_f32; 2_048];
        d.process_block(&mut buf, 1_024, 1.0);
        let energy: f32 = buf.iter().map(|s| s * s).sum();
        assert!(energy > 0.0);
    }

    #[test]
    fn triggered_drum_eventually_decays() {
        let mut d = DrumVoice::new(48_000.0);
        d.trigger(DrumKind::HatClosed, 100, 0.0, 1);
        let mut buf = vec![0.0_f32; 2_048];
        for _ in 0..256 {
            buf.fill(0.0);
            d.process_block(&mut buf, 1_024, 1.0);
        }
        assert!(!d.is_active(), "hat-closed should decay to silence");
    }

    #[test]
    fn gm_map_covers_full_gm_range_without_panic() {
        for key in 35..=81u8 {
            let kind = gm_map(key);
            // Trigger the resolved kind to confirm it's a real variant
            // that drives a voice without panicking.
            let mut d = DrumVoice::new(48_000.0);
            d.trigger(kind, 100, 0.0, u64::from(key));
            let mut buf = vec![0.0_f32; 512];
            d.process_block(&mut buf, 256, 1.0);
        }
    }

    #[test]
    fn every_drum_kind_triggers_audibly() {
        let kinds = [
            DrumKind::Kick,
            DrumKind::Snare,
            DrumKind::Clap,
            DrumKind::HatClosed,
            DrumKind::HatOpen,
            DrumKind::Crash,
            DrumKind::Ride,
            DrumKind::TomLow,
            DrumKind::TomMid,
            DrumKind::TomHigh,
            DrumKind::Perc,
            DrumKind::Cowbell,
        ];
        for k in kinds {
            let mut d = DrumVoice::new(48_000.0);
            d.trigger(k, 120, 0.0, 1);
            let mut buf = vec![0.0_f32; 512];
            d.process_block(&mut buf, 256, 1.0);
            let peak = buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
            assert!(peak > 0.0, "{k:?} produced silence");
        }
    }

    #[test]
    fn velocity_scales_amplitude() {
        let render = |vel: u8| -> f32 {
            let mut d = DrumVoice::new(48_000.0);
            d.trigger(DrumKind::Kick, vel, 0.0, 1);
            let mut buf = vec![0.0_f32; 4_096];
            d.process_block(&mut buf, 2_048, 1.0);
            buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()))
        };
        let low = render(32);
        let high = render(127);
        assert!(low > 0.0);
        assert!(high > low, "vel127 ({high}) should exceed vel32 ({low})");
    }

    #[test]
    fn pan_left_makes_left_louder() {
        let mut d = DrumVoice::new(48_000.0);
        d.trigger(DrumKind::Snare, 120, -1.0, 1);
        let mut buf = vec![0.0_f32; 1_024];
        d.process_block(&mut buf, 512, 1.0);
        let mut pl = 0.0_f32;
        let mut pr = 0.0_f32;
        let mut i = 0;
        while i + 1 < buf.len() {
            pl = pl.max(buf[i].abs());
            pr = pr.max(buf[i + 1].abs());
            i += 2;
        }
        assert!(pl > pr, "pan -1.0: left {pl} > right {pr}");
    }
}
