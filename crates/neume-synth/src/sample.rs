//! Pitch-shifted sample-playback voice and registry.
//!
//! A [`SampleRegistry`] stores small mono PCM clips by `u32` id. Each
//! [`SampleVoice`] grabs a clip by id at note-on and reads it back at a
//! pitch-shifted rate computed from `(midi_note - root_note)`. The
//! playhead steps through the clip in fractional source frames; output
//! samples come from a 4-point cubic Hermite interpolator (kept
//! bit-compatible with `neume_engine::clip_player::hermite4`).
//!
//! All clips are preallocated into the registry; the audio thread
//! never allocates.

use std::collections::HashMap;
use std::sync::Arc;

use crate::env::Adsr;
use crate::patch::{Patch, PatchParams};
use crate::voice::note_to_hz;

/// One immutable mono PCM clip plus its tuning metadata.
#[derive(Clone, Debug)]
pub struct SampleClip {
    samples: Arc<Vec<f32>>,
    root_note: u8,
    sample_rate: u32,
}

impl SampleClip {
    /// Build a clip from owned mono PCM, tuned so that note `root_note`
    /// plays at `1.0` pitch ratio.
    #[must_use]
    pub fn new(samples: Vec<f32>, root_note: u8, sample_rate: u32) -> Self {
        Self {
            samples: Arc::new(samples),
            root_note,
            sample_rate: sample_rate.max(1),
        }
    }

    /// Number of source frames.
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.samples.len()
    }

    /// Root MIDI note (1.0 pitch ratio).
    #[must_use]
    pub fn root_note(&self) -> u8 {
        self.root_note
    }

    /// Source sample rate.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Mono PCM samples.
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
}

/// Pre-built collection of sample clips, addressed by `u32` id.
#[derive(Clone, Debug)]
pub struct SampleRegistry {
    clips: HashMap<u32, SampleClip>,
}

impl SampleRegistry {
    /// Build an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            clips: HashMap::new(),
        }
    }

    /// Insert (or replace) a clip at `id`.
    pub fn insert(&mut self, id: u32, clip: SampleClip) {
        self.clips.insert(id, clip);
    }

    /// Look up a clip by id.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&SampleClip> {
        self.clips.get(&id)
    }

    /// Number of clips.
    #[must_use]
    pub fn len(&self) -> usize {
        self.clips.len()
    }

    /// `true` if no clips are loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    /// Build the default set of in-tree clips used by the bundled
    /// sample presets: a tiny sine pulse (id 0) and a tiny saw pulse
    /// (id 1). Both are root-tuned to MIDI note 60 (middle C).
    #[must_use]
    pub fn default_set() -> Self {
        let mut r = Self::new();
        r.insert(0, SampleClip::new(default_sine_clip(), 60, 48_000));
        r.insert(1, SampleClip::new(default_saw_clip(), 60, 48_000));
        r
    }
}

impl Default for SampleRegistry {
    fn default() -> Self {
        Self::default_set()
    }
}

/// One pitch-shifted sample-playback voice.
#[derive(Clone, Debug)]
pub struct SampleVoice {
    sample_rate: f32,
    clip: Option<SampleClip>,
    playhead: f64,
    rate: f64,
    amp_env: Adsr,
    params: PatchParams,
    velocity: f32,
    pan_l: f32,
    pan_r: f32,
    finished: bool,
}

