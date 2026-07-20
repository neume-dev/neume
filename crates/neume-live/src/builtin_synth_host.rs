//! Built-in synth wrapped as a [`PluginHost`].
//!
//! Gives the engine a single uniform abstraction over plugin
//! instruments: VST3, CLAP, and the built-in subtractive / wavetable
//! / sample synth in [`neume_synth::DefaultSynth`] all implement the
//! same [`PluginHost`] trait. A track declared `bus X : synth
//! 'preset'` carries a `BuiltinSynthHost` in its plugin sidecar; the
//! engine routes [`PluginEvent`]s to it through the standard plugin
//! pipeline. Parameter automation (`param X.cutoff = lfo(...)`)
//! reaches the audio thread the same way it does for a VST3 plugin:
//! the param runtime samples each evaluator per block and emits a
//! `PluginEvent::ParamValue { id, value }`, and `set_param` writes
//! into the channel's [`Patch`] field.

use std::sync::Arc;

use neume_rt::plugin_host::{
    MidiMappingSummary, ParamValueCache, PluginEvent, PluginHost, PluginHostError, PluginParam,
    PluginParamFlags,
};
use neume_synth::patch::PatchField;
use neume_synth::{DefaultSynth, presets};

/// Built-in synth as a per-track plugin host. Each instance owns a
/// fresh [`DefaultSynth`]; the engine renders one stereo block per
/// `process` call.
pub struct BuiltinSynthHost {
    synth: Option<DefaultSynth>,
    preset_name: String,
    channel: u8,
    sample_rate: f32,
    activated: bool,
    /// Lock-free per-parameter value cache. `process` mirrors the
    /// synth's live patch fields here every block so control-side
    /// display reads the last-processed value through
    /// [`PluginHost::param_value_cache`] without the audio-world lock.
    param_cache: Arc<ParamValueCache>,
}

impl BuiltinSynthHost {
    /// Construct a host bound to `preset_name` (a registered
    /// [`presets::lookup`] name) on MIDI channel `channel`. The synth
    /// is allocated lazily inside [`activate`](PluginHost::activate)
    /// because that is the call where the sample rate is fixed.
    ///
    /// # Errors
    ///
    /// Returns `Err(preset_name)` when `preset_name` is not a
    /// registered preset.
    pub fn new(preset_name: impl Into<String>, channel: u8) -> Result<Self, String> {
        let preset_name = preset_name.into();
        if presets::lookup(&preset_name).is_none() {
            return Err(preset_name);
        }
        Ok(Self {
            synth: None,
            preset_name,
            channel: channel.min(15),
            sample_rate: 0.0,
            activated: false,
            param_cache: Arc::new(ParamValueCache::default()),
        })
    }

    /// MIDI channel this host routes events on.
    #[must_use]
    pub fn channel(&self) -> u8 {
        self.channel
    }

    /// Currently loaded preset name.
    #[must_use]
    pub fn preset(&self) -> &str {
        &self.preset_name
    }

    fn param_id_for(field: PatchField) -> u32 {
        PatchField::ALL
            .iter()
            .position(|f| *f == field)
            .expect("PatchField::ALL covers every variant") as u32
    }

    fn field_for_id(id: u32) -> Option<PatchField> {
        PatchField::ALL.get(id as usize).copied()
    }

    fn current_value(&self, field: PatchField) -> f32 {
        if let Some(s) = &self.synth {
            s.patch_field(self.channel, field)
        } else {
            // Pre-activation snapshot: return the preset's default.
            presets::lookup(&self.preset_name)
                .expect("preset validated at construction")
                .field(field)
        }
    }
}

impl PluginHost for BuiltinSynthHost {
    fn activate(
        &mut self,
        sample_rate: f32,
        _max_block_size: usize,
    ) -> Result<(), PluginHostError> {
        self.sample_rate = sample_rate.max(8_000.0);
        let mut synth = DefaultSynth::new(self.sample_rate);
        synth
            .set_program(self.channel, &self.preset_name)
            .map_err(|unknown| {
                PluginHostError::ActivationFailed(format!("unknown synth preset `{unknown}`"))
            })?;
        // Per-track hosts embed inside the engine's larger signal chain;
        // the master reverb send and limiter live one layer up. Without
        // this bypass each host runs its own reverb + limiter and the
        // mix accumulates reverb tails across every bus.
        synth.set_bypass_master_chain(true);
        self.synth = Some(synth);
        self.activated = true;
        self.param_cache = Arc::new(ParamValueCache::new(
            self.params().into_iter().map(|p| (p.id, p.value)),
        ));
        Ok(())
    }

    fn process(
        &mut self,
        _input: &[f32],
        output: &mut [f32],
        events: &[PluginEvent],
    ) -> Result<(), PluginHostError> {
        let Some(synth) = self.synth.as_mut() else {
            for sample in output.iter_mut() {
                *sample = 0.0;
            }
            return Ok(());
        };
        let frames = (output.len() / 2) as u32;
        for ev in events {
            match *ev {
                PluginEvent::NoteOn {
                    channel,
                    key,
                    velocity,
                    frame,
                } => {
                    synth.note_on(channel, key, velocity, frame);
                }
                PluginEvent::NoteOff {
                    channel,
                    key,
                    frame,
                } => {
                    synth.note_off(channel, key, frame);
                }
                PluginEvent::Cc {
                    channel,
                    cc,
                    value,
                    frame,
                } => {
                    synth.cc(channel, cc, value, frame);
                }
                PluginEvent::PitchBend {
                    channel,
                    value,
                    frame,
                } => {
                    synth.pitch_bend(channel, value, frame);
                }
                PluginEvent::ChannelPressure { .. } | PluginEvent::PolyAftertouch { .. } => {
                    // The built-in synth does not respond to aftertouch.
                }
                PluginEvent::ParamValue { id, value, .. } => {
                    if let Some(field) = Self::field_for_id(id) {
                        synth.set_patch_field(self.channel, field, value);
                    }
                }
            }
        }
        for sample in output.iter_mut() {
            *sample = 0.0;
        }
        synth.render_block(output, frames);
        // Mirror the synth's live patch fields into the lock-free cache
        // so control-side display reads the last-processed value without
        // the audio-world lock. Plain relaxed atomic stores, no
        // allocation.
        for (i, field) in PatchField::ALL.iter().enumerate() {
            self.param_cache
                .store(i as u32, synth.patch_field(self.channel, *field));
        }
        Ok(())
    }

