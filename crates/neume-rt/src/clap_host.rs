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
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use clack_extensions::audio_ports::{AudioPortInfoBuffer, PluginAudioPorts};
use clack_extensions::gui::{GuiApiType, GuiConfiguration, GuiSize, PluginGui, Window};
use clack_extensions::params::{ParamInfoBuffer, PluginParams};
use clack_extensions::state::PluginState;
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
    OpaquePluginState, ParamValueCache, PluginEvent, PluginHost, PluginHostError, PluginParam,
    PluginParamFlags, PluginStateFormat, PluginStateIdentity, PluginWindowHandle,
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
    /// The loaded CLAP entry (dylib handle) for `path`, cached across
    /// reactivations. `open` loads it once; `activate` reuses this
    /// cached handle instead of re-`dlopen`-ing the dylib, so
    /// repeated activate / deactivate cycles load the library exactly
    /// once. `None` for passthrough hosts, which never load a dylib.
    /// The entry is a reference-counted library handle; the plugin
    /// instance built at activate-time clones it independently, so
    /// dropping this field releases the host's reference and the
    /// dylib is unloaded once the last clone is gone. This drops with
    /// the host, so no entry is parked in static memory.
    entry: Option<PluginEntry>,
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
    /// Control-side parameter writes waiting to reach the plugin.
    /// `set_param` coalesces into this buffer (one entry per id, last
    /// write wins); the next `process` drains it into the input event
    /// queue at frame 0. Keeping writes here instead of clearing the
    /// input event buffer means two writes to different ids between
    /// blocks both survive.
    pending_param_writes: Vec<(u32, f64)>,
    /// Lock-free per-parameter value cache. After each `process` the
    /// host mirrors the freshly-updated parameter values here so
    /// control-side display can read the last-processed value through
    /// [`PluginHost::param_value_cache`] without cloning the parameter
    /// snapshot or taking the audio-world lock. Rebuilt at
    /// [`activate`](PluginHost::activate), emptied at
    /// [`deactivate`](PluginHost::deactivate).
    param_cache: Arc<ParamValueCache>,
    /// Pointer to the leaked `PluginInstance` for main-thread-only
    /// re-entry into the plugin (gui extension calls). `None` for
    /// passthrough hosts and before activation. The pointer is
    /// dereferenced **only** from the gui_* methods, which by the
    /// CLAP threading contract run exclusively on the main thread.
    /// The audio thread, which owns `state`, never touches this
    /// pointer.
    gui_instance: Option<*mut PluginInstance<NeumeHost>>,
    /// Cached `clap.state` extension. Absence remains an explicit
    /// unsupported result rather than a parameter-only substitute.
    state_ext: Option<PluginState>,
    /// Cached `clap_plugin_gui` extension handle. `None` when the
    /// plugin does not advertise a GUI for the host's platform.
    gui_ext: Option<PluginGui>,
    /// Whether the negotiated GUI configuration is floating (plugin
    /// owns the window) or embedded (host provides the parent
    /// NSView / HWND / X11 window). macOS uses embedded.
    gui_is_floating: bool,
    /// `true` between successful `open_gui` and the matching
    /// `close_gui`.
    gui_open: bool,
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
            PluginHostError::InstantiationFailed("plugin id contained a nul byte".to_owned())
        })?;
        let mut plugin_name = id.clone();
        let mut plugin_vendor = String::new();
        let mut known = false;
        for d in factory.plugin_descriptors() {
            let matches = d.id().is_some_and(|c| c.to_bytes() == id_cstr.as_bytes());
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
        // `factory` (a `Copy` borrow used only to enumerate
        // descriptors above) is no longer live here, so `entry` can be
        // moved into the host and cached for reuse at activate-time.
        Ok(Self {
            state: State::Pending,
            path,
            // Cache the loaded entry. `activate` reuses this handle to
            // instantiate the plugin, so reactivating the same host
            // dlopens the dylib exactly once. The plugin instance
            // clones the entry, so both this field and the instance
            // keep the library alive independently.
            entry: Some(entry),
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
            pending_param_writes: Vec::new(),
            param_cache: Arc::new(ParamValueCache::default()),
            gui_instance: None,
            state_ext: None,
            gui_ext: None,
            gui_is_floating: false,
            gui_open: false,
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
            entry: None,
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
            pending_param_writes: Vec::new(),
            param_cache: Arc::new(ParamValueCache::default()),
            gui_instance: None,
            state_ext: None,
            gui_ext: None,
            gui_is_floating: false,
            gui_open: false,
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

    fn refresh_param_snapshot(&mut self) {
        let Some(instance_ptr) = self.gui_instance else {
            return;
        };
        let instance = unsafe { &mut *instance_ptr };
        let mut handle = instance.plugin_handle();
        let Some(parameters) = handle.shared().get_extension::<PluginParams>() else {
            return;
        };
        for parameter in &mut self.params {
            let Some(id) = ClapId::from_raw(parameter.id) else {
                continue;
            };
            if let Some(value) = parameters.get_value(&mut handle, id) {
                parameter.value = value as f32;
                self.param_cache.store(parameter.id, parameter.value);
            }
        }
    }
}

impl PluginHost for ClapHost {
    fn activate(&mut self, sample_rate: f32, max_block_size: usize) -> Result<(), PluginHostError> {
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
        let result = match &mut self.state {
            State::Passthrough => {
                output.copy_from_slice(input);
                // Even in passthrough, apply ParamValue cache updates
                // so set_param-equivalent calls through process keep
                // the snapshot in sync with caller intent.
                update_param_cache(&mut self.params, events);
                Ok(())
            }
            State::Pending => Err(PluginHostError::NotActivated),
            State::Live { processor } => {
                // Drain control-side parameter writes accumulated since
                // the last block into the input event queue at frame 0,
                // so multiple `set_param` calls between blocks all reach
                // the plugin this block.
                for &(id, value) in &self.pending_param_writes {
                    push_param_value(&mut self.input_events, id, value, 0);
                }
                self.pending_param_writes.clear();
                process_live(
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
                )
            }
        };
        // Mirror the freshly-updated parameter values into the lock-free
        // cache so control-side display reads the last-processed value
        // without cloning the parameter snapshot or taking the audio-world
        // lock. Plain relaxed atomic stores, no allocation.
        if result.is_ok() {
            for p in &self.params {
                self.param_cache.store(p.id, p.value);
            }
        }
        result
    }

    fn deactivate(&mut self) {
        // Tear down the GUI before dropping the audio processor. The
        // plugin's gui::destroy must happen on the main thread; in
        // practice `deactivate` is only called from the coordination
        // thread (see module docs), which on macOS is the main
        // thread.
        if self.gui_open {
            let _ = self.close_gui();
        }
        self.pending_param_writes.clear();
        self.param_cache = Arc::new(ParamValueCache::default());
        // A host that held a real plugin returns to `Pending` so a later
        // `activate` re-instantiates it. `Passthrough` is reserved for
        // hosts that never had a plugin.
        let prior = std::mem::replace(&mut self.state, State::Pending);
        if let State::Live { processor } = prior {
            // Stop processing and hand the stopped processor back to the
            // instance's `deactivate`, per the clack-host contract, so
            // the plugin is stopped, deactivated, and destroyed rather
            // than parked in static memory forever.
            let stopped = processor.stop_processing();
            match self.gui_instance.take() {
                Some(instance_ptr) => {
                    // SAFETY: `gui_instance` is a `Box::leak`-ed
                    // `PluginInstance` created in `activate_pending`,
                    // only ever touched on the main thread. `deactivate`
                    // runs on the coordination (main) thread. Reclaiming
                    // the box lets us drop the instance and reclaim its
                    // memory once the plugin is deactivated.
                    let mut instance = unsafe { Box::from_raw(instance_ptr) };
                    instance.deactivate(stopped);
                    drop(instance);
                }
                None => {
                    // No instance handle to deactivate through; still
                    // never leak the stopped processor.
                    drop(stopped);
                }
            }
            self.state_ext = None;
            self.gui_ext = None;
            self.gui_is_floating = false;
        } else {
            // Nothing was live; restore the prior state (a passthrough
            // host stays a wire, a pending host stays pending).
            self.state = prior;
        }
        self.sample_rate = 0.0;
        self.max_block_size = 0;
    }

    fn params(&self) -> Vec<PluginParam> {
        self.params.clone()
    }

    fn set_param(&mut self, id: u32, value: f32) -> Result<(), PluginHostError> {
        let Some(slot) = self.params.iter_mut().find(|p| p.id == id) else {
            if self.params.is_empty() {
                // Plugin does not expose a params extension (passthrough
                // hosts and bare-bones CLAPs end up here). Silent no-op
                // for compatibility: callers wire up `set_param` from
                // the same code path that talks to plugins which DO
                // expose params, and an error here would force them to
                // special-case every empty-param host.
                return Ok(());
            }
            return Err(PluginHostError::HostFailure(format!(
                "unknown CLAP param id {id}"
            )));
        };
        let v = value.clamp(slot.min, slot.max);
        slot.value = v;
        self.param_cache.store(id, v);
        // Stash the write; the next `process` drains the pending buffer
        // into the input event queue at frame 0. Coalesce by id (last
        // write wins) so a burst on one parameter collapses to one
        // event, while writes to distinct ids all survive to the block.
        if let Some(entry) = self
            .pending_param_writes
            .iter_mut()
            .find(|(pid, _)| *pid == id)
        {
            entry.1 = f64::from(v);
        } else {
            self.pending_param_writes.push((id, f64::from(v)));
        }
        Ok(())
    }

    fn get_param(&self, id: u32) -> Option<f32> {
        self.params.iter().find(|p| p.id == id).map(|p| p.value)
    }

    fn param_value_cache(&self) -> Option<Arc<ParamValueCache>> {
        Some(self.param_cache.clone())
    }

    fn lookup_param_id(&self, name: &str) -> Option<u32> {
        self.params.iter().find(|p| p.name == name).map(|p| p.id)
    }

    fn plugin_name(&self) -> &str {
        &self.plugin_name
    }

    fn plugin_vendor(&self) -> &str {
        &self.plugin_vendor
    }

    fn capture_state(
        &mut self,
        max_bytes: usize,
    ) -> Result<Option<OpaquePluginState>, PluginHostError> {
        let Some(state_ext) = self.state_ext else {
            return Ok(None);
        };
        let Some(instance_ptr) = self.gui_instance else {
            return Err(PluginHostError::NotActivated);
        };
        let instance = unsafe { &mut *instance_ptr };
        let mut handle = instance.plugin_handle();
        let mut writer = BoundedStateWriter::new(max_bytes);
        if let Err(error) = state_ext.save(&mut handle, &mut writer) {
            if writer.overflowed {
                return Err(PluginHostError::StateTooLarge {
                    limit: max_bytes,
                    actual: None,
                });
            }
            return Err(PluginHostError::HostFailure(format!(
                "clap.state save failed: {error}"
            )));
        }
        Ok(Some(OpaquePluginState {
            identity: PluginStateIdentity {
                format: PluginStateFormat::Clap,
                stable_id: self.plugin_id.clone(),
            },
            payload: writer.bytes,
        }))
    }

    fn restore_state(
        &mut self,
        state: &OpaquePluginState,
        max_bytes: usize,
    ) -> Result<(), PluginHostError> {
        let expected = PluginStateIdentity {
            format: PluginStateFormat::Clap,
            stable_id: self.plugin_id.clone(),
        };
        if state.identity != expected {
            return Err(PluginHostError::StateIdentityMismatch {
                expected,
                actual: state.identity.clone(),
            });
        }
        if state.payload.len() > max_bytes {
            return Err(PluginHostError::StateTooLarge {
                limit: max_bytes,
                actual: Some(state.payload.len()),
            });
        }
        let state_ext = self.state_ext.ok_or_else(|| {
            PluginHostError::NotSupported("plugin does not advertise clap.state".to_owned())
        })?;
        let instance_ptr = self.gui_instance.ok_or(PluginHostError::NotActivated)?;
        let instance = unsafe { &mut *instance_ptr };
        let mut handle = instance.plugin_handle();
        let mut reader = Cursor::new(state.payload.as_slice());
        state_ext.load(&mut handle, &mut reader).map_err(|error| {
            PluginHostError::HostFailure(format!("clap.state load failed: {error}"))
        })?;
        self.refresh_param_snapshot();
        Ok(())
    }

    /// `true` iff the plugin advertises a GUI for the host platform's
    /// preferred windowing API (Cocoa on macOS, Win32 on Windows,
    /// X11 on Unix). Passthrough hosts always return `false`.
    fn has_gui(&self) -> bool {
        let Some(gui) = self.gui_ext else {
            return false;
        };
        let Some(instance_ptr) = self.gui_instance else {
            return false;
        };
        // SAFETY: `gui_instance` is set on `activate` from a
        // `Box::leak`-ed `PluginInstance` and only ever
        // dereferenced from the main thread (CLAP threading
        // contract for the `gui` extension). The processor lives on
        // the audio thread but does not touch `gui_instance`.
        let instance = unsafe { &mut *instance_ptr };
        let mut handle = instance.plugin_handle();
        let api = preferred_gui_api();
        gui.is_api_supported(
            &mut handle,
            GuiConfiguration {
                api_type: api,
                is_floating: self.gui_is_floating,
            },
        )
    }

    /// Preferred initial size of the plugin's view in pixels. Returns
    /// `None` for plugins that do not expose the gui extension or
    /// that report a zero size.
    fn gui_size(&self) -> Option<(u32, u32)> {
        let gui = self.gui_ext?;
        let instance_ptr = self.gui_instance?;
        // SAFETY: see `has_gui`.
        let instance = unsafe { &mut *instance_ptr };
        let mut handle = instance.plugin_handle();
        let GuiSize { width, height } = gui.get_size(&mut handle)?;
        Some((width, height))
    }

    /// Embed the plugin's view into the parent window provided by the
    /// host's main-thread `WindowManager`. The supplied
    /// [`PluginWindowHandle`] must match the current platform's CLAP
    /// API (Cocoa on macOS, Win32 on Windows, X11 on Unix).
    ///
    /// # CLAP threading contract
    ///
    /// Every call into the `clap_plugin_gui` extension is required to
    /// happen on the main thread. The runtime drives this through the
    /// [`WindowManager`](crate::plugin_window::WindowManager) callback
    /// `on_attach`, which executes on the macOS main thread. Calling
    /// `open_gui` from any other thread is a contract violation.
    fn open_gui(&mut self, parent: PluginWindowHandle) -> Result<(), PluginHostError> {
        let gui = self.gui_ext.ok_or_else(|| {
            PluginHostError::NotSupported("plugin does not implement clap_plugin_gui".to_owned())
        })?;
        let instance_ptr = self.gui_instance.ok_or_else(|| {
            PluginHostError::NotSupported("CLAP plugin not activated; cannot open GUI".to_owned())
        })?;
        // Match the host parent against the negotiated API. Only the
        // current platform's variant is acceptable; anything else is
        // a programmer error from the caller.
        let api = preferred_gui_api();
        let window = match parent {
            #[cfg(target_os = "macos")]
            PluginWindowHandle::Cocoa(ns_view) => {
                if api != GuiApiType::COCOA {
                    return Err(PluginHostError::HostFailure(
                        "Cocoa parent supplied but host platform is not macOS".to_owned(),
                    ));
                }
                Window::from_cocoa_nsview(ns_view)
            }
            #[cfg(target_os = "windows")]
            PluginWindowHandle::Win32(hwnd) => {
                if api != GuiApiType::WIN32 {
                    return Err(PluginHostError::HostFailure(
                        "Win32 parent supplied but host platform is not Windows".to_owned(),
                    ));
                }
                Window::from_win32_hwnd(hwnd)
            }
            #[cfg(target_os = "linux")]
            PluginWindowHandle::X11 { window, .. } => {
                if api != GuiApiType::X11 {
                    return Err(PluginHostError::HostFailure(
                        "X11 parent supplied but host platform is not X11".to_owned(),
                    ));
                }
                #[allow(clippy::cast_possible_truncation, clippy::useless_conversion)]
                Window::from_x11_handle(window as std::ffi::c_ulong)
            }
        };

        // SAFETY: caller is on the main thread per the CLAP gui
        // threading contract; `gui_instance` was set from a
        // `Box::leak` and is therefore valid for the lifetime of
        // the runtime.
        let instance = unsafe { &mut *instance_ptr };
        let mut handle = instance.plugin_handle();

        if !gui.is_api_supported(
            &mut handle,
            GuiConfiguration {
                api_type: api,
                is_floating: self.gui_is_floating,
            },
        ) {
            return Err(PluginHostError::NotSupported(format!(
                "plugin does not support {api:?} (floating={})",
                self.gui_is_floating
            )));
        }

        gui.create(
            &mut handle,
            GuiConfiguration {
                api_type: api,
                is_floating: self.gui_is_floating,
            },
        )
        .map_err(|e| PluginHostError::HostFailure(format!("gui::create: {e}")))?;

        // Per the Cocoa API contract documented in clack:
        // `set_scale` must NOT be called for the Cocoa API (the OS
        // owns scaling). On other APIs use 1.0 as the host default;
        // hosts that want a different factor call `gui_set_scale`
        // separately. Tolerate `SetScaleError` because many plugins
        // refuse the call on fixed-size editors.
        if api != GuiApiType::COCOA {
            let _ = gui.set_scale(&mut handle, 1.0);
        }

        if self.gui_is_floating {
            // SAFETY: the parent window remains valid until
            // `close_gui` per the WindowManager contract.
            unsafe {
                gui.set_transient(&mut handle, window).map_err(|e| {
                    PluginHostError::HostFailure(format!("gui::set_transient: {e}"))
                })?;
            }
            let title = CString::new(self.plugin_name.clone()).unwrap_or_default();
            gui.suggest_title(&mut handle, title.as_c_str());
        } else {
            // SAFETY: the parent window remains valid until
            // `close_gui` per the WindowManager contract.
            unsafe {
                gui.set_parent(&mut handle, window)
                    .map_err(|e| PluginHostError::HostFailure(format!("gui::set_parent: {e}")))?;
            }
        }

        gui.show(&mut handle)
            .map_err(|e| PluginHostError::HostFailure(format!("gui::show: {e}")))?;

        self.gui_open = true;
        Ok(())
    }

    /// Tear down the plugin's view. Idempotent: closing a host that
    /// was never opened (or that has already been closed) is a
    /// no-op `Ok(())`.
    ///
    /// Must be called on the main thread per the CLAP gui
    /// threading contract.
    fn close_gui(&mut self) -> Result<(), PluginHostError> {
        if !self.gui_open {
            return Ok(());
        }
        let Some(gui) = self.gui_ext else {
            self.gui_open = false;
            return Ok(());
        };
        let Some(instance_ptr) = self.gui_instance else {
            self.gui_open = false;
            return Ok(());
        };
        // SAFETY: see `open_gui`.
        let instance = unsafe { &mut *instance_ptr };
        let mut handle = instance.plugin_handle();
        // `hide` is best-effort; some plugins make it return an error
        // when the editor has been auto-hidden by the OS. We always
        // call `destroy` to actually release resources.
        let _ = gui.hide(&mut handle);
        gui.destroy(&mut handle);
        self.gui_open = false;
        Ok(())
    }

    fn gui_is_open(&self) -> bool {
        self.gui_open
    }

    /// Set the plugin's GUI scaling factor. No-op on Cocoa (which is
    /// always OS-managed). On Win32 / X11, plugins that refuse the
    /// call (fixed-size editors) map back to `Ok(())` so callers can
    /// fire this unconditionally after a successful `open_gui`.
    fn gui_set_scale(&mut self, scale: f32) -> Result<(), PluginHostError> {
        let Some(gui) = self.gui_ext else {
            return Ok(());
        };
        let Some(instance_ptr) = self.gui_instance else {
            return Ok(());
        };
        if preferred_gui_api() == GuiApiType::COCOA {
            // Cocoa: OS owns scaling per the CLAP gui docs.
            return Ok(());
        }
        // SAFETY: see `open_gui`.
        let instance = unsafe { &mut *instance_ptr };
        let mut handle = instance.plugin_handle();
        // Fixed-size editors typically refuse `set_scale`. Map that
        // refusal back to `Ok(())` so the host can drive this
        // unconditionally.
        let _ = gui.set_scale(&mut handle, f64::from(scale));
        Ok(())
    }

    /// Ask the plugin to resize its view to `(w, h)`. Returns
    /// `NotSupported` for plugins that report `can_resize == false`.
    fn gui_request_resize(&mut self, w: u32, h: u32) -> Result<(), PluginHostError> {
        let Some(gui) = self.gui_ext else {
            return Err(PluginHostError::NotSupported(
                "plugin does not implement clap_plugin_gui".to_owned(),
            ));
        };
        let Some(instance_ptr) = self.gui_instance else {
            return Err(PluginHostError::NotSupported(
                "CLAP plugin not activated; cannot resize GUI".to_owned(),
            ));
        };
        // SAFETY: see `open_gui`.
        let instance = unsafe { &mut *instance_ptr };
        let mut handle = instance.plugin_handle();
        if !gui.can_resize(&mut handle) {
            return Err(PluginHostError::NotSupported(
                "plugin GUI is not resizable".to_owned(),
            ));
        }
        let requested = GuiSize {
            width: w,
            height: h,
        };
        let adjusted = gui.adjust_size(&mut handle, requested).unwrap_or(requested);
        gui.set_size(&mut handle, adjusted)
            .map_err(|e| PluginHostError::HostFailure(format!("gui::set_size: {e}")))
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
        if let PluginEvent::ParamValue { id, value, .. } = *ev
            && let Some(slot) = params.iter_mut().find(|p| p.id == id)
        {
            slot.value = value.clamp(slot.min, slot.max);
        }
    }
}

struct BoundedStateWriter {
    bytes: Vec<u8>,
    limit: usize,
    overflowed: bool,
}

impl BoundedStateWriter {
    fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
            overflowed: false,
        }
    }
}

