//! Polyphonic voice container and dispatch.
//!
//! A [`Voice`] is a per-slot record (channel, note, age) plus one
//! preallocated engine of every kind. A [`VoiceKindTag`] selects which
//! engine is live:
//!
//! - Subtractive: dual oscillators + sub + noise feeding an amp ADSR,
//!   filter ADSR, TPT-SVF, and LFO modulation. This is the default and
//!   the only kind that any pre-existing preset selects.
//! - Wavetable: phase-accumulator readout of one of the band-limited
//!   tables in a [`WavetableRegistry`], with the same amp envelope and
//!   filter behaviour as the subtractive voice.
//! - Sample: pitch-shifted sample playback against a clip in a
//!   [`SampleRegistry`], with a simple amp envelope.
//! - Fm: 6-operator phase-modulation (DX7-style) engine.
//! - Drum: a single drum voice allocated on a tonal MIDI channel.
//!
//! `Voice` itself owns no audio buffers; each engine's `process_block`
//! does the work. Every engine kind is allocated once at construction;
//! `note_on` selects one by tag and rewrites it in-place, so the audio
//! thread never allocates.

use crate::drums::DrumVoice;
use crate::env::Adsr;
use crate::filter::{FilterMode, Svf};
use crate::fm::FmVoice;
use crate::lfo::Lfo;
use crate::osc::{Oscillator, Waveform};
use crate::patch::{FilterTopology, Patch, PatchParams, VoiceKindTag};
use crate::sample::{SampleRegistry, SampleVoice};
use crate::wavetable::{WavetableRegistry, WavetableVoice};

/// Convert a MIDI note number to Hz (A4 = 69 = 440 Hz).
#[must_use]
pub fn note_to_hz(note: u8) -> f32 {
    440.0 * 2.0_f32.powf((f32::from(note) - 69.0) / 12.0)
}

/// One slot in the polyphonic voice pool. Every engine kind is
/// preallocated; `active` selects which one is currently playing or
/// parked, and the wrapper tracks scheduling metadata.
#[derive(Clone, Debug)]
pub struct Voice {
    pub(crate) channel: u8,
    pub(crate) note: u8,
    pub(crate) age: u64,
    /// Fundamental frequency selected at trigger time.
    frequency_hz: f32,
    /// `true` when a NoteOff arrived while the channel's sustain pedal
    /// (CC64) was down: the gate stays held until the pedal lifts.
    /// Cleared on the next trigger and by a pedal-up or force-release.
    pub(crate) sustained: bool,
    /// Which engine is currently selected. `note_on` sets this from
    /// the patch's [`VoiceKindTag`]; every dispatch reads it.
    active: VoiceKindTag,
    /// Subtractive engine (dual osc + sub + noise + filter).
    subtractive: Box<SubtractiveVoice>,
    /// Wavetable engine.
    wavetable: Box<WavetableVoice>,
    /// Sample-playback engine.
    sample: Box<SampleVoice>,
    /// 6-operator phase-modulation engine.
    fm: Box<FmVoice>,
    /// Single-drum voice engine on a tonal MIDI channel. Lets a
    /// producer put one drum element (kick, snare, etc.) on its own
    /// bus, with its own pan / volume / send-routing.
    drum: Box<DrumVoice>,
}

impl Voice {
    /// Construct an idle voice with every engine kind preallocated.
    /// The active kind is [`VoiceKindTag::Subtractive`] until `note_on`
    /// selects another; no engine is allocated after this point.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            channel: 0,
            note: 0,
            age: 0,
            frequency_hz: note_to_hz(0),
            sustained: false,
            active: VoiceKindTag::Subtractive,
            subtractive: Box::new(SubtractiveVoice::new(sample_rate)),
            wavetable: Box::new(WavetableVoice::new(sample_rate)),
            sample: Box::new(SampleVoice::new(sample_rate)),
            fm: Box::new(FmVoice::new(sample_rate)),
            drum: Box::new(DrumVoice::new(sample_rate)),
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

    /// Fundamental frequency selected for the current trigger.
    #[must_use]
    pub fn frequency_hz(&self) -> f32 {
        self.frequency_hz
    }

    /// Which engine kind is currently parked or playing in this slot.
    #[must_use]
    pub fn active_kind(&self) -> VoiceKindTag {
        self.active
    }

    pub(crate) fn set_live_cutoff(&mut self, cutoff_hz: f32) {
        if self.active == VoiceKindTag::Subtractive {
            self.subtractive.params.cutoff_hz = cutoff_hz;
        }
    }

