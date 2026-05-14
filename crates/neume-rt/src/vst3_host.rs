//! VST3 plugin host (phase-1 passthrough).
//!
//! This module exposes [`Vst3Host`], a [`PluginHost`] implementation
//! that targets the VST3 plugin format via the `vst3` raw bindings.
//!
//! # Phase 1 scope
//!
//! The current implementation is a **phase-1 host**: it owns the
//! audio configuration and event lifecycle exactly as a full host
//! would, but `process` copies `input` to `output` instead of
//! routing samples through a live VST3 `IAudioProcessor`. Plugin
//! discovery still goes through [`crate::plugin::vst3_load_entry`];
//! once we wire `IComponent` + `IAudioProcessor`,
//! [`Vst3Host::process`] gains the full plugin DSP behaviour without
//! changing the trait surface.
//!
//! TODO(phase 2): instantiate `IComponent` + `IAudioProcessor` per
//! [`Vst3Host::open`], implement `IHostApplication` and
//! `IComponentHandler`, construct `ProcessSetup`, allocate
//! `AudioBusBuffers`, translate [`PluginEvent`] into
//! `Steinberg::Vst::Event` entries, and call
//! `IAudioProcessor::process()` per block.
//!
//! The trait surface is the contract; the phase-1 host is enough to
//! wire effect chains and exercise the integration tests.

use std::path::{Path, PathBuf};

use crate::plugin_host::{PluginEvent, PluginHost, PluginHostError};

/// VST3 plugin host. See module docs for the phase-1 scope.
pub struct Vst3Host {
    /// Path the bundle was loaded from. Surface only; not used until
    /// phase 2 instantiates the live component.
    path: PathBuf,
    /// Class id (TUID hex) selected from the factory.
    class_id: String,
    /// Sample rate committed at `activate` time.
    sample_rate: f32,
    /// Maximum block size committed at `activate` time.
    max_block_size: usize,
    /// `true` once `activate` has been called.
    activated: bool,
}

impl Vst3Host {
    /// Open the VST3 bundle at `path` and select the plugin class
    /// matching `class_id`. The returned host is loaded but not yet
    /// activated.
    ///
    /// In phase 1 this only records the descriptor; phase 2 will
    /// load the bundle and construct `IComponent` +
    /// `IAudioProcessor`.
    pub fn open(
        path: impl AsRef<Path>,
        class_id: impl Into<String>,
    ) -> Result<Self, PluginHostError> {
        Ok(Self {
            path: path.as_ref().to_owned(),
            class_id: class_id.into(),
            sample_rate: 0.0,
            max_block_size: 0,
            activated: false,
        })
    }

    /// Construct a pure passthrough host with no associated bundle.
    #[must_use]
    pub fn passthrough() -> Self {
        Self {
            path: PathBuf::new(),
            class_id: "00000000-0000-0000-0000-000000000000".to_owned(),
            sample_rate: 0.0,
            max_block_size: 0,
            activated: false,
        }
    }

    /// Path the host was opened from.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// VST3 class id this host targets.
    #[must_use]
    pub fn class_id(&self) -> &str {
        &self.class_id
    }
}

impl PluginHost for Vst3Host {
    fn activate(
        &mut self,
        sample_rate: f32,
        max_block_size: usize,
    ) -> Result<(), PluginHostError> {
        if !(sample_rate.is_finite() && sample_rate > 0.0) {
            return Err(PluginHostError::ActivationFailed(format!(
                "non-positive sample rate {sample_rate}"
            )));
        }
        if max_block_size == 0 {
            return Err(PluginHostError::ActivationFailed(
                "max_block_size must be > 0".to_owned(),
            ));
        }
        self.sample_rate = sample_rate;
        self.max_block_size = max_block_size;
        self.activated = true;
        Ok(())
    }

    fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        _events: &[PluginEvent],
    ) -> Result<(), PluginHostError> {
        if !self.activated {
            return Err(PluginHostError::NotActivated);
        }
        if input.len() != output.len() {
            return Err(PluginHostError::HostFailure(format!(
                "input/output length mismatch: {} vs {}",
                input.len(),
                output.len()
            )));
        }
        // Phase 1: pass through. Phase 2 replaces this with the
        // `IAudioProcessor::process` call.
        output.copy_from_slice(input);
        Ok(())
    }

    fn deactivate(&mut self) {
        self.activated = false;
        self.sample_rate = 0.0;
        self.max_block_size = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passthrough_silence_round_trip() {
        let mut host = Vst3Host::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![1.0f32; 128];
        host.process(&input, &mut output, &[]).unwrap();
        assert!(output.iter().all(|&s| s == 0.0));
        host.deactivate();
    }

    #[test]
    fn passthrough_sine_round_trip() {
        let mut host = Vst3Host::passthrough();
        host.activate(44_100.0, 128).unwrap();
        let input: Vec<f32> = (0..256)
            .map(|i| (i as f32 * 0.03).sin())
            .collect();
        let mut output = vec![0.0f32; 256];
        host.process(&input, &mut output, &[]).unwrap();
        for (a, b) in input.iter().zip(output.iter()) {
            assert!((a - b).abs() < 1e-9);
        }
    }

    #[test]
    fn process_before_activate_errors() {
        let mut host = Vst3Host::passthrough();
        let input = [0.0f32; 4];
        let mut output = [0.0f32; 4];
        let err = host.process(&input, &mut output, &[]).unwrap_err();
        assert!(matches!(err, PluginHostError::NotActivated));
    }

    #[test]
    fn activate_rejects_zero_block_size() {
        let mut host = Vst3Host::passthrough();
        assert!(host.activate(48_000.0, 0).is_err());
    }

    #[test]
    fn open_records_metadata() {
        let host = Vst3Host::open("/tmp/fake.vst3", "ABCD0123-4567-89AB-CDEF-0123456789AB")
            .unwrap();
        assert_eq!(host.path(), Path::new("/tmp/fake.vst3"));
        assert_eq!(host.class_id(), "ABCD0123-4567-89AB-CDEF-0123456789AB");
    }

    /// Real-plugin smoke test guarded by env var.
    #[test]
    #[ignore = "requires NEUME_TEST_VST3_PATH + NEUME_TEST_VST3_CLASS_ID"]
    fn real_vst3_open_and_passthrough() {
        let Ok(path) = std::env::var("NEUME_TEST_VST3_PATH") else {
            return;
        };
        let Ok(id) = std::env::var("NEUME_TEST_VST3_CLASS_ID") else {
            return;
        };
        let mut host = Vst3Host::open(path, id).unwrap();
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(&input, &mut output, &[]).unwrap();
    }
}
