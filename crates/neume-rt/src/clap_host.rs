//! CLAP plugin host.
//!
//! [`ClapHost`] implements [`PluginHost`] for the CLAP plugin format
//! via the `clack-host` crate. The host loads a CLAP entry,
//! instantiates the requested plugin, activates it for a given
//! sample rate + block size, starts processing, and exposes
//! per-block audio + event routing through the [`PluginHost`]
//! trait so the runtime's [`crate::effect`] chain can include CLAP
//! plugins on equal footing with the in-tree `neume_dsp` effects.
//!
//!
//! This module is allow-listed for `unsafe_code` because
//! `PluginEntry::load` is `unsafe` (it dlopens a dylib) and because
//! we need an `unsafe impl Send` to carry the `StartedPluginAudioProcessor`-
//! holding `ClapHost` across the cpal audio-thread boundary.

#![allow(unsafe_code)]
#![allow(clippy::similar_names)]
#![allow(clippy::needless_lifetimes)]
#![allow(clippy::redundant_closure)]
#![allow(clippy::items_after_statements)]
#![allow(clippy::unit_arg)]
#![allow(clippy::drop_non_drop)]
#![allow(clippy::forget_non_drop)]
#![allow(clippy::manual_let_else)]
#![allow(clippy::match_single_binding)]
#![allow(clippy::option_if_let_else)]

//! ## Threading
//!
//! CLAP's threading contract:
//!
//! - `PluginInstance` lives on the main thread (it is `!Send`).
//! - `StartedPluginAudioProcessor` is `Send`; the audio thread
//!   drives `process` on it.
//! - Deactivation must happen on the main thread with the stopped
//!   processor handed back from the audio thread.
//!
//! [`crate::effect::EffectChain`] is owned by the audio thread, so
//! the host's per-block state must be `Send`. We accept the standard
//! DAW trade-off: the `PluginInstance` is `Box::leak`-ed at activate
//! time so the audio thread can carry the `Send`-able started
//! processor independently. The leak is the lifetime of the plugin
//! instance, which is the lifetime of the audio runtime - a finite,
//! bounded cost in exchange for not having to thread a main-thread
//! coordination channel through every plugin slot. A future
//! revision can add that channel and reclaim the instance.

use std::ffi::CString;
use std::path::{Path, PathBuf};

use clack_host::events::event_types::MidiEvent;
use clack_host::events::io::{EventBuffer, InputEvents, OutputEvents};
use clack_host::host::{HostHandlers, HostInfo, SharedHandler};
use clack_host::plugin::PluginInstance;
use clack_host::prelude::{
    AudioPortBuffer, AudioPortBufferType, AudioPorts, InputChannel,
    PluginAudioConfiguration, PluginEntry,
};
use clack_host::process::StartedPluginAudioProcessor;

use crate::plugin_host::{PluginEvent, PluginHost, PluginHostError};

/// Minimal `SharedHandler`. CLAP plugins call into this for the
/// "request restart / process / callback" callbacks; we silently
/// ignore restart / callback requests and tolerate process requests
/// (the audio thread is already pumping).
struct NeumeHostShared;

impl<'a> SharedHandler<'a> for NeumeHostShared {
    fn request_restart(&self) {}
    fn request_process(&self) {}
    fn request_callback(&self) {}
}

/// Marker host type with stateless main-thread / audio-processor /
/// shared handlers. The smallest `HostHandlers` impl that satisfies
/// `clack-host`.
struct NeumeHost;

impl HostHandlers for NeumeHost {
    type Shared<'a> = NeumeHostShared;
    type MainThread<'a> = ();
    type AudioProcessor<'a> = ();
}

/// CLAP plugin host.
///
/// `state == Live`: the host owns a live `StartedPluginAudioProcessor`
/// and `process` routes samples through the plugin.
/// `state == Passthrough`: no plugin is loaded; `process` copies
/// input to output (used by tests and as a graceful fallback).
pub struct ClapHost {
    state: State,
    path: PathBuf,
    plugin_id: String,
    sample_rate: f32,
    max_block_size: usize,
    /// Stereo input + output port wrappers. Reused per block.
    input_ports: AudioPorts,
    output_ports: AudioPorts,
    /// Per-block de-interleaved scratch sized to `max_block_size`.
    input_l: Vec<f32>,
    input_r: Vec<f32>,
    output_l: Vec<f32>,
    output_r: Vec<f32>,
    /// Reusable event buffers.
    input_events: EventBuffer,
    output_events: EventBuffer,
}

