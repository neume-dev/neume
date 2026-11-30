//! Subtractive-synth patch definition. [`PatchParams`] is a `Copy`
//! parameter block cached per voice on note-on, so the audio thread
//! never allocates while a patch is in use. [`Patch`] is the thin
//! control-side owner that pairs those params with a display name.

use serde::{Deserialize, Serialize};

use crate::env::AdsrParams;
use crate::filter::FilterMode;
use crate::osc::Waveform;

/// Selector for which voice engine a patch instantiates. Defaults to
/// [`VoiceKindTag::Subtractive`] so existing presets stay bit-identical.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum VoiceKindTag {
    /// Classic dual-osc + sub + noise + filter voice.
    #[default]
    Subtractive,
    /// Band-limited wavetable readout.
    Wavetable,
    /// Pitch-shifted sample playback.
    Sample,
    /// 6-operator phase-modulation (DX7-style FM).
    Fm,
    /// A single [`crate::drums::DrumKind`] rendered through the
    /// dedicated drum-synthesis engine, but allocated on a tonal
    /// MIDI channel (not the GM drum channel). This lets a producer
    /// put one drum element on its own bus with its own reverb /
    /// delay sends, sidechain compression target, panning, and
    /// gain - solving the "kick needs to be dry, snare needs to be
    /// wet, but they share channel 10" routing constraint.
    Drum,
}