    fn deactivate(&mut self) {
        self.synth = None;
        self.activated = false;
        self.param_cache = Arc::new(ParamValueCache::default());
    }

    fn params(&self) -> Vec<PluginParam> {
        PatchField::ALL
            .iter()
            .enumerate()
            .map(|(i, field)| {
                let (min, max) = field.range();
                PluginParam {
                    id: i as u32,
                    name: field.canonical_name().to_owned(),
                    min,
                    max,
                    default: presets::lookup(&self.preset_name)
                        .expect("preset validated at construction")
                        .field(*field),
                    value: self.current_value(*field),
                    flags: PluginParamFlags {
                        is_automatable: true,
                        ..PluginParamFlags::default()
                    },
                }
            })
            .collect()
    }

    fn set_param(&mut self, id: u32, value: f32) -> Result<(), PluginHostError> {
        let Some(field) = Self::field_for_id(id) else {
            return Err(PluginHostError::HostFailure(format!(
                "built-in synth has no parameter with id {id}"
            )));
        };
        if let Some(synth) = self.synth.as_mut() {
            synth.set_patch_field(self.channel, field, value);
        }
        self.param_cache.store(id, self.current_value(field));
        Ok(())
    }

    fn get_param(&self, id: u32) -> Option<f32> {
        Self::field_for_id(id).map(|f| self.current_value(f))
    }

    fn param_value_cache(&self) -> Option<Arc<ParamValueCache>> {
        Some(self.param_cache.clone())
    }

    fn lookup_param_id(&self, name: &str) -> Option<u32> {
        PatchField::from_name(name).map(Self::param_id_for)
    }

    fn param_range(&self, id: u32) -> Option<(f32, f32)> {
        Self::field_for_id(id).map(PatchField::range)
    }

    fn plugin_name(&self) -> &str {
        &self.preset_name
    }

    fn plugin_vendor(&self) -> &str {
        "neume-synth"
    }

    fn midi_mapping_summary(&self) -> Option<MidiMappingSummary> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(preset: &str, channel: u8) -> BuiltinSynthHost {
        BuiltinSynthHost::new(preset, channel).expect("preset registered")
    }

    #[test]
    fn unknown_preset_is_rejected_at_construction() {
        match BuiltinSynthHost::new("nonexistent_preset", 0) {
            Ok(_) => panic!("expected unknown preset to be rejected"),
            Err(name) => assert_eq!(name, "nonexistent_preset"),
        }
    }

    #[test]
    fn drums_preset_is_not_admitted() {
        // GM drum dispatch is keyed on `channel == 9`, not on the
        // preset name. The blessed shape is `bus drums @ ch=10 :
        // synth 'default'`.
        match BuiltinSynthHost::new("drums", 9) {
            Ok(_) => panic!("expected `drums` preset to be rejected"),
            Err(_) => {}
        }
    }

    #[test]
    fn params_advertise_every_patch_field() {
        let mut h = host("default", 0);
        h.activate(48_000.0, 512).unwrap();
        let params = h.params();
        assert_eq!(params.len(), PatchField::ALL.len());
        let cutoff_id = h.lookup_param_id("cutoff").unwrap();
        let listed = params.iter().find(|p| p.id == cutoff_id).unwrap();
        assert_eq!(listed.name, "cutoff");
        assert_eq!((listed.min, listed.max), PatchField::Cutoff.range());
    }

    #[test]
    fn set_param_round_trips_into_synth_patch() {
        let mut h = host("default", 0);
        h.activate(48_000.0, 512).unwrap();
        let id = h.lookup_param_id("cutoff").unwrap();
        h.set_param(id, 2_500.0).unwrap();
        let back = h.get_param(id).unwrap();
        assert!((back - 2_500.0).abs() < 1e-1);
    }

    #[test]
    fn name_aliases_resolve_to_same_param_id() {
        let h = host("default", 0);
        let canonical = h.lookup_param_id("cutoff").unwrap();
        let alias = h.lookup_param_id("Filter Cutoff").unwrap();
        assert_eq!(canonical, alias);
    }

    #[test]
    fn process_renders_a_note_through_default_preset() {
        let mut h = host("default", 0);
        h.activate(48_000.0, 256).unwrap();
        let mut out = vec![0.0f32; 512];
        let events = vec![PluginEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
            frame: 0,
        }];
        h.process(&[], &mut out, &events).unwrap();
        let peak = out.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
        assert!(peak > 0.0, "expected non-zero output on note-on");
    }

    #[test]
    fn param_value_event_inside_process_writes_through() {
        let mut h = host("default", 0);
        h.activate(48_000.0, 256).unwrap();
        let id = h.lookup_param_id("resonance").unwrap();
        let events = vec![PluginEvent::ParamValue {
            id,
            value: 0.75,
            frame: 0,
        }];
        let mut out = vec![0.0f32; 512];
        h.process(&[], &mut out, &events).unwrap();
        let back = h.get_param(id).unwrap();
        assert!((back - 0.75).abs() < 1e-6);
    }
}
