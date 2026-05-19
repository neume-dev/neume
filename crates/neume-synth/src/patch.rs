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