/// The `Copy` parameter block of a synth patch: every numeric and
/// enum field a voice reads while rendering. Held by value on each
/// voice so `note_on` and `process_block` copy it without allocating
/// and without touching the heap.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatchParams {
    /// Primary oscillator waveform.
    pub osc1_wave: Waveform,
    /// Primary oscillator level `[0.0, 1.0]`.
    pub osc1_level: f32,
    /// Second oscillator waveform.
    pub osc2_wave: Waveform,
    /// Second oscillator level.
    pub osc2_level: f32,
    /// Second oscillator detune in cents.
    pub osc2_detune_cents: f32,
    /// Second oscillator octave shift, e.g. `-1` or `+1`.
    pub osc2_octave: i8,
    /// Sub-oscillator waveform (rendered one octave below note pitch).
    pub sub_wave: Waveform,
    /// Sub-oscillator level.
    pub sub_level: f32,
    /// White-noise level.
    pub noise_level: f32,
    /// Amp ADSR.
    pub amp_env: AdsrParams,
    /// Filter ADSR.
    pub filt_env: AdsrParams,
    /// Filter envelope depth in octaves (positive opens the filter).
    pub filt_env_amount: f32,
    /// Filter response.
    pub filter_mode: FilterMode,
    /// Filter cutoff in Hz at note 60 (middle C).
    pub cutoff_hz: f32,
    /// Filter resonance `[0.0, 1.0]`.
    pub resonance: f32,
    /// Cutoff key-track amount: 0 = no tracking, 1 = octave-per-octave.
    pub key_track: f32,
    /// LFO waveform.
    pub lfo_shape: Waveform,
    /// LFO frequency in Hz.
    pub lfo_freq_hz: f32,
    /// LFO depth applied to pitch (semitones).
    pub lfo_to_pitch: f32,
    /// LFO depth applied to filter cutoff (octaves).
    pub lfo_to_cutoff: f32,
    /// LFO depth applied to amp (`[0,1]`, modulates around unity).
    pub lfo_to_amp: f32,
    /// Mod-wheel depth applied to pitch (semitones at full wheel).
    pub mod_to_pitch: f32,
    /// Mod-wheel depth applied to filter (octaves at full wheel).
    pub mod_to_cutoff: f32,
    /// Portamento glide time in seconds.
    pub portamento: f32,
    /// Output gain multiplier.
    pub gain: f32,
    /// Stereo pan `[-1, 1]`.
    pub pan: f32,
    /// Default reverb-send level `[0, 1]` for voices using this patch.
    pub reverb_send: f32,
    /// Which voice engine renders this patch. Defaults to
    /// [`VoiceKindTag::Subtractive`].
    #[serde(default)]
    pub voice_kind: VoiceKindTag,
    /// Wavetable id used when `voice_kind == Wavetable`. Ignored
    /// otherwise.
    #[serde(default)]
    pub wavetable_id: u32,
    /// Sample-clip id used when `voice_kind == Sample`. Ignored
    /// otherwise.
    #[serde(default)]
    pub sample_clip_id: u32,

    // ---- Unison / supersaw (per-osc-pair stacking) ----------------
    /// Number of unison sub-voices per oscillator pair, `1..=7`.
    /// `1` reproduces the historical single-osc behaviour. Higher
    /// values stack detuned copies of `osc1` and `osc2` for the
    /// JP-8000 supersaw or generic chorus-stack effect.
    #[serde(default = "default_unison_voices")]
    pub unison_voices: u8,
    /// Maximum detune of the outer unison voices in cents. The
    /// remaining voices are spread linearly across `[-cents, +cents]`.
    /// `4..9` gives gentle chorus; `12..25` is JP-8000 lead character.
    #[serde(default)]
    pub unison_detune_cents: f32,
    /// Stereo spread of unison voices `[0, 1]`. `0` = mono;
    /// `1` = outer voices fully panned hard L/R using equal-power.
    #[serde(default)]
    pub unison_stereo: f32,
    /// Per-unison-voice phase randomisation `[0, 1]`. `0` resets all
    /// unison sub-voices to phase 0 (tight, percussive attack);
    /// `1` distributes them uniformly around the cycle (lush stack,
    /// avoids comb-filter cancellation at the attack).
    #[serde(default = "default_unison_phase_rand")]
    pub unison_phase_random: f32,

    // ---- Per-voice analog drift -----------------------------------
    /// Per-voice analog character: scales random tuning and cutoff
    /// offsets sampled at note-on, `[0, 1]`. `0` is dead-rail digital
    /// behaviour; `0.5` is the Diva default ("analog feel"); `1`
    /// gives audible per-note drift (each note slightly different).
    #[serde(default)]
    pub voice_drift: f32,

    // ---- Drive / saturation per voice -----------------------------
    /// Pre-filter `tanh` drive `[0, 1]`. The pre-filter saturator
    /// adds harmonics that the filter then shapes - the classic
    /// "warm-it-up-before-the-filter" colour. Counts effective gain
    /// from `1.0` (no drive) to roughly `6.0` (heavy).
    #[serde(default)]
    pub drive_pre: f32,
    /// Post-filter `tanh` drive `[0, 1]`. Adds harmonics after the
    /// filter; brighter and more aggressive than pre-filter drive.
    #[serde(default)]
    pub drive_post: f32,

    // ---- Noise colour ---------------------------------------------
    /// When `true`, the noise source emits pink noise (1/f spectrum
    /// via Voss-McCartney). When `false` (default), white noise.
    /// Pink noise is the right choice for analog-strings, brushed
    /// snares, snare-wire textures, and any "natural" noise layer.
    #[serde(default)]
    pub noise_pink: bool,

    // ---- LFO 2 (independent second LFO) ---------------------------
    /// Second LFO waveform.
    #[serde(default = "default_lfo2_shape")]
    pub lfo2_shape: Waveform,
    /// Second LFO frequency in Hz.
    #[serde(default)]
    pub lfo2_freq_hz: f32,
    /// LFO2 depth applied to pitch (semitones).
    #[serde(default)]
    pub lfo2_to_pitch: f32,
    /// LFO2 depth applied to filter cutoff (octaves).
    #[serde(default)]
    pub lfo2_to_cutoff: f32,
    /// LFO2 depth applied to amp `[0, 1]`.
    #[serde(default)]
    pub lfo2_to_amp: f32,

    // ---- LFO 1 fade-in --------------------------------------------
    /// Linear fade-in of LFO1 depth from `0` to full over this many
    /// seconds after note-on. Default `0` (LFO active from the first
    /// sample). Use `0.3..0.6` for the "vibrato that grows" effect.
    #[serde(default)]
    pub lfo_fade_in_s: f32,

    // ---- Filter topology ------------------------------------------
    /// Which filter topology to use. Defaults to `Svf` for backward
    /// compatibility; `Ladder` is a 4-pole Moog-style TPT ladder with
    /// per-stage `tanh` saturation - the classic warm low-pass.
    #[serde(default)]
    pub filter_topology: FilterTopology,

    /// 6-operator phase-modulation configuration. Used when
    /// `voice_kind == VoiceKindTag::Fm`; ignored otherwise. The
    /// default is a 2-op stack with silent operators (no audio).
    #[serde(default)]
    pub fm_config: crate::fm::FmConfig,

    /// Wavetable Z-axis position `[0, 1]`. Used when
    /// `voice_kind == VoiceKindTag::Wavetable` and the table has
    /// multiple frames; selects the morph point. `0` = first frame,
    /// `1` = last frame. Mod-routable via `mod_to_wavetable_pos`
    /// and `lfo_to_wavetable_pos`.
    #[serde(default)]
    pub wavetable_pos: f32,
    /// Mod-wheel depth applied to wavetable Z position.
    #[serde(default)]
    pub mod_to_wavetable_pos: f32,
    /// LFO1 depth applied to wavetable Z position (bipolar around
    /// the static `wavetable_pos`).
    #[serde(default)]
    pub lfo_to_wavetable_pos: f32,

    /// Drum role selected when `voice_kind == VoiceKindTag::Drum`.
    /// Defaults to [`crate::drums::DrumKind::Perc`]; presets that
    /// want a specific drum (e.g. the `kick909_bus` preset) set this
    /// to the appropriate variant.
    #[serde(default = "default_drum_kind")]
    pub drum_kind: crate::drums::DrumKind,
    /// Drum modifiers applied at trigger time when
    /// `voice_kind == VoiceKindTag::Drum`. Lets the preset tune the
    /// drum, scale its brightness, decay, drive, etc. - the same
    /// fields the drum-channel `param x.tune = N` exposes, but
    /// here baked into the preset itself.
    #[serde(default)]
    pub drum_mods: crate::drums::DrumModifiers,
}