    /// `true` while the engine is still producing output.
    #[must_use]
    pub fn is_active(&self) -> bool {
        match self.active {
            VoiceKindTag::Subtractive => self.subtractive.is_active(),
            VoiceKindTag::Wavetable => self.wavetable.is_active(),
            VoiceKindTag::Sample => self.sample.is_active(),
            VoiceKindTag::Fm => self.fm.is_active(),
            VoiceKindTag::Drum => self.drum.is_active(),
        }
    }

    /// `true` while the voice's gate is held.
    #[must_use]
    pub fn is_held(&self) -> bool {
        match self.active {
            VoiceKindTag::Subtractive => self.subtractive.is_held(),
            VoiceKindTag::Wavetable => self.wavetable.is_held(),
            VoiceKindTag::Sample => self.sample.is_held(),
            VoiceKindTag::Fm => self.fm.is_held(),
            // Drum voices are one-shot: they never hold a gate, so
            // `is_held()` is always false. Note-off is a no-op.
            VoiceKindTag::Drum => false,
        }
    }

    /// Reverb-send level from the live patch.
    #[must_use]
    pub fn reverb_send(&self) -> f32 {
        match self.active {
            VoiceKindTag::Subtractive => self.subtractive.reverb_send(),
            VoiceKindTag::Wavetable => self.wavetable.reverb_send(),
            VoiceKindTag::Sample => self.sample.reverb_send(),
            VoiceKindTag::Fm => 0.2,
            VoiceKindTag::Drum => 0.0,
        }
    }

    /// Trigger a note. Selects the engine implied by `patch.voice_kind`
    /// and forwards to that engine's note-on. No engine is allocated:
    /// every kind already exists in the slot.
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
        self.note_on_at_frequency(
            channel,
            key,
            velocity,
            note_to_hz(key),
            patch,
            age,
            wavetables,
            samples,
        );
    }

    /// Trigger a note at an explicitly realized frequency.
    ///
    /// This is the tuning-aware counterpart to [`Self::note_on`]. The MIDI
    /// key remains attached to the voice for note-off matching and sample
    /// selection, while every pitched engine receives `frequency_hz`.
    #[allow(clippy::too_many_arguments)]
    pub fn note_on_at_frequency(
        &mut self,
        channel: u8,
        key: u8,
        velocity: u8,
        frequency_hz: f32,
        patch: &Patch,
        age: u64,
        wavetables: &WavetableRegistry,
        samples: &SampleRegistry,
    ) {
        self.channel = channel;
        self.note = key;
        self.age = age;
        self.frequency_hz = frequency_hz.max(1.0);
        // A fresh trigger is gated normally; drop any pedal-hold state
        // carried over from the note that previously used this slot.
        self.sustained = false;
        self.active = patch.voice_kind;
        match patch.voice_kind {
            VoiceKindTag::Subtractive => {
                self.subtractive.note_on_at_frequency(
                    channel,
                    key,
                    velocity,
                    self.frequency_hz,
                    patch,
                    age,
                );
            }
            VoiceKindTag::Wavetable => {
                self.wavetable.note_on_at_frequency(
                    key,
                    velocity,
                    self.frequency_hz,
                    patch,
                    wavetables,
                );
            }
            VoiceKindTag::Sample => {
                self.sample
                    .note_on_at_frequency(key, velocity, self.frequency_hz, patch, samples);
            }
            VoiceKindTag::Fm => {
                self.fm.note_on(
                    self.frequency_hz,
                    velocity,
                    &patch.fm_config,
                    patch.pan,
                    patch.gain,
                );
            }
            VoiceKindTag::Drum => {
                // The patch's `drum_mods` carries tune / brightness /
                // decay / drive / pan-offset / etc., applied at
                // trigger time so a bus-routed kick can be tuned and
                // shaped independent of the GM drum bus.
                self.drum
                    .trigger(patch.drum_kind, velocity, patch.pan, age, patch.drum_mods);
            }
        }
    }

    /// Release the gate on whichever engine is live.
    pub fn note_off(&mut self) {
        match self.active {
            VoiceKindTag::Subtractive => self.subtractive.note_off(),
            VoiceKindTag::Wavetable => self.wavetable.note_off(),
            VoiceKindTag::Sample => self.sample.note_off(),
            VoiceKindTag::Fm => self.fm.note_off(),
            VoiceKindTag::Drum => {
                // Drum voices are one-shot; note_off has no effect.
            }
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
        match self.active {
            VoiceKindTag::Subtractive => {
                self.subtractive.process_block(
                    out,
                    frames,
                    pitch_bend_semi,
                    mod_wheel,
                    channel_gain,
                    channel_pan,
                );
            }
            VoiceKindTag::Wavetable => {
                self.wavetable
                    .process_block(out, frames, pitch_bend_semi, mod_wheel, channel_gain);
            }
            VoiceKindTag::Sample => {
                self.sample
                    .process_block(out, frames, pitch_bend_semi, mod_wheel, channel_gain);
            }
            VoiceKindTag::Fm => {
                // The FM path uses only the trigger-time pan; channel
                // pan is not applied to FM voices.
                let _ = channel_pan;
                self.fm
                    .process_block(out, frames, pitch_bend_semi, mod_wheel, channel_gain);
            }
            VoiceKindTag::Drum => {
                // Drums don't respond to pitch bend, mod wheel, or
                // live channel pan; the DrumVoice mixed its pan at
                // trigger time. `channel_gain` does compose through
                // (CC#7 still works for channel volume).
                let _ = (pitch_bend_semi, mod_wheel, channel_pan);
                self.drum.process_block(out, frames, channel_gain);
            }
        }
    }
}

