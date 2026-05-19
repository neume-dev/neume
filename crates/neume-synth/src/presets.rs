//! Built-in patch library. Each preset is a fully-specified [`Patch`]
//! constant that the synth resolves at program-change time.

use crate::env::AdsrParams;
use crate::filter::FilterMode;
use crate::osc::Waveform;
use crate::patch::{Patch, VoiceKindTag};

/// Resolve a preset name to a [`Patch`]. Returns `None` for unknown
/// names so callers reject at the load boundary with an "available
/// presets: ..." diagnostic instead of silently typo-promoting to
/// the default patch.
///
/// GM drum dispatch is keyed on `midi_channel == 9` in the audio
/// engine, not on preset. A bus that should play the drum kit is
/// declared `bus drums : synth 'default' @ ch=10`, never via a
/// magic preset name. There is no `'drums'` preset; the audio path
/// uses [`crate::drums`] independently of preset selection.
#[must_use]
pub fn lookup(name: &str) -> Option<Patch> {
    let patch = match name {
        "default" => default(),
        "piano" => piano(),
        "epiano" | "e_piano" | "rhodes" => epiano(),
        "organ" => organ(),
        "strings" => strings(),
        "brass" => brass(),
        "pad" => pad(),
        "lead" => lead(),
        "bass" => bass(),
        "pluck" => pluck(),
        "bell" => bell(),
        "choir" => choir(),
        "synth" => synth_neutral(),
        "sawtooth_pad" => sawtooth_pad(),
        "harmonic_bell" => harmonic_bell(),
        "square_lead" => square_lead(),
        "hollow_flute" => hollow_flute(),
        "piano_hit" => piano_hit(),
        "bass_pluck" => bass_pluck(),
        _ => return None,
    };
    Some(patch)
}

/// List every preset name shipped in this build.
#[must_use]
pub fn names() -> &'static [&'static str] {
    &[
        "default",
        "piano",
        "epiano",
        "organ",
        "strings",
        "brass",
        "pad",
        "lead",
        "bass",
        "pluck",
        "bell",
        "choir",
        "synth",
        "sawtooth_pad",
        "harmonic_bell",
        "square_lead",
        "hollow_flute",
        "piano_hit",
        "bass_pluck",
    ]
}

fn default() -> Patch {
    Patch::default()
}