/// One synth patch (program): a [`PatchParams`] block plus an
/// out-of-band display name. Built at the control / preset boundary;
/// voices copy the `Copy` `params` at note-on and never read `name`.
/// [`Deref`](std::ops::Deref) exposes the parameter fields directly on
/// a `Patch`, so `patch.cutoff_hz` reads through to `params.cutoff_hz`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    /// Display name (used only for diagnostics; lookups are by string
    /// key in the preset table).
    pub name: String,
    /// Every audio-rate parameter, copied onto voices at note-on. The
    /// `flatten` keeps the serialized form identical to a single flat
    /// object (name alongside every parameter field).
    #[serde(flatten)]
    pub params: PatchParams,
}

impl std::ops::Deref for Patch {
    type Target = PatchParams;
    fn deref(&self) -> &Self::Target {
        &self.params
    }
}

impl std::ops::DerefMut for Patch {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.params
    }
}

fn default_drum_kind() -> crate::drums::DrumKind {
    crate::drums::DrumKind::Perc
}

/// Filter topology selector for the tonal voice path.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FilterTopology {
    /// Cytomic TPT state-variable filter (2-pole, simultaneous
    /// LP/BP/HP). The historical default - clean, neutral, low CPU.
    #[default]
    Svf,
    /// Moog-style 4-pole ladder filter with per-stage `tanh`
    /// saturation. Resonance can be driven into self-oscillation.
    /// Warm, "analog" character with rich harmonic distortion at
    /// high drive levels.
    Ladder,
}

fn default_unison_voices() -> u8 {
    1
}

fn default_unison_phase_rand() -> f32 {
    0.5
}

fn default_lfo2_shape() -> Waveform {
    Waveform::Sine
}