/// Maximum number of unison sub-voices per oscillator pair. `7`
/// matches the JP-8000 supersaw, which is the most common preset
/// target. Above 7 the stack starts to phase-cancel itself unless
/// you also widen the detune past audibility.
pub const MAX_UNISON_VOICES: usize = 7;

/// Subtractive-synth voice: dual oscillators + sub + noise → amp env →
/// filter (with envelope and LFO modulation) → pan / gain.
#[derive(Clone, Debug)]
pub struct SubtractiveVoice {
    pub(crate) sample_rate: f32,
    /// Unison oscillator stack for `osc1`. Index `0` is always
    /// active; indices `1..unison_voices` are active only when the
    /// patch requests them.
    osc1: [Oscillator; MAX_UNISON_VOICES],
    /// Same for `osc2`.
    osc2: [Oscillator; MAX_UNISON_VOICES],
    /// Detune offset per unison voice in cents, sampled at note-on
    /// from `patch.unison_detune_cents`. Index `0` is always `0.0`.
    unison_detune_cents: [f32; MAX_UNISON_VOICES],
    /// Per-unison-voice pan-left coefficient (`cos(theta)`).
    unison_pan_l: [f32; MAX_UNISON_VOICES],
    /// Per-unison-voice pan-right coefficient (`sin(theta)`).
    unison_pan_r: [f32; MAX_UNISON_VOICES],
    /// Number of unison voices currently active (1..=MAX_UNISON_VOICES).
    unison_count: u8,
    /// Reciprocal of `unison_count` for level normalisation.
    unison_norm: f32,
    sub: Oscillator,
    noise: Oscillator,
    pink_rows: [f32; 7],
    pink_counter: u32,
    pink_running: f32,
    amp_env: Adsr,
    filt_env: Adsr,
    filter: Svf,
    /// Moog ladder state (4 one-pole stages + feedback) used when
    /// `patch.filter_topology == Ladder`. Zero-cost when SVF is
    /// selected: the array stays untouched.
    ladder: [f32; 4],
    /// One-pole sub-stage cache for the ladder (for SIMD-free TPT).
    ladder_state: [f32; 4],
    lfo: Lfo,
    /// Second LFO. Used when `patch.lfo2_freq_hz > 0`.
    lfo2: Lfo,
    params: PatchParams,
    velocity: f32,
    base_freq: f32,
    target_freq: f32,
    current_freq: f32,
    porta_coef: f32,
    pan_l: f32,
    pan_r: f32,
    note: u8,
    /// Per-voice random tuning offset in cents, sampled at note-on
    /// from `patch.voice_drift` and a PRNG. Adds analog "no two
    /// notes the same" character.
    drift_cents: f32,
    /// Per-voice random cutoff offset in octaves, same source.
    drift_cutoff_oct: f32,
    /// Sample counter for LFO1 fade-in.
    samples_since_trigger: u32,
    /// PRNG state for per-voice randomisation (drift, unison phases).
    rng_state: u32,
    /// Last stereo output sample this voice emitted (post-gain,
    /// post-pan), tracked so a steal can fade the old tone out from
    /// its exact final level with no discontinuity.
    last_out_l: f32,
    last_out_r: f32,
    /// Declick fade held over from a stolen note: the emitted output
    /// at the steal boundary, ramped linearly to zero over
    /// `declick_len` samples while the new note starts.
    declick_l: f32,
    declick_r: f32,
    /// Remaining samples in the active declick fade (0 = inactive).
    declick_remaining: u32,
    /// Declick fade length in samples (a few ms at the host rate).
    declick_len: u32,
}

