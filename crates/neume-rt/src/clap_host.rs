//! CLAP plugin host.
//!
//! [`ClapHost`] implements [`PluginHost`] for the CLAP plugin format
//! via the `clack-host` crate. The host loads a CLAP entry,
//! instantiates the requested plugin, activates it for a given
//! sample rate + block size, starts processing, and exposes
//! per-block audio + event routing through the [`PluginHost`]
//! trait so the runtime's `effect` chain can include CLAP
//! plugins on equal footing with the in-tree `neume_dsp` effects.
//!
//!
//! This module is allow-listed for `unsafe_code` because
//! `PluginEntry::load` is `unsafe` (it dlopens a dylib) and because
//! we need an `unsafe impl Send` to carry the `StartedPluginAudioProcessor`-
//! holding `ClapHost` across the cpal audio-thread boundary.

#![allow(unsafe_code)]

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
//! `effect::EffectChain` is owned by the audio thread, so
//! the host's per-block state must be `Send`. We accept the standard
//! DAW trade-off: the `PluginInstance` is `Box::leak`-ed at activate
//! time so the audio thread can carry the `Send`-able started
//! processor independently. The leak is the lifetime of the plugin
//! instance, which is the lifetime of the audio runtime - a finite,
//! bounded cost in exchange for not having to thread a main-thread
//! coordination channel through every plugin slot.

use std::ffi::CString;
use std::path::{Path, PathBuf};

use clack_extensions::audio_ports::{AudioPortInfoBuffer, PluginAudioPorts};
use clack_extensions::params::{ParamInfoBuffer, PluginParams};
use clack_host::events::event_types::{MidiEvent, ParamValueEvent};
use clack_host::events::io::{EventBuffer, InputEvents, OutputEvents};
use clack_host::events::{Match, Pckn};
use clack_host::host::{HostHandlers, HostInfo, SharedHandler};
use clack_host::plugin::PluginInstance;
use clack_host::prelude::{
    AudioPortBuffer, AudioPortBufferType, AudioPorts, ClapId, InputChannel,
    PluginAudioConfiguration, PluginEntry,
};
use clack_host::process::StartedPluginAudioProcessor;
use clack_host::utils::Cookie;

use crate::plugin_host::{
    PluginEvent, PluginHost, PluginHostError, PluginParam, PluginParamFlags,
};

/// Minimal `SharedHandler`. CLAP plugins call into this for the
/// "request restart / process / callback" callbacks; we silently
/// ignore restart / callback requests and tolerate process requests
/// (the audio thread is already pumping).
struct NeumeHostShared;