/// A single addressable patch parameter. Bound 1:1 to fields on
/// [`Patch`]; resolves from a textual name through [`PatchField::from_name`]
/// so DSL `param bus.<name> = <expr>` mappings reach the audio thread
/// through one shared enumeration.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum PatchField {
    /// `cutoff_hz`.
    Cutoff,
    /// `resonance`.
    Resonance,
    /// `gain`.
    Gain,
    /// `pan`.
    Pan,
    /// `reverb_send`.
    ReverbSend,
    /// `osc1_level`.
    Osc1Level,
    /// `osc2_level`.
    Osc2Level,
    /// `osc2_detune_cents`.
    Osc2Detune,
    /// `sub_level`.
    SubLevel,
    /// `noise_level`.
    NoiseLevel,
    /// `amp_env.attack`.
    AmpAttack,
    /// `amp_env.decay`.
    AmpDecay,
    /// `amp_env.sustain`.
    AmpSustain,
    /// `amp_env.release`.
    AmpRelease,
    /// `filt_env.attack`.
    FiltAttack,
    /// `filt_env.decay`.
    FiltDecay,
    /// `filt_env.sustain`.
    FiltSustain,
    /// `filt_env.release`.
    FiltRelease,
    /// `filt_env_amount`.
    FiltEnvAmount,
    /// `key_track`.
    KeyTrack,
    /// `lfo_freq_hz`.
    LfoRate,
    /// `lfo_to_pitch`.
    LfoToPitch,
    /// `lfo_to_cutoff`.
    LfoToCutoff,
    /// `lfo_to_amp`.
    LfoToAmp,
    /// `mod_to_pitch`.
    ModToPitch,
    /// `mod_to_cutoff`.
    ModToCutoff,
    /// `portamento`.
    Portamento,
    /// `drum_mods.tune_semis`: for `VoiceKindTag::Drum` presets.
    DrumTune,
    /// `drum_mods.brightness`: for `VoiceKindTag::Drum` presets.
    DrumBrightness,
    /// `drum_mods.decay_scale`: for `VoiceKindTag::Drum` presets.
    DrumDecay,
    /// `drum_mods.drive_scale`: for `VoiceKindTag::Drum` presets.
    DrumDrive,
    /// `drum_mods.click_level`: for `VoiceKindTag::Drum` presets.
    DrumClick,
    /// `drum_mods.noise_level`: for `VoiceKindTag::Drum` presets.
    DrumNoise,
    /// `drum_mods.gain_scale`: for `VoiceKindTag::Drum` presets.
    DrumGain,
    /// `drum_mods.pan_offset`: for `VoiceKindTag::Drum` presets.
    DrumPan,
}