impl SampleVoice {
    /// Construct an idle voice.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            clip: None,
            playhead: 0.0,
            rate: 1.0,
            amp_env: Adsr::new(sample_rate),
            params: PatchParams::default(),
            velocity: 1.0,
            pan_l: std::f32::consts::FRAC_1_SQRT_2,
            pan_r: std::f32::consts::FRAC_1_SQRT_2,
            finished: true,
        }
    }

    /// `true` while either the envelope or the playhead is still live.
    #[must_use]
    pub fn is_active(&self) -> bool {
        !self.finished && self.amp_env.is_active()
    }

    /// `true` while the gate is held (pre-release).
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.amp_env.is_held()
    }

    /// Trigger a note. Pulls the clip identified by `patch.sample_clip_id`
    /// from `registry`; if missing, the voice stays idle.
    pub fn note_on(&mut self, note: u8, velocity: u8, patch: &Patch, registry: &SampleRegistry) {
        self.note_on_at_frequency(note, velocity, note_to_hz(note), patch, registry);
    }

    /// Trigger a sample at an explicitly realized target frequency.
    pub fn note_on_at_frequency(
        &mut self,
        _note: u8,
        velocity: u8,
        frequency_hz: f32,
        patch: &Patch,
        registry: &SampleRegistry,
    ) {
        self.params = patch.params;
        self.velocity = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        self.playhead = 0.0;
        self.finished = false;
        self.amp_env.set_params(self.params.amp_env);
        self.amp_env.gate_on();
        let pan = self.params.pan.clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.pan_l = theta.cos();
        self.pan_r = theta.sin();
        let clip = registry.get(patch.sample_clip_id).cloned();
        if let Some(c) = clip {
            // Playback rate combines pitch shift and source-vs-host rate.
            let pitch_ratio = f64::from(frequency_hz.max(1.0)) / f64::from(note_to_hz(c.root_note));
            let sr_ratio = f64::from(c.sample_rate) / f64::from(self.sample_rate);
            self.rate = pitch_ratio * sr_ratio;
            self.clip = Some(c);
        } else {
            self.clip = None;
            self.finished = true;
        }
    }

    /// Release the gate.
    pub fn note_off(&mut self) {
        self.amp_env.gate_off();
    }

    /// Mix-add `frames` stereo frames into `out`.
    pub fn process_block(
        &mut self,
        out: &mut [f32],
        frames: usize,
        pitch_bend_semi: f32,
        _mod_wheel: f32,
        channel_gain: f32,
    ) {
        if self.finished {
            return;
        }
        let clip = match &self.clip {
            Some(c) => c.clone(),
            None => return,
        };
        let samples = clip.samples();
        let frame_count = samples.len();
        if frame_count == 0 {
            self.finished = true;
            return;
        }
        let bend_ratio = 2.0_f64.powf(f64::from(pitch_bend_semi) / 12.0);
        let step = self.rate * bend_ratio;
        let p = &self.params;

        for f in 0..frames {
            if self.playhead >= frame_count as f64 {
                self.finished = true;
                self.amp_env.gate_off();
                break;
            }
            let int_pos = self.playhead.floor() as usize;
            let frac = (self.playhead - self.playhead.floor()) as f32;
            let s = hermite_mono(samples, int_pos, frac);

            let env_a = self.amp_env.tick();
            let amp = env_a * self.velocity * p.gain * channel_gain;
            let v = s * amp;
            out[2 * f] += v * self.pan_l;
            out[2 * f + 1] += v * self.pan_r;

            self.playhead += step;
        }

        if !self.amp_env.is_active() {
            self.finished = true;
        }
    }

    /// Reverb-send level from the patch.
    #[must_use]
    pub fn reverb_send(&self) -> f32 {
        self.params.reverb_send
    }
}

/// 4-point cubic Hermite interpolation.
///
/// Keep in sync with `neume_engine::clip_player::hermite4`.
#[inline]
#[must_use]
pub fn hermite_step(samples: &[f32], pos: f64) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let int_pos = pos.floor() as usize;
    let frac = (pos - pos.floor()) as f32;
    hermite_mono(samples, int_pos, frac)
}

#[inline]
fn hermite_mono(samples: &[f32], int_pos: usize, frac: f32) -> f32 {
    let last = samples.len().saturating_sub(1);
    let pi = int_pos.min(last);
    let prev = samples[pi.saturating_sub(1)];
    let y0 = samples[pi];
    let y1 = samples[(pi + 1).min(last)];
    let y2 = samples[(pi + 2).min(last)];
    let c0 = y0;
    let c1 = 0.5 * (y1 - prev);
    let c2 = prev - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - prev) + 1.5 * (y0 - y1);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