impl SharedHandler<'_> for NeumeHostShared {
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
    /// Plugin display name and vendor, captured from the factory
    /// descriptor at `open` time.
    plugin_name: String,
    plugin_vendor: String,
    sample_rate: f32,
    max_block_size: usize,
    /// Number of audio input channels for the plugin's main input
    /// port. `0` if the plugin declares no main input.
    in_channels: usize,
    /// Number of audio output channels for the plugin's main output
    /// port. Always >= 1 once activated against a real plugin.
    out_channels: usize,
    /// Stereo-or-mono input + output port wrappers, sized for the
    /// plugin's declared port topology.
    input_ports: AudioPorts,
    output_ports: AudioPorts,
    /// Per-channel de-interleaved scratch sized to `max_block_size`.
    in_bufs: Vec<Vec<f32>>,
    out_bufs: Vec<Vec<f32>>,
    /// Reusable event buffers.
    input_events: EventBuffer,
    output_events: EventBuffer,
    /// Cached parameter table populated at activate-time and updated
    /// on `set_param` / per-block ParamValue automation.
    params: Vec<PluginParam>,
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
        let mut plugin_name = id.clone();
        let mut plugin_vendor = String::new();
        let mut known = false;
        for d in factory.plugin_descriptors() {
            let matches = d
                .id()
                .is_some_and(|c| c.to_bytes() == id_cstr.as_bytes());
            if matches {
                known = true;
                if let Some(n) = d.name()
                    && let Ok(s) = n.to_str()
                {
                    s.clone_into(&mut plugin_name);
                }
                if let Some(v) = d.vendor()
                    && let Ok(s) = v.to_str()
                {
                    s.clone_into(&mut plugin_vendor);
                }
                break;
            }
        }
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
            plugin_name,
            plugin_vendor,
            sample_rate: 0.0,
            max_block_size: 0,
            in_channels: 0,
            out_channels: 0,
            input_ports: AudioPorts::with_capacity(8, 1),
            output_ports: AudioPorts::with_capacity(8, 1),
            in_bufs: Vec::new(),
            out_bufs: Vec::new(),
            input_events: EventBuffer::new(),
            output_events: EventBuffer::new(),
            params: Vec::new(),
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
            plugin_name: "neume CLAP passthrough".to_owned(),
            plugin_vendor: "neume".to_owned(),
            sample_rate: 0.0,
            max_block_size: 0,
            in_channels: 2,
            out_channels: 2,
            input_ports: AudioPorts::with_capacity(2, 1),
            output_ports: AudioPorts::with_capacity(2, 1),
            in_bufs: Vec::new(),
            out_bufs: Vec::new(),
            input_events: EventBuffer::new(),
            output_events: EventBuffer::new(),
            params: Vec::new(),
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
        let in_chans = self.in_channels.max(1);
        let out_chans = self.out_channels.max(1);
        if self.in_bufs.len() == in_chans {
            for b in &mut self.in_bufs {
                if b.len() < block {
                    b.resize(block, 0.0);
                }
            }
        } else {
            self.in_bufs = (0..in_chans).map(|_| vec![0.0; block]).collect();
        }
        if self.out_bufs.len() == out_chans {
            for b in &mut self.out_bufs {
                if b.len() < block {
                    b.resize(block, 0.0);
                }
            }
        } else {
            self.out_bufs = (0..out_chans).map(|_| vec![0.0; block]).collect();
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
        // Pre-activated hosts (e.g. ones the session builder
        // activated to populate parameter lists for `param ... = ...`
        // mappings) report `Live` here before we have stamped the new
        // (sample_rate, max_block_size) onto `self`. Treat a matching
        // configuration as an idempotent success; a mismatch is a hard
        // error so the caller knows to deactivate first.
        if let State::Live { .. } = self.state {
            if (self.sample_rate - sample_rate).abs() < f32::EPSILON
                && self.max_block_size >= max_block_size
            {
                return Ok(());
            }
            return Err(PluginHostError::ActivationFailed(format!(
                "already activated at {} Hz / max block {}; deactivate before \
                 re-activating at {} Hz / max block {}",
                self.sample_rate, self.max_block_size, sample_rate, max_block_size,
            )));
        }

        self.sample_rate = sample_rate;
        self.max_block_size = max_block_size;

        match self.state {
            State::Passthrough => {
                self.in_channels = 2;
                self.out_channels = 2;
                self.ensure_buffers(max_block_size);
                Ok(())
            }
            State::Live { .. } => unreachable!("handled above"),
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
                // Even in passthrough, apply ParamValue cache updates
                // so set_param-equivalent calls through process keep
                // the snapshot in sync with caller intent.
                update_param_cache(&mut self.params, events);
                Ok(())
            }
            State::Pending => Err(PluginHostError::NotActivated),
            State::Live { processor } => process_live(
                processor,
                &mut self.input_ports,
                &mut self.output_ports,
                &mut self.in_bufs,
                &mut self.out_bufs,
                self.in_channels,
                self.out_channels,
                &mut self.input_events,
                &mut self.output_events,
                input,
                output,
                frames,
                events,
                &mut self.params,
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

    fn params(&self) -> Vec<PluginParam> {
        self.params.clone()
    }

    fn set_param(&mut self, id: u32, value: f32) -> Result<(), PluginHostError> {
        let Some(slot) = self.params.iter_mut().find(|p| p.id == id) else {
            if self.params.is_empty() {
                return Err(PluginHostError::HostFailure(
                    "plugin does not expose params extension".to_owned(),
                ));
            }
            return Err(PluginHostError::HostFailure(format!(
                "unknown CLAP param id {id}"
            )));
        };
        let v = value.clamp(slot.min, slot.max);
        slot.value = v;
        // The actual plugin sees the new value the next time the
        // audio thread calls `process` and the cached `params`
        // contents are flushed into the input event buffer.
        // Synthesize a pending ParamValue event that
        // `flush_pending_param_writes` injects at frame 0 on the
        // next block.
        self.input_events.clear();
        push_param_value(&mut self.input_events, id, f64::from(v), 0);
        Ok(())
    }

    fn get_param(&self, id: u32) -> Option<f32> {
        self.params.iter().find(|p| p.id == id).map(|p| p.value)
    }

    fn lookup_param_id(&self, name: &str) -> Option<u32> {
        self.params
            .iter()
            .find(|p| p.name == name)
            .map(|p| p.id)
    }

    fn plugin_name(&self) -> &str {
        &self.plugin_name
    }

    fn plugin_vendor(&self) -> &str {
        &self.plugin_vendor
    }
}

fn push_param_value(buffer: &mut EventBuffer, id: u32, value: f64, frame: u32) {
    let Some(clap_id) = ClapId::from_raw(id) else {
        return;
    };
    let ev = ParamValueEvent::new(
        frame,
        clap_id,
        Pckn::new(Match::All, Match::All, Match::All, Match::All),
        value,
        Cookie::empty(),
    );
    buffer.push(&ev);
}

fn update_param_cache(params: &mut [PluginParam], events: &[PluginEvent]) {
    for ev in events {
        if let PluginEvent::ParamValue { id, value, .. } = *ev {
            if let Some(slot) = params.iter_mut().find(|p| p.id == id) {
                slot.value = value.clamp(slot.min, slot.max);
            }
        }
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
        |()| NeumeHostShared,
        |_| (),
        entry_ref,
        id_cstr.as_c_str(),
        &info,
    )
    .map_err(|e| {
        PluginHostError::ActivationFailed(format!("PluginInstance::new: {e}"))
    })?;

    // Query the plugin's audio-ports extension to figure out the
    // real channel topology before activation. Mono / stereo / N
    // channels are all valid; fall back to stereo input + stereo
    // output for plugins that don't expose the extension.
    let mut in_channels = 2usize;
    let mut out_channels = 2usize;
    {
        let mut handle = instance.plugin_handle();
        if let Some(audio_ports) = handle.shared().get_extension::<PluginAudioPorts>() {
            let in_count = audio_ports.count(&mut handle, true);
            let out_count = audio_ports.count(&mut handle, false);
            let mut buf = AudioPortInfoBuffer::new();
            if in_count > 0 {
                if let Some(info) = audio_ports.get(&mut handle, 0, true, &mut buf) {
                    in_channels = info.channel_count.max(1) as usize;
                }
            } else {
                in_channels = 0;
            }
            if out_count > 0 {
                if let Some(info) = audio_ports.get(&mut handle, 0, false, &mut buf) {
                    out_channels = info.channel_count.max(1) as usize;
                }
            }
        }
    }
    host.in_channels = in_channels;
    host.out_channels = out_channels;
    host.input_ports = AudioPorts::with_capacity(in_channels.max(1), 1);
    host.output_ports = AudioPorts::with_capacity(out_channels.max(1), 1);
    host.ensure_buffers(max_block_size);

    // Query the params extension. The CLAP params extension's
    // methods take a `PluginMainThreadHandle`, which we have here
    // because the PluginInstance is still on the main thread.
    let mut params_cache: Vec<PluginParam> = Vec::new();
    {
        let mut handle = instance.plugin_handle();
        if let Some(plugin_params) = handle.shared().get_extension::<PluginParams>() {
            let count = plugin_params.count(&mut handle);
            let mut buf = ParamInfoBuffer::new();
            for idx in 0..count {
                let Some(info) = plugin_params.get_info(&mut handle, idx, &mut buf) else {
                    continue;
                };
                let id = info.id.get();
                let value = plugin_params
                    .get_value(&mut handle, info.id)
                    .unwrap_or(info.default_value);
                let name = std::str::from_utf8(info.name)
                    .unwrap_or("")
                    .trim_end_matches('\0')
                    .to_owned();
                let flags = PluginParamFlags {
                    is_automatable: info
                        .flags
                        .contains(clack_extensions::params::ParamInfoFlags::IS_AUTOMATABLE),
                    is_stepped: info
                        .flags
                        .contains(clack_extensions::params::ParamInfoFlags::IS_STEPPED),
                    is_hidden: info
                        .flags
                        .contains(clack_extensions::params::ParamInfoFlags::IS_HIDDEN),
                    is_readonly: info
                        .flags
                        .contains(clack_extensions::params::ParamInfoFlags::IS_READONLY),
                };
                params_cache.push(PluginParam {
                    id,
                    name,
                    min: info.min_value as f32,
                    max: info.max_value as f32,
                    default: info.default_value as f32,
                    value: value as f32,
                    flags,
                });
            }
        }
    }
    host.params = params_cache;

    let audio_config = PluginAudioConfiguration {
        sample_rate: f64::from(sample_rate),
        min_frames_count: 1,
        max_frames_count: max_block_size as u32,
    };
    let stopped = instance
        .activate(|_, ()| (), audio_config)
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
    in_bufs: &mut [Vec<f32>],
    out_bufs: &mut [Vec<f32>],
    in_channels: usize,
    out_channels: usize,
    input_events: &mut EventBuffer,
    output_events: &mut EventBuffer,
    interleaved_in: &[f32],
    interleaved_out: &mut [f32],
    frames: usize,
    events: &[PluginEvent],
    params: &mut [PluginParam],
) -> Result<(), PluginHostError> {
    // De-interleave from the host's stereo interface to the plugin's
    // declared channel layout. If the plugin is mono we sum L+R; if
    // it has more than 2 channels we duplicate the host's stereo
    // pair into the first two slots and zero the rest.
    for (ch, buf) in in_bufs.iter_mut().enumerate() {
        if buf.len() < frames {
            buf.resize(frames, 0.0);
        }
        match (ch, in_channels) {
            (_, 0) => {
                for s in buf.iter_mut().take(frames) {
                    *s = 0.0;
                }
            }
            (0, 1) => {
                for i in 0..frames {
                    buf[i] = 0.5 * (interleaved_in[2 * i] + interleaved_in[2 * i + 1]);
                }
            }
            (0, _) => {
                for i in 0..frames {
                    buf[i] = interleaved_in[2 * i];
                }
            }
            (1, _) => {
                for i in 0..frames {
                    buf[i] = interleaved_in[2 * i + 1];
                }
            }
            _ => {
                for s in buf.iter_mut().take(frames) {
                    *s = 0.0;
                }
            }
        }
    }
    for buf in out_bufs.iter_mut() {
        if buf.len() < frames {
            buf.resize(frames, 0.0);
        }
    }

    // Translate host events to CLAP raw-MIDI / structured events.
    // We feed everything through the input event queue rather than
    // a separate flush path so that automation arrives sample-
    // accurate when the plugin supports it.
    //
    // Pending ParamValue writes from `set_param` are already
    // sitting at the front of `input_events`; preserve them and
    // append the per-block events behind them.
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
            PluginEvent::PitchBend { channel, value, frame } => {
                // Map -8192..=8191 to MIDI 14-bit unsigned 0..=16383.
                let unsigned = (i32::from(value) + 8192).clamp(0, 16383) as u16;
                let lsb = (unsigned & 0x7F) as u8;
                let msb = ((unsigned >> 7) & 0x7F) as u8;
                let status = 0xE0 | (channel & 0x0F);
                input_events
                    .push(&MidiEvent::new(frame, 0, [status, lsb, msb]));
            }
            PluginEvent::ChannelPressure { channel, value, frame } => {
                let status = 0xD0 | (channel & 0x0F);
                input_events
                    .push(&MidiEvent::new(frame, 0, [status, value, 0]));
            }
            PluginEvent::PolyAftertouch { channel, key, value, frame } => {
                let status = 0xA0 | (channel & 0x0F);
                input_events
                    .push(&MidiEvent::new(frame, 0, [status, key, value]));
            }
            PluginEvent::ParamValue { id, value, frame } => {
                push_param_value(input_events, id, f64::from(value), frame);
            }
        }
    }
    update_param_cache(params, events);
    output_events.clear();

    // Build the audio buffer wrappers. We always present at least
    // one input channel: plugins that declare zero input ports
    // ignore it, and the clack_host AudioPorts type is parameterised
    // over a non-empty const array.
    {
        let mut in_slices: Vec<&mut [f32]> =
            in_bufs.iter_mut().map(|b| &mut b[..frames]).collect();
        let in_buffers = input_ports.with_input_buffers([AudioPortBuffer {
            latency: 0,
            channels: AudioPortBufferType::f32_input_only(
                in_slices.iter_mut().map(|b| InputChannel::variable(&mut **b)),
            ),
        }]);
        let mut out_slices: Vec<&mut [f32]> =
            out_bufs.iter_mut().map(|b| &mut b[..frames]).collect();
        let mut output_buffers = output_ports.with_output_buffers([AudioPortBuffer {
            latency: 0,
            channels: AudioPortBufferType::f32_output_only(
                out_slices.iter_mut().map(|b| &mut **b),
            ),
        }]);

        let in_events_ref = InputEvents::from_buffer(input_events);
        let mut out_events_ref = OutputEvents::from_buffer(output_events);

        processor
            .process(
                &in_buffers,
                &mut output_buffers,
                &in_events_ref,
                &mut out_events_ref,
                None,
                None,
            )
            .map_err(|e| PluginHostError::HostFailure(format!("process: {e}")))?;
    }

    // Re-interleave the plugin's output. If the plugin is mono,
    // duplicate to both stereo channels. If it has more channels,
    // take the first two.
    match out_channels {
        0 => {
            for s in interleaved_out.iter_mut() {
                *s = 0.0;
            }
        }
        1 => {
            let mono = &out_bufs[0];
            for i in 0..frames {
                interleaved_out[2 * i] = mono[i];
                interleaved_out[2 * i + 1] = mono[i];
            }
        }
        _ => {
            for i in 0..frames {
                interleaved_out[2 * i] = out_bufs[0][i];
                interleaved_out[2 * i + 1] = out_bufs[1][i];
            }
        }
    }
    // Clear the input events buffer so any pending `set_param`-
    // injected events are not replayed next block.
    input_events.clear();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_host::PluginEvent;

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
        let Err(err) = result else {
            panic!("expected open to fail on missing path")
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

    #[test]
    fn passthrough_params_empty() {
        let host = ClapHost::passthrough();
        assert!(host.params().is_empty());
        assert!(host.get_param(42).is_none());
        assert!(host.lookup_param_id("Cutoff").is_none());
    }

    #[test]
    fn passthrough_set_param_errors_when_no_extension() {
        let mut host = ClapHost::passthrough();
        let err = host
            .set_param(7, 0.5)
            .expect_err("passthrough has no params extension");
        assert!(matches!(err, PluginHostError::HostFailure(_)));
    }

    #[test]
    fn plugin_name_and_vendor_available_on_passthrough() {
        let host = ClapHost::passthrough();
        assert!(!host.plugin_name().is_empty());
        assert!(!host.plugin_vendor().is_empty());
    }

    #[test]
    fn passthrough_param_event_updates_cache() {
        // Inject a param into the cache by hand to exercise update.
        let mut host = ClapHost::passthrough();
        host.params.push(PluginParam {
            id: 1,
            name: "Cutoff".to_owned(),
            min: 0.0,
            max: 1.0,
            default: 0.5,
            value: 0.5,
            flags: PluginParamFlags::default(),
        });
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(
            &input,
            &mut output,
            &[PluginEvent::ParamValue { id: 1, value: 0.25, frame: 0 }],
        )
        .unwrap();
        assert!((host.get_param(1).unwrap() - 0.25).abs() < 1e-6);
        assert_eq!(host.lookup_param_id("Cutoff"), Some(1));
    }

    #[test]
    fn passthrough_set_param_with_cache_clamps_value() {
        let mut host = ClapHost::passthrough();
        host.params.push(PluginParam {
            id: 3,
            name: "Drive".to_owned(),
            min: 0.0,
            max: 1.0,
            default: 0.2,
            value: 0.2,
            flags: PluginParamFlags::default(),
        });
        host.set_param(3, 5.0).unwrap();
        assert!((host.get_param(3).unwrap() - 1.0).abs() < 1e-6);
        host.set_param(3, -1.0).unwrap();
        assert!((host.get_param(3).unwrap() - 0.0).abs() < 1e-6);
    }

    #[test]
    fn passthrough_pitch_bend_and_aftertouch_are_accepted() {
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        let events = [
            PluginEvent::PitchBend { channel: 0, value: 0, frame: 0 },
            PluginEvent::ChannelPressure { channel: 0, value: 64, frame: 0 },
            PluginEvent::PolyAftertouch { channel: 0, key: 60, value: 64, frame: 0 },
        ];
        host.process(&input, &mut output, &events).unwrap();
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
        // Touch param surface; whether the plugin exposes params or
        // not, the call must not panic.
        let _ = host.params();
        host.deactivate();
    }
}
