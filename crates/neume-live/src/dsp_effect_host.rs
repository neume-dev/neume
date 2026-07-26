//! Built-in DSP effect wrapped as a [`PluginHost`].
//!
//! Every send-return / return-bus declared `send X : <kind> kw=v ...`
//! ends up here: the user-typed effect kind and kwargs are compiled
//! through [`neume_dsp::automate::build_automatable`], the result is
//! wrapped in [`DspEffectHost`], and the engine drives it through
//! the same `PluginHost` pipeline that runs VST3, CLAP, and the
//! built-in synth. `param send.field = lfo(...)` mappings reach the
//! audio thread as standard `PluginEvent::ParamValue` records.

use std::sync::Arc;

use neume_dsp::automate::{
    Automatable, AutomatableKwarg, BuildAutomatableError, build_automatable,
};
use neume_rt::plugin_host::{
    MidiMappingSummary, ParamValueCache, PluginEvent, PluginHost, PluginHostError, PluginParam,
    PluginParamFlags,
};

/// A built-in DSP effect (reverb / delay / compressor / limiter /
/// saturator / EQ-eight / bit-crush / coarse-pitch / formant)
/// exposed as a `neume-rt::PluginHost`.
pub struct DspEffectHost {
    effect: Box<dyn Automatable>,
    kind: String,
    sample_rate: f32,
    activated: bool,
    /// Lock-free per-parameter value cache. `process` mirrors the
    /// effect's live field values here every block so control-side
    /// display reads the last-processed value through
    /// [`PluginHost::param_value_cache`] without the audio-world lock.
    param_cache: Arc<ParamValueCache>,
}

impl DspEffectHost {
    /// Build a host from a DSL `send X : <kind> kw=v ...` declaration.
    ///
    /// # Errors
    ///
    /// Returns [`BuildAutomatableError`] when the effect kind is
    /// unknown or a kwarg name does not resolve on the chosen
    /// effect.
    pub fn build(
        kind: &str,
        sample_rate: f32,
        kwargs: &[AutomatableKwarg<'_>],
    ) -> Result<Self, BuildAutomatableError> {
        let effect = build_automatable(kind, sample_rate.max(8_000.0), kwargs)?;
        Ok(Self {
            effect,
            kind: kind.to_owned(),
            sample_rate,
            activated: false,
            param_cache: Arc::new(ParamValueCache::default()),
        })
    }
}

impl PluginHost for DspEffectHost {
    fn activate(
        &mut self,
        sample_rate: f32,
        _max_block_size: usize,
    ) -> Result<(), PluginHostError> {
        let sr = sample_rate.max(8_000.0);
        if (sr - self.sample_rate).abs() > 1e-3 {
            self.effect.activate(sr);
            self.sample_rate = sr;
        }
        self.activated = true;
        self.param_cache = Arc::new(ParamValueCache::new(
            self.params().into_iter().map(|p| (p.id, p.value)),
        ));
        Ok(())
    }

    fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        events: &[PluginEvent],
    ) -> Result<(), PluginHostError> {
        let descriptors = self.effect.field_descriptors();
        for ev in events {
            if let PluginEvent::ParamValue { id, value, .. } = *ev {
                if let Some(desc) = descriptors.get(id as usize) {
                    self.effect.set_field(desc.name, value);
                }
            }
        }
        let len = output.len().min(input.len());
        output[..len].copy_from_slice(&input[..len]);
        for s in output.iter_mut().skip(len) {
            *s = 0.0;
        }
        self.effect.process_interleaved(output);
        // Mirror the effect's live field values into the lock-free cache
        // so control-side display reads the last-processed value without
        // the audio-world lock. Plain relaxed atomic stores, no
        // allocation.
        for (i, desc) in descriptors.iter().enumerate() {
            if let Some(v) = self.effect.get_field(desc.name) {
                self.param_cache.store(i as u32, v);
            }
        }
        Ok(())
    }

    fn deactivate(&mut self) {
        self.activated = false;
        self.param_cache = Arc::new(ParamValueCache::default());
    }

    fn params(&self) -> Vec<PluginParam> {
        self.effect
            .field_descriptors()
            .iter()
            .enumerate()
            .map(|(i, field)| {
                let value = self.effect.get_field(field.name).unwrap_or(field.default);
                PluginParam {
                    id: i as u32,
                    name: field.name.to_owned(),
                    min: field.range.0,
                    max: field.range.1,
                    default: field.default,
                    value,
                    flags: PluginParamFlags {
                        is_automatable: true,
                        ..PluginParamFlags::default()
                    },
                }
            })
            .collect()
    }

