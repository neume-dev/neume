//! Subtractive-synth patch definition. A [`Patch`] is a flat
//! parameter struct cached per voice on note-on; the audio thread
//! never allocates while a patch is in use.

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
}

/// One synth patch (program).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    /// Display name (used only for diagnostics; lookups are by string
    /// key in the preset table).
    pub name: String,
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
    ];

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
            "filt_env_amount" | "filter_env_amount" | "env_amount" => {
                Some(Self::FiltEnvAmount)
            }
            "key_track" | "keytrack" => Some(Self::KeyTrack),
            "lfo_rate" | "lfo_freq" | "lfo_freq_hz" | "lfo_frequency" => Some(Self::LfoRate),
            "lfo_to_pitch" | "lfo_pitch" => Some(Self::LfoToPitch),
            "lfo_to_cutoff" | "lfo_cutoff" => Some(Self::LfoToCutoff),
            "lfo_to_amp" | "lfo_amp" => Some(Self::LfoToAmp),
            "mod_to_pitch" | "mod_pitch" => Some(Self::ModToPitch),
            "mod_to_cutoff" | "mod_cutoff" => Some(Self::ModToCutoff),
            "portamento" | "glide" | "porta" => Some(Self::Portamento),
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
            Self::Resonance => (0.0, 1.0),
            Self::Gain => (0.0, 1.5),
            Self::Pan => (-1.0, 1.0),
            Self::ReverbSend => (0.0, 1.0),
            Self::Osc1Level
            | Self::Osc2Level
            | Self::SubLevel
            | Self::NoiseLevel => (0.0, 1.5),
            Self::Osc2Detune => (-100.0, 100.0),
            Self::AmpAttack
            | Self::AmpDecay
            | Self::AmpRelease
            | Self::FiltAttack
            | Self::FiltDecay
            | Self::FiltRelease => (0.0, 10.0),
            Self::AmpSustain | Self::FiltSustain => (0.0, 1.0),
            Self::FiltEnvAmount => (-6.0, 6.0),
            Self::KeyTrack => (0.0, 1.0),
            Self::LfoRate => (0.01, 50.0),
            Self::LfoToPitch => (0.0, 24.0),
            Self::LfoToCutoff => (0.0, 6.0),
            Self::LfoToAmp => (0.0, 1.0),
            Self::ModToPitch => (0.0, 24.0),
            Self::ModToCutoff => (0.0, 6.0),
            Self::Portamento => (0.0, 5.0),
        }
    }
}

impl Patch {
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
        }
    }
}

impl Default for Patch {
    fn default() -> Self {
        Self {
            name: "default".into(),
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
            let p = presets::lookup(name)
                .unwrap_or_else(|| panic!("preset `{name}` registered in names() but lookup returned None"));
            let json = serde_json::to_string(&p)
                .unwrap_or_else(|e| panic!("serialise {name}: {e}"));
            let back: Patch = serde_json::from_str(&json)
                .unwrap_or_else(|e| panic!("deserialise {name}: {e}"));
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