impl PatchField {
    /// Every field, in canonical iteration order.
    pub const ALL: &'static [Self] = &[
        Self::Cutoff,
        Self::Resonance,
        Self::Gain,
        Self::Pan,
        Self::ReverbSend,
        Self::Osc1Level,
        Self::Osc2Level,
        Self::Osc2Detune,
        Self::SubLevel,
        Self::NoiseLevel,
        Self::AmpAttack,
        Self::AmpDecay,
        Self::AmpSustain,
        Self::AmpRelease,
        Self::FiltAttack,
        Self::FiltDecay,
        Self::FiltSustain,
        Self::FiltRelease,
        Self::FiltEnvAmount,
        Self::KeyTrack,
        Self::LfoRate,
        Self::LfoToPitch,
        Self::LfoToCutoff,
        Self::LfoToAmp,
        Self::ModToPitch,
        Self::ModToCutoff,
        Self::Portamento,
        Self::DrumTune,
        Self::DrumBrightness,
        Self::DrumDecay,
        Self::DrumDrive,
        Self::DrumClick,
        Self::DrumNoise,
        Self::DrumGain,
        Self::DrumPan,
    ];

    /// Parameter identifier in the built-in synth's canonical field table.
    #[must_use]
    pub fn id(self) -> u16 {
        Self::ALL
            .iter()
            .position(|field| *field == self)
            .expect("all patch fields have a parameter identifier") as u16
    }

    /// Look up a parameter identifier from the built-in synth field table.
    #[must_use]
    pub fn from_id(id: u16) -> Option<Self> {
        Self::ALL.get(usize::from(id)).copied()
    }

    /// Unit of the plain parameter value consumed by the synthesis engine.
    #[must_use]
    pub const fn plain_unit(self) -> &'static str {
        match self {
            Self::Cutoff | Self::LfoRate => "hertz",
            Self::Osc2Detune => "cents",
            Self::DrumTune | Self::LfoToPitch | Self::ModToPitch => "semitones",
            Self::FiltEnvAmount | Self::LfoToCutoff | Self::ModToCutoff => "octaves",
            Self::AmpAttack
            | Self::AmpDecay
            | Self::AmpRelease
            | Self::FiltAttack
            | Self::FiltDecay
            | Self::FiltRelease
            | Self::Portamento => "seconds",
            _ => "unitless",
        }
    }

    /// Canonical lowercase identifier (the recommended DSL spelling).
    #[must_use]
    pub fn canonical_name(self) -> &'static str {
        match self {
            Self::Cutoff => "cutoff",
            Self::Resonance => "resonance",
            Self::Gain => "gain",
            Self::Pan => "pan",
            Self::ReverbSend => "reverb_send",
            Self::Osc1Level => "osc1_level",
            Self::Osc2Level => "osc2_level",
            Self::Osc2Detune => "osc2_detune",
            Self::SubLevel => "sub_level",
            Self::NoiseLevel => "noise_level",
            Self::AmpAttack => "amp_attack",
            Self::AmpDecay => "amp_decay",
            Self::AmpSustain => "amp_sustain",
            Self::AmpRelease => "amp_release",
            Self::FiltAttack => "filt_attack",
            Self::FiltDecay => "filt_decay",
            Self::FiltSustain => "filt_sustain",
            Self::FiltRelease => "filt_release",
            Self::FiltEnvAmount => "filt_env_amount",
            Self::KeyTrack => "key_track",
            Self::LfoRate => "lfo_rate",
            Self::LfoToPitch => "lfo_to_pitch",
            Self::LfoToCutoff => "lfo_to_cutoff",
            Self::LfoToAmp => "lfo_to_amp",
            Self::ModToPitch => "mod_to_pitch",
            Self::ModToCutoff => "mod_to_cutoff",
            Self::Portamento => "portamento",
            Self::DrumTune => "drum_tune",
            Self::DrumBrightness => "drum_brightness",
            Self::DrumDecay => "drum_decay",
            Self::DrumDrive => "drum_drive",
            Self::DrumClick => "drum_click",
            Self::DrumNoise => "drum_noise",
            Self::DrumGain => "drum_gain",
            Self::DrumPan => "drum_pan",
        }
    }

    /// Resolve a user-supplied parameter name to a [`PatchField`].
    /// Accepts canonical lowercase, common synonyms, and the
    /// case-insensitive spellings users typically reach for (`Cutoff`,
    /// `Filter Cutoff`, `Filter/Cutoff`).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let normalised = name
            .trim()
            .to_ascii_lowercase()
            .replace([' ', '/', '-'], "_");
        match normalised.as_str() {
            "cutoff" | "cutoff_hz" | "filter_cutoff" | "filter" => Some(Self::Cutoff),
            "resonance" | "filter_resonance" | "q" => Some(Self::Resonance),
            "gain" | "volume" | "level" => Some(Self::Gain),
            "pan" | "balance" => Some(Self::Pan),
            "reverb_send" | "send" | "reverb" => Some(Self::ReverbSend),
            "osc1_level" | "osc1" | "oscillator_1" => Some(Self::Osc1Level),
            "osc2_level" | "osc2" | "oscillator_2" => Some(Self::Osc2Level),
            "osc2_detune" | "osc2_detune_cents" | "detune" => Some(Self::Osc2Detune),
            "sub_level" | "sub" => Some(Self::SubLevel),
            "noise_level" | "noise" => Some(Self::NoiseLevel),
            "attack" | "amp_attack" | "envelope_attack" => Some(Self::AmpAttack),
            "decay" | "amp_decay" => Some(Self::AmpDecay),
            "sustain" | "amp_sustain" => Some(Self::AmpSustain),
            "release" | "amp_release" => Some(Self::AmpRelease),
            "filt_attack" | "filter_attack" => Some(Self::FiltAttack),
            "filt_decay" | "filter_decay" => Some(Self::FiltDecay),
            "filt_sustain" | "filter_sustain" => Some(Self::FiltSustain),
            "filt_release" | "filter_release" => Some(Self::FiltRelease),
            "filt_env_amount" | "filter_env_amount" | "env_amount" => Some(Self::FiltEnvAmount),
            "key_track" | "keytrack" => Some(Self::KeyTrack),
            "lfo_rate" | "lfo_freq" | "lfo_freq_hz" | "lfo_frequency" => Some(Self::LfoRate),
            "lfo_to_pitch" | "lfo_pitch" => Some(Self::LfoToPitch),
            "lfo_to_cutoff" | "lfo_cutoff" => Some(Self::LfoToCutoff),
            "lfo_to_amp" | "lfo_amp" => Some(Self::LfoToAmp),
            "mod_to_pitch" | "mod_pitch" => Some(Self::ModToPitch),
            "mod_to_cutoff" | "mod_cutoff" => Some(Self::ModToCutoff),
            "portamento" | "glide" | "porta" => Some(Self::Portamento),
            // Drum modifiers on tonal-channel Drum-kind tracks. The
            // `drum_*` spellings are unambiguous; the bare names
            // (`tune`, `brightness`, `click`, `snappy`, `position`)
            // are accepted only when they don't collide with an
            // existing subtractive field. Notably `decay`, `drive`,
            // `pan`, and `gain` MUST be spelled `drum_decay`,
            // `drum_drive`, etc. - the bare forms resolve to the
            // subtractive equivalents (AmpDecay etc.). This keeps
            // existing subtractive patches unbroken while giving
            // bus-routed drum patches a clean spelling.
            "drum_tune" | "tune" | "tune_semis" | "pitch" => Some(Self::DrumTune),
            "drum_bright" | "drum_brightness" | "brightness" => Some(Self::DrumBrightness),
            "drum_decay" => Some(Self::DrumDecay),
            "drum_drive" => Some(Self::DrumDrive),
            "drum_click" | "click" | "click_level" => Some(Self::DrumClick),
            "drum_noise" | "snappy" => Some(Self::DrumNoise),
            "drum_gain" => Some(Self::DrumGain),
            "drum_pan" | "pan_offset" | "position" => Some(Self::DrumPan),
            _ => None,
        }
    }

    /// The plain `(min, max)` range the audio thread expects for this
    /// field. Param-runtime evaluators rescale into this range when a
    /// mapping targets it.
    #[must_use]
    pub fn range(self) -> (f32, f32) {
        match self {
            Self::Cutoff => (20.0, 20_000.0),
            Self::Resonance
            | Self::ReverbSend
            | Self::AmpSustain
            | Self::FiltSustain
            | Self::KeyTrack
            | Self::LfoToAmp => (0.0, 1.0),
            Self::Gain | Self::Osc1Level | Self::Osc2Level | Self::SubLevel | Self::NoiseLevel => {
                (0.0, 1.5)
            }
            Self::Pan | Self::DrumPan => (-1.0, 1.0),
            Self::Osc2Detune => (-100.0, 100.0),
            Self::AmpAttack
            | Self::AmpDecay
            | Self::AmpRelease
            | Self::FiltAttack
            | Self::FiltDecay
            | Self::FiltRelease => (0.0, 10.0),
            Self::FiltEnvAmount => (-6.0, 6.0),
            Self::LfoRate => (0.01, 50.0),
            Self::LfoToPitch | Self::ModToPitch => (0.0, 24.0),
            Self::LfoToCutoff | Self::ModToCutoff => (0.0, 6.0),
            Self::Portamento => (0.0, 5.0),
            Self::DrumTune => (-36.0, 36.0),
            Self::DrumBrightness | Self::DrumDecay => (0.1, 4.0),
            Self::DrumDrive => (0.0, 4.0),
            Self::DrumClick | Self::DrumNoise | Self::DrumGain => (0.0, 2.0),
        }
    }
}