enum State {
    /// No real plugin; `process` copies input to output.
    Passthrough,
    /// Pre-activation: the dylib has been loaded and the requested
    /// id confirmed in its factory, but no `PluginInstance` exists
    /// yet. `activate` consumes this state.
    Pending,
    /// Plugin instantiated, activated, audio processor started.
    /// The `PluginInstance` itself is leaked (see module docs); we
    /// only hold the `Send`-able processor.
    Live {
        processor: StartedPluginAudioProcessor<NeumeHost>,
    },
}

// SAFETY: the audio thread is the sole accessor of `ClapHost` once
// it has been moved through `EffectChain`. `StartedPluginAudioProcessor`
// is already `Send`; the other fields are plain data or `Send`-only
// CLAP wrappers (`AudioPorts`, `EventBuffer`). We never touch the
// leaked `PluginInstance` from the audio thread - it stays parked
// in static memory.
unsafe impl Send for ClapHost {}

impl ClapHost {
    /// Open the CLAP dynamic library at `path` and pre-select the
    /// plugin whose id is `plugin_id`. The host is loaded but not
    /// yet activated; call [`PluginHost::activate`] with the device
    /// sample rate + max block size before processing.
    ///
    /// # Errors
    ///
    /// Returns [`PluginHostError::InstantiationFailed`] when the
    /// dylib does not load, when its plugin factory cannot be
    /// retrieved, or when the requested plugin id is not present in
    /// the factory.
    pub fn open(
        path: impl AsRef<Path>,
        plugin_id: impl Into<String>,
    ) -> Result<Self, PluginHostError> {
        let path = path.as_ref().to_owned();
        let id = plugin_id.into();
        let entry = unsafe { PluginEntry::load(&path) }.map_err(|e| {
            PluginHostError::InstantiationFailed(format!(
                "CLAP entry `{}` load failed: {e}",
                path.display()
            ))
        })?;
        let factory = entry.get_plugin_factory().ok_or_else(|| {
            PluginHostError::InstantiationFailed(format!(
                "CLAP entry `{}` has no plugin factory",
                path.display()
            ))
        })?;
        let id_cstr = CString::new(id.clone()).map_err(|_| {
            PluginHostError::InstantiationFailed(
                "plugin id contained a nul byte".to_owned(),
            )
        })?;
        let known = factory.plugin_descriptors().any(|d| {
            d.id()
                .map(|c| c.to_bytes() == id_cstr.as_bytes())
                .unwrap_or(false)
        });
        if !known {
            return Err(PluginHostError::InstantiationFailed(format!(
                "CLAP factory in `{}` has no plugin id `{id}`",
                path.display()
            )));
        }
        // Leak the entry: the plugin instance we'll build at
        // activate-time must outlive its entry, and tying the entry
        // to a `'static` lifetime is what lets us hand the started
        // processor to the audio thread without dragging lifetimes.
        let _ = Box::leak(Box::new(entry));
        Ok(Self {
            state: State::Pending,
            path,
            plugin_id: id,
            sample_rate: 0.0,
            max_block_size: 0,
            input_ports: AudioPorts::with_capacity(2, 1),
            output_ports: AudioPorts::with_capacity(2, 1),
            input_l: Vec::new(),
            input_r: Vec::new(),
            output_l: Vec::new(),
            output_r: Vec::new(),
            input_events: EventBuffer::new(),
            output_events: EventBuffer::new(),
        })
    }

