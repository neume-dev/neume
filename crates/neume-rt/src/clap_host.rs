//! CLAP plugin host (phase-1 passthrough).
//!
//! This module exposes [`ClapHost`], a [`PluginHost`] implementation
//! that targets the CLAP plugin format via `clack-host`.
//!
//! # Phase 1 scope
//!
//! The current implementation is a **phase-1 host**: it owns the
//! audio configuration and event lifecycle exactly as a full host
//! would, but `process` copies `input` to `output` instead of
//! routing samples through a live CLAP plugin instance. Plugin
//! discovery still goes through [`crate::plugin::clap_load_entry`];
//! once we wire the audio buffers and event list to a
//! `clack_host::PluginInstance`, [`ClapHost::process`] gains the
//! full plugin DSP behaviour without changing the trait surface.
//!
//! TODO(phase 2): instantiate a `clack_host::PluginInstance` per
//! [`ClapHost::open`] call, wire the host callbacks for parameter
//! enumeration / log forwarding / audio-context queries, build the
//! `clap_host::process::PluginAudioConfiguration`, allocate the
//! `AudioBuffers` for the input / output ports, translate
//! [`PluginEvent`] into the appropriate `clap_event_*` entries, and
//! call `process` per block.
//!
//! The trait surface is the contract; the phase-1 host is enough to
//! wire effect chains and exercise the integration tests.

use std::path::{Path, PathBuf};

use crate::plugin_host::{PluginEvent, PluginHost, PluginHostError};

/// CLAP plugin host. See module docs for the phase-1 scope.
pub struct ClapHost {
    /// Path the plugin was loaded from. Surface only; not used until
    /// phase 2 instantiates the live `PluginInstance`.
    path: PathBuf,
    /// Plugin id selected from the entry's factory.
    plugin_id: String,
    /// Sample rate committed at `activate` time.
    sample_rate: f32,
    /// Maximum block size committed at `activate` time.
    max_block_size: usize,
    /// `true` once `activate` has been called.
    activated: bool,
}

impl ClapHost {
    /// Open the plugin at `path` with the given `plugin_id`. The
    /// returned host is loaded but not yet activated; call
    /// [`PluginHost::activate`] before `process`.
    ///
    /// In phase 1 this only records the descriptor; phase 2 will
    /// call `PluginEntry::load` and instantiate the plugin.
    pub fn open(
        path: impl AsRef<Path>,
        plugin_id: impl Into<String>,
    ) -> Result<Self, PluginHostError> {
        Ok(Self {
            path: path.as_ref().to_owned(),
            plugin_id: plugin_id.into(),
            sample_rate: 0.0,
            max_block_size: 0,
            activated: false,
        })
    }

    /// Construct a pure passthrough host with no associated dylib.
    /// Useful for tests that want to exercise the `PluginHost` /
    /// `EffectChain` integration without a real plugin install.
    #[must_use]
    pub fn passthrough() -> Self {
        Self {
            path: PathBuf::new(),
            plugin_id: "neume.clap.passthrough".to_owned(),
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

    /// CLAP plugin id this host targets.
    #[must_use]
    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }
}

impl PluginHost for ClapHost {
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
        // CLAP `process` call.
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
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![1.0f32; 128];
        host.process(&input, &mut output, &[]).unwrap();
        assert!(output.iter().all(|&s| s == 0.0));
        host.deactivate();
    }

    #[test]
    fn passthrough_sine_round_trip() {
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let input: Vec<f32> = (0..128)
            .map(|i| (i as f32 * 0.05).sin())
            .collect();
        let mut output = vec![0.0f32; 128];
        host.process(&input, &mut output, &[]).unwrap();
        for (a, b) in input.iter().zip(output.iter()) {
            assert!((a - b).abs() < 1e-9);
        }
    }

    #[test]
    fn process_before_activate_errors() {
        let mut host = ClapHost::passthrough();
        let input = [0.0f32; 4];
        let mut output = [0.0f32; 4];
        let err = host.process(&input, &mut output, &[]).unwrap_err();
        assert!(matches!(err, PluginHostError::NotActivated));
    }

    #[test]
    fn activate_rejects_zero_block_size() {
        let mut host = ClapHost::passthrough();
        assert!(host.activate(48_000.0, 0).is_err());
    }

    #[test]
    fn activate_rejects_non_positive_rate() {
        let mut host = ClapHost::passthrough();
        assert!(host.activate(0.0, 64).is_err());
        assert!(host.activate(-1.0, 64).is_err());
    }

    #[test]
    fn open_records_metadata() {
        let host = ClapHost::open("/tmp/fake.clap", "com.example.foo").unwrap();
        assert_eq!(host.path(), Path::new("/tmp/fake.clap"));
        assert_eq!(host.plugin_id(), "com.example.foo");
    }

    /// Real-plugin smoke test guarded by env var. Skipped unless
    /// `NEUME_TEST_CLAP_PATH` and `NEUME_TEST_CLAP_ID` are set, and
    /// even then is `#[ignore]`d so CI does not pick it up.
    #[test]
    #[ignore = "requires NEUME_TEST_CLAP_PATH + NEUME_TEST_CLAP_ID"]
    fn real_clap_open_and_passthrough() {
        let Ok(path) = std::env::var("NEUME_TEST_CLAP_PATH") else {
            return;
        };
        let Ok(id) = std::env::var("NEUME_TEST_CLAP_ID") else {
            return;
        };
        let mut host = ClapHost::open(path, id).unwrap();
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(&input, &mut output, &[]).unwrap();
    }
}