impl PatchParams {
    /// Read a field by enumeration tag.
    #[must_use]
    pub fn field(&self, field: PatchField) -> f32 {
        match field {
            PatchField::Cutoff => self.cutoff_hz,
            PatchField::Resonance => self.resonance,
            PatchField::Gain => self.gain,
            PatchField::Pan => self.pan,
            PatchField::ReverbSend => self.reverb_send,
            PatchField::Osc1Level => self.osc1_level,
            PatchField::Osc2Level => self.osc2_level,
            PatchField::Osc2Detune => self.osc2_detune_cents,
            PatchField::SubLevel => self.sub_level,
            PatchField::NoiseLevel => self.noise_level,
            PatchField::AmpAttack => self.amp_env.attack,
            PatchField::AmpDecay => self.amp_env.decay,
            PatchField::AmpSustain => self.amp_env.sustain,
            PatchField::AmpRelease => self.amp_env.release,
            PatchField::FiltAttack => self.filt_env.attack,
            PatchField::FiltDecay => self.filt_env.decay,
            PatchField::FiltSustain => self.filt_env.sustain,
            PatchField::FiltRelease => self.filt_env.release,
            PatchField::FiltEnvAmount => self.filt_env_amount,
            PatchField::KeyTrack => self.key_track,
            PatchField::LfoRate => self.lfo_freq_hz,
            PatchField::LfoToPitch => self.lfo_to_pitch,
            PatchField::LfoToCutoff => self.lfo_to_cutoff,
            PatchField::LfoToAmp => self.lfo_to_amp,
            PatchField::ModToPitch => self.mod_to_pitch,
            PatchField::ModToCutoff => self.mod_to_cutoff,
            PatchField::Portamento => self.portamento,
            PatchField::DrumTune => self.drum_mods.tune_semis,
            PatchField::DrumBrightness => self.drum_mods.brightness,
            PatchField::DrumDecay => self.drum_mods.decay_scale,
            PatchField::DrumDrive => self.drum_mods.drive_scale,
            PatchField::DrumClick => self.drum_mods.click_level,
            PatchField::DrumNoise => self.drum_mods.noise_level,
            PatchField::DrumGain => self.drum_mods.gain_scale,
            PatchField::DrumPan => self.drum_mods.pan_offset,
        }
    }