fn piano() -> Patch {
    Patch {
        name: "piano".into(),
        osc1_wave: Waveform::Triangle,
        osc1_level: 0.7,
        osc2_wave: Waveform::Sine,
        osc2_level: 0.5,
        osc2_detune_cents: 0.0,
        osc2_octave: 1,
        sub_wave: Waveform::Sine,
        sub_level: 0.3,
        noise_level: 0.0,
        amp_env: AdsrParams {
            attack: 0.003,
            hold: 0.0,
            decay: 1.2,
            sustain: 0.0,
            release: 0.35,
        },
        filt_env: AdsrParams {
            attack: 0.0,
            hold: 0.0,
            decay: 0.6,
            sustain: 0.0,
            release: 0.3,
        },
        filt_env_amount: 2.5,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 1_500.0,
        resonance: 0.05,
        key_track: 0.7,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 4.5,
        lfo_to_pitch: 0.0,
        lfo_to_cutoff: 0.0,
        lfo_to_amp: 0.0,
        mod_to_pitch: 0.5,
        mod_to_cutoff: 0.5,
        portamento: 0.0,
        gain: 0.6,
        pan: 0.0,
        reverb_send: 0.25,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn epiano() -> Patch {
    Patch {
        name: "epiano".into(),
        osc1_wave: Waveform::Sine,
        osc1_level: 0.55,
        osc2_wave: Waveform::Triangle,
        osc2_level: 0.45,
        osc2_detune_cents: 0.0,
        osc2_octave: 1,
        sub_wave: Waveform::Sine,
        sub_level: 0.35,
        noise_level: 0.0,
        amp_env: AdsrParams {
            attack: 0.002,
            hold: 0.0,
            decay: 0.9,
            sustain: 0.15,
            release: 0.45,
        },
        filt_env: AdsrParams {
            attack: 0.0,
            hold: 0.0,
            decay: 0.5,
            sustain: 0.0,
            release: 0.3,
        },
        filt_env_amount: 2.0,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 1_300.0,
        resonance: 0.1,
        key_track: 0.6,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 5.5,
        lfo_to_pitch: 0.05,
        lfo_to_cutoff: 0.0,
        lfo_to_amp: 0.0,
        mod_to_pitch: 0.5,
        mod_to_cutoff: 0.3,
        portamento: 0.0,
        gain: 0.55,
        pan: 0.0,
        reverb_send: 0.35,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn organ() -> Patch {
    Patch {
        name: "organ".into(),
        osc1_wave: Waveform::Sine,
        osc1_level: 0.5,
        osc2_wave: Waveform::Sine,
        osc2_level: 0.5,
        osc2_detune_cents: 0.0,
        osc2_octave: 1,
        sub_wave: Waveform::Sine,
        sub_level: 0.4,
        noise_level: 0.0,
        amp_env: AdsrParams {
            attack: 0.005,
            hold: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 0.05,
        },
        filt_env: AdsrParams::snappy(),
        filt_env_amount: 0.0,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 5_000.0,
        resonance: 0.0,
        key_track: 0.0,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 6.0,
        lfo_to_pitch: 0.1,
        lfo_to_cutoff: 0.0,
        lfo_to_amp: 0.05,
        mod_to_pitch: 0.5,
        mod_to_cutoff: 0.5,
        portamento: 0.0,
        gain: 0.5,
        pan: 0.0,
        reverb_send: 0.2,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn strings() -> Patch {
    Patch {
        name: "strings".into(),
        osc1_wave: Waveform::Saw,
        osc1_level: 0.55,
        osc2_wave: Waveform::Saw,
        osc2_level: 0.55,
        osc2_detune_cents: 11.0,
        osc2_octave: 0,
        sub_wave: Waveform::Sine,
        sub_level: 0.15,
        noise_level: 0.0,
        amp_env: AdsrParams {
            attack: 0.25,
            hold: 0.0,
            decay: 0.3,
            sustain: 0.85,
            release: 0.6,
        },
        filt_env: AdsrParams {
            attack: 0.3,
            hold: 0.0,
            decay: 0.4,
            sustain: 0.7,
            release: 0.4,
        },
        filt_env_amount: 1.5,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 900.0,
        resonance: 0.1,
        key_track: 0.5,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 4.5,
        lfo_to_pitch: 0.08,
        lfo_to_cutoff: 0.0,
        lfo_to_amp: 0.05,
        mod_to_pitch: 0.5,
        mod_to_cutoff: 0.5,
        portamento: 0.0,
        gain: 0.45,
        pan: 0.0,
        reverb_send: 0.45,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn brass() -> Patch {
    Patch {
        name: "brass".into(),
        osc1_wave: Waveform::Saw,
        osc1_level: 0.55,
        osc2_wave: Waveform::Saw,
        osc2_level: 0.45,
        osc2_detune_cents: 5.0,
        osc2_octave: 0,
        sub_wave: Waveform::Square,
        sub_level: 0.15,
        noise_level: 0.0,
        amp_env: AdsrParams {
            attack: 0.04,
            hold: 0.0,
            decay: 0.25,
            sustain: 0.75,
            release: 0.25,
        },
        filt_env: AdsrParams {
            attack: 0.03,
            hold: 0.0,
            decay: 0.3,
            sustain: 0.5,
            release: 0.25,
        },
        filt_env_amount: 2.8,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 800.0,
        resonance: 0.2,
        key_track: 0.4,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 5.0,
        lfo_to_pitch: 0.05,
        lfo_to_cutoff: 0.0,
        lfo_to_amp: 0.0,
        mod_to_pitch: 0.5,
        mod_to_cutoff: 0.8,
        portamento: 0.0,
        gain: 0.5,
        pan: 0.0,
        reverb_send: 0.3,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn pad() -> Patch {
    Patch {
        name: "pad".into(),
        osc1_wave: Waveform::Saw,
        osc1_level: 0.5,
        osc2_wave: Waveform::Saw,
        osc2_level: 0.5,
        osc2_detune_cents: 15.0,
        osc2_octave: 0,
        sub_wave: Waveform::Triangle,
        sub_level: 0.25,
        noise_level: 0.02,
        amp_env: AdsrParams {
            attack: 0.7,
            hold: 0.0,
            decay: 0.5,
            sustain: 0.9,
            release: 1.2,
        },
        filt_env: AdsrParams {
            attack: 0.9,
            hold: 0.0,
            decay: 0.6,
            sustain: 0.8,
            release: 1.0,
        },
        filt_env_amount: 1.2,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 700.0,
        resonance: 0.15,
        key_track: 0.3,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 0.4,
        lfo_to_pitch: 0.05,
        lfo_to_cutoff: 0.2,
        lfo_to_amp: 0.0,
        mod_to_pitch: 0.0,
        mod_to_cutoff: 1.0,
        portamento: 0.0,
        gain: 0.4,
        pan: 0.0,
        reverb_send: 0.6,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn lead() -> Patch {
    Patch {
        name: "lead".into(),
        osc1_wave: Waveform::Saw,
        osc1_level: 0.6,
        osc2_wave: Waveform::Square,
        osc2_level: 0.4,
        osc2_detune_cents: 7.0,
        osc2_octave: 0,
        sub_wave: Waveform::Square,
        sub_level: 0.2,
        noise_level: 0.0,
        amp_env: AdsrParams {
            attack: 0.005,
            hold: 0.0,
            decay: 0.2,
            sustain: 0.7,
            release: 0.2,
        },
        filt_env: AdsrParams {
            attack: 0.01,
            hold: 0.0,
            decay: 0.4,
            sustain: 0.4,
            release: 0.2,
        },
        filt_env_amount: 3.0,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 1_000.0,
        resonance: 0.35,
        key_track: 0.5,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 5.5,
        lfo_to_pitch: 0.12,
        lfo_to_cutoff: 0.0,
        lfo_to_amp: 0.0,
        mod_to_pitch: 0.0,
        mod_to_cutoff: 1.0,
        portamento: 0.06,
        gain: 0.5,
        pan: 0.0,
        reverb_send: 0.25,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn bass() -> Patch {
    Patch {
        name: "bass".into(),
        osc1_wave: Waveform::Saw,
        osc1_level: 0.7,
        osc2_wave: Waveform::Square,
        osc2_level: 0.0,
        osc2_detune_cents: 0.0,
        osc2_octave: 0,
        sub_wave: Waveform::Sine,
        sub_level: 0.55,
        noise_level: 0.0,
        amp_env: AdsrParams {
            attack: 0.003,
            hold: 0.0,
            decay: 0.3,
            sustain: 0.5,
            release: 0.2,
        },
        filt_env: AdsrParams {
            attack: 0.003,
            hold: 0.0,
            decay: 0.18,
            sustain: 0.0,
            release: 0.2,
        },
        filt_env_amount: 3.5,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 280.0,
        resonance: 0.3,
        key_track: 0.6,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 5.0,
        lfo_to_pitch: 0.0,
        lfo_to_cutoff: 0.0,
        lfo_to_amp: 0.0,
        mod_to_pitch: 0.0,
        mod_to_cutoff: 0.8,
        portamento: 0.0,
        gain: 0.6,
        pan: 0.0,
        reverb_send: 0.1,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn pluck() -> Patch {
    Patch {
        name: "pluck".into(),
        osc1_wave: Waveform::Triangle,
        osc1_level: 0.5,
        osc2_wave: Waveform::Triangle,
        osc2_level: 0.45,
        osc2_detune_cents: 9.0,
        osc2_octave: 1,
        sub_wave: Waveform::Sine,
        sub_level: 0.25,
        noise_level: 0.0,
        amp_env: AdsrParams {
            attack: 0.002,
            hold: 0.0,
            decay: 0.35,
            sustain: 0.0,
            release: 0.2,
        },
        filt_env: AdsrParams {
            attack: 0.0,
            hold: 0.0,
            decay: 0.25,
            sustain: 0.0,
            release: 0.1,
        },
        filt_env_amount: 2.5,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 1_400.0,
        resonance: 0.1,
        key_track: 0.5,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 5.0,
        lfo_to_pitch: 0.0,
        lfo_to_cutoff: 0.0,
        lfo_to_amp: 0.0,
        mod_to_pitch: 0.0,
        mod_to_cutoff: 0.6,
        portamento: 0.0,
        gain: 0.55,
        pan: 0.0,
        reverb_send: 0.35,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn bell() -> Patch {
    Patch {
        name: "bell".into(),
        osc1_wave: Waveform::Sine,
        osc1_level: 0.55,
        osc2_wave: Waveform::Sine,
        osc2_level: 0.4,
        osc2_detune_cents: 0.0,
        osc2_octave: 2,
        sub_wave: Waveform::Sine,
        sub_level: 0.15,
        noise_level: 0.0,
        amp_env: AdsrParams {
            attack: 0.0,
            hold: 0.0,
            decay: 1.8,
            sustain: 0.0,
            release: 1.0,
        },
        filt_env: AdsrParams {
            attack: 0.0,
            hold: 0.0,
            decay: 1.0,
            sustain: 0.0,
            release: 0.5,
        },
        filt_env_amount: 0.0,
        filter_mode: FilterMode::HighPass,
        cutoff_hz: 200.0,
        resonance: 0.0,
        key_track: 0.0,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 4.0,
        lfo_to_pitch: 0.0,
        lfo_to_cutoff: 0.0,
        lfo_to_amp: 0.05,
        mod_to_pitch: 0.0,
        mod_to_cutoff: 0.0,
        portamento: 0.0,
        gain: 0.5,
        pan: 0.0,
        reverb_send: 0.5,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn choir() -> Patch {
    Patch {
        name: "choir".into(),
        osc1_wave: Waveform::Saw,
        osc1_level: 0.5,
        osc2_wave: Waveform::Saw,
        osc2_level: 0.5,
        osc2_detune_cents: 18.0,
        osc2_octave: 0,
        sub_wave: Waveform::Triangle,
        sub_level: 0.2,
        noise_level: 0.03,
        amp_env: AdsrParams {
            attack: 0.5,
            hold: 0.0,
            decay: 0.4,
            sustain: 0.8,
            release: 0.8,
        },
        filt_env: AdsrParams {
            attack: 0.4,
            hold: 0.0,
            decay: 0.5,
            sustain: 0.7,
            release: 0.6,
        },
        filt_env_amount: 1.0,
        filter_mode: FilterMode::BandPass,
        cutoff_hz: 1_200.0,
        resonance: 0.4,
        key_track: 0.4,
        lfo_shape: Waveform::Sine,
        lfo_freq_hz: 3.5,
        lfo_to_pitch: 0.08,
        lfo_to_cutoff: 0.1,
        lfo_to_amp: 0.0,
        mod_to_pitch: 0.0,
        mod_to_cutoff: 0.5,
        portamento: 0.0,
        gain: 0.45,
        pan: 0.0,
        reverb_send: 0.55,
        voice_kind: crate::patch::VoiceKindTag::Subtractive,
        wavetable_id: 0,
        sample_clip_id: 0,
    }
}

fn synth_neutral() -> Patch {
    Patch {
        name: "synth".into(),
        ..Patch::default()
    }
}

fn sawtooth_pad() -> Patch {
    Patch {
        name: "sawtooth_pad".into(),
        voice_kind: VoiceKindTag::Wavetable,
        wavetable_id: 1, // band-limited saw
        amp_env: AdsrParams {
            attack: 0.5,
            hold: 0.0,
            decay: 0.4,
            sustain: 0.85,
            release: 0.9,
        },
        filt_env: AdsrParams {
            attack: 0.6,
            hold: 0.0,
            decay: 0.5,
            sustain: 0.7,
            release: 0.7,
        },
        filt_env_amount: 1.0,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 900.0,
        resonance: 0.2,
        key_track: 0.3,
        gain: 0.45,
        pan: 0.0,
        reverb_send: 0.5,
        ..Patch::default()
    }
}

fn harmonic_bell() -> Patch {
    Patch {
        name: "harmonic_bell".into(),
        voice_kind: VoiceKindTag::Wavetable,
        wavetable_id: 4, // harmonic-bell additive table
        amp_env: AdsrParams {
            attack: 0.0,
            hold: 0.0,
            decay: 1.6,
            sustain: 0.0,
            release: 0.9,
        },
        filt_env: AdsrParams::snappy(),
        filt_env_amount: 0.0,
        filter_mode: FilterMode::HighPass,
        cutoff_hz: 200.0,
        resonance: 0.0,
        key_track: 0.0,
        gain: 0.5,
        pan: 0.0,
        reverb_send: 0.55,
        ..Patch::default()
    }
}

fn square_lead() -> Patch {
    Patch {
        name: "square_lead".into(),
        voice_kind: VoiceKindTag::Wavetable,
        wavetable_id: 2, // band-limited square
        amp_env: AdsrParams {
            attack: 0.005,
            hold: 0.0,
            decay: 0.25,
            sustain: 0.7,
            release: 0.2,
        },
        filt_env: AdsrParams {
            attack: 0.01,
            hold: 0.0,
            decay: 0.3,
            sustain: 0.4,
            release: 0.2,
        },
        filt_env_amount: 2.0,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 1_400.0,
        resonance: 0.3,
        key_track: 0.5,
        gain: 0.5,
        pan: 0.0,
        reverb_send: 0.25,
        ..Patch::default()
    }
}

fn hollow_flute() -> Patch {
    Patch {
        name: "hollow_flute".into(),
        voice_kind: VoiceKindTag::Wavetable,
        wavetable_id: 6, // hollow odd-harmonic additive
        amp_env: AdsrParams {
            attack: 0.08,
            hold: 0.0,
            decay: 0.2,
            sustain: 0.85,
            release: 0.3,
        },
        filt_env: AdsrParams::snappy(),
        filt_env_amount: 0.0,
        filter_mode: FilterMode::LowPass,
        cutoff_hz: 4_000.0,
        resonance: 0.05,
        key_track: 0.3,
        gain: 0.45,
        pan: 0.0,
        reverb_send: 0.4,
        ..Patch::default()
    }
}

fn piano_hit() -> Patch {
    Patch {
        name: "piano_hit".into(),
        voice_kind: VoiceKindTag::Sample,
        sample_clip_id: 0, // bundled sine pulse
        amp_env: AdsrParams {
            attack: 0.002,
            hold: 0.0,
            decay: 0.4,
            sustain: 0.0,
            release: 0.25,
        },
        gain: 0.6,
        pan: 0.0,
        reverb_send: 0.3,
        ..Patch::default()
    }
}

fn bass_pluck() -> Patch {
    Patch {
        name: "bass_pluck".into(),
        voice_kind: VoiceKindTag::Sample,
        sample_clip_id: 1, // bundled saw pulse
        amp_env: AdsrParams {
            attack: 0.002,
            hold: 0.0,
            decay: 0.3,
            sustain: 0.0,
            release: 0.2,
        },
        gain: 0.6,
        pan: 0.0,
        reverb_send: 0.15,
        ..Patch::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unwrap_preset(name: &str) -> Patch {
        lookup(name).unwrap_or_else(|| panic!("preset `{name}` must resolve"))
    }

    #[test]
    fn all_named_presets_resolve() {
        for name in names() {
            let p = unwrap_preset(name);
            assert_eq!(p.name, *name, "lookup({name}) returned {}", p.name);
        }
    }

    #[test]
    fn unknown_preset_returns_none() {
        assert!(
            lookup("nonexistent_preset").is_none(),
            "lookup of unknown preset must return None so callers can reject at load time",
        );
        // Specifically: the fictional `drums` preset is removed and
        // must surface as a load-time error (Issue 9 in the DSL
        // handoff). Channel-9 drum dispatch is opted into via
        // `bus drums : synth 'default' @ ch=10`, never via preset.
        assert!(lookup("drums").is_none());
        assert!(lookup("kit").is_none());
    }

    #[test]
    fn every_documented_preset_resolves() {
        let documented = [
            "default",
            "piano",
            "epiano",
            "organ",
            "strings",
            "brass",
            "pad",
            "lead",
            "bass",
            "pluck",
            "bell",
            "choir",
            "synth",
            "sawtooth_pad",
            "harmonic_bell",
            "square_lead",
            "hollow_flute",
            "piano_hit",
            "bass_pluck",
        ];
        for name in documented {
            let p = unwrap_preset(name);
            assert_eq!(p.name, name, "lookup({name}) returned {}", p.name);
        }
    }

    #[test]
    fn aliases_resolve_to_epiano() {
        for alias in ["epiano", "e_piano", "rhodes"] {
            let p = unwrap_preset(alias);
            assert_eq!(p.name, "epiano", "alias {alias}");
        }
    }

    #[test]
    fn every_preset_passes_sanity_ranges() {
        for name in names() {
            let p = unwrap_preset(name);
            assert!(
                (0.0..=1.5).contains(&p.osc1_level),
                "{name}: osc1_level {} out of [0, 1.5]",
                p.osc1_level
            );
            assert!(
                (0.0..=1.5).contains(&p.osc2_level),
                "{name}: osc2_level {} out of [0, 1.5]",
                p.osc2_level
            );
            assert!(
                (0.0..=1.5).contains(&p.sub_level),
                "{name}: sub_level {} out of [0, 1.5]",
                p.sub_level
            );
            assert!(
                (0.0..=1.5).contains(&p.noise_level),
                "{name}: noise_level {} out of [0, 1.5]",
                p.noise_level
            );
            assert!(
                (20.0..=20_000.0).contains(&p.cutoff_hz),
                "{name}: cutoff_hz {} out of [20, 20000]",
                p.cutoff_hz
            );
            assert!(
                (0.0..=1.0).contains(&p.reverb_send),
                "{name}: reverb_send {} out of [0, 1]",
                p.reverb_send
            );
            assert!(
                (-1.0..=1.0).contains(&p.pan),
                "{name}: pan {} out of [-1, 1]",
                p.pan
            );
        }
    }

    #[test]
    fn voice_kind_metadata_is_coherent() {
        use crate::patch::VoiceKindTag;
        use crate::sample::SampleRegistry;
        use crate::wavetable::WavetableRegistry;
        let wt = WavetableRegistry::default_set();
        let smp = SampleRegistry::default_set();
        for name in names() {
            let p = unwrap_preset(name);
            match p.voice_kind {
                VoiceKindTag::Subtractive => {
                    // Subtractive presets ignore the ids; nothing to check.
                }
                VoiceKindTag::Wavetable => {
                    assert!(
                        wt.get(p.wavetable_id).is_some(),
                        "{name}: wavetable_id {} not in default registry",
                        p.wavetable_id
                    );
                }
                VoiceKindTag::Sample => {
                    assert!(
                        smp.get(p.sample_clip_id).is_some(),
                        "{name}: sample_clip_id {} not in default registry",
                        p.sample_clip_id
                    );
                }
            }
        }
    }

    #[test]
    fn new_voice_kind_presets_resolve() {
        for name in ["sawtooth_pad", "harmonic_bell", "square_lead", "hollow_flute"] {
            let p = unwrap_preset(name);
            assert_eq!(p.voice_kind, crate::patch::VoiceKindTag::Wavetable);
            assert_eq!(p.name, name);
        }
        for name in ["piano_hit", "bass_pluck"] {
            let p = unwrap_preset(name);
            assert_eq!(p.voice_kind, crate::patch::VoiceKindTag::Sample);
            assert_eq!(p.name, name);
        }
    }

    #[test]
    fn names_list_is_complete() {
        for name in names() {
            let p = unwrap_preset(name);
            assert_eq!(p.name, *name);
        }
    }
}