fn default_sine_clip() -> Vec<f32> {
    // 16-frame single-cycle sine pulse.
    let n = 16;
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let phase = (i as f32 / n as f32) * std::f32::consts::TAU;
        v.push(phase.sin());
    }
    v
}

fn default_saw_clip() -> Vec<f32> {
    // 16-frame single-cycle saw ramp from -1 to (almost) +1.
    let n = 16;
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        v.push(2.0 * t - 1.0);
    }
    v
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    #[test]
    fn default_set_has_two_clips() {
        let r = SampleRegistry::default_set();
        assert_eq!(r.len(), 2);
        assert!(r.get(0).is_some());
        assert!(r.get(1).is_some());
        assert_eq!(r.get(0).unwrap().root_note(), 60);
    }

    #[test]
    fn idle_voice_emits_silence() {
        let mut v = SampleVoice::new(48_000.0);
        let mut out = vec![0.0_f32; 256];
        v.process_block(&mut out, 128, 0.0, 0.0, 1.0);
        assert!(out.iter().all(|&s| s == 0.0));
    }

    fn make_simple_clip(samples: Vec<f32>) -> (SampleRegistry, Patch) {
        let mut reg = SampleRegistry::new();
        reg.insert(7, SampleClip::new(samples, 60, 48_000));
        let mut patch = Patch::default();
        patch.sample_clip_id = 7;
        patch.amp_env.attack = 0.0;
        patch.amp_env.decay = 0.0;
        patch.amp_env.sustain = 1.0;
        patch.amp_env.release = 0.0;
        patch.gain = 1.0;
        patch.pan = 0.0;
        (reg, patch)
    }

    #[test]
    fn sample_voice_root_note_plays_first_samples_unchanged() {
        // host sample rate = source rate, root note == playing note ->
        // step is exactly 1.0 and Hermite at frac 0 returns y0.
        let samples: Vec<f32> = (0..32).map(|i| (i as f32) * 0.02).collect();
        let (reg, patch) = make_simple_clip(samples.clone());
        let mut v = SampleVoice::new(48_000.0);
        v.note_on(60, 127, &patch, &reg);
        let mut out = vec![0.0_f32; 2 * 16];
        v.process_block(&mut out, 16, 0.0, 0.0, 1.0);
        // The left channel under center pan multiplies by FRAC_1_SQRT_2.
        let factor = std::f32::consts::FRAC_1_SQRT_2;
        for i in 0..16 {
            let want = samples[i] * factor;
            let got = out[2 * i];
            assert!(
                (got - want).abs() < 1e-4,
                "frame {i}: got {got}, want {want}"
            );
        }
    }

    #[test]
    fn sample_voice_octave_up_doubles_rate() {
        // Note one octave above root => playback rate 2.0; output frame
        // N corresponds to source frame 2N.
        let samples: Vec<f32> = (0..64).map(|i| (i as f32) * 0.01).collect();
        let (reg, patch) = make_simple_clip(samples.clone());
        let mut v = SampleVoice::new(48_000.0);
        v.note_on(72, 127, &patch, &reg); // one octave above root 60
        let mut out = vec![0.0_f32; 2 * 16];
        v.process_block(&mut out, 16, 0.0, 0.0, 1.0);
        let factor = std::f32::consts::FRAC_1_SQRT_2;
        for k in 0..16 {
            let want = samples[2 * k] * factor;
            let got = out[2 * k];
            assert!(
                (got - want).abs() < 1e-4,
                "frame {k}: got {got}, want {want}"
            );
        }
    }

    #[test]
    fn missing_clip_id_keeps_voice_idle() {
        let reg = SampleRegistry::new();
        let mut patch = Patch::default();
        patch.sample_clip_id = 99;
        let mut v = SampleVoice::new(48_000.0);
        v.note_on(60, 127, &patch, &reg);
        assert!(!v.is_active());
    }
}