    /// Write a field by enumeration tag, clamping into the field's
    /// natural range.
    pub fn set_field(&mut self, field: PatchField, value: f32) {
        let (lo, hi) = field.range();
        let v = value.clamp(lo, hi);
        match field {
            PatchField::Cutoff => self.cutoff_hz = v,
            PatchField::Resonance => self.resonance = v,
            PatchField::Gain => self.gain = v,
            PatchField::Pan => self.pan = v,
            PatchField::ReverbSend => self.reverb_send = v,
            PatchField::Osc1Level => self.osc1_level = v,
            PatchField::Osc2Level => self.osc2_level = v,
            PatchField::Osc2Detune => self.osc2_detune_cents = v,
            PatchField::SubLevel => self.sub_level = v,
            PatchField::NoiseLevel => self.noise_level = v,
            PatchField::AmpAttack => self.amp_env.attack = v,
            PatchField::AmpDecay => self.amp_env.decay = v,
            PatchField::AmpSustain => self.amp_env.sustain = v,
            PatchField::AmpRelease => self.amp_env.release = v,
            PatchField::FiltAttack => self.filt_env.attack = v,
            PatchField::FiltDecay => self.filt_env.decay = v,
            PatchField::FiltSustain => self.filt_env.sustain = v,
            PatchField::FiltRelease => self.filt_env.release = v,
            PatchField::FiltEnvAmount => self.filt_env_amount = v,
            PatchField::KeyTrack => self.key_track = v,
            PatchField::LfoRate => self.lfo_freq_hz = v,
            PatchField::LfoToPitch => self.lfo_to_pitch = v,
            PatchField::LfoToCutoff => self.lfo_to_cutoff = v,
            PatchField::LfoToAmp => self.lfo_to_amp = v,
            PatchField::ModToPitch => self.mod_to_pitch = v,
            PatchField::ModToCutoff => self.mod_to_cutoff = v,
            PatchField::Portamento => self.portamento = v,
            PatchField::DrumTune => self.drum_mods.tune_semis = v,
            PatchField::DrumBrightness => self.drum_mods.brightness = v,
            PatchField::DrumDecay => self.drum_mods.decay_scale = v,
            PatchField::DrumDrive => self.drum_mods.drive_scale = v,
            PatchField::DrumClick => self.drum_mods.click_level = v,
            PatchField::DrumNoise => self.drum_mods.noise_level = v,
            PatchField::DrumGain => self.drum_mods.gain_scale = v,
            PatchField::DrumPan => self.drum_mods.pan_offset = v,
        }
    }
}

impl Default for Patch {
    fn default() -> Self {
        Self {
            name: "default".into(),
            params: PatchParams::default(),
        }
    }
}