    fn set_param(&mut self, id: u32, value: f32) -> Result<(), PluginHostError> {
        let descriptors = self.effect.field_descriptors();
        let Some(field) = descriptors.get(id as usize) else {
            return Err(PluginHostError::HostFailure(format!(
                "DSP effect has no parameter with id {id}"
            )));
        };
        if !self.effect.set_field(field.name, value) {
            return Err(PluginHostError::HostFailure(format!(
                "DSP effect rejected parameter `{}`",
                field.name
            )));
        }
        if let Some(v) = self.effect.get_field(field.name) {
            self.param_cache.store(id, v);
        }
        Ok(())
    }

    fn get_param(&self, id: u32) -> Option<f32> {
        let descriptors = self.effect.field_descriptors();
        let field = descriptors.get(id as usize)?;
        self.effect.get_field(field.name)
    }

    fn param_value_cache(&self) -> Option<Arc<ParamValueCache>> {
        Some(self.param_cache.clone())
    }

    fn lookup_param_id(&self, name: &str) -> Option<u32> {
        let canonical = self.effect.resolve_field_name(name)?;
        self.effect
            .field_descriptors()
            .iter()
            .position(|f| f.name == canonical)
            .map(|i| i as u32)
    }

    fn param_range(&self, id: u32) -> Option<(f32, f32)> {
        self.effect
            .field_descriptors()
            .get(id as usize)
            .map(|f| f.range)
    }

    fn plugin_name(&self) -> &str {
        &self.kind
    }

    fn plugin_vendor(&self) -> &'static str {
        "neume-dsp"
    }

    fn midi_mapping_summary(&self) -> Option<MidiMappingSummary> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(kind: &str, kwargs: &[(&str, f32)]) -> DspEffectHost {
        let kws: Vec<AutomatableKwarg<'_>> = kwargs
            .iter()
            .map(|(k, v)| AutomatableKwarg { key: k, value: *v })
            .collect();
        DspEffectHost::build(kind, 48_000.0, &kws).expect("effect builds")
    }

    #[test]
    fn reverb_param_round_trips_through_host_set_param() {
        let mut h = host("reverb", &[("decay", 2.0), ("mix", 1.0)]);
        h.activate(48_000.0, 512).unwrap();
        let id = h.lookup_param_id("dry_wet").unwrap();
        h.set_param(id, 0.4).unwrap();
        let back = h.get_param(id).unwrap();
        assert!((back - 0.4).abs() < 1e-6);
    }

    #[test]
    fn delay_aliases_resolve_identically() {
        let h = host("delay", &[("time", 0.25), ("feedback", 0.6), ("mix", 0.5)]);
        let canonical = h.lookup_param_id("feedback").unwrap();
        let alias = h.lookup_param_id("Feedback").unwrap();
        assert_eq!(canonical, alias);
    }

    #[test]
    fn compressor_threshold_is_addressable() {
        let mut h = host("compressor", &[("threshold", -18.0), ("ratio", 3.0)]);
        h.activate(48_000.0, 512).unwrap();
        let id = h.lookup_param_id("threshold").unwrap();
        h.set_param(id, -12.0).unwrap();
        assert!((h.get_param(id).unwrap() - -12.0).abs() < 1e-6);
    }

    #[test]
    fn eq_eight_addresses_a_band() {
        let mut h = host("eq", &[]);
        h.activate(48_000.0, 512).unwrap();
        let id = h.lookup_param_id("band3_gain_db").unwrap();
        h.set_param(id, -6.0).unwrap();
        assert!((h.get_param(id).unwrap() - -6.0).abs() < 1e-6);
    }

    #[test]
    fn process_passes_audio_through_the_wrapped_effect() {
        // Saturator with mix=1 is a unity-gain pass-through for
        // small signals; we use it to verify the input audio
        // reaches the wrapped effect's process_interleaved.
        let mut h = host("saturator", &[("drive_db", 0.0), ("mix", 1.0)]);
        h.activate(48_000.0, 256).unwrap();
        let input: Vec<f32> = (0..512).map(|i| 0.25 * ((i as f32) * 0.05).sin()).collect();
        let mut output = vec![0.0f32; 512];
        h.process(&input, &mut output, &[]).unwrap();
        let energy: f32 = output.iter().map(|s| s * s).sum();
        assert!(
            energy > 0.01,
            "saturator should pass the sine through; energy was {energy}"
        );
    }

    #[test]
    fn every_kind_constructs_with_defaults_and_lists_params() {
        for kind in [
            "reverb",
            "delay",
            "compressor",
            "limiter",
            "saturator",
            "eq",
            "bit_crush",
            "coarse_pitch",
            "formant",
        ] {
            let h = host(kind, &[]);
            let params = h.params();
            assert!(!params.is_empty(), "{kind} should advertise params");
            for p in &params {
                assert!(
                    p.min <= p.max,
                    "{kind}.{} has min>max ({} > {})",
                    p.name,
                    p.min,
                    p.max
                );
            }
        }
    }
}