    /// Construct a host with no real plugin attached. `process`
    /// copies input to output. Used by tests and as a graceful
    /// fallback when a CLAP plugin fails to load partway through.
    #[must_use]
    pub fn passthrough() -> Self {
        Self {
            state: State::Passthrough,
            path: PathBuf::new(),
            plugin_id: "neume.clap.passthrough".to_owned(),
            sample_rate: 0.0,
            max_block_size: 0,
            input_ports: AudioPorts::with_capacity(2, 1),
            output_ports: AudioPorts::with_capacity(2, 1),
            input_l: Vec::new(),
            input_r: Vec::new(),
            output_l: Vec::new(),
            output_r: Vec::new(),
            input_events: EventBuffer::new(),
            output_events: EventBuffer::new(),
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

    fn ensure_buffers(&mut self, block: usize) {
        if self.input_l.len() < block {
            self.input_l.resize(block, 0.0);
            self.input_r.resize(block, 0.0);
            self.output_l.resize(block, 0.0);
            self.output_r.resize(block, 0.0);
        }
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
        self.ensure_buffers(max_block_size);

        match self.state {
            State::Passthrough => Ok(()),
            State::Live { .. } => Err(PluginHostError::ActivationFailed(
                "already activated".to_owned(),
            )),
            State::Pending => activate_pending(self, sample_rate, max_block_size),
        }
    }

    fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        events: &[PluginEvent],
    ) -> Result<(), PluginHostError> {
        if input.len() != output.len() {
            return Err(PluginHostError::HostFailure(format!(
                "input/output length mismatch: {} vs {}",
                input.len(),
                output.len()
            )));
        }
        let frames = input.len() / 2;
        match &mut self.state {
            State::Passthrough => {
                output.copy_from_slice(input);
                Ok(())
            }
            State::Pending => Err(PluginHostError::NotActivated),
            State::Live { processor } => process_live(
                processor,
                &mut self.input_ports,
                &mut self.output_ports,
                &mut self.input_l,
                &mut self.input_r,
                &mut self.output_l,
                &mut self.output_r,
                &mut self.input_events,
                &mut self.output_events,
                input,
                output,
                frames,
                events,
            ),
        }
    }

    fn deactivate(&mut self) {
        // Replace state with Passthrough; drop the started processor.
        // The leaked PluginInstance stays parked for the runtime's
        // lifetime (see module docs).
        self.state = State::Passthrough;
        self.sample_rate = 0.0;
        self.max_block_size = 0;
    }
}

fn activate_pending(
    host: &mut ClapHost,
    sample_rate: f32,
    max_block_size: usize,
) -> Result<(), PluginHostError> {
    // Reload the entry. We leaked the previous one in `open`; the
    // re-load is cheap (dlopen-ref-count-bumped) and gives us a fresh
    // reference we can borrow from.
    let entry = unsafe { PluginEntry::load(&host.path) }.map_err(|e| {
        PluginHostError::ActivationFailed(format!("re-load entry: {e}"))
    })?;
    let info = HostInfo::new("neume", "neume", "https://neume.example", "0.1.0")
        .map_err(|e| PluginHostError::ActivationFailed(format!("HostInfo: {e}")))?;
    let id_cstr = CString::new(host.plugin_id.clone()).map_err(|_| {
        PluginHostError::ActivationFailed("plugin id has nul byte".to_owned())
    })?;
    // Leak the freshly-loaded entry so the instance can borrow from
    // 'static. Box::leak returns `&'static mut T` which we coerce.
    let entry_ref: &'static PluginEntry = Box::leak(Box::new(entry));
    let mut instance = PluginInstance::<NeumeHost>::new(
        |_| NeumeHostShared,
        |_| (),
        entry_ref,
        id_cstr.as_c_str(),
        &info,
    )
    .map_err(|e| {
        PluginHostError::ActivationFailed(format!("PluginInstance::new: {e}"))
    })?;
    let audio_config = PluginAudioConfiguration {
        sample_rate: f64::from(sample_rate),
        min_frames_count: 1,
        max_frames_count: max_block_size as u32,
    };
    let stopped = instance
        .activate(|_, _| (), audio_config)
        .map_err(|e| PluginHostError::ActivationFailed(format!("activate: {e}")))?;
    let started = stopped
        .start_processing()
        .map_err(|_| {
            PluginHostError::ActivationFailed(
                "start_processing returned an error".to_owned(),
            )
        })?;
    // Leak the instance: the audio thread carries only the Send-able
    // started processor. The instance lives in static memory for the
    // duration of the runtime. See module docs for the trade-off.
    let _ = Box::leak(Box::new(instance));
    host.state = State::Live { processor: started };
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn process_live(
    processor: &mut StartedPluginAudioProcessor<NeumeHost>,
    input_ports: &mut AudioPorts,
    output_ports: &mut AudioPorts,
    input_l: &mut Vec<f32>,
    input_r: &mut Vec<f32>,
    output_l: &mut Vec<f32>,
    output_r: &mut Vec<f32>,
    input_events: &mut EventBuffer,
    output_events: &mut EventBuffer,
    interleaved_in: &[f32],
    interleaved_out: &mut [f32],
    frames: usize,
    events: &[PluginEvent],
) -> Result<(), PluginHostError> {
    if input_l.len() < frames {
        input_l.resize(frames, 0.0);
        input_r.resize(frames, 0.0);
        output_l.resize(frames, 0.0);
        output_r.resize(frames, 0.0);
    }
    // De-interleave.
    for i in 0..frames {
        input_l[i] = interleaved_in[2 * i];
        input_r[i] = interleaved_in[2 * i + 1];
    }
    // Translate host events to CLAP raw-MIDI events. CLAP also has
    // structured NoteOn / NoteOff events, but MidiEvent covers the
    // CC range with a uniform 3-byte representation that any CLAP
    // synth accepts.
    input_events.clear();
    output_events.clear();
    for ev in events {
        match *ev {
            PluginEvent::NoteOn { channel, key, velocity, frame } => {
                let status = 0x90 | (channel & 0x0F);
                input_events
                    .push(&MidiEvent::new(frame, 0, [status, key, velocity]));
            }
            PluginEvent::NoteOff { channel, key, frame } => {
                let status = 0x80 | (channel & 0x0F);
                input_events
                    .push(&MidiEvent::new(frame, 0, [status, key, 0]));
            }
            PluginEvent::Cc { channel, cc, value, frame } => {
                let status = 0xB0 | (channel & 0x0F);
                input_events
                    .push(&MidiEvent::new(frame, 0, [status, cc, value]));
            }
        }
    }

    // Build the audio buffer wrappers. `InputChannel::variable`
    // takes `&mut D: AsMut<[T]>`, so we use the input scratch's
    // mutable iter even though we treat it as read-only.
    let in_l_slice = &mut input_l[..frames];
    let in_r_slice = &mut input_r[..frames];
    let mut in_channels: [&mut [f32]; 2] = [in_l_slice, in_r_slice];
    let in_buffers = input_ports.with_input_buffers([AudioPortBuffer {
        latency: 0,
        channels: AudioPortBufferType::f32_input_only(
            in_channels.iter_mut().map(|b| InputChannel::variable(*b)),
        ),
    }]);
    let out_l_slice = &mut output_l[..frames];
    let out_r_slice = &mut output_r[..frames];
    let mut out_channels: [&mut [f32]; 2] = [out_l_slice, out_r_slice];
    let mut output_buffers = output_ports.with_output_buffers([AudioPortBuffer {
        latency: 0,
        channels: AudioPortBufferType::f32_output_only(
            out_channels.iter_mut().map(|b| &mut **b),
        ),
    }]);
    let in_events = InputEvents::from_buffer(input_events);
    let mut out_events = OutputEvents::from_buffer(output_events);

    processor
        .process(
            &in_buffers,
            &mut output_buffers,
            &in_events,
            &mut out_events,
            None,
            None,
        )
        .map_err(|e| PluginHostError::HostFailure(format!("process: {e}")))?;
    drop(output_buffers);
    drop(in_buffers);

    // Re-interleave the plugin's output.
    for i in 0..frames {
        interleaved_out[2 * i] = output_l[i];
        interleaved_out[2 * i + 1] = output_r[i];
    }
    Ok(())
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
        let input: Vec<f32> = (0..128).map(|i| (i as f32 * 0.05).sin()).collect();
        let mut output = vec![0.0f32; 128];
        host.process(&input, &mut output, &[]).unwrap();
        for (a, b) in input.iter().zip(output.iter()) {
            assert!((a - b).abs() < 1e-9);
        }
    }

    #[test]
    fn open_records_metadata_for_unknown_path() {
        let result = ClapHost::open("/tmp/__neume_nonexistent.clap", "test");
        let err = match result {
            Ok(_) => panic!("expected open to fail on missing path"),
            Err(e) => e,
        };
        assert!(matches!(err, PluginHostError::InstantiationFailed(_)));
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

    /// Real-plugin smoke test guarded by env vars.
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
        host.deactivate();
    }
}