impl Default for PatchParams {
    fn default() -> Self {
        Self {
            osc1_wave: Waveform::Saw,
            osc1_level: 0.6,
            osc2_wave: Waveform::Saw,
            osc2_level: 0.4,
            osc2_detune_cents: 7.0,
            osc2_octave: 0,
            sub_wave: Waveform::Sine,
            sub_level: 0.2,
            noise_level: 0.0,
            amp_env: AdsrParams {
                attack: 0.005,
                hold: 0.0,
                decay: 0.15,
                sustain: 0.7,
                release: 0.25,
            },
            filt_env: AdsrParams {
                attack: 0.01,
                hold: 0.0,
                decay: 0.4,
                sustain: 0.3,
                release: 0.3,
            },
            filt_env_amount: 2.0,
            filter_mode: FilterMode::LowPass,
            cutoff_hz: 1_200.0,
            resonance: 0.2,
            key_track: 0.4,
            lfo_shape: Waveform::Sine,
            lfo_freq_hz: 5.0,
            lfo_to_pitch: 0.0,
            lfo_to_cutoff: 0.0,
            lfo_to_amp: 0.0,
            mod_to_pitch: 0.0,
            mod_to_cutoff: 1.0,
            portamento: 0.0,
            gain: 0.5,
            pan: 0.0,
            reverb_send: 0.2,
            voice_kind: VoiceKindTag::Subtractive,
            wavetable_id: 0,
            sample_clip_id: 0,
            unison_voices: 1,
            unison_detune_cents: 0.0,
            unison_stereo: 0.0,
            unison_phase_random: 0.5,
            voice_drift: 0.0,
            drive_pre: 0.0,
            drive_post: 0.0,
            noise_pink: false,
            lfo2_shape: Waveform::Sine,
            lfo2_freq_hz: 0.0,
            lfo2_to_pitch: 0.0,
            lfo2_to_cutoff: 0.0,
            lfo2_to_amp: 0.0,
            lfo_fade_in_s: 0.0,
            filter_topology: FilterTopology::Svf,
            fm_config: crate::fm::FmConfig::default(),
            wavetable_pos: 0.0,
            mod_to_wavetable_pos: 0.0,
            lfo_to_wavetable_pos: 0.0,
            drum_kind: crate::drums::DrumKind::Perc,
            drum_mods: crate::drums::DrumModifiers::IDENTITY,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets;

    #[test]
    fn default_values_match_documented_baseline() {
        let p = Patch::default();
        assert_eq!(p.name, "default");
        assert_eq!(p.osc1_wave, Waveform::Saw);
        assert!((p.osc1_level - 0.6).abs() < 1e-6);
        assert_eq!(p.osc2_wave, Waveform::Saw);
        assert!((p.osc2_level - 0.4).abs() < 1e-6);
        assert!((p.osc2_detune_cents - 7.0).abs() < 1e-6);
        assert_eq!(p.osc2_octave, 0);
        assert_eq!(p.sub_wave, Waveform::Sine);
        assert!((p.sub_level - 0.2).abs() < 1e-6);
        assert!((p.noise_level - 0.0).abs() < 1e-6);
        assert!((p.amp_env.attack - 0.005).abs() < 1e-6);
        assert!((p.amp_env.decay - 0.15).abs() < 1e-6);
        assert!((p.amp_env.sustain - 0.7).abs() < 1e-6);
        assert!((p.amp_env.release - 0.25).abs() < 1e-6);
        assert_eq!(p.filter_mode, FilterMode::LowPass);
        assert!((p.cutoff_hz - 1_200.0).abs() < 1e-3);
        assert!((p.resonance - 0.2).abs() < 1e-6);
        assert!((p.key_track - 0.4).abs() < 1e-6);
        assert!((p.gain - 0.5).abs() < 1e-6);
        assert!((p.pan - 0.0).abs() < 1e-6);
        assert!((p.reverb_send - 0.2).abs() < 1e-6);
    }

    #[test]
    fn json_round_trip_for_every_preset() {
        for name in presets::names() {
            let p = presets::lookup(name).unwrap_or_else(|| {
                panic!("preset `{name}` registered in names() but lookup returned None")
            });
            let json =
                serde_json::to_string(&p).unwrap_or_else(|e| panic!("serialise {name}: {e}"));
            let back: Patch =
                serde_json::from_str(&json).unwrap_or_else(|e| panic!("deserialise {name}: {e}"));
            assert_eq!(p, back, "round-trip mismatch for preset {name}");
        }
    }

    #[test]
    fn default_round_trips_through_json() {
        let p = Patch::default();
        let s = serde_json::to_string(&p).unwrap();
        let back: Patch = serde_json::from_str(&s).unwrap();
        assert_eq!(p, back);
    }
}