impl SubtractiveVoice {
    /// Construct an idle voice at the given host sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(1.0);
        let mk = || Oscillator::new(sr);
        Self {
            sample_rate: sr,
            osc1: [mk(), mk(), mk(), mk(), mk(), mk(), mk()],
            osc2: [mk(), mk(), mk(), mk(), mk(), mk(), mk()],
            unison_detune_cents: [0.0; MAX_UNISON_VOICES],
            unison_pan_l: [std::f32::consts::FRAC_1_SQRT_2; MAX_UNISON_VOICES],
            unison_pan_r: [std::f32::consts::FRAC_1_SQRT_2; MAX_UNISON_VOICES],
            unison_count: 1,
            unison_norm: 1.0,
            sub: Oscillator::new(sr),
            noise: Oscillator::new(sr),
            pink_rows: [0.0; 7],
            pink_counter: 0,
            pink_running: 0.0,
            amp_env: Adsr::new(sr),
            filt_env: Adsr::new(sr),
            filter: Svf::new(sr),
            ladder: [0.0; 4],
            ladder_state: [0.0; 4],
            lfo: Lfo::new(sr),
            lfo2: Lfo::new(sr),
            params: PatchParams::default(),
            velocity: 1.0,
            base_freq: 440.0,
            target_freq: 440.0,
            current_freq: 440.0,
            porta_coef: 1.0,
            pan_l: std::f32::consts::FRAC_1_SQRT_2,
            pan_r: std::f32::consts::FRAC_1_SQRT_2,
            note: 0,
            drift_cents: 0.0,
            drift_cutoff_oct: 0.0,
            samples_since_trigger: 0,
            rng_state: 0x9E37_79B9,
            last_out_l: 0.0,
            last_out_r: 0.0,
            declick_l: 0.0,
            declick_r: 0.0,
            declick_remaining: 0,
            // 3 ms declick fade, at least one sample.
            declick_len: ((sr * 0.003) as u32).max(1),
        }
    }

    /// Step the per-voice xorshift PRNG. Used for drift and unison
    /// phase randomisation. Returns a value in `[0, 1)`.
    #[inline]
    fn next_rand_unit(&mut self) -> f32 {
        let mut x = self.rng_state | 1;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x >> 8) as f32 / ((1u32 << 24) as f32)
    }

    /// Same but signed `[-1, 1)`.
    #[inline]
    fn next_rand_signed(&mut self) -> f32 {
        self.next_rand_unit() * 2.0 - 1.0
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
    pub fn note_on(&mut self, channel: u8, note: u8, velocity: u8, patch: &Patch, age: u64) {
        self.note_on_at_frequency(channel, note, velocity, note_to_hz(note), patch, age);
    }

    /// Trigger a subtractive voice at an explicitly realized frequency.
    pub fn note_on_at_frequency(
        &mut self,
        _channel: u8,
        note: u8,
        velocity: u8,
        frequency_hz: f32,
        patch: &Patch,
        age: u64,
    ) {
        // Voice-steal declick: if this voice is still sounding, seed a
        // short fade from its exact last output level. The oscillator
        // phase, filter memory, and envelopes are all reset below,
        // which would otherwise snap the waveform and click; the fade
        // ramps the old tone's final sample down to zero over the next
        // few ms while the new note builds up.
        if self.is_active() {
            self.declick_l = self.last_out_l;
            self.declick_r = self.last_out_r;
            self.declick_remaining = self.declick_len;
        }
        self.note = note;
        self.velocity = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        self.params = patch.params;

        // Seed per-voice PRNG from (note, age) so each trigger has
        // an independent random stream for drift and unison phase.
        self.rng_state = (u32::from(note).wrapping_mul(0x9E37_79B9))
            .wrapping_add(age as u32)
            .wrapping_add(0x12345);
        if self.rng_state == 0 {
            self.rng_state = 1;
        }

        // Configure the unison stack.
        let n = self.params.unison_voices.clamp(1, MAX_UNISON_VOICES as u8) as usize;
        self.unison_count = n as u8;
        // Energy-preserving level normalisation: each voice scaled
        // by 1/sqrt(N) so the summed RMS stays roughly constant
        // regardless of how many voices are stacked.
        self.unison_norm = 1.0 / (n as f32).sqrt();
        let detune_max = self.params.unison_detune_cents;
        let stereo = self.params.unison_stereo.clamp(0.0, 1.0);
        let phase_rand = self.params.unison_phase_random.clamp(0.0, 1.0);
        for i in 0..MAX_UNISON_VOICES {
            if i < n {
                // Symmetric spread across [-detune_max, +detune_max].
                let pos = if n == 1 {
                    0.0
                } else {
                    (i as f32 / (n - 1) as f32) * 2.0 - 1.0
                };
                self.unison_detune_cents[i] = pos * detune_max;
                // Per-voice pan coefficients on a SUM-PRESERVING basis:
                // the centre position (`pos=0`) contributes `1.0` to
                // both L and R so the historical single-voice mono
                // path stays bit-identical. Outer voices use equal-
                // power pan around the centre point; we subtract the
                // centre's contribution (`FRAC_1_SQRT_2`) to keep the
                // sum at unity when `stereo == 0`. Multiply by 2 so
                // hard-pan reaches the same channel-only level the
                // master-pan formula would produce.
                let pan_pos = pos * stereo;
                let theta = (pan_pos + 1.0) * std::f32::consts::FRAC_PI_4;
                let center = std::f32::consts::FRAC_1_SQRT_2;
                // Linear blend between mono (sum-to-1) and panned.
                let l_pan = theta.cos() * std::f32::consts::SQRT_2;
                let r_pan = theta.sin() * std::f32::consts::SQRT_2;
                self.unison_pan_l[i] = if stereo == 0.0 || n == 1 { 1.0 } else { l_pan };
                self.unison_pan_r[i] = if stereo == 0.0 || n == 1 { 1.0 } else { r_pan };
                let _ = center;
                // Phase init: 0 for the centre voice, randomised for
                // the rest scaled by phase_random. Each oscillator
                // pair (osc1 + osc2) starts at the same phase so
                // detune produces beating, not static comb-filtering.
                self.osc1[i].reset();
                self.osc2[i].reset();
                if i > 0 && phase_rand > 0.0 {
                    let r1 = self.next_rand_unit() * phase_rand;
                    let r2 = self.next_rand_unit() * phase_rand;
                    self.osc1[i].set_phase(r1);
                    self.osc2[i].set_phase(r2);
                }
            }
        }
        // Re-seed noise generators.
        let noise_seed = u32::from(note).wrapping_mul(2_654_435_761).max(1);
        self.sub.reset();
        self.noise.seed_noise(noise_seed);
        // Pink-noise state reset.
        self.pink_rows = [0.0; 7];
        self.pink_counter = 0;
        self.pink_running = 0.0;
        self.lfo.reset();
        self.lfo2.reset();

        // Per-voice analog drift, sampled once at note-on and held.
        let drift = self.params.voice_drift.clamp(0.0, 1.0);
        if drift > 0.0 {
            // Up to ±6 cents and ±0.08 octaves at drift=1.
            self.drift_cents = self.next_rand_signed() * drift * 6.0;
            self.drift_cutoff_oct = self.next_rand_signed() * drift * 0.08;
        } else {
            self.drift_cents = 0.0;
            self.drift_cutoff_oct = 0.0;
        }

        self.samples_since_trigger = 0;
        self.ladder = [0.0; 4];
        self.ladder_state = [0.0; 4];

        self.amp_env.set_params(self.params.amp_env);
        self.filt_env.set_params(self.params.filt_env);
        self.amp_env.gate_on();
        self.filt_env.gate_on();
        self.filter.reset();

        let pan = self.params.pan.clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.pan_l = theta.cos();
        self.pan_r = theta.sin();

        let f = frequency_hz.max(1.0);
        self.base_freq = f;
        self.target_freq = f;
        if !self.amp_env.is_active() || self.params.portamento <= 0.0 {
            self.current_freq = f;
        }
        self.porta_coef = porta_coef(self.params.portamento, self.sample_rate);
    }

    #[inline]
    fn pink_tick(&mut self) -> f32 {
        // Voss-McCartney pink noise (1/f spectrum): cheap, ~3 dB/oct
        // tilt. Uses the same xorshift state we already have on the
        // voice for free.
        self.pink_counter = self.pink_counter.wrapping_add(1);
        let n = self.pink_counter.trailing_zeros().min(6) as usize;
        let old = self.pink_rows[n];
        // Step PRNG inline (cheaper than self.next_rand_unit which
        // does two shifts).
        let mut x = self.rng_state | 1;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        let new = (x as i32 as f32) / (i32::MAX as f32);
        self.pink_rows[n] = new;
        self.pink_running += new - old;
        let mut y = self.rng_state | 1;
        y ^= y << 13;
        y ^= y >> 17;
        y ^= y << 5;
        self.rng_state = y;
        let hf = (y as i32 as f32) / (i32::MAX as f32) * 0.5;
        (self.pink_running + hf) * 0.18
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
        let pan = (self.params.pan + channel_pan).clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.pan_l = theta.cos();
        self.pan_r = theta.sin();
        let p = self.params;
        let detune_ratio =
            cents_to_ratio(p.osc2_detune_cents) * 2.0_f32.powi(i32::from(p.osc2_octave));
        let sub_ratio = 0.5_f32;
        let lfo_amount_pitch = p.lfo_to_pitch + mod_wheel * p.mod_to_pitch;
        let lfo_amount_cut = p.lfo_to_cutoff + mod_wheel * p.mod_to_cutoff;
        let unison_n = self.unison_count as usize;
        let unison_norm = self.unison_norm;
        let drift_pitch_ratio = cents_to_ratio(self.drift_cents);
        let drift_cutoff_mult = 2.0_f32.powf(self.drift_cutoff_oct);
        let drive_pre_g = 1.0 + p.drive_pre.max(0.0) * 5.0;
        let drive_pre_norm = if p.drive_pre > 0.0 {
            1.0 / drive_pre_g.tanh()
        } else {
            1.0
        };
        let drive_post_g = 1.0 + p.drive_post.max(0.0) * 5.0;
        let drive_post_norm = if p.drive_post > 0.0 {
            1.0 / drive_post_g.tanh()
        } else {
            1.0
        };
        let fade_in_samples = (p.lfo_fade_in_s.max(0.0) * self.sample_rate) as u32;
        let use_pink = p.noise_pink;
        let use_ladder = matches!(p.filter_topology, FilterTopology::Ladder);
        let pink_mode = use_pink;
        let primary_lfo_shape = p.lfo_shape;
        let primary_lfo_freq = p.lfo_freq_hz;
        let secondary_lfo_shape = p.lfo2_shape;
        let secondary_lfo_freq = p.lfo2_freq_hz;
        let secondary_lfo_active = secondary_lfo_freq > 0.0
            || p.lfo2_to_pitch != 0.0
            || p.lfo2_to_cutoff != 0.0
            || p.lfo2_to_amp != 0.0;

        for f in 0..frames {
            self.current_freq += (self.target_freq - self.current_freq) * self.porta_coef;
            let bent = self.current_freq * 2.0_f32.powf(pitch_bend_semi / 12.0) * drift_pitch_ratio;

            // LFO1 with fade-in.
            let primary_lfo_raw = self.lfo.tick(primary_lfo_freq, primary_lfo_shape);
            let primary_lfo_fade =
                if fade_in_samples == 0 || self.samples_since_trigger >= fade_in_samples {
                    1.0
                } else {
                    self.samples_since_trigger as f32 / fade_in_samples as f32
                };
            let primary_lfo_value = primary_lfo_raw * primary_lfo_fade;
            self.samples_since_trigger = self.samples_since_trigger.saturating_add(1);

            // LFO2 (no fade-in by design - LFO2 is typically slow
            // pad-breath or chorus-rate, not vibrato).
            let secondary_lfo_value = if secondary_lfo_active {
                self.lfo2.tick(secondary_lfo_freq, secondary_lfo_shape)
            } else {
                0.0
            };

            let pitch_mod = 2.0_f32.powf(
                (primary_lfo_value * lfo_amount_pitch + secondary_lfo_value * p.lfo2_to_pitch)
                    / 12.0,
            );
            let freq1 = bent * pitch_mod;
            let freq2_base = freq1 * detune_ratio;
            let freq_sub = freq1 * sub_ratio;

            // Unison stack on osc1 and osc2: each sub-voice runs at
            // freq1/freq2 multiplied by its detune ratio and is
            // panned into L/R via its precomputed pan coefficients.
            // To preserve mono compatibility we accumulate L and R
            // separately, then mix into the output buffer at the end.
            let (mut oscs_l, mut oscs_r) = (0.0_f32, 0.0_f32);
            for i in 0..unison_n {
                let det = cents_to_ratio(self.unison_detune_cents[i]);
                let f1 = freq1 * det;
                let f2 = freq2_base * det;
                let o1 = self.osc1[i].tick(f1, p.osc1_wave) * p.osc1_level;
                let o2 = self.osc2[i].tick(f2, p.osc2_wave) * p.osc2_level;
                let s_i = (o1 + o2) * unison_norm;
                oscs_l += s_i * self.unison_pan_l[i];
                oscs_r += s_i * self.unison_pan_r[i];
            }

            // Sub and noise: mono, summed into both channels.
            let su = self.sub.tick(freq_sub, p.sub_wave) * p.sub_level;
            let no_raw = if pink_mode {
                self.pink_tick()
            } else {
                self.noise.tick(0.0, Waveform::Noise)
            };
            let no = no_raw * p.noise_level;
            let mono_extra = su + no;
            let mut left = oscs_l + mono_extra;
            let mut right = oscs_r + mono_extra;

            // Pre-filter drive (tanh, normalised so peak stays ~1.0).
            if p.drive_pre > 0.0 {
                left = (left * drive_pre_g).tanh() * drive_pre_norm;
                right = (right * drive_pre_g).tanh() * drive_pre_norm;
            }

            // Filter envelope + LFO modulation of cutoff.
            let env_f = self.filt_env.tick();
            let cutoff = (p.cutoff_hz
                * 2.0_f32.powf(
                    env_f * p.filt_env_amount
                        + primary_lfo_value * lfo_amount_cut
                        + secondary_lfo_value * p.lfo2_to_cutoff,
                )
                * key_track_ratio(p.key_track, self.note)
                * drift_cutoff_mult)
                .clamp(20.0, 0.45 * self.sample_rate);
            let res = p.resonance;
            if use_ladder {
                left = self.ladder_tick_mono(left, cutoff, res, 0);
                right = self.ladder_tick_mono(right, cutoff, res, 1);
                // ladder_tick_mono uses ladder_state[0..2] for L,
                // [2..4] for R via the channel index argument.
            } else {
                self.filter.set(cutoff, res);
                let (l2, r2) = self.filter.process_stereo(left, right, p.filter_mode);
                left = l2;
                right = r2;
            }

            // Post-filter drive.
            if p.drive_post > 0.0 {
                left = (left * drive_post_g).tanh() * drive_post_norm;
                right = (right * drive_post_g).tanh() * drive_post_norm;
            }

            let env_a = self.amp_env.tick();
            let amp_lfo =
                1.0 + primary_lfo_value * p.lfo_to_amp + secondary_lfo_value * p.lfo2_to_amp;
            let amp = env_a * self.velocity * p.gain * channel_gain * amp_lfo;
            let voice_l = left * amp * self.pan_l;
            let voice_r = right * amp * self.pan_r;

            // Voice-steal declick: crossfade the held tail out while
            // the fresh note fades in. At the steal boundary the fade
            // emits exactly the previous output sample (out_frac = 1),
            // so there is no discontinuity; over `declick_len` samples
            // the new note takes over cleanly.
            let (emit_l, emit_r) = if self.declick_remaining > 0 {
                let out_frac = self.declick_remaining as f32 / self.declick_len as f32;
                let in_frac = 1.0 - out_frac;
                self.declick_remaining -= 1;
                (
                    voice_l * in_frac + self.declick_l * out_frac,
                    voice_r * in_frac + self.declick_r * out_frac,
                )
            } else {
                (voice_l, voice_r)
            };
            out[2 * f] += emit_l;
            out[2 * f + 1] += emit_r;
            self.last_out_l = emit_l;
            self.last_out_r = emit_r;
        }
    }

    /// One sample of 4-pole Moog ladder filter (Zavalishin TPT).
    /// Each one-pole stage has its own `tanh` saturator for the
    /// classic analog character; the global feedback `k` drives
    /// the filter into resonance and self-oscillation.
    ///
    /// `channel` selects between two independent state arrays so
    /// the same voice can run stereo without crosstalk:
    /// channel 0 uses `ladder[0..2]` + `ladder_state[0..2]`,
    /// channel 1 uses `ladder[2..4]` + `ladder_state[2..4]`.
    /// (We pack four stages into the same arrays but in stereo
    /// mode only run two each; mono pre-stereo path always uses
    /// channel 0 with all four stages.)
    #[inline]
    fn ladder_tick_mono(&mut self, x: f32, cutoff: f32, resonance: f32, channel: usize) -> f32 {
        let g = (std::f32::consts::PI * cutoff / self.sample_rate).tan();
        let g_norm = g / (1.0 + g);
        // Resonance: 0..1 maps to k = 0..4.5 so we can reach (and
        // slightly exceed) self-oscillation at k=4.
        let k = resonance.clamp(0.0, 1.0) * 4.5;
        // Compensate feedback for the integrator's gain at cutoff
        // so the filter response stays musical across the frequency
        // range. Zavalishin's TPT compensation.
        let g4 = g_norm * g_norm * g_norm * g_norm;
        let s_base = channel * 2;
        let s0 = self.ladder[s_base];
        let s1 = self.ladder[s_base + 1];
        let s2 = self.ladder_state[s_base];
        let s3 = self.ladder_state[s_base + 1];
        let s_acc = g_norm * g_norm * g_norm * s0 + g_norm * g_norm * s1 + g_norm * s2 + s3;
        let denom = 1.0 + k * g4;
        // Implicit feedback solution.
        let u = (x - k * (s_acc / denom)).tanh();
        // Cascade four one-pole TPT stages.
        let v0 = (u - s0) * g_norm;
        let y0 = v0 + s0;
        self.ladder[s_base] = y0 + v0;
        let v1 = (y0 - s1) * g_norm;
        let y1 = v1 + s1;
        self.ladder[s_base + 1] = y1 + v1;
        let v2 = (y1 - s2) * g_norm;
        let y2 = v2 + s2;
        self.ladder_state[s_base] = y2 + v2;
        let v3 = (y2 - s3) * g_norm;
        let y3 = v3 + s3;
        self.ladder_state[s_base + 1] = y3 + v3;
        y3
    }

    /// Reverb-send level from the patch.
    #[must_use]
    pub fn reverb_send(&self) -> f32 {
        self.params.reverb_send
    }

    /// Filter mode currently in use.
    #[must_use]
    pub fn filter_mode(&self) -> FilterMode {
        self.params.filter_mode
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

    #[test]
    fn voice_steal_has_no_boundary_click() {
        // Play a note to steady state, then steal the still-sounding
        // voice with a new note. The declick crossfade must emit the
        // previous output level at the steal boundary so there is no
        // single-sample discontinuity; a hard phase/filter reset would
        // jump by up to the oscillator's full amplitude.
        let sr = 48_000.0;
        let mut v = Voice::new(sr);
        let patch = clean_patch();
        v.note_on(0, 60, 100, &patch, 0, &empty_wt(), &empty_smp());
        let frames = 512;
        let mut a = vec![0.0_f32; frames * 2];
        for _ in 0..8 {
            a.fill(0.0);
            v.process_block(&mut a, frames, 0.0, 0.0, 1.0, 0.0);
        }
        // Confirm the pre-steal voice is genuinely producing signal, so
        // the boundary is a real discontinuity risk.
        let last_l = a[(frames - 1) * 2];
        let last_r = a[(frames - 1) * 2 + 1];
        let pre_peak = a
            .chunks_exact(2)
            .map(|c| c[0].abs().max(c[1].abs()))
            .fold(0.0_f32, f32::max);
        assert!(pre_peak > 0.1, "pre-steal voice too quiet: {pre_peak}");
        // Steal: a new note on the still-active voice.
        assert!(v.is_active());
        v.note_on(0, 67, 100, &patch, 1, &empty_wt(), &empty_smp());
        let mut b = vec![0.0_f32; frames * 2];
        v.process_block(&mut b, frames, 0.0, 0.0, 1.0, 0.0);
        let step = (b[0] - last_l).abs().max((b[1] - last_r).abs());
        assert!(
            step < 0.01,
            "voice-steal boundary click: step {step} (last=({last_l},{last_r}), first=({},{}))",
            b[0],
            b[1]
        );
    }

    fn mono_from_stereo(buf: &[f32]) -> Vec<f32> {
        buf.chunks_exact(2).map(|c| (c[0] + c[1]) * 0.5).collect()
    }

    fn clean_patch() -> Patch {
        Patch {
            params: PatchParams {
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
                ..PatchParams::default()
            },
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
        assert_eq!(v.active_kind(), VoiceKindTag::Wavetable);
        assert!(v.is_active());
    }

    #[test]
    fn voice_kind_switches_to_sample() {
        let mut v = Voice::new(48_000.0);
        let mut patch = Patch::default();
        patch.voice_kind = VoiceKindTag::Sample;
        patch.sample_clip_id = 0;
        v.note_on(0, 60, 100, &patch, 0, &empty_wt(), &empty_smp());
        assert_eq!(v.active_kind(), VoiceKindTag::Sample);
    }
}