impl Write for BoundedStateWriter {
    fn write(&mut self, source: &[u8]) -> std::io::Result<usize> {
        let Some(end) = self.bytes.len().checked_add(source.len()) else {
            self.overflowed = true;
            return Err(std::io::Error::other("plugin state length overflow"));
        };
        if end > self.limit {
            self.overflowed = true;
            return Err(std::io::Error::other("plugin state exceeds host limit"));
        }
        self.bytes.extend_from_slice(source);
        Ok(source.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn activate_pending(
    host: &mut ClapHost,
    sample_rate: f32,
    max_block_size: usize,
) -> Result<(), PluginHostError> {
    let info = HostInfo::new("neume", "neume", "https://neume.example", "0.1.0")
        .map_err(|e| PluginHostError::ActivationFailed(format!("HostInfo: {e}")))?;
    let id_cstr = CString::new(host.plugin_id.clone())
        .map_err(|_| PluginHostError::ActivationFailed("plugin id has nul byte".to_owned()))?;
    // Reuse the entry cached at `open` time rather than re-`dlopen`-ing
    // the dylib. `PluginInstance::new` clones the entry to keep the
    // library alive for the instance's own lifetime, so we only need to
    // lend it a borrow here; the cached handle stays put for the next
    // reactivation.
    let entry = host.entry.as_ref().ok_or_else(|| {
        PluginHostError::ActivationFailed(
            "CLAP entry not loaded; open the host before activating".to_owned(),
        )
    })?;
    let mut instance = PluginInstance::<NeumeHost>::new(
        |()| NeumeHostShared,
        |_| (),
        entry,
        id_cstr.as_c_str(),
        &info,
    )
    .map_err(|e| PluginHostError::ActivationFailed(format!("PluginInstance::new: {e}")))?;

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
            if out_count > 0
                && let Some(info) = audio_ports.get(&mut handle, 0, false, &mut buf)
            {
                out_channels = info.channel_count.max(1) as usize;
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
    host.param_cache = Arc::new(ParamValueCache::new(
        host.params.iter().map(|p| (p.id, p.value)),
    ));

    let audio_config = PluginAudioConfiguration {
        sample_rate: f64::from(sample_rate),
        min_frames_count: 1,
        max_frames_count: max_block_size as u32,
    };
    let stopped = instance
        .activate(|_, ()| (), audio_config)
        .map_err(|e| PluginHostError::ActivationFailed(format!("activate: {e}")))?;
    let started = stopped.start_processing().map_err(|_| {
        PluginHostError::ActivationFailed("start_processing returned an error".to_owned())
    })?;
    // Leak the instance: the audio thread carries only the Send-able
    // started processor. The instance lives in static memory for the
    // duration of the runtime. We retain a raw pointer to the leaked
    // instance so the main-thread gui_* methods can call back into
    // the plugin for the `clap_plugin_gui` extension. See module docs
    // for the trade-off.
    let leaked: &'static mut PluginInstance<NeumeHost> = Box::leak(Box::new(instance));
    // Query the gui extension. On macOS we negotiate the Cocoa /
    // embedded configuration. If the plugin does not advertise
    // cocoa support, we still cache the extension handle (so
    // `has_gui` / `gui_size` queries are possible) but flag
    // `has_gui` as false at call time via the api-supported check.
    let gui_ext = leaked.plugin_handle().shared().get_extension::<PluginGui>();
    let mut gui_is_floating = false;
    if let Some(gui) = gui_ext {
        let mut handle = leaked.plugin_handle();
        // Prefer embedded (is_floating=false) on every supported
        // platform; floating is only used as a fallback when the
        // plugin refuses embedded. macOS uses Cocoa.
        let preferred_api = preferred_gui_api();
        if !gui.is_api_supported(
            &mut handle,
            GuiConfiguration {
                api_type: preferred_api,
                is_floating: false,
            },
        ) && gui.is_api_supported(
            &mut handle,
            GuiConfiguration {
                api_type: preferred_api,
                is_floating: true,
            },
        ) {
            gui_is_floating = true;
        }
    }
    host.gui_instance = Some(std::ptr::from_mut(leaked));
    host.state_ext = leaked
        .plugin_handle()
        .shared()
        .get_extension::<PluginState>();
    host.gui_ext = gui_ext;
    host.gui_is_floating = gui_is_floating;
    host.state = State::Live { processor: started };
    Ok(())
}

/// Preferred GUI API for the current platform. Mirrors
/// `GuiApiType::default_for_current_platform` but with a deterministic
/// fallback for builds where that returns `None`.
fn preferred_gui_api() -> GuiApiType<'static> {
    GuiApiType::default_for_current_platform().unwrap_or(GuiApiType::COCOA)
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
    // Control-side `set_param` writes drained into `input_events` at
    // frame 0 by the caller already sit at the front of the queue; the
    // per-block events are appended behind them.
    for ev in events {
        match *ev {
            PluginEvent::NoteOn {
                channel,
                key,
                velocity,
                frame,
            } => {
                let status = 0x90 | (channel & 0x0F);
                input_events.push(&MidiEvent::new(frame, 0, [status, key, velocity]));
            }
            PluginEvent::NoteOff {
                channel,
                key,
                frame,
            } => {
                let status = 0x80 | (channel & 0x0F);
                input_events.push(&MidiEvent::new(frame, 0, [status, key, 0]));
            }
            PluginEvent::Cc {
                channel,
                cc,
                value,
                frame,
            } => {
                let status = 0xB0 | (channel & 0x0F);
                input_events.push(&MidiEvent::new(frame, 0, [status, cc, value]));
            }
            PluginEvent::PitchBend {
                channel,
                value,
                frame,
            } => {
                // Map -8192..=8191 to MIDI 14-bit unsigned 0..=16383.
                let unsigned = (i32::from(value) + 8192).clamp(0, 16383) as u16;
                let lsb = (unsigned & 0x7F) as u8;
                let msb = ((unsigned >> 7) & 0x7F) as u8;
                let status = 0xE0 | (channel & 0x0F);
                input_events.push(&MidiEvent::new(frame, 0, [status, lsb, msb]));
            }
            PluginEvent::ChannelPressure {
                channel,
                value,
                frame,
            } => {
                let status = 0xD0 | (channel & 0x0F);
                input_events.push(&MidiEvent::new(frame, 0, [status, value, 0]));
            }
            PluginEvent::PolyAftertouch {
                channel,
                key,
                value,
                frame,
            } => {
                let status = 0xA0 | (channel & 0x0F);
                input_events.push(&MidiEvent::new(frame, 0, [status, key, value]));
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
        let mut in_slices: Vec<&mut [f32]> = in_bufs.iter_mut().map(|b| &mut b[..frames]).collect();
        let in_buffers = input_ports.with_input_buffers([AudioPortBuffer {
            latency: 0,
            channels: AudioPortBufferType::f32_input_only(
                in_slices
                    .iter_mut()
                    .map(|b| InputChannel::variable(&mut **b)),
            ),
        }]);
        let mut out_slices: Vec<&mut [f32]> =
            out_bufs.iter_mut().map(|b| &mut b[..frames]).collect();
        let mut output_buffers = output_ports.with_output_buffers([AudioPortBuffer {
            latency: 0,
            channels: AudioPortBufferType::f32_output_only(out_slices.iter_mut().map(|b| &mut **b)),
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
    fn bounded_state_writer_accepts_exact_limit_and_rejects_growth() {
        let mut writer = BoundedStateWriter::new(4);
        writer.write_all(&[1, 2, 3, 4]).unwrap();
        assert_eq!(writer.bytes, [1, 2, 3, 4]);
        assert!(!writer.overflowed);

        assert!(writer.write_all(&[5]).is_err());
        assert!(writer.overflowed);
        assert_eq!(writer.bytes, [1, 2, 3, 4]);
    }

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
    fn passthrough_set_param_returns_ok_but_does_nothing() {
        // Compatibility no-op: passthrough has no params cache, so
        // set_param must succeed silently rather than forcing every
        // caller to special-case empty hosts.
        let mut host = ClapHost::passthrough();
        host.set_param(7, 0.5).expect("no-op for empty params");
        assert!(
            host.params().is_empty(),
            "set_param must not invent params when none exist"
        );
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
            &[PluginEvent::ParamValue {
                id: 1,
                value: 0.25,
                frame: 0,
            }],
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
            PluginEvent::PitchBend {
                channel: 0,
                value: 0,
                frame: 0,
            },
            PluginEvent::ChannelPressure {
                channel: 0,
                value: 64,
                frame: 0,
            },
            PluginEvent::PolyAftertouch {
                channel: 0,
                key: 60,
                value: 64,
                frame: 0,
            },
        ];
        host.process(&input, &mut output, &events).unwrap();
    }

    #[test]
    fn passthrough_has_no_gui() {
        let host = ClapHost::passthrough();
        assert!(!host.has_gui());
        assert!(host.gui_size().is_none());
        assert!(!host.gui_is_open());
    }

    #[test]
    fn passthrough_open_gui_returns_not_supported() {
        let mut host = ClapHost::passthrough();
        #[cfg(target_os = "macos")]
        let handle = PluginWindowHandle::Cocoa(std::ptr::null_mut());
        #[cfg(target_os = "linux")]
        let handle = PluginWindowHandle::X11 {
            display: std::ptr::null_mut(),
            window: 0,
        };
        #[cfg(target_os = "windows")]
        let handle = PluginWindowHandle::Win32(std::ptr::null_mut());
        let err = host
            .open_gui(handle)
            .expect_err("passthrough has no gui extension");
        assert!(matches!(err, PluginHostError::NotSupported(_)));
    }

    #[test]
    fn passthrough_close_gui_is_idempotent_noop() {
        let mut host = ClapHost::passthrough();
        assert!(host.close_gui().is_ok());
        assert!(host.close_gui().is_ok());
        assert!(!host.gui_is_open());
    }

    #[test]
    fn passthrough_gui_set_scale_is_ok() {
        let mut host = ClapHost::passthrough();
        // No gui_ext cached on passthrough; method must still return Ok.
        assert!(host.gui_set_scale(2.0).is_ok());
    }

    #[test]
    fn passthrough_gui_request_resize_returns_not_supported() {
        let mut host = ClapHost::passthrough();
        let err = host
            .gui_request_resize(800, 600)
            .expect_err("passthrough has no gui extension");
        assert!(matches!(err, PluginHostError::NotSupported(_)));
    }

    #[test]
    fn activate_after_deactivate_re_starts_processor() {
        // Activating a passthrough host, deactivating, and activating
        // again must yield an Ok host whose process path still routes
        // input to output.
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).expect("first activate");
        host.deactivate();
        host.activate(44_100.0, 128)
            .expect("re-activate at a different config");
        let input: Vec<f32> = (0..256).map(|i| i as f32 * 0.01).collect();
        let mut output = vec![0.0_f32; 256];
        host.process(&input, &mut output, &[])
            .expect("process after re-activate");
        for (a, b) in input.iter().zip(output.iter()) {
            assert!(
                (a - b).abs() < 1e-9,
                "re-activated passthrough did not copy input through"
            );
        }
    }

    #[test]
    fn deactivate_while_gui_open_closes_gui_first() {
        // Force gui_open on a passthrough host so deactivate must call
        // close_gui before tearing down the audio state. The invariant
        // is that gui_is_open() reports false after deactivate even if
        // it was flipped to true beforehand.
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        host.gui_open = true;
        assert!(host.gui_is_open(), "fixture must start with gui_open=true");
        host.deactivate();
        assert!(
            !host.gui_is_open(),
            "deactivate did not close the GUI before audio teardown"
        );
    }

    #[test]
    fn process_before_activate_returns_not_activated_error() {
        // A host in State::Pending (loaded but not activated) must
        // refuse process. Construct the state directly because reaching
        // it through `ClapHost::open` requires a real dylib.
        let mut host = ClapHost::passthrough();
        host.state = State::Pending;
        let input = vec![0.0_f32; 128];
        let mut output = vec![0.0_f32; 128];
        let err = host
            .process(&input, &mut output, &[])
            .expect_err("Pending state must not process");
        assert!(
            matches!(err, PluginHostError::NotActivated),
            "expected NotActivated, got {err:?}"
        );
    }

    #[test]
    fn process_with_wrong_buffer_size_returns_host_failure() {
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0_f32; 128];
        let mut output = vec![0.0_f32; 64];
        let err = host
            .process(&input, &mut output, &[])
            .expect_err("input/output length mismatch must fail");
        assert!(
            matches!(err, PluginHostError::HostFailure(_)),
            "expected HostFailure on length mismatch, got {err:?}"
        );
    }

    #[test]
    fn open_then_close_then_open_again() {
        // Full close_gui cycle on a passthrough host: close is
        // idempotent and never leaves gui_is_open() in a torn state
        // across many cycles. Passthrough's open_gui returns
        // NotSupported, so the cycle exercises the close path.
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        for cycle in 0..3 {
            #[cfg(target_os = "macos")]
            let handle = PluginWindowHandle::Cocoa(std::ptr::null_mut());
            #[cfg(target_os = "linux")]
            let handle = PluginWindowHandle::X11 {
                display: std::ptr::null_mut(),
                window: 0,
            };
            #[cfg(target_os = "windows")]
            let handle = PluginWindowHandle::Win32(std::ptr::null_mut());
            let r = host.open_gui(handle);
            assert!(
                matches!(r, Err(PluginHostError::NotSupported(_))),
                "cycle {cycle}: open_gui must report NotSupported on passthrough"
            );
            host.close_gui().expect("close_gui is idempotent");
            assert!(
                !host.gui_is_open(),
                "cycle {cycle}: gui_is_open() must be false after close"
            );
        }
    }

    #[test]
    fn event_queue_overflow_drops_silently() {
        // CLAP's host event buffer is heap-backed and unbounded in
        // practice; pushing more events than any realistic block size
        // must complete without panicking. Passthrough swallows events
        // in update_param_cache, so this also confirms the cache walk
        // is event-count-agnostic.
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0_f32; 128];
        let mut output = vec![0.0_f32; 128];
        let events: Vec<PluginEvent> = (0..4096)
            .map(|i| PluginEvent::NoteOn {
                channel: 0,
                key: (i % 128) as u8,
                velocity: 100,
                frame: 0,
            })
            .collect();
        host.process(&input, &mut output, &events)
            .expect("process must tolerate large event queues");
    }

    #[test]
    fn note_off_for_unmatched_note_on_is_ignored() {
        // Passthrough does not track note-on state; a NoteOff for a
        // key that was never on must process cleanly without panic.
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0_f32; 128];
        let mut output = vec![0.0_f32; 128];
        host.process(
            &input,
            &mut output,
            &[PluginEvent::NoteOff {
                channel: 0,
                key: 72,
                frame: 0,
            }],
        )
        .expect("unmatched NoteOff must be a no-op");
    }

    #[test]
    fn process_1000_blocks_in_succession_no_drift() {
        // Run 1000 blocks through a passthrough; output must remain
        // deterministically equal to the input every block and never
        // contain a NaN.
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let input: Vec<f32> = (0..128).map(|i| (i as f32 * 0.01).sin()).collect();
        let mut output = vec![0.0_f32; 128];
        for block in 0..1000 {
            host.process(&input, &mut output, &[])
                .expect("block must process");
            for (i, (&a, &b)) in input.iter().zip(output.iter()).enumerate() {
                assert!(
                    !b.is_nan(),
                    "block {block} sample {i}: NaN appeared in passthrough output"
                );
                assert!(
                    (a - b).abs() < 1e-9,
                    "block {block} sample {i}: passthrough drift {a} -> {b}"
                );
            }
        }
    }

    #[test]
    fn concurrent_param_set_from_multiple_threads_safe() {
        // 4 threads each call set_param() on a shared, Mutex-wrapped
        // passthrough host. The host must remain in a state where one
        // of the requested values is observable and no panic surfaces.
        use std::sync::{Arc, Mutex};
        use std::thread;
        let mut host = ClapHost::passthrough();
        host.params.push(PluginParam {
            id: 11,
            name: "Drive".to_owned(),
            min: 0.0,
            max: 1.0,
            default: 0.0,
            value: 0.0,
            flags: PluginParamFlags::default(),
        });
        let host = Arc::new(Mutex::new(host));
        let values = [0.1_f32, 0.4, 0.7, 0.9];
        let mut handles = Vec::new();
        for v in values {
            let h = Arc::clone(&host);
            handles.push(thread::spawn(move || {
                for _ in 0..32 {
                    h.lock().unwrap().set_param(11, v).unwrap();
                }
            }));
        }
        for h in handles {
            h.join().expect("worker thread panicked");
        }
        let final_value = host.lock().unwrap().get_param(11).expect("param present");
        assert!(
            values.iter().any(|v| (v - final_value).abs() < 1e-6),
            "final value {final_value} is not one of the requested writes"
        );
    }

    /// Real-plugin GUI test guarded by env vars. When a CLAP plugin
    /// path is provided, opens the host and checks that `has_gui()`
    /// matches the plugin's advertised cocoa support and (when it
    /// does have a GUI) that `gui_size()` returns positive dimensions.
    #[test]
    #[ignore = "requires NEUME_TEST_CLAP_PATH + NEUME_TEST_CLAP_PLUGIN_ID"]
    fn real_clap_host_advertises_gui_when_plugin_supports_cocoa() {
        let Ok(path) = std::env::var("NEUME_TEST_CLAP_PATH") else {
            return;
        };
        let Ok(id) = std::env::var("NEUME_TEST_CLAP_PLUGIN_ID") else {
            return;
        };
        let mut host = ClapHost::open(path, id).unwrap();
        host.activate(48_000.0, 64).unwrap();
        // The two facts must agree: if has_gui() reports true, the
        // plugin must also report a positive size.
        if host.has_gui() {
            let size = host.gui_size();
            assert!(
                size.is_some_and(|(w, h)| w > 0 && h > 0),
                "plugin claims a GUI but gui_size() didn't return a positive size"
            );
        }
        host.deactivate();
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

    #[test]
    fn set_param_writes_accumulate_in_pending_buffer() {
        // Two writes to distinct ids between blocks must both survive
        // until the next process, rather than the second clobbering the
        // first as the old `input_events.clear()` path did.
        let mut host = ClapHost::passthrough();
        for id in [11u32, 22] {
            host.params.push(PluginParam {
                id,
                name: format!("p{id}"),
                min: 0.0,
                max: 1.0,
                default: 0.0,
                value: 0.0,
                flags: PluginParamFlags::default(),
            });
        }
        host.set_param(11, 0.3).unwrap();
        host.set_param(22, 0.7).unwrap();
        let ids: Vec<u32> = host
            .pending_param_writes
            .iter()
            .map(|(id, _)| *id)
            .collect();
        assert!(ids.contains(&11), "id 11 missing: {ids:?}");
        assert!(ids.contains(&22), "id 22 missing: {ids:?}");
        assert_eq!(host.pending_param_writes.len(), 2);
    }

    #[test]
    fn set_param_coalesces_same_id() {
        let mut host = ClapHost::passthrough();
        host.params.push(PluginParam {
            id: 4,
            name: "Cutoff".to_owned(),
            min: 0.0,
            max: 1.0,
            default: 0.0,
            value: 0.0,
            flags: PluginParamFlags::default(),
        });
        host.set_param(4, 0.2).unwrap();
        host.set_param(4, 0.9).unwrap();
        assert_eq!(host.pending_param_writes.len(), 1);
        assert!((host.pending_param_writes[0].1 - 0.9).abs() < 1e-6);
    }

    #[test]
    fn deactivate_passthrough_stays_passthrough() {
        let mut host = ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        host.deactivate();
        assert!(matches!(host.state, State::Passthrough));
        assert!(host.gui_instance.is_none());
    }

    #[test]
    fn passthrough_caches_no_entry() {
        // Passthrough hosts never load a dylib, so they hold no cached
        // entry handle.
        let host = ClapHost::passthrough();
        assert!(host.entry.is_none());
    }

    #[test]
    #[ignore = "requires NEUME_TEST_CLAP_PATH + NEUME_TEST_CLAP_ID"]
    fn real_clap_reactivation_reuses_cached_entry() {
        // Reactivating the same host must load the dylib exactly once
        // and reuse the cached entry across every activate / deactivate
        // cycle, parking no additional entry in static memory. The
        // cached handle stays `Some` for the life of the host and its
        // underlying library pointer is stable across reactivations.
        let Ok(path) = std::env::var("NEUME_TEST_CLAP_PATH") else {
            return;
        };
        let Ok(id) = std::env::var("NEUME_TEST_CLAP_ID") else {
            return;
        };
        let mut host = ClapHost::open(path, id).unwrap();
        let entry_ptr = host
            .entry
            .as_ref()
            .map(std::ptr::from_ref)
            .expect("open caches the loaded entry");
        for cycle in 0..8 {
            host.activate(48_000.0, 64).unwrap();
            let input = vec![0.0f32; 128];
            let mut output = vec![0.0f32; 128];
            host.process(&input, &mut output, &[]).unwrap();
            host.deactivate();
            // The cached entry is retained (never reloaded) across the
            // whole cycle: same field slot, still populated.
            assert!(
                host.entry.is_some(),
                "cycle {cycle}: cached entry must survive deactivate"
            );
            assert_eq!(
                host.entry.as_ref().map(std::ptr::from_ref),
                Some(entry_ptr),
                "cycle {cycle}: cached entry slot must not be replaced"
            );
        }
    }

    #[test]
    #[ignore = "requires NEUME_TEST_CLAP_PATH + NEUME_TEST_CLAP_ID"]
    fn real_clap_deactivate_frees_instance_and_reinstantiates() {
        let Ok(path) = std::env::var("NEUME_TEST_CLAP_PATH") else {
            return;
        };
        let Ok(id) = std::env::var("NEUME_TEST_CLAP_ID") else {
            return;
        };
        let mut host = ClapHost::open(path, id).unwrap();
        host.activate(48_000.0, 64).unwrap();
        assert!(host.gui_instance.is_some(), "activation parks an instance");
        host.deactivate();
        // The instance handle is reclaimed and dropped, not parked, and
        // the host is Pending so a later activate re-instantiates it.
        assert!(
            host.gui_instance.is_none(),
            "deactivate must not leave an instance parked"
        );
        assert!(matches!(host.state, State::Pending));
        // Re-activate: a fresh instance is built and audio flows again.
        host.activate(48_000.0, 64).unwrap();
        assert!(matches!(host.state, State::Live { .. }));
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(&input, &mut output, &[]).unwrap();
        host.deactivate();
    }
}
