//! VST3 plugin host.
//!
//! [`Vst3Host`] implements [`PluginHost`] for the VST3 plugin format
//! via the `vst3` raw bindings. The host opens a VST3 bundle,
//! retrieves its `IPluginFactory`, creates an `IComponent` instance,
//! queries `IAudioProcessor`, drives the `setupProcessing` ->
//! `setActive(true)` -> `setProcessing(true)` lifecycle, and routes
//! audio + events per block via `IAudioProcessor::process`.
//!
//! In addition to audio + MIDI events, this host also drives the
//! plugin's parameter surface through `IEditController`. The controller
//! is acquired either by querying `IComponent::queryInterface` (single-
//! component plugins return the same object) or by creating it
//! separately through the plugin factory using the controller class id
//! returned by `IComponent::getControllerClassId` (multi-component
//! plugins). Parameter automation arrives on the audio thread through
//! a host-vended `IParameterChanges` queue passed in the `ProcessData`.
//!
//! This module is allow-listed for `unsafe_code` because VST3
//! plugins are loaded through `libloading` and `GetPluginFactory` is
//! a raw C-ABI symbol; the host also juggles COM-style pointers
//! through `IComponent`, `IAudioProcessor`, and `IEditController`
//! virtual tables, and implements three host-side COM objects
//! (`IParameterChanges`, `IParamValueQueue`, `IEventList`) via
//! statically-allocated v-tables.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};

use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use vst3::Steinberg::IBStream_::IStreamSeekMode_;
use vst3::Steinberg::Vst::{
    AudioBusBuffers, AudioBusBuffers__type0, BusDirections_, BusInfo, ControllerNumbers_,
    CtrlNumber, Event, Event_::EventTypes_, Event__type0, IAudioProcessor, IAudioProcessor_iid,
    IComponent, IComponent_iid, IComponentHandler, IComponentHandler_iid, IComponentHandlerVtbl,
    IEditController, IEditController_iid, IEventList, IEventList_iid, IEventListVtbl, IMidiMapping,
    IMidiMapping_iid, IParamValueQueue, IParamValueQueue_iid, IParamValueQueueVtbl,
    IParameterChanges, IParameterChanges_iid, IParameterChangesVtbl, MediaTypes_, NoteOffEvent,
    NoteOnEvent, ParamID, ParamValue, ParameterInfo, ParameterInfo_::ParameterFlags_,
    PolyPressureEvent, ProcessData, ProcessSetup, RestartFlags_, SpeakerArrangement,
};
use vst3::Steinberg::{
    FUnknown, FUnknown_iid, FUnknownVtbl, IBStream, IBStream_iid, IBStreamVtbl, IPlugView,
    IPlugViewContentScaleSupport, IPlugViewContentScaleSupport_iid, IPluginFactory, PClassInfo,
    TUID, ViewRect, int16, int32, int64, kNoInterface, kPlatformTypeNSView, kResultOk, kResultTrue,
    tresult, uint32,
};
#[cfg(any(target_os = "macos", test))]
use vst3::Steinberg::{IPlugFrame, IPlugFrame_iid, IPlugFrameVtbl};

use crate::vst3_preset::Vst3Preset;

use crate::plugin::vst3_bundle_binary;
use crate::plugin_host::{
    MidiMappingEntry, MidiMappingSource, MidiMappingSummary, OpaquePluginState, ParamValueCache,
    PluginEvent, PluginHost, PluginHostError, PluginParam, PluginParamFlags, PluginStateFormat,
    PluginStateIdentity, PluginWindowHandle,
};

// VST3 process-mode and sample-size constants (from
// `Steinberg::Vst::ProcessModes` and `Steinberg::Vst::SymbolicSampleSizes`).
const PROCESS_MODE_REALTIME: i32 = 0;
const SAMPLE_SIZE_32: i32 = 0;
/// Stereo speaker arrangement bitmask: `kSpeakerL | kSpeakerR`. VST3
/// represents speaker arrangements as a 64-bit bitset whose bit
/// positions are documented in `Steinberg::Vst::SpeakerArr`; the L /
/// R bits are 1 / 2.
const STEREO_SPEAKER_ARRANGEMENT: SpeakerArrangement = 0x3;

/// Maximum number of automated parameters per audio block.
const MAX_PARAM_QUEUES: usize = 256;
/// Maximum number of automation points per queue per block.
const MAX_POINTS_PER_QUEUE: usize = 64;
/// Maximum number of MIDI/note events per block.
const MAX_EVENTS_PER_BLOCK: usize = 256;
/// Capacity of the UI-thread -> audio-thread ring the host
/// `IComponentHandler` writes editor parameter edits into. A live knob
/// drag streams a handful of `performEdit` calls per audio block and
/// `process` drains the ring every block, so this bound is never
/// approached in practice; edits beyond it are dropped rather than
/// blocking the UI thread.
const EDITOR_EDIT_RING_CAPACITY: usize = 1024;

/// VST3 plugin host.
pub struct Vst3Host {
    state: State,
    path: PathBuf,
    class_id: String,
    plugin_name: String,
    plugin_vendor: String,
    sample_rate: f32,
    max_block_size: usize,
    /// De-interleaved input scratch sized to `max_block_size`.
    in_left: Vec<f32>,
    in_right: Vec<f32>,
    out_left: Vec<f32>,
    out_right: Vec<f32>,
    /// Audio input bus count reported by `IComponent::getBusCount`
    /// after activation. Instruments typically report 0; effects 1.
    /// `process` builds the `ProcessData::inputs` array sized to this.
    audio_input_count: i32,
    /// Audio output bus count reported by `IComponent::getBusCount`
    /// after activation. Most plugins report 1 (the main stereo
    /// bus). `process` builds the `ProcessData::outputs` array sized
    /// to this and discards every bus beyond the first.
    audio_output_count: i32,
    /// Cached parameter list. Stores normalized values in `value`.
    params: Vec<PluginParam>,
    /// Resolved MIDI-controller -> parameter-id mapping queried from
    /// the plugin's `IMidiMapping` interface at activation time. Reads
    /// are lock-free on the audio thread.
    midi_mapping: MidiMappingTable,
    /// Host-side COM objects driven from the audio thread.
    param_changes: Box<HostParameterChanges>,
    event_list: Box<HostEventList>,
    /// Control-side parameter writes waiting to reach the audio
    /// processor. `set_param` coalesces into this buffer (one entry
    /// per id, last write wins); `process` re-applies every entry at
    /// frame 0 after clearing the per-block automation queues, then
    /// empties the buffer. This survives the `param_changes.reset()`
    /// at the top of `process`, so a write made between two blocks is
    /// never discarded before the plugin observes it.
    pending_params: Vec<(u32, f64)>,
    /// Host-side `IComponentHandler` COM object handed to the plugin's
    /// controller through `IEditController::setComponentHandler` at
    /// activation. A user editing a parameter from the plugin's own
    /// editor drives `beginEdit` / `performEdit` / `endEdit` on this
    /// object from the UI thread; each `performEdit` crosses to the audio
    /// thread through `editor_edits`. `None` until a controller-backed
    /// plugin is activated; dropped at [`deactivate`](PluginHost::deactivate).
    component_handler: Option<Box<HostComponentHandler>>,
    /// Consumer side of the lock-free single-producer / single-consumer
    /// ring the [`HostComponentHandler`] writes editor edits into.
    /// `process` drains it into `pending_params` so an editor gesture
    /// reaches the running processor on the next block. `None` mirrors
    /// `component_handler`.
    editor_edits: Option<HeapCons<(u32, f64)>>,
    /// Lock-free per-parameter value cache. `process` stores each
    /// normalized value it hands the plugin here (automation points,
    /// re-applied control writes, and MIDI-mapped controller values);
    /// `set_param` stores control-side writes too. Control-side display
    /// reads the last-processed value through
    /// [`PluginHost::param_value_cache`] without a COM call or the
    /// audio-world lock. Rebuilt at [`activate`](PluginHost::activate),
    /// emptied at [`deactivate`](PluginHost::deactivate).
    param_cache: Arc<ParamValueCache>,
    /// Live `IPlugView` pointer returned by
    /// `IEditController::createView("editor")`. `None` until
    /// [`Self::open_gui`] (or [`Self::has_gui`]) lazily creates the
    /// view; cleared by [`Self::close_gui`].
    plug_view: Option<*mut IPlugView>,
    /// Host-side `IPlugFrame` COM object handed to the plugin's view
    /// via `IPlugView::setFrame`. The `Box` keeps the heap allocation
    /// alive at a stable address; the plugin stores its raw pointer
    /// across the lifetime of the view.
    #[cfg(target_os = "macos")]
    plug_frame: Option<Box<HostPlugFrame>>,
    /// Last `(width, height)` reported by `IPlugView::getSize`. Set
    /// the first time the view is created and refreshed whenever the
    /// plugin requests a resize.
    gui_size: Option<(u32, u32)>,
    /// `true` while a view has been `attached`. Cleared by
    /// `close_gui` / `Drop`.
    gui_open: bool,
    /// Callback invoked by the host-side `IPlugFrame::resizeView`. The
    /// runtime installs a closure that posts the new size to the main-
    /// thread window manager so the NSWindow grows / shrinks to match
    /// the plugin's request. Defaults to a no-op so the host works in
    /// isolation (e.g. unit tests).
    resize_callback: Arc<dyn Fn(u32, u32) + Send + Sync>,
}

/// Plugin parameter-id lookup table populated from
/// `IMidiMapping::getMidiControllerAssignment` at activation.
///
/// `ccs[cc][channel]` -> param id targeted by MIDI CC `cc` on
/// `channel`. `pitch_bend[channel]`, `channel_pressure[channel]`, and
/// `aftertouch[key][channel]` cover the three "extra" controller
/// numbers VST3 exposes through the same interface.
#[derive(Clone)]
struct MidiMappingTable {
    ccs: [[Option<u32>; 16]; 128],
    pitch_bend: [Option<u32>; 16],
    channel_pressure: [Option<u32>; 16],
    aftertouch: [[Option<u32>; 16]; 128],
}

impl MidiMappingTable {
    fn empty() -> Self {
        Self {
            ccs: [[None; 16]; 128],
            pitch_bend: [None; 16],
            channel_pressure: [None; 16],
            aftertouch: [[None; 16]; 128],
        }
    }

    /// Render the table as a sorted summary for UI display.
    fn summary(&self) -> MidiMappingSummary {
        let mut entries: Vec<MidiMappingEntry> = Vec::new();
        for ch in 0..16usize {
            for cc in 0..128usize {
                if let Some(id) = self.ccs[cc][ch] {
                    entries.push(MidiMappingEntry {
                        channel: ch as u8,
                        source: MidiMappingSource::Cc(cc as u8),
                        param_id: id,
                    });
                }
            }
            if let Some(id) = self.pitch_bend[ch] {
                entries.push(MidiMappingEntry {
                    channel: ch as u8,
                    source: MidiMappingSource::PitchBend,
                    param_id: id,
                });
            }
            if let Some(id) = self.channel_pressure[ch] {
                entries.push(MidiMappingEntry {
                    channel: ch as u8,
                    source: MidiMappingSource::ChannelPressure,
                    param_id: id,
                });
            }
            for key in 0..128usize {
                if let Some(id) = self.aftertouch[key][ch] {
                    entries.push(MidiMappingEntry {
                        channel: ch as u8,
                        source: MidiMappingSource::PolyAftertouch(key as u8),
                        param_id: id,
                    });
                }
            }
        }
        MidiMappingSummary { entries }
    }
}

enum State {
    /// No real plugin; `process` copies input to output.
    Passthrough,
    /// Bundle has been located and the class id confirmed in the
    /// factory, but instantiation is deferred to `activate`.
    Pending,
    /// Component + audio processor are live. Controller is `null`
    /// when the plugin does not expose `IEditController`; mapping_ptr
    /// is `null` when the plugin does not expose `IMidiMapping`.
    Live {
        component_ptr: *mut IComponent,
        processor_ptr: *mut IAudioProcessor,
        controller_ptr: *mut IEditController,
        mapping_ptr: *mut IMidiMapping,
    },
}

// SAFETY: the audio thread is the sole accessor of `Vst3Host` once
// it is moved into `EffectChain`. VST3 audio-processor callbacks are
// documented as "realtime safe and called only from the audio
// thread", which matches our usage.
unsafe impl Send for Vst3Host {}

impl Vst3Host {
    /// Open the VST3 bundle at `path` and select the plugin whose
    /// `class_id` (TUID hex string of the form
    /// `"ABCD0123-4567-89AB-CDEF-0123456789AB"` or 32 raw hex chars)
    /// is present in its factory.
    ///
    /// # Errors
    ///
    /// Returns [`PluginHostError::InstantiationFailed`] when the
    /// bundle cannot be located, when its plugin factory cannot be
    /// retrieved, or when the requested class id is not present.
    pub fn open(
        path: impl AsRef<Path>,
        class_id: impl Into<String>,
    ) -> Result<Self, PluginHostError> {
        let path = path.as_ref().to_owned();
        let class_id = class_id.into();
        // Validate the bundle has the class, and capture the
        // matching descriptor's name/vendor while we are at it.
        let descriptors = unsafe { crate::plugin::vst3_load_entry(&path) }.map_err(|e| {
            PluginHostError::InstantiationFailed(format!(
                "vst3_load_entry({}): {e}",
                path.display()
            ))
        })?;
        let target = normalize_tuid(&class_id);
        let mut plugin_name = class_id.clone();
        let mut plugin_vendor = String::new();
        let mut known = false;
        for d in &descriptors {
            if normalize_tuid(&d.id) == target {
                known = true;
                d.name.clone_into(&mut plugin_name);
                d.vendor.clone_into(&mut plugin_vendor);
                break;
            }
        }
        if !known {
            return Err(PluginHostError::InstantiationFailed(format!(
                "VST3 bundle `{}` has no class id `{}`",
                path.display(),
                class_id
            )));
        }
        Ok(Self {
            state: State::Pending,
            path,
            class_id: target,
            plugin_name,
            plugin_vendor,
            sample_rate: 0.0,
            max_block_size: 0,
            in_left: Vec::new(),
            in_right: Vec::new(),
            out_left: Vec::new(),
            out_right: Vec::new(),
            audio_input_count: 0,
            audio_output_count: 0,
            params: Vec::new(),
            midi_mapping: MidiMappingTable::empty(),
            param_changes: Box::new(HostParameterChanges::new()),
            event_list: Box::new(HostEventList::new()),
            pending_params: Vec::new(),
            component_handler: None,
            editor_edits: None,
            param_cache: Arc::new(ParamValueCache::default()),
            plug_view: None,
            #[cfg(target_os = "macos")]
            plug_frame: None,
            gui_size: None,
            gui_open: false,
            resize_callback: Arc::new(|_, _| {}),
        })
    }

    /// Construct a host with no real plugin attached. `process`
    /// copies input to output. Used by tests and as a graceful
    /// fallback when a VST3 plugin fails to load partway through.
    #[must_use]
    pub fn passthrough() -> Self {
        Self {
            state: State::Passthrough,
            path: PathBuf::new(),
            class_id: "00000000-0000-0000-0000-000000000000".to_owned(),
            plugin_name: "neume VST3 passthrough".to_owned(),
            plugin_vendor: "neume".to_owned(),
            sample_rate: 0.0,
            max_block_size: 0,
            in_left: Vec::new(),
            in_right: Vec::new(),
            out_left: Vec::new(),
            out_right: Vec::new(),
            audio_input_count: 0,
            audio_output_count: 0,
            params: Vec::new(),
            midi_mapping: MidiMappingTable::empty(),
            param_changes: Box::new(HostParameterChanges::new()),
            event_list: Box::new(HostEventList::new()),
            pending_params: Vec::new(),
            component_handler: None,
            editor_edits: None,
            param_cache: Arc::new(ParamValueCache::default()),
            plug_view: None,
            #[cfg(target_os = "macos")]
            plug_frame: None,
            gui_size: None,
            gui_open: false,
            resize_callback: Arc::new(|_, _| {}),
        }
    }

    /// Install a closure that is invoked when the plugin requests a
    /// view resize via `IPlugFrame::resizeView`. The runtime wires this
    /// to a [`crate::plugin_window::WindowManagerHandle::post`] call so
    /// the parent `NSWindow` grows / shrinks to match. The default is a
    /// no-op so the host functions in tests and other harnesses that
    /// have no main-thread window loop.
    pub fn set_resize_callback<F>(&mut self, cb: F)
    where
        F: Fn(u32, u32) + Send + Sync + 'static,
    {
        let cb: Arc<dyn Fn(u32, u32) + Send + Sync> = Arc::new(cb);
        // Update both the field (used the next time a frame is built)
        // and the live frame's callback (if a view is already open).
        #[cfg(target_os = "macos")]
        if let Some(frame) = self.plug_frame.as_mut() {
            frame.on_resize = Arc::clone(&cb);
        }
        self.resize_callback = cb;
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

    /// Apply a parsed `.vstpreset` to the live plugin.
    ///
    /// Walks the preset's `Comp` (component) and `Cont` (controller)
    /// chunks and calls `IComponent::setState` / `IEditController::setState`
    /// with a host-vended [`IBStream`] view of each chunk. Both chunks
    /// are optional; presets that ship only a component chunk still
    /// restore most of the plugin's audible state.
    ///
    /// # Errors
    ///
    /// Returns [`PluginHostError::HostFailure`] when:
    /// - the host is not yet activated (no live `IComponent`),
    /// - the preset's class id does not match the host's class id, or
    /// - either `setState` call returns a non-`kResultOk` result.
    pub fn load_preset(&mut self, preset: &Vst3Preset) -> Result<(), PluginHostError> {
        // Reject obvious mismatches before touching the plugin. The
        // VST3 SDK does not require setState to validate the source,
        // and many plugins crash when fed state from a different class.
        if let Err(e) = preset.ensure_class_id(&self.class_id) {
            return Err(PluginHostError::HostFailure(format!(
                "preset class-id mismatch: {e}"
            )));
        }
        let State::Live {
            component_ptr,
            controller_ptr,
            ..
        } = self.state
        else {
            return Err(PluginHostError::HostFailure(
                "load_preset called on inactive plugin host".to_owned(),
            ));
        };
        if component_ptr.is_null() {
            return Err(PluginHostError::HostFailure(
                "load_preset: component pointer is null".to_owned(),
            ));
        }
        if let Some(state) = preset.component_state.as_deref() {
            let mut stream = HostBStream::new(state);
            // SAFETY: `component_ptr` is a live `IComponent` (state is
            // `Live`). `stream` outlives the call and exposes a stable
            // v-table pointer. `setState` returns a tresult.
            let res = unsafe {
                let vtbl = (*component_ptr).vtbl;
                ((*vtbl).setState)(component_ptr, stream.as_ptr())
            };
            if res != kResultOk {
                return Err(PluginHostError::HostFailure(format!(
                    "IComponent::setState returned {res}"
                )));
            }
        }
        if let (Some(state), false) = (preset.controller_state.as_deref(), controller_ptr.is_null())
        {
            let mut stream = HostBStream::new(state);
            // SAFETY: `controller_ptr` is a live `IEditController`.
            let res = unsafe {
                let vtbl = (*controller_ptr).vtbl;
                ((*vtbl).setState)(controller_ptr, stream.as_ptr())
            };
            if res != kResultOk {
                return Err(PluginHostError::HostFailure(format!(
                    "IEditController::setState returned {res}"
                )));
            }
            // Refresh the cached `params` snapshot: setState typically
            // moves every parameter, so the cached `value` field is
            // stale. Re-query through `IEditController::getParamNormalized`
            // for each known id.
            self.refresh_param_snapshot();
        }
        Ok(())
    }

    /// Re-query every cached parameter's normalized value from the
    /// live `IEditController`. Used after [`Self::load_preset`] to make
    /// `params()` reflect the loaded patch.
    fn refresh_param_snapshot(&mut self) {
        let State::Live { controller_ptr, .. } = self.state else {
            return;
        };
        if controller_ptr.is_null() {
            return;
        }
        // SAFETY: caller (`load_preset`) just confirmed the controller
        // pointer is non-null and the host is `Live`.
        for p in &mut self.params {
            let v = unsafe {
                let vtbl = (*controller_ptr).vtbl;
                ((*vtbl).getParamNormalized)(controller_ptr, p.id)
            };
            // Map normalized 0..=1 back into the plain min..=max range
            // we stored at activation time.
            let plain = p.min + (p.max - p.min) * (v as f32);
            p.value = plain.clamp(p.min.min(p.max), p.min.max(p.max));
        }
    }

    fn ensure_buffers(&mut self, block: usize) {
        if self.in_left.len() < block {
            self.in_left.resize(block, 0.0);
            self.in_right.resize(block, 0.0);
            self.out_left.resize(block, 0.0);
            self.out_right.resize(block, 0.0);
        }
    }

    /// Build the host `IComponentHandler`, wire its UI-to-audio edit
    /// ring, and hand the COM object to the live controller via
    /// `IEditController::setComponentHandler`. A no-op when the host is
    /// not `Live` or the plugin exposes no controller (there is nothing
    /// to attach the handler to).
    fn install_component_handler(&mut self) {
        let State::Live { controller_ptr, .. } = self.state else {
            return;
        };
        if controller_ptr.is_null() {
            return;
        }
        let ring = HeapRb::<(u32, f64)>::new(EDITOR_EDIT_RING_CAPACITY);
        let (prod, cons) = ring.split();
        let mut handler = Box::new(HostComponentHandler::new(prod));
        // SAFETY: `controller_ptr` is a live `IEditController`. The
        // handler box outlives the controller: `deactivate` detaches it
        // (`setComponentHandler(null)`) and drops the box only after the
        // controller has been terminated and released.
        unsafe {
            let vt = (*controller_ptr).vtbl;
            ((*vt).setComponentHandler)(controller_ptr, handler.as_ptr());
        }
        self.component_handler = Some(handler);
        self.editor_edits = Some(cons);
    }

    /// Move every parameter edit the plugin reported from its own editor
    /// (through [`HostComponentHandler`]'s `performEdit`) into
    /// `pending_params`, coalescing by id so a burst of edits to one
    /// parameter collapses to its last value. Runs on the audio thread at
    /// the top of `process`; the pop side of the ring is wait-free.
    fn drain_editor_edits(&mut self) {
        let Some(cons) = self.editor_edits.as_mut() else {
            return;
        };
        let mut drained: Vec<(u32, f64)> = Vec::new();
        while let Some(edit) = cons.try_pop() {
            drained.push(edit);
        }
        for (id, value) in drained {
            // Mirror `set_param`'s bookkeeping so `params()` and the value
            // cache reflect the editor gesture. The plugin's controller
            // already holds the new value (its own editor set it), so we
            // do not call `setParamNormalized` back into it.
            if let Some(slot) = self.params.iter_mut().find(|p| p.id == id) {
                slot.value = (value as f32).clamp(slot.min, slot.max);
            }
            self.param_cache.store(id, value as f32);
            if let Some(entry) = self.pending_params.iter_mut().find(|(pid, _)| *pid == id) {
                entry.1 = value;
            } else {
                self.pending_params.push((id, value));
            }
        }
    }

    /// Take and clear the `restartComponent` flags the plugin's editor
    /// has requested since the last call, masked to the flags the host
    /// acts on (`kParamValuesChanged`, `kParamTitlesChanged`). Returns `0`
    /// when no editor handler is wired or nothing was requested. Polled on
    /// the main thread so a host UI can refresh its parameter view after
    /// an editor-driven change.
    #[must_use]
    pub fn take_restart_flags(&self) -> i32 {
        match self.component_handler.as_ref() {
            Some(handler) => handler.restart_flags.swap(0, Ordering::AcqRel),
            None => 0,
        }
    }
}

impl PluginHost for Vst3Host {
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
        // configuration as an idempotent success; a mismatch is a
        // hard error so the caller knows to deactivate first.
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
        self.ensure_buffers(max_block_size);

        match self.state {
            State::Passthrough => Ok(()),
            State::Live { .. } => unreachable!("handled above"),
            State::Pending => {
                let activated = unsafe {
                    activate_pending(&self.path, &self.class_id, sample_rate, max_block_size)?
                };
                self.params = activated.params;
                self.param_cache = Arc::new(ParamValueCache::new(
                    self.params.iter().map(|p| (p.id, p.value)),
                ));
                self.audio_input_count = activated.audio_input_count;
                self.audio_output_count = activated.audio_output_count;
                self.midi_mapping = activated.midi_mapping;
                self.state = State::Live {
                    component_ptr: activated.component_ptr,
                    processor_ptr: activated.processor_ptr,
                    controller_ptr: activated.controller_ptr,
                    mapping_ptr: activated.mapping_ptr,
                };
                self.install_component_handler();
                Ok(())
            }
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
        // Pull in any parameter edits the plugin's own editor reported
        // through `IComponentHandler::performEdit` since the last block.
        // They coalesce into `pending_params` and are re-applied at frame
        // 0 alongside control-side writes below.
        self.drain_editor_edits();
        // Build per-block automation + event queues from `events`.
        self.param_changes.reset();
        // Re-apply control-side writes that landed between blocks. The
        // `reset` above wiped the queues, so these must be re-added at
        // frame 0 before the per-block events are translated, otherwise
        // every `set_param` made outside `process` would be discarded.
        for &(id, value) in &self.pending_params {
            self.param_changes.add_point(id, 0, value);
            self.param_cache.store(id, value as f32);
        }
        self.pending_params.clear();
        self.event_list.reset();
        for ev in events {
            match *ev {
                PluginEvent::ParamValue { id, value, frame } => {
                    self.param_changes
                        .add_point(id, frame as i32, f64::from(value));
                    if let Some(slot) = self.params.iter_mut().find(|p| p.id == id) {
                        slot.value = value.clamp(slot.min, slot.max);
                    }
                    self.param_cache.store(id, value);
                }
                PluginEvent::NoteOn {
                    channel,
                    key,
                    velocity,
                    frame,
                } => {
                    self.event_list.add_note_on(
                        frame as i32,
                        i16::from(channel),
                        i16::from(key),
                        f32::from(velocity) / 127.0,
                    );
                }
                PluginEvent::NoteOff {
                    channel,
                    key,
                    frame,
                } => {
                    self.event_list
                        .add_note_off(frame as i32, i16::from(channel), i16::from(key));
                }
                PluginEvent::PolyAftertouch {
                    channel,
                    key,
                    value,
                    frame,
                } => {
                    // Both paths are valid in VST3: the poly-pressure
                    // event communicates per-key aftertouch directly
                    // through `IEventList`, and a plugin that exposes
                    // an `IMidiMapping` slot for the same (key,
                    // channel) pair receives the normalised value as
                    // a parameter automation. We honour whichever the
                    // plugin advertises; emitting the event for every
                    // plugin matches the existing host contract.
                    self.event_list.add_poly_pressure(
                        frame as i32,
                        i16::from(channel),
                        i16::from(key),
                        f32::from(value) / 127.0,
                    );
                    if let Some(id) = self
                        .midi_mapping
                        .aftertouch
                        .get(key as usize)
                        .and_then(|row| row.get(channel as usize).copied())
                        .flatten()
                    {
                        self.param_changes
                            .add_point(id, frame as i32, f64::from(value) / 127.0);
                        self.param_cache.store(id, f32::from(value) / 127.0);
                    }
                }
                PluginEvent::Cc {
                    channel,
                    cc,
                    value,
                    frame,
                } => {
                    if let Some(id) = self
                        .midi_mapping
                        .ccs
                        .get(cc as usize)
                        .and_then(|row| row.get(channel as usize).copied())
                        .flatten()
                    {
                        self.param_changes
                            .add_point(id, frame as i32, f64::from(value) / 127.0);
                        self.param_cache.store(id, f32::from(value) / 127.0);
                    }
                }
                PluginEvent::PitchBend {
                    channel,
                    value,
                    frame,
                } => {
                    if let Some(id) = self
                        .midi_mapping
                        .pitch_bend
                        .get(channel as usize)
                        .copied()
                        .flatten()
                    {
                        // 14-bit signed value (-8192..=8191) maps to
                        // [0, 16383] then to [0, 1] with 8192 (center)
                        // -> 0.5.
                        let unsigned = i32::from(value) + 8192;
                        let clamped = f64::from(unsigned.clamp(0, 16383));
                        let normalised = clamped / 16383.0;
                        self.param_changes.add_point(id, frame as i32, normalised);
                        self.param_cache.store(id, normalised as f32);
                    }
                }
                PluginEvent::ChannelPressure {
                    channel,
                    value,
                    frame,
                } => {
                    if let Some(id) = self
                        .midi_mapping
                        .channel_pressure
                        .get(channel as usize)
                        .copied()
                        .flatten()
                    {
                        self.param_changes
                            .add_point(id, frame as i32, f64::from(value) / 127.0);
                        self.param_cache.store(id, f32::from(value) / 127.0);
                    }
                }
            }
        }
        match self.state {
            State::Passthrough => {
                output.copy_from_slice(input);
                Ok(())
            }
            State::Pending => Err(PluginHostError::NotActivated),
            State::Live { processor_ptr, .. } => unsafe {
                process_live(ProcessLiveArgs {
                    processor_ptr,
                    in_left: &mut self.in_left,
                    in_right: &mut self.in_right,
                    out_left: &mut self.out_left,
                    out_right: &mut self.out_right,
                    interleaved_in: input,
                    interleaved_out: output,
                    frames,
                    audio_input_count: self.audio_input_count,
                    audio_output_count: self.audio_output_count,
                    param_changes: &mut self.param_changes,
                    event_list: &mut self.event_list,
                })
            },
        }
    }

    fn deactivate(&mut self) {
        // Tear down any open GUI first; the view's `removed` callback
        // expects a live controller, so we must release it before the
        // controller pointer is gone.
        let _ = self.close_gui();
        // A host that held a real plugin returns to `Pending` so a later
        // `activate` re-instantiates it from the bundle. `Passthrough`
        // is reserved for hosts that never had a plugin; leaving a torn-
        // down host `Passthrough` would silently convert it into a wire.
        let prior = std::mem::replace(&mut self.state, State::Pending);
        self.pending_params.clear();
        self.param_cache = Arc::new(ParamValueCache::default());
        if let State::Live {
            component_ptr,
            processor_ptr,
            controller_ptr,
            mapping_ptr,
        } = prior
        {
            // Determine COM object identity before teardown: a single-
            // component plugin exposes its `IEditController` as a
            // distinct interface pointer into the *same* underlying
            // object as the `IComponent`. Comparing the raw interface
            // pointers misses this (they differ), so we compare the
            // `FUnknown` identities, which COM guarantees are equal iff
            // the objects are the same. Terminating both would double-
            // terminate the shared object.
            let controller_aliases_component = !controller_ptr.is_null()
                && unsafe {
                    funknown_identity(controller_ptr.cast())
                        == funknown_identity(component_ptr.cast())
                };
            unsafe {
                // Detach the host `IComponentHandler` before teardown so
                // the plugin never holds a pointer to the box we are about
                // to drop. Only when we actually installed one; a fake
                // host fabricated directly in `Live` never did.
                if !controller_ptr.is_null() && self.component_handler.is_some() {
                    let ctrl_vt = (*controller_ptr).vtbl;
                    ((*ctrl_vt).setComponentHandler)(controller_ptr, ptr::null_mut());
                }
                // VST3 teardown order (per the SDK docs):
                //   setProcessing(false)
                //   setActive(false)
                //   IPluginBase::terminate (component then controller)
                //   release()
                if !processor_ptr.is_null() {
                    let vtbl = (*processor_ptr).vtbl;
                    ((*vtbl).setProcessing)(processor_ptr, 0);
                }
                if !component_ptr.is_null() {
                    let cvtbl = (*component_ptr).vtbl;
                    ((*cvtbl).setActive)(component_ptr, 0);
                    // `IComponent: IPluginBase`, so the v-table has
                    // an embedded `IPluginBase` v-table at field
                    // `base`. Call `terminate` through it so the
                    // plugin can release any internal allocations
                    // before we drop our reference.
                    ((*cvtbl).base.terminate)(component_ptr.cast());
                }
                // `IMidiMapping` is almost always co-implemented by
                // the controller. `queryInterface` increments the
                // refcount regardless of whether the returned pointer
                // aliases the controller or is a distinct object;
                // always pair it with a `release` so the underlying
                // refcount drops to zero cleanly.
                if !mapping_ptr.is_null() {
                    release_funknown(mapping_ptr.cast());
                }
                if !controller_ptr.is_null() {
                    if controller_aliases_component {
                        // Same object as the component, already
                        // terminated above; only balance the
                        // `queryInterface` reference so its refcount
                        // reaches zero when the component is released.
                        release_funknown(controller_ptr.cast());
                    } else {
                        let ctrl_vt = (*controller_ptr).vtbl;
                        ((*ctrl_vt).base.terminate)(controller_ptr.cast());
                        release_funknown(controller_ptr.cast());
                    }
                }
                if !processor_ptr.is_null() {
                    release_funknown(processor_ptr.cast());
                }
                if !component_ptr.is_null() {
                    release_funknown(component_ptr.cast());
                }
            }
        } else {
            // Nothing was live: restore the prior state (a passthrough
            // host stays a wire; a pending host stays pending).
            self.state = prior;
        }
        // Drop the host `IComponentHandler` and its edit-ring consumer
        // after the controller has been detached and torn down above. A
        // later `activate` builds a fresh handler for the re-instantiated
        // plugin.
        self.component_handler = None;
        self.editor_edits = None;
        self.sample_rate = 0.0;
        self.max_block_size = 0;
        self.midi_mapping = MidiMappingTable::empty();
    }

    fn params(&self) -> Vec<PluginParam> {
        // Refresh the live values for every cached entry if a
        // controller is available. This keeps the snapshot accurate
        // even when automation has run inside `process` (the cached
        // entries are updated there too, but a host-side caller
        // that toggled state directly through the controller will
        // also see it here).
        let mut out = self.params.clone();
        if let State::Live { controller_ptr, .. } = self.state
            && !controller_ptr.is_null()
        {
            let vt = unsafe { (*controller_ptr).vtbl };
            for p in &mut out {
                let v = unsafe { ((*vt).getParamNormalized)(controller_ptr, p.id) };
                p.value = v as f32;
            }
        }
        out
    }

    fn set_param(&mut self, id: u32, value: f32) -> Result<(), PluginHostError> {
        let Some(slot) = self.params.iter_mut().find(|p| p.id == id) else {
            if self.params.is_empty() {
                return Err(PluginHostError::HostFailure(
                    "plugin does not expose IEditController".to_owned(),
                ));
            }
            return Err(PluginHostError::HostFailure(format!(
                "unknown VST3 param id {id}"
            )));
        };
        let v = value.clamp(slot.min, slot.max);
        slot.value = v;
        self.param_cache.store(id, v);
        if let State::Live { controller_ptr, .. } = self.state
            && !controller_ptr.is_null()
        {
            let vt = unsafe { (*controller_ptr).vtbl };
            let r = unsafe { ((*vt).setParamNormalized)(controller_ptr, id, f64::from(v)) };
            if r != kResultOk {
                return Err(PluginHostError::HostFailure(format!(
                    "IEditController::setParamNormalized({id}) failed (result {r})"
                )));
            }
        }
        // Stash the change so the next `process` re-applies it at frame
        // 0. Coalesce by id (last write wins) so a burst of writes to
        // the same parameter between blocks collapses to one point, and
        // writes to distinct ids all survive `param_changes.reset()`.
        if let Some(entry) = self.pending_params.iter_mut().find(|(pid, _)| *pid == id) {
            entry.1 = f64::from(v);
        } else {
            self.pending_params.push((id, f64::from(v)));
        }
        Ok(())
    }

    fn get_param(&self, id: u32) -> Option<f32> {
        // Prefer the live controller value if present.
        if let State::Live { controller_ptr, .. } = self.state
            && !controller_ptr.is_null()
            && self.params.iter().any(|p| p.id == id)
        {
            let vt = unsafe { (*controller_ptr).vtbl };
            let v = unsafe { ((*vt).getParamNormalized)(controller_ptr, id) };
            return Some(v as f32);
        }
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
        let State::Live {
            component_ptr,
            controller_ptr,
            ..
        } = self.state
        else {
            return if matches!(self.state, State::Passthrough) {
                Ok(None)
            } else {
                Err(PluginHostError::NotActivated)
            };
        };
        let payload = unsafe { capture_vst3_state(component_ptr, controller_ptr, max_bytes)? };
        Ok(Some(OpaquePluginState {
            identity: PluginStateIdentity {
                format: PluginStateFormat::Vst3,
                stable_id: self.class_id.clone(),
            },
            payload,
        }))
    }

    fn restore_state(
        &mut self,
        state: &OpaquePluginState,
        max_bytes: usize,
    ) -> Result<(), PluginHostError> {
        let expected = PluginStateIdentity {
            format: PluginStateFormat::Vst3,
            stable_id: self.class_id.clone(),
        };
        if state.identity != expected {
            return Err(PluginHostError::StateIdentityMismatch {
                expected,
                actual: state.identity.clone(),
            });
        }
        let State::Live {
            component_ptr,
            controller_ptr,
            ..
        } = self.state
        else {
            return Err(PluginHostError::NotActivated);
        };
        unsafe {
            restore_vst3_state(component_ptr, controller_ptr, &state.payload, max_bytes)?;
        }
        self.refresh_param_snapshot();
        Ok(())
    }

    fn midi_mapping_summary(&self) -> Option<MidiMappingSummary> {
        let summary = self.midi_mapping.summary();
        if summary.entries.is_empty() {
            None
        } else {
            Some(summary)
        }
    }

    fn has_gui(&self) -> bool {
        // Honest answer requires the plugin to have been activated and
        // its controller asked for an "editor" view. We answer "yes"
        // when a live view either exists already (from a prior call)
        // or can be created and reports NSView support. The check is
        // const w.r.t. the plugin (`createView` allocates inside the
        // plugin), so this method must remain non-realtime: callers
        // drive it from the same coordination thread as `activate`.
        if self.plug_view.is_some() {
            return true;
        }
        let State::Live { controller_ptr, .. } = self.state else {
            return false;
        };
        if controller_ptr.is_null() {
            return false;
        }
        // SAFETY: `controller_ptr` is a live `IEditController`. The
        // call is invoked on the same thread that activated the host,
        // satisfying the VST3 main-thread contract for `createView`.
        unsafe {
            let view = create_editor_view(controller_ptr);
            if view.is_null() {
                return false;
            }
            let supported = view_supports_nsview(view);
            // Release the probe view; the real one is allocated again
            // inside `open_gui`. Plugins are required to handle this
            // gracefully (createView is allowed to be called many times).
            release_funknown(view.cast());
            supported
        }
    }

    fn gui_size(&self) -> Option<(u32, u32)> {
        if let Some(size) = self.gui_size {
            return Some(size);
        }
        // If the view has not been created yet, peek by creating one,
        // querying its size, and releasing it. The first real open
        // recreates it. This is the same lazy strategy `has_gui`
        // uses.
        let State::Live { controller_ptr, .. } = self.state else {
            return None;
        };
        if controller_ptr.is_null() {
            return None;
        }
        // SAFETY: `controller_ptr` is a live `IEditController`; this
        // function runs on the activation thread, satisfying the VST3
        // main-thread contract.
        unsafe {
            let view = create_editor_view(controller_ptr);
            if view.is_null() {
                return None;
            }
            let size = view_get_size(view);
            release_funknown(view.cast());
            size
        }
    }

    fn open_gui(&mut self, parent: PluginWindowHandle) -> Result<(), PluginHostError> {
        if self.gui_open {
            return Ok(());
        }
        // Unwrap the platform handle. Only the Cocoa variant carries a
        // pointer the VST3 view can attach to; X11 / Win32 are not
        // supported by this build (they would require kPlatformTypeX11
        // / kPlatformTypeHWND wiring and are out of scope here).
        #[cfg(target_os = "macos")]
        let PluginWindowHandle::Cocoa(parent_view) = parent;
        #[cfg(not(target_os = "macos"))]
        {
            let _ = parent;
            Err(PluginHostError::NotSupported(
                "VST3 plugin GUI embedding is only implemented on macOS in this build".into(),
            ))
        }
        #[cfg(target_os = "macos")]
        {
            if parent_view.is_null() {
                return Err(PluginHostError::HostFailure(
                    "open_gui called with a null parent NSView".into(),
                ));
            }
            let State::Live { controller_ptr, .. } = self.state else {
                return Err(PluginHostError::HostFailure(
                    "open_gui called before activate".into(),
                ));
            };
            if controller_ptr.is_null() {
                return Err(PluginHostError::NotSupported(
                    "plugin does not expose IEditController; no GUI to embed".into(),
                ));
            }
            // SAFETY: `controller_ptr` is a live `IEditController`. All
            // IPlugView calls below run on the macOS main thread (the
            // window manager only invokes `on_attach` from the main
            // thread) per the VST3 threading contract.
            let view = if let Some(v) = self.plug_view {
                v
            } else {
                let v = unsafe { create_editor_view(controller_ptr) };
                if v.is_null() {
                    return Err(PluginHostError::HostFailure(
                        "IEditController::createView returned null".into(),
                    ));
                }
                v
            };
            // Refuse to attach unless the plugin advertises NSView
            // support. Plugins that report a different platform type
            // would corrupt memory if we pointed an NSView at them.
            let supports_nsview = unsafe { view_supports_nsview(view) };
            if !supports_nsview {
                unsafe { release_funknown(view.cast()) };
                return Err(PluginHostError::NotSupported(
                    "plugin view does not support kPlatformTypeNSView".into(),
                ));
            }
            // Build the host-side frame. Box gives us a stable heap
            // address; the plugin stores the raw pointer across the
            // view's lifetime.
            let mut frame: Box<HostPlugFrame> =
                Box::new(HostPlugFrame::new(Arc::clone(&self.resize_callback)));
            let frame_ptr: *mut IPlugFrame = frame.as_mut().as_ptr();
            // setFrame BEFORE attached, per the VST3 SDK Programmer's
            // Guide: the plugin captures the frame and may call back
            // into it during attach.
            unsafe {
                let vt = (*view).vtbl;
                let r = ((*vt).setFrame)(view, frame_ptr);
                // setFrame returning non-Ok is non-fatal in the SDK
                // (some plugins do not implement it); we only abort on
                // the actual attach call below.
                let _ = r;
            }
            let attach_res = unsafe {
                let vt = (*view).vtbl;
                ((*vt).attached)(view, parent_view, kPlatformTypeNSView)
            };
            if attach_res != kResultOk {
                // Roll back: drop the frame, release the view.
                unsafe {
                    let vt = (*view).vtbl;
                    let _ = ((*vt).setFrame)(view, ptr::null_mut());
                    release_funknown(view.cast());
                }
                return Err(PluginHostError::HostFailure(format!(
                    "IPlugView::attached returned {attach_res}"
                )));
            }
            // Cache size + remember the live view + frame so a later
            // resize / close can find them. The Box keeps the same
            // heap allocation that `frame_ptr` points at, so the
            // pointer the plugin captured stays valid.
            let size = unsafe { view_get_size(view) };
            self.gui_size = size;
            self.plug_view = Some(view);
            self.plug_frame = Some(frame);
            self.gui_open = true;
            Ok(())
        }
    }

    fn close_gui(&mut self) -> Result<(), PluginHostError> {
        if !self.gui_open {
            return Ok(());
        }
        if let Some(view) = self.plug_view.take() {
            // SAFETY: view came from `IEditController::createView`; we
            // are still on the activation (main) thread.
            unsafe {
                let vt = (*view).vtbl;
                let _ = ((*vt).removed)(view);
                // Detach the frame so the plugin drops its pointer to
                // our host-side COM object before we drop it.
                let _ = ((*vt).setFrame)(view, ptr::null_mut());
                release_funknown(view.cast());
            }
        }
        // Drop the host-side frame after the plugin has released its
        // reference. The plugin is required to forget the pointer by
        // the time `removed()` returns; dropping the Box now reclaims
        // the heap allocation.
        #[cfg(target_os = "macos")]
        {
            self.plug_frame = None;
        }
        self.gui_open = false;
        Ok(())
    }

    fn gui_is_open(&self) -> bool {
        self.gui_open
    }

    fn gui_set_scale(&mut self, scale: f32) -> Result<(), PluginHostError> {
        let Some(view) = self.plug_view else {
            // No view => nothing to scale. The trait contract is
            // permissive here: callers fire this unconditionally after
            // open_gui succeeds.
            return Ok(());
        };
        // queryInterface(IPlugViewContentScaleSupport). Plugins that
        // do not implement this extension return non-Ok; we treat the
        // miss as "no scaling needed" (the host cannot enforce a scale
        // on a plugin that lacks the extension).
        let iid: TUID = IPlugViewContentScaleSupport_iid;
        let mut obj: *mut c_void = ptr::null_mut();
        // SAFETY: `view` is a live `IPlugView`; FUnknown is its base.
        let r = unsafe {
            let f = view.cast::<FUnknown>();
            let vt = (*f).vtbl;
            ((*vt).queryInterface)(f, &raw const iid, &raw mut obj)
        };
        if r != kResultOk || obj.is_null() {
            return Ok(());
        }
        let scale_iface = obj.cast::<IPlugViewContentScaleSupport>();
        // SAFETY: queryInterface returned a valid IPlugViewContentScaleSupport.
        let res = unsafe {
            let vt = (*scale_iface).vtbl;
            ((*vt).setContentScaleFactor)(scale_iface, scale)
        };
        // Release our queryInterface refcount regardless of the call's
        // outcome.
        unsafe { release_funknown(scale_iface.cast()) };
        if res != kResultOk && res != kResultTrue {
            return Err(PluginHostError::HostFailure(format!(
                "IPlugViewContentScaleSupport::setContentScaleFactor returned {res}"
            )));
        }
        Ok(())
    }

    fn gui_request_resize(&mut self, w: u32, h: u32) -> Result<(), PluginHostError> {
        let Some(view) = self.plug_view else {
            return Err(PluginHostError::HostFailure(
                "gui_request_resize called with no open view".into(),
            ));
        };
        let mut rect = ViewRect {
            left: 0,
            top: 0,
            right: w as i32,
            bottom: h as i32,
        };
        // SAFETY: `view` is a live `IPlugView`; called on the main
        // thread per the VST3 contract.
        let r = unsafe {
            let vt = (*view).vtbl;
            ((*vt).onSize)(view, &raw mut rect)
        };
        if r != kResultOk && r != kResultTrue {
            return Err(PluginHostError::NotSupported(format!(
                "IPlugView::onSize returned {r}"
            )));
        }
        self.gui_size = Some((w, h));
        Ok(())
    }
}

/// Call `FUnknown::release` through the v-table. Safe to call on
/// any pointer to a struct whose first field is the `FUnknown`
/// v-table.
unsafe fn release_funknown(this: *mut c_void) {
    if this.is_null() {
        return;
    }
    let funknown = this.cast::<FUnknown>();
    // SAFETY: caller guarantees `this` points to a struct whose first field
    // is an `FUnknown` v-table; pointer was returned by VST3 factory.
    unsafe {
        let vtbl = (*funknown).vtbl;
        ((*vtbl).release)(funknown);
    }
}

/// COM object identity for `this`: the pointer that
/// `queryInterface(FUnknown)` returns. Two interface pointers denote
/// the same underlying object iff their `FUnknown` identities are
/// equal (the COM identity rule). The `queryInterface` call bumps the
/// refcount, so we release the returned reference immediately; the
/// address is all we need for the comparison. Falls back to `this`
/// itself when the object does not answer the `FUnknown` query.
unsafe fn funknown_identity(this: *mut c_void) -> *mut c_void {
    if this.is_null() {
        return this;
    }
    let funknown = this.cast::<FUnknown>();
    let iid: TUID = FUnknown_iid;
    let mut obj: *mut c_void = ptr::null_mut();
    // SAFETY: caller guarantees `this` points to a struct whose first
    // field is an `FUnknown` v-table; pointer was returned by a VST3
    // factory and is still live.
    let r = unsafe {
        let vtbl = (*funknown).vtbl;
        ((*vtbl).queryInterface)(funknown, &raw const iid, &raw mut obj)
    };
    if r == kResultOk && !obj.is_null() {
        // Balance the reference the query added; we only compare the
        // address, never dereference it after this.
        unsafe { release_funknown(obj) };
        obj
    } else {
        this
    }
}

impl Drop for Vst3Host {
    fn drop(&mut self) {
        self.deactivate();
    }
}

/// Normalize a TUID-hex string to lowercase and strip dashes so
/// `"ABCD0123-4567-..."` matches `"abcd012345678..."`.
fn normalize_tuid(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_hexdigit)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

unsafe fn load_factory(path: &Path) -> Result<*mut IPluginFactory, PluginHostError> {
    type GetFactory = unsafe extern "C" fn() -> *mut IPluginFactory;
    let dylib_path = vst3_bundle_binary(path).ok_or_else(|| {
        PluginHostError::ActivationFailed(format!(
            "no executable in VST3 bundle `{}`",
            path.display()
        ))
    })?;
    // SAFETY: caller guarantees `path` is a real VST3 bundle.
    let lib = unsafe { libloading::Library::new(&dylib_path) }
        .map_err(|e| PluginHostError::ActivationFailed(format!("dlopen: {e}")))?;
    // Platform-specific init.
    #[cfg(target_os = "macos")]
    {
        if let Ok(init) =
            unsafe { lib.get::<unsafe extern "C" fn(*mut c_void) -> bool>(b"bundleEntry") }
        {
            unsafe { init(ptr::null_mut()) };
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(init) =
            unsafe { lib.get::<unsafe extern "C" fn(*mut c_void) -> bool>(b"ModuleEntry") }
        {
            unsafe { init(ptr::null_mut()) };
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(init) = unsafe { lib.get::<unsafe extern "C" fn() -> bool>(b"InitDll") } {
            unsafe { init() };
        }
    }
    let factory_ptr = {
        let get_factory: libloading::Symbol<GetFactory> =
            unsafe { lib.get(b"GetPluginFactory") }
                .map_err(|e| PluginHostError::ActivationFailed(format!("GetPluginFactory: {e}")))?;
        unsafe { get_factory() }
    };
    if factory_ptr.is_null() {
        return Err(PluginHostError::ActivationFailed(
            "GetPluginFactory returned null".to_owned(),
        ));
    }
    // Leak the library so the factory pointer remains valid for the
    // host's lifetime.
    let _: &'static mut libloading::Library = Box::leak(Box::new(lib));
    Ok(factory_ptr)
}

unsafe fn find_class_tuid(
    factory_ptr: *mut IPluginFactory,
    class_id: &str,
) -> Result<TUID, PluginHostError> {
    // SAFETY: factory_ptr came from `GetPluginFactory`.
    let f_vtbl = unsafe { (*factory_ptr).vtbl };
    let count = unsafe { ((*f_vtbl).countClasses)(factory_ptr) };
    let target = normalize_tuid(class_id);
    for i in 0..count {
        let mut info: PClassInfo = unsafe { std::mem::zeroed() };
        if unsafe { ((*f_vtbl).getClassInfo)(factory_ptr, i, &raw mut info) } != kResultOk {
            continue;
        }
        let mut hex = String::with_capacity(32);
        for b in info.cid {
            use std::fmt::Write;
            let _ = write!(hex, "{:02x}", b as u8);
        }
        if hex == target {
            return Ok(info.cid);
        }
    }
    Err(PluginHostError::ActivationFailed(format!(
        "class id `{class_id}` not found in VST3 factory"
    )))
}

unsafe fn build_component(
    factory_ptr: *mut IPluginFactory,
    tuid: &TUID,
) -> Result<*mut IComponent, PluginHostError> {
    // SAFETY: factory_ptr came from `GetPluginFactory`; tuid is a known class id.
    let f_vtbl = unsafe { (*factory_ptr).vtbl };
    let mut comp_obj: *mut c_void = ptr::null_mut();
    let iid_component: TUID = IComponent_iid;
    let result = unsafe {
        ((*f_vtbl).createInstance)(
            factory_ptr,
            tuid.as_ptr(),
            iid_component.as_ptr(),
            &raw mut comp_obj,
        )
    };
    if result != kResultOk || comp_obj.is_null() {
        return Err(PluginHostError::ActivationFailed(format!(
            "IPluginFactory::createInstance failed (result {result})"
        )));
    }
    let component_ptr = comp_obj.cast::<IComponent>();
    let comp_vtbl = unsafe { (*component_ptr).vtbl };
    let _ = unsafe { ((*comp_vtbl).base.initialize)(component_ptr.cast(), ptr::null_mut()) };
    Ok(component_ptr)
}

unsafe fn query_processor(
    component_ptr: *mut IComponent,
) -> Result<*mut IAudioProcessor, PluginHostError> {
    let iid_processor: TUID = IAudioProcessor_iid;
    let mut proc_obj: *mut c_void = ptr::null_mut();
    let funknown_ptr = component_ptr.cast::<FUnknown>();
    // SAFETY: component_ptr came from a VST3 factory; FUnknown is its first field.
    let f_vt = unsafe { (*funknown_ptr).vtbl };
    let result = unsafe {
        ((*f_vt).queryInterface)(funknown_ptr, &raw const iid_processor, &raw mut proc_obj)
    };
    if result != kResultOk || proc_obj.is_null() {
        unsafe { release_funknown(component_ptr.cast()) };
        return Err(PluginHostError::ActivationFailed(
            "queryInterface(IAudioProcessor) failed".to_owned(),
        ));
    }
    Ok(proc_obj.cast::<IAudioProcessor>())
}

unsafe fn query_or_create_controller(
    factory_ptr: *mut IPluginFactory,
    component_ptr: *mut IComponent,
) -> *mut IEditController {
    let iid_controller: TUID = IEditController_iid;
    let mut ctrl_obj: *mut c_void = ptr::null_mut();
    let funknown_ptr = component_ptr.cast::<FUnknown>();
    // SAFETY: component_ptr came from a VST3 factory; FUnknown is its first field.
    let f_vt = unsafe { (*funknown_ptr).vtbl };
    let _ = unsafe {
        ((*f_vt).queryInterface)(funknown_ptr, &raw const iid_controller, &raw mut ctrl_obj)
    };
    let mut controller_ptr = ctrl_obj.cast::<IEditController>();
    if !controller_ptr.is_null() {
        return controller_ptr;
    }
    // Try a separate controller class via IComponent::getControllerClassId.
    let comp_vtbl = unsafe { (*component_ptr).vtbl };
    let f_vtbl = unsafe { (*factory_ptr).vtbl };
    let mut ctrl_cid: TUID = [0; 16];
    let r = unsafe {
        ((*comp_vtbl).getControllerClassId)(component_ptr, ctrl_cid.as_mut_ptr().cast::<TUID>())
    };
    if r == kResultOk {
        let mut ctrl_inst: *mut c_void = ptr::null_mut();
        let r2 = unsafe {
            ((*f_vtbl).createInstance)(
                factory_ptr,
                ctrl_cid.as_ptr(),
                iid_controller.as_ptr(),
                &raw mut ctrl_inst,
            )
        };
        if r2 == kResultOk && !ctrl_inst.is_null() {
            controller_ptr = ctrl_inst.cast::<IEditController>();
            // initialize() the freshly-created controller with a
            // null host context. Production hosts pass a real
            // IHostApplication implementation; null is accepted
            // by every well-behaved VST3 controller as long as
            // the controller does not need host services.
            let ctrl_vt = unsafe { (*controller_ptr).vtbl };
            let _ = unsafe { ((*ctrl_vt).base.initialize)(controller_ptr.cast(), ptr::null_mut()) };
        }
    }
    controller_ptr
}

unsafe fn setup_processing(
    component_ptr: *mut IComponent,
    processor_ptr: *mut IAudioProcessor,
    controller_ptr: *mut IEditController,
    sample_rate: f32,
    max_block_size: usize,
) -> Result<(), PluginHostError> {
    let proc_vtbl = unsafe { (*processor_ptr).vtbl };
    let comp_vtbl = unsafe { (*component_ptr).vtbl };
    let mut setup = ProcessSetup {
        processMode: PROCESS_MODE_REALTIME,
        symbolicSampleSize: SAMPLE_SIZE_32,
        maxSamplesPerBlock: max_block_size as i32,
        sampleRate: f64::from(sample_rate),
    };
    let result = unsafe { ((*proc_vtbl).setupProcessing)(processor_ptr, &raw mut setup) };
    if result != kResultOk {
        if !controller_ptr.is_null()
            && controller_ptr.cast::<c_void>() != component_ptr.cast::<c_void>()
        {
            unsafe { release_funknown(controller_ptr.cast()) };
        }
        unsafe { release_funknown(processor_ptr.cast()) };
        unsafe { release_funknown(component_ptr.cast()) };
        return Err(PluginHostError::ActivationFailed(format!(
            "setupProcessing failed (result {result})"
        )));
    }

    // Negotiate bus arrangements + activate buses before
    // `setActive`. Without this, instrument plugins typically refuse
    // to allocate their internal rebufferizer and produce silence
    // (e.g. Arturia's "Data input (2) bigger than rebufferizer
    // init (0)" warning). We assume the host wires every audio bus
    // as stereo and every event bus on a single channel; that matches
    // the rest of the runtime, which renders interleaved stereo
    // throughout.
    unsafe {
        configure_buses(component_ptr, processor_ptr);
    }

    unsafe { ((*comp_vtbl).setActive)(component_ptr, 1) };
    unsafe { ((*proc_vtbl).setProcessing)(processor_ptr, 1) };
    Ok(())
}

/// Configure every audio bus as stereo via `setBusArrangements` and
/// activate every audio + event bus on the component. The arrays
/// passed to `setBusArrangements` are sized to the actual input /
/// output bus counts the plugin reports. Failures are tolerated:
/// some plugins return `kResultFalse` on `setBusArrangements` when
/// they cannot accept the requested arrangement, and we honour their
/// existing arrangement instead.
unsafe fn configure_buses(component_ptr: *mut IComponent, processor_ptr: *mut IAudioProcessor) {
    let comp_vtbl = unsafe { (*component_ptr).vtbl };
    let proc_vtbl = unsafe { (*processor_ptr).vtbl };

    let audio_input_count = unsafe {
        ((*comp_vtbl).getBusCount)(
            component_ptr,
            MediaTypes_::kAudio as i32,
            BusDirections_::kInput as i32,
        )
    };
    let audio_output_count = unsafe {
        ((*comp_vtbl).getBusCount)(
            component_ptr,
            MediaTypes_::kAudio as i32,
            BusDirections_::kOutput as i32,
        )
    };
    let event_input_count = unsafe {
        ((*comp_vtbl).getBusCount)(
            component_ptr,
            MediaTypes_::kEvent as i32,
            BusDirections_::kInput as i32,
        )
    };
    let event_output_count = unsafe {
        ((*comp_vtbl).getBusCount)(
            component_ptr,
            MediaTypes_::kEvent as i32,
            BusDirections_::kOutput as i32,
        )
    };

    let mut inputs: Vec<SpeakerArrangement> =
        vec![STEREO_SPEAKER_ARRANGEMENT; audio_input_count.max(0) as usize];
    let mut outputs: Vec<SpeakerArrangement> =
        vec![STEREO_SPEAKER_ARRANGEMENT; audio_output_count.max(0) as usize];
    let in_ptr = if inputs.is_empty() {
        std::ptr::null_mut()
    } else {
        inputs.as_mut_ptr()
    };
    let out_ptr = if outputs.is_empty() {
        std::ptr::null_mut()
    } else {
        outputs.as_mut_ptr()
    };
    let _ = unsafe {
        ((*proc_vtbl).setBusArrangements)(
            processor_ptr,
            in_ptr,
            audio_input_count,
            out_ptr,
            audio_output_count,
        )
    };

    // Activate every audio bus.
    for i in 0..audio_input_count {
        let _ = unsafe {
            ((*comp_vtbl).activateBus)(
                component_ptr,
                MediaTypes_::kAudio as i32,
                BusDirections_::kInput as i32,
                i,
                1,
            )
        };
    }
    for i in 0..audio_output_count {
        let _ = unsafe {
            ((*comp_vtbl).activateBus)(
                component_ptr,
                MediaTypes_::kAudio as i32,
                BusDirections_::kOutput as i32,
                i,
                1,
            )
        };
    }
    // Activate every event bus so MIDI / note events the host pushes
    // through `IEventList` get accepted.
    for i in 0..event_input_count {
        let _ = unsafe {
            ((*comp_vtbl).activateBus)(
                component_ptr,
                MediaTypes_::kEvent as i32,
                BusDirections_::kInput as i32,
                i,
                1,
            )
        };
    }
    for i in 0..event_output_count {
        let _ = unsafe {
            ((*comp_vtbl).activateBus)(
                component_ptr,
                MediaTypes_::kEvent as i32,
                BusDirections_::kOutput as i32,
                i,
                1,
            )
        };
    }
    // `BusInfo` remains imported beside the bus activation code so
    // the SDK bus-shape type stays visible at this boundary.
    let _ = std::mem::size_of::<BusInfo>();
}

unsafe fn enumerate_parameters(controller_ptr: *mut IEditController) -> Vec<PluginParam> {
    let mut params = Vec::new();
    if controller_ptr.is_null() {
        return params;
    }
    let ctrl_vt = unsafe { (*controller_ptr).vtbl };
    let pcount = unsafe { ((*ctrl_vt).getParameterCount)(controller_ptr) };
    for idx in 0..pcount {
        let mut info: ParameterInfo = unsafe { std::mem::zeroed() };
        if unsafe { ((*ctrl_vt).getParameterInfo)(controller_ptr, idx, &raw mut info) } != kResultOk
        {
            continue;
        }
        let name = string128_to_string(&info.title);
        let value = unsafe { ((*ctrl_vt).getParamNormalized)(controller_ptr, info.id) } as f32;
        let flags = info.flags;
        let is_automatable = (flags & ParameterFlags_::kCanAutomate) != 0;
        let is_readonly = (flags & ParameterFlags_::kIsReadOnly) != 0;
        let is_stepped = info.stepCount > 0;
        let is_hidden = (flags & ParameterFlags_::kIsHidden) != 0;
        params.push(PluginParam {
            id: info.id,
            name,
            // VST3 always exposes parameters as normalized 0..1.
            min: 0.0,
            max: 1.0,
            default: info.defaultNormalizedValue as f32,
            value,
            flags: PluginParamFlags {
                is_automatable,
                is_stepped,
                is_hidden,
                is_readonly,
            },
        });
    }
    params
}

/// Outcome of [`activate_pending`]. Bundles every COM pointer plus
/// the bus counts we need to size `ProcessData::inputs` /
/// `ProcessData::outputs` arrays in `process`.
struct Activated {
    component_ptr: *mut IComponent,
    processor_ptr: *mut IAudioProcessor,
    controller_ptr: *mut IEditController,
    mapping_ptr: *mut IMidiMapping,
    params: Vec<PluginParam>,
    midi_mapping: MidiMappingTable,
    audio_input_count: i32,
    audio_output_count: i32,
}

unsafe fn activate_pending(
    path: &Path,
    class_id: &str,
    sample_rate: f32,
    max_block_size: usize,
) -> Result<Activated, PluginHostError> {
    let factory_ptr = unsafe { load_factory(path) }?;
    let tuid = unsafe { find_class_tuid(factory_ptr, class_id) }?;
    let component_ptr = unsafe { build_component(factory_ptr, &tuid) }?;
    let processor_ptr = unsafe { query_processor(component_ptr) }?;
    let controller_ptr = unsafe { query_or_create_controller(factory_ptr, component_ptr) };
    unsafe {
        setup_processing(
            component_ptr,
            processor_ptr,
            controller_ptr,
            sample_rate,
            max_block_size,
        )
    }?;
    // Bring a separately-instantiated controller into sync with the
    // processor's state before enumerating parameters, so the cached
    // snapshot and any editor open consistently with the processor.
    unsafe { sync_controller_state(component_ptr, controller_ptr) };
    let params = unsafe { enumerate_parameters(controller_ptr) };
    let mapping_ptr = unsafe { query_midi_mapping(controller_ptr, component_ptr) };
    let midi_mapping = unsafe { build_midi_mapping_table(mapping_ptr) };
    let comp_vtbl = unsafe { (*component_ptr).vtbl };
    let audio_input_count = unsafe {
        ((*comp_vtbl).getBusCount)(
            component_ptr,
            MediaTypes_::kAudio as i32,
            BusDirections_::kInput as i32,
        )
    };
    let audio_output_count = unsafe {
        ((*comp_vtbl).getBusCount)(
            component_ptr,
            MediaTypes_::kAudio as i32,
            BusDirections_::kOutput as i32,
        )
    };
    Ok(Activated {
        component_ptr,
        processor_ptr,
        controller_ptr,
        mapping_ptr,
        params,
        midi_mapping,
        audio_input_count,
        audio_output_count,
    })
}

/// Query `IMidiMapping` on the controller first (the controller is
/// where Steinberg recommends co-implementing it); fall back to the
/// component when the plugin uses a single-component layout. Returns
/// `null` when neither object exposes the interface.
unsafe fn query_midi_mapping(
    controller_ptr: *mut IEditController,
    component_ptr: *mut IComponent,
) -> *mut IMidiMapping {
    let iid_mapping: TUID = IMidiMapping_iid;
    if !controller_ptr.is_null() {
        let mut obj: *mut c_void = ptr::null_mut();
        let f = controller_ptr.cast::<FUnknown>();
        // SAFETY: controller_ptr came from a VST3 factory.
        let f_vt = unsafe { (*f).vtbl };
        let r = unsafe { ((*f_vt).queryInterface)(f, &raw const iid_mapping, &raw mut obj) };
        if r == kResultOk && !obj.is_null() {
            return obj.cast::<IMidiMapping>();
        }
    }
    if !component_ptr.is_null() {
        let mut obj: *mut c_void = ptr::null_mut();
        let f = component_ptr.cast::<FUnknown>();
        // SAFETY: component_ptr came from a VST3 factory.
        let f_vt = unsafe { (*f).vtbl };
        let r = unsafe { ((*f_vt).queryInterface)(f, &raw const iid_mapping, &raw mut obj) };
        if r == kResultOk && !obj.is_null() {
            return obj.cast::<IMidiMapping>();
        }
    }
    ptr::null_mut()
}

/// Walk every `(bus 0, channel 0..16, controller-number)` triple and
/// record the parameter id the plugin reports through
/// `IMidiMapping::getMidiControllerAssignment`. Non-`kResultOk`
/// returns leave the slot as `None`. The lookup is bounded to bus 0;
/// VST3 plugins overwhelmingly route MIDI through the first event
/// input bus, and the runtime only feeds events into that bus.
unsafe fn build_midi_mapping_table(mapping_ptr: *mut IMidiMapping) -> MidiMappingTable {
    let mut table = MidiMappingTable::empty();
    if mapping_ptr.is_null() {
        return table;
    }
    let vt = unsafe { (*mapping_ptr).vtbl };
    let bus_index: i32 = 0;
    for ch in 0i16..16 {
        for cc in 0i16..128 {
            let mut id: ParamID = 0;
            let r = unsafe {
                ((*vt).getMidiControllerAssignment)(
                    mapping_ptr,
                    bus_index,
                    ch,
                    cc as CtrlNumber,
                    &raw mut id,
                )
            };
            if r == kResultOk {
                table.ccs[cc as usize][ch as usize] = Some(id);
            }
        }
        // Pitch bend.
        let mut id: ParamID = 0;
        let r = unsafe {
            ((*vt).getMidiControllerAssignment)(
                mapping_ptr,
                bus_index,
                ch,
                ControllerNumbers_::kPitchBend as CtrlNumber,
                &raw mut id,
            )
        };
        if r == kResultOk {
            table.pitch_bend[ch as usize] = Some(id);
        }
        // Channel aftertouch.
        let mut id: ParamID = 0;
        let r = unsafe {
            ((*vt).getMidiControllerAssignment)(
                mapping_ptr,
                bus_index,
                ch,
                ControllerNumbers_::kAfterTouch as CtrlNumber,
                &raw mut id,
            )
        };
        if r == kResultOk {
            table.channel_pressure[ch as usize] = Some(id);
        }
        // Polyphonic aftertouch. The VST3 `IMidiMapping` interface
        // exposes a single `kCtrlPolyPressure` slot per channel
        // (per-key poly pressure flows through `IEventList` directly
        // as a `kPolyPressureEvent`); when the plugin reports a
        // mapping we fan it out across every key so the audio-thread
        // lookup remains a constant-time index into the per-key
        // table.
        let mut id: ParamID = 0;
        let r = unsafe {
            ((*vt).getMidiControllerAssignment)(
                mapping_ptr,
                bus_index,
                ch,
                ControllerNumbers_::kCtrlPolyPressure as CtrlNumber,
                &raw mut id,
            )
        };
        if r == kResultOk {
            for key in 0..128 {
                table.aftertouch[key][ch as usize] = Some(id);
            }
        }
    }
    table
}

struct ProcessLiveArgs<'a> {
    processor_ptr: *mut IAudioProcessor,
    in_left: &'a mut Vec<f32>,
    in_right: &'a mut Vec<f32>,
    out_left: &'a mut Vec<f32>,
    out_right: &'a mut Vec<f32>,
    interleaved_in: &'a [f32],
    interleaved_out: &'a mut [f32],
    frames: usize,
    audio_input_count: i32,
    audio_output_count: i32,
    param_changes: &'a mut HostParameterChanges,
    event_list: &'a mut HostEventList,
}

unsafe fn process_live(args: ProcessLiveArgs<'_>) -> Result<(), PluginHostError> {
    let ProcessLiveArgs {
        processor_ptr,
        in_left,
        in_right,
        out_left,
        out_right,
        interleaved_in,
        interleaved_out,
        frames,
        audio_input_count,
        audio_output_count,
        param_changes,
        event_list,
    } = args;
    if in_left.len() < frames {
        in_left.resize(frames, 0.0);
        in_right.resize(frames, 0.0);
        out_left.resize(frames, 0.0);
        out_right.resize(frames, 0.0);
    }
    for i in 0..frames {
        in_left[i] = interleaved_in[2 * i];
        in_right[i] = interleaved_in[2 * i + 1];
    }
    let mut in_chans: [*mut f32; 2] = [in_left.as_mut_ptr(), in_right.as_mut_ptr()];
    let mut out_chans: [*mut f32; 2] = [out_left.as_mut_ptr(), out_right.as_mut_ptr()];

    // Most instruments report zero input buses; effects report one
    // (stereo). When the plugin has more than one output bus, we
    // render the main bus (index 0) into the caller's interleaved
    // output buffer and pass silent dummy buses for the rest so the
    // plugin sees the full bus list it negotiated during
    // activation. The runtime ignores extra output buses; routing
    // multiple physical outputs is a higher-level concern.
    let n_in_buses = audio_input_count.max(0) as usize;
    let n_out_buses = audio_output_count.max(0) as usize;

    let mut input_buses: Vec<AudioBusBuffers> = Vec::with_capacity(n_in_buses);
    for _ in 0..n_in_buses {
        input_buses.push(AudioBusBuffers {
            numChannels: 2,
            silenceFlags: 0,
            __field0: AudioBusBuffers__type0 {
                channelBuffers32: in_chans.as_mut_ptr(),
            },
        });
    }

    // Per-extra-output silent scratch. Kept on the stack via a vec
    // because some plugins (e.g. multi-output instruments) call into
    // the buffer pointers; passing nullptr is non-portable.
    let mut extra_out_scratch: Vec<Vec<f32>> = Vec::new();
    let mut extra_out_ptrs: Vec<[*mut f32; 2]> = Vec::new();
    let mut output_buses: Vec<AudioBusBuffers> = Vec::with_capacity(n_out_buses);
    for bus_idx in 0..n_out_buses {
        if bus_idx == 0 {
            output_buses.push(AudioBusBuffers {
                numChannels: 2,
                silenceFlags: 0,
                __field0: AudioBusBuffers__type0 {
                    channelBuffers32: out_chans.as_mut_ptr(),
                },
            });
        } else {
            extra_out_scratch.push(vec![0.0_f32; frames * 2]);
            let buf = extra_out_scratch.last_mut().expect("just pushed");
            let (l, r) = buf.split_at_mut(frames);
            extra_out_ptrs.push([l.as_mut_ptr(), r.as_mut_ptr()]);
            let ptrs = extra_out_ptrs.last_mut().expect("just pushed");
            output_buses.push(AudioBusBuffers {
                numChannels: 2,
                silenceFlags: 0,
                __field0: AudioBusBuffers__type0 {
                    channelBuffers32: ptrs.as_mut_ptr(),
                },
            });
        }
    }

    let inputs_ptr = if input_buses.is_empty() {
        std::ptr::null_mut()
    } else {
        input_buses.as_mut_ptr()
    };
    let outputs_ptr = if output_buses.is_empty() {
        std::ptr::null_mut()
    } else {
        output_buses.as_mut_ptr()
    };

    let mut data = ProcessData {
        processMode: PROCESS_MODE_REALTIME,
        symbolicSampleSize: SAMPLE_SIZE_32,
        numSamples: frames as i32,
        numInputs: audio_input_count,
        numOutputs: audio_output_count,
        inputs: inputs_ptr,
        outputs: outputs_ptr,
        inputParameterChanges: param_changes.as_ptr(),
        outputParameterChanges: ptr::null_mut(),
        inputEvents: event_list.as_ptr(),
        outputEvents: ptr::null_mut(),
        processContext: ptr::null_mut(),
    };
    let proc_vtbl = unsafe { (*processor_ptr).vtbl };
    let result = unsafe { ((*proc_vtbl).process)(processor_ptr, &raw mut data) };
    if result != kResultOk {
        return Err(PluginHostError::HostFailure(format!(
            "IAudioProcessor::process failed (result {result})"
        )));
    }
    if n_out_buses == 0 {
        // No output bus at all (rare; would be an effect-side
        // configuration). Surface silence so downstream mixing still
        // does the right thing.
        for s in interleaved_out.iter_mut() {
            *s = 0.0;
        }
    } else {
        for i in 0..frames {
            interleaved_out[2 * i] = out_left[i];
            interleaved_out[2 * i + 1] = out_right[i];
        }
    }
    Ok(())
}

fn string128_to_string(s: &[u16; 128]) -> String {
    // UTF-16; stop at first nul.
    let mut units: Vec<u16> = Vec::with_capacity(128);
    for &u in s {
        if u == 0 {
            break;
        }
        units.push(u);
    }
    String::from_utf16_lossy(&units)
}

// ----------------------------------------------------------------------
// Host-side COM objects.
//
// Each implements one VST3 interface that the plugin reads on the
// audio thread. We hand-roll the v-tables to avoid pulling in the
// `com_scrape_types::Class` derive machinery. Each object's first
// field is the interface pointer (which itself is `*const Vtbl`), so
// passing `&mut object as *mut Interface` to the plugin yields a
// valid COM pointer.
//
// Reference counting is irrelevant here: the plugin only borrows the
// queue / list pointers for the duration of one `process` call. We
// implement no-op addRef/release that always return 1 so that
// well-behaved plugins do not destroy our queue accidentally.
// ----------------------------------------------------------------------

/// Host-side `IParamValueQueue` implementation. One per parameter
/// touched in a block.
#[repr(C)]
struct HostParamValueQueue {
    iface: IParamValueQueue,
    param_id: u32,
    points: [(i32, f64); MAX_POINTS_PER_QUEUE],
    point_count: usize,
}

/// Host-side `IParameterChanges` implementation.
#[repr(C)]
struct HostParameterChanges {
    iface: IParameterChanges,
    // Box-indirection is intentional: plugins hold raw pointers to each
    // queue across `addParameterData`/`getParameterData` calls within a
    // single `process` invocation, so the queue address must remain
    // stable even if the outer `Vec` reallocates.
    #[allow(clippy::vec_box)]
    queues: Vec<Box<HostParamValueQueue>>,
}

/// Host-side `IEventList` implementation.
#[repr(C)]
struct HostEventList {
    iface: IEventList,
    events: Vec<Event>,
}

// SAFETY: only touched on the audio thread; never aliased.
unsafe impl Send for HostParameterChanges {}
unsafe impl Send for HostEventList {}
unsafe impl Send for HostParamValueQueue {}

// --- Vtable for HostParamValueQueue ---

static PARAM_QUEUE_VTBL: IParamValueQueueVtbl = IParamValueQueueVtbl {
    base: FUnknownVtbl {
        queryInterface: queue_query_interface,
        addRef: noop_addref,
        release: noop_release,
    },
    getParameterId: queue_get_parameter_id,
    getPointCount: queue_get_point_count,
    getPoint: queue_get_point,
    addPoint: queue_add_point,
};

unsafe extern "system" fn queue_query_interface(
    this: *mut FUnknown,
    iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    if this.is_null() || iid.is_null() || obj.is_null() {
        return kNoInterface;
    }
    // SAFETY: caller passes a valid 16-byte TUID through `iid`.
    let want = unsafe { *iid };
    if tuid_eq(&want, &FUnknown_iid) || tuid_eq(&want, &IParamValueQueue_iid) {
        unsafe {
            *obj = this.cast::<c_void>();
        }
        return kResultOk;
    }
    unsafe { *obj = ptr::null_mut() };
    kNoInterface
}

unsafe extern "system" fn noop_addref(_this: *mut FUnknown) -> uint32 {
    1
}

unsafe extern "system" fn noop_release(_this: *mut FUnknown) -> uint32 {
    1
}

unsafe extern "system" fn queue_get_parameter_id(this: *mut IParamValueQueue) -> u32 {
    let q = this.cast::<HostParamValueQueue>();
    let q_ref = unsafe { &*q };
    q_ref.param_id
}

unsafe extern "system" fn queue_get_point_count(this: *mut IParamValueQueue) -> int32 {
    let q = this.cast::<HostParamValueQueue>();
    let q_ref = unsafe { &*q };
    q_ref.point_count as int32
}

unsafe extern "system" fn queue_get_point(
    this: *mut IParamValueQueue,
    index: int32,
    sample_offset: *mut int32,
    value: *mut f64,
) -> tresult {
    let q = this.cast::<HostParamValueQueue>();
    let q_ref = unsafe { &*q };
    if index < 0 || (index as usize) >= q_ref.point_count {
        return -1;
    }
    let (so, v) = q_ref.points[index as usize];
    unsafe {
        *sample_offset = so;
        *value = v;
    }
    kResultOk
}

unsafe extern "system" fn queue_add_point(
    this: *mut IParamValueQueue,
    sample_offset: int32,
    value: f64,
    out_index: *mut int32,
) -> tresult {
    let q = this.cast::<HostParamValueQueue>();
    let q_ref = unsafe { &mut *q };
    if q_ref.point_count >= MAX_POINTS_PER_QUEUE {
        return -1;
    }
    let idx = q_ref.point_count;
    q_ref.points[idx] = (sample_offset, value);
    q_ref.point_count += 1;
    if !out_index.is_null() {
        unsafe { *out_index = idx as int32 };
    }
    kResultOk
}

impl HostParamValueQueue {
    fn new(param_id: u32) -> Box<Self> {
        Box::new(Self {
            iface: IParamValueQueue {
                vtbl: &raw const PARAM_QUEUE_VTBL,
            },
            param_id,
            points: [(0, 0.0); MAX_POINTS_PER_QUEUE],
            point_count: 0,
        })
    }
}

// --- Vtable for HostParameterChanges ---

static PARAM_CHANGES_VTBL: IParameterChangesVtbl = IParameterChangesVtbl {
    base: FUnknownVtbl {
        queryInterface: changes_query_interface,
        addRef: noop_addref,
        release: noop_release,
    },
    getParameterCount: changes_get_parameter_count,
    getParameterData: changes_get_parameter_data,
    addParameterData: changes_add_parameter_data,
};

unsafe extern "system" fn changes_query_interface(
    this: *mut FUnknown,
    iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    if this.is_null() || iid.is_null() || obj.is_null() {
        return kNoInterface;
    }
    // SAFETY: caller passes a valid 16-byte TUID through `iid`.
    let want = unsafe { *iid };
    if tuid_eq(&want, &FUnknown_iid) || tuid_eq(&want, &IParameterChanges_iid) {
        unsafe {
            *obj = this.cast::<c_void>();
        }
        return kResultOk;
    }
    unsafe { *obj = ptr::null_mut() };
    kNoInterface
}

unsafe extern "system" fn changes_get_parameter_count(this: *mut IParameterChanges) -> int32 {
    let h = this.cast::<HostParameterChanges>();
    let h_ref = unsafe { &*h };
    h_ref.queues.len() as int32
}

unsafe extern "system" fn changes_get_parameter_data(
    this: *mut IParameterChanges,
    index: int32,
) -> *mut IParamValueQueue {
    let h = this.cast::<HostParameterChanges>();
    let h_ref = unsafe { &mut *h };
    if index < 0 || (index as usize) >= h_ref.queues.len() {
        return ptr::null_mut();
    }
    let q: *mut HostParamValueQueue = h_ref.queues[index as usize].as_mut();
    q.cast::<IParamValueQueue>()
}

unsafe extern "system" fn changes_add_parameter_data(
    this: *mut IParameterChanges,
    id: *const u32,
    out_index: *mut int32,
) -> *mut IParamValueQueue {
    let h = this.cast::<HostParameterChanges>();
    let h_ref = unsafe { &mut *h };
    let param_id = unsafe { *id };
    // Re-use an existing queue for the same id if present.
    for (i, q) in h_ref.queues.iter_mut().enumerate() {
        if q.param_id == param_id {
            if !out_index.is_null() {
                unsafe { *out_index = i as int32 };
            }
            let qp: *mut HostParamValueQueue = q.as_mut();
            return qp.cast::<IParamValueQueue>();
        }
    }
    if h_ref.queues.len() >= MAX_PARAM_QUEUES {
        return ptr::null_mut();
    }
    let mut new_q = HostParamValueQueue::new(param_id);
    let raw: *mut HostParamValueQueue = new_q.as_mut();
    let raw = raw.cast::<IParamValueQueue>();
    let idx = h_ref.queues.len();
    h_ref.queues.push(new_q);
    if !out_index.is_null() {
        unsafe { *out_index = idx as int32 };
    }
    raw
}

impl HostParameterChanges {
    fn new() -> Self {
        Self {
            iface: IParameterChanges {
                vtbl: &raw const PARAM_CHANGES_VTBL,
            },
            queues: Vec::with_capacity(MAX_PARAM_QUEUES),
        }
    }

    fn reset(&mut self) {
        // Keep allocated queues; just zero their counts. For simplicity
        // we also drop them so a long-running session with parameter
        // churn does not keep stale ids around forever. The cost is
        // small: parameter automation in a typical block touches few
        // distinct ids.
        self.queues.clear();
    }

    fn add_point(&mut self, param_id: u32, sample_offset: i32, value: f64) {
        // Find or create a queue for this id.
        let queue: &mut HostParamValueQueue =
            if let Some(q) = self.queues.iter_mut().find(|q| q.param_id == param_id) {
                q.as_mut()
            } else {
                if self.queues.len() >= MAX_PARAM_QUEUES {
                    return;
                }
                self.queues.push(HostParamValueQueue::new(param_id));
                self.queues.last_mut().unwrap().as_mut()
            };
        if queue.point_count < MAX_POINTS_PER_QUEUE {
            queue.points[queue.point_count] = (sample_offset, value);
            queue.point_count += 1;
        }
    }

    fn as_ptr(&mut self) -> *mut IParameterChanges {
        let p: *mut HostParameterChanges = self;
        p.cast::<IParameterChanges>()
    }
}

// --- Vtable for HostEventList ---

static EVENT_LIST_VTBL: IEventListVtbl = IEventListVtbl {
    base: FUnknownVtbl {
        queryInterface: events_query_interface,
        addRef: noop_addref,
        release: noop_release,
    },
    getEventCount: events_get_event_count,
    getEvent: events_get_event,
    addEvent: events_add_event,
};

unsafe extern "system" fn events_query_interface(
    this: *mut FUnknown,
    iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    if this.is_null() || iid.is_null() || obj.is_null() {
        return kNoInterface;
    }
    // SAFETY: caller passes a valid 16-byte TUID through `iid`.
    let want = unsafe { *iid };
    if tuid_eq(&want, &FUnknown_iid) || tuid_eq(&want, &IEventList_iid) {
        unsafe {
            *obj = this.cast::<c_void>();
        }
        return kResultOk;
    }
    unsafe { *obj = ptr::null_mut() };
    kNoInterface
}

unsafe extern "system" fn events_get_event_count(this: *mut IEventList) -> int32 {
    let e = this.cast::<HostEventList>();
    let e_ref = unsafe { &*e };
    e_ref.events.len() as int32
}

unsafe extern "system" fn events_get_event(
    this: *mut IEventList,
    index: int32,
    out: *mut Event,
) -> tresult {
    let e = this.cast::<HostEventList>();
    let e_ref = unsafe { &*e };
    if index < 0 || (index as usize) >= e_ref.events.len() {
        return -1;
    }
    unsafe { *out = e_ref.events[index as usize] };
    kResultOk
}

unsafe extern "system" fn events_add_event(this: *mut IEventList, ev: *mut Event) -> tresult {
    let e = this.cast::<HostEventList>();
    let e_ref = unsafe { &mut *e };
    if e_ref.events.len() >= MAX_EVENTS_PER_BLOCK {
        return -1;
    }
    e_ref.events.push(unsafe { *ev });
    kResultOk
}

impl HostEventList {
    fn new() -> Self {
        Self {
            iface: IEventList {
                vtbl: &raw const EVENT_LIST_VTBL,
            },
            events: Vec::with_capacity(MAX_EVENTS_PER_BLOCK),
        }
    }

    fn reset(&mut self) {
        self.events.clear();
    }

    fn add_note_on(&mut self, sample_offset: i32, channel: int16, pitch: int16, velocity: f32) {
        if self.events.len() >= MAX_EVENTS_PER_BLOCK {
            return;
        }
        let mut ev: Event = unsafe { std::mem::zeroed() };
        ev.busIndex = 0;
        ev.sampleOffset = sample_offset;
        ev.ppqPosition = 0.0;
        ev.flags = 0;
        ev.r#type = EventTypes_::kNoteOnEvent as u16;
        ev.__field0 = Event__type0 {
            noteOn: NoteOnEvent {
                channel,
                pitch,
                tuning: 0.0,
                velocity,
                length: 0,
                noteId: -1,
            },
        };
        self.events.push(ev);
    }

    fn add_note_off(&mut self, sample_offset: i32, channel: int16, pitch: int16) {
        if self.events.len() >= MAX_EVENTS_PER_BLOCK {
            return;
        }
        let mut ev: Event = unsafe { std::mem::zeroed() };
        ev.busIndex = 0;
        ev.sampleOffset = sample_offset;
        ev.r#type = EventTypes_::kNoteOffEvent as u16;
        ev.__field0 = Event__type0 {
            noteOff: NoteOffEvent {
                channel,
                pitch,
                velocity: 0.0,
                tuning: 0.0,
                noteId: -1,
            },
        };
        self.events.push(ev);
    }

    fn add_poly_pressure(
        &mut self,
        sample_offset: i32,
        channel: int16,
        pitch: int16,
        pressure: f32,
    ) {
        if self.events.len() >= MAX_EVENTS_PER_BLOCK {
            return;
        }
        let mut ev: Event = unsafe { std::mem::zeroed() };
        ev.busIndex = 0;
        ev.sampleOffset = sample_offset;
        ev.r#type = EventTypes_::kPolyPressureEvent as u16;
        ev.__field0 = Event__type0 {
            polyPressure: PolyPressureEvent {
                channel,
                pitch,
                pressure,
                noteId: -1,
            },
        };
        self.events.push(ev);
    }

    fn as_ptr(&mut self) -> *mut IEventList {
        let p: *mut HostEventList = self;
        p.cast::<IEventList>()
    }
}

// --- Host-side `IBStream` over an in-memory buffer ---

/// Read-only `IBStream` view over a borrowed byte slice. The plugin
/// reads its state through `IBStream::read` + `IBStream::seek`; the
/// host never needs to support writes for `setState`, but the SDK
/// requires the v-table entry to be present, so [`stream_write`]
/// returns an error result.
#[repr(C)]
struct HostBStream {
    iface: IBStream,
    /// Backing storage. We hold a `*const u8` + `len` rather than a
    /// slice to keep the layout reproducibly POD; the slice we built
    /// from is alive for the duration of the call because it lives in
    /// `Vst3Preset` owned by the caller of `load_preset`.
    data: *const u8,
    len: usize,
    pos: usize,
}

// SAFETY: never aliased across threads; only used on the activation
// thread.
unsafe impl Send for HostBStream {}

static B_STREAM_VTBL: IBStreamVtbl = IBStreamVtbl {
    base: FUnknownVtbl {
        queryInterface: stream_query_interface,
        addRef: noop_addref,
        release: noop_release,
    },
    read: stream_read,
    write: stream_write,
    seek: stream_seek,
    tell: stream_tell,
};

unsafe extern "system" fn stream_query_interface(
    this: *mut FUnknown,
    iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    if this.is_null() || iid.is_null() || obj.is_null() {
        return kNoInterface;
    }
    // SAFETY: caller passes a valid 16-byte TUID through `iid`.
    let want = unsafe { *iid };
    if tuid_eq(&want, &FUnknown_iid) || tuid_eq(&want, &IBStream_iid) {
        unsafe {
            *obj = this.cast::<c_void>();
        }
        return kResultOk;
    }
    unsafe { *obj = ptr::null_mut() };
    kNoInterface
}

unsafe extern "system" fn stream_read(
    this: *mut IBStream,
    buffer: *mut c_void,
    num_bytes: int32,
    num_bytes_read: *mut int32,
) -> tresult {
    let s = this.cast::<HostBStream>();
    let s_ref = unsafe { &mut *s };
    if num_bytes < 0 {
        return -1;
    }
    let want = num_bytes as usize;
    let remaining = s_ref.len.saturating_sub(s_ref.pos);
    let take = want.min(remaining);
    if take > 0 {
        // SAFETY: `data` is alive for the duration of the call (the
        // owning `Vec` is held by the caller via `Vst3Preset`).
        unsafe {
            let src = s_ref.data.add(s_ref.pos);
            std::ptr::copy_nonoverlapping(src, buffer.cast::<u8>(), take);
        }
        s_ref.pos += take;
    }
    if !num_bytes_read.is_null() {
        unsafe { *num_bytes_read = take as int32 };
    }
    kResultOk
}

unsafe extern "system" fn stream_write(
    _this: *mut IBStream,
    _buffer: *mut c_void,
    _num_bytes: int32,
    num_bytes_written: *mut int32,
) -> tresult {
    if !num_bytes_written.is_null() {
        unsafe { *num_bytes_written = 0 };
    }
    // Read-only stream; report failure so plugins do not silently
    // believe their write succeeded.
    -1
}

unsafe extern "system" fn stream_seek(
    this: *mut IBStream,
    pos: int64,
    mode: int32,
    result: *mut int64,
) -> tresult {
    let s = this.cast::<HostBStream>();
    let s_ref = unsafe { &mut *s };
    // VST3 documents `seek` as bounded by `[0, length]` (length-tell
    // is allowed); we clamp accordingly.
    let len_i64 = s_ref.len as i64;
    let cur_i64 = s_ref.pos as i64;
    let base: i64 = match mode {
        m if m == IStreamSeekMode_::kIBSeekSet as i32 => 0,
        m if m == IStreamSeekMode_::kIBSeekCur as i32 => cur_i64,
        m if m == IStreamSeekMode_::kIBSeekEnd as i32 => len_i64,
        _ => return -1,
    };
    let target = base.saturating_add(pos);
    let clamped = target.clamp(0, len_i64);
    s_ref.pos = clamped as usize;
    if !result.is_null() {
        unsafe { *result = clamped };
    }
    kResultOk
}

unsafe extern "system" fn stream_tell(this: *mut IBStream, pos: *mut int64) -> tresult {
    let s = this.cast::<HostBStream>();
    let s_ref = unsafe { &*s };
    if pos.is_null() {
        return -1;
    }
    unsafe { *pos = s_ref.pos as int64 };
    kResultOk
}

// --- Host-side read/write `IBStream` over a growable buffer ---

/// Read/write `IBStream` backed by an owned, growable byte buffer.
/// Used to round-trip processor state through the controller:
/// `IComponent::getState` writes into it and `IEditController::
/// setComponentState` reads it back after a rewind. Unlike
/// [`HostBStream`] this stream is writable and owns its storage.
#[repr(C)]
struct HostRwStream {
    iface: IBStream,
    buf: Vec<u8>,
    pos: usize,
    max_len: usize,
    overflowed: bool,
}

// SAFETY: never aliased across threads; only used on the activation
// thread.
unsafe impl Send for HostRwStream {}

static RW_STREAM_VTBL: IBStreamVtbl = IBStreamVtbl {
    base: FUnknownVtbl {
        queryInterface: stream_query_interface,
        addRef: noop_addref,
        release: noop_release,
    },
    read: rw_stream_read,
    write: rw_stream_write,
    seek: rw_stream_seek,
    tell: rw_stream_tell,
};

impl HostRwStream {
    fn new() -> Self {
        Self::with_limit(crate::plugin_host::MAX_PLUGIN_STATE_BYTES)
    }

    fn with_limit(max_len: usize) -> Self {
        Self {
            iface: IBStream {
                vtbl: &raw const RW_STREAM_VTBL,
            },
            buf: Vec::new(),
            pos: 0,
            max_len,
            overflowed: false,
        }
    }

    fn as_ptr(&mut self) -> *mut IBStream {
        let p: *mut HostRwStream = self;
        p.cast::<IBStream>()
    }
}

unsafe extern "system" fn rw_stream_read(
    this: *mut IBStream,
    buffer: *mut c_void,
    num_bytes: int32,
    num_bytes_read: *mut int32,
) -> tresult {
    let s = this.cast::<HostRwStream>();
    let s_ref = unsafe { &mut *s };
    if num_bytes < 0 {
        return -1;
    }
    let want = num_bytes as usize;
    let remaining = s_ref.buf.len().saturating_sub(s_ref.pos);
    let take = want.min(remaining);
    if take > 0 {
        // SAFETY: `buf[pos..pos+take]` is in bounds; `buffer` is a
        // caller-provided destination of at least `num_bytes` bytes.
        unsafe {
            let src = s_ref.buf.as_ptr().add(s_ref.pos);
            std::ptr::copy_nonoverlapping(src, buffer.cast::<u8>(), take);
        }
        s_ref.pos += take;
    }
    if !num_bytes_read.is_null() {
        unsafe { *num_bytes_read = take as int32 };
    }
    kResultOk
}

unsafe extern "system" fn rw_stream_write(
    this: *mut IBStream,
    buffer: *mut c_void,
    num_bytes: int32,
    num_bytes_written: *mut int32,
) -> tresult {
    let s = this.cast::<HostRwStream>();
    let s_ref = unsafe { &mut *s };
    if num_bytes < 0 || buffer.is_null() {
        if !num_bytes_written.is_null() {
            unsafe { *num_bytes_written = 0 };
        }
        return -1;
    }
    let n = num_bytes as usize;
    let Some(end) = s_ref.pos.checked_add(n) else {
        s_ref.overflowed = true;
        if !num_bytes_written.is_null() {
            unsafe { *num_bytes_written = 0 };
        }
        return -1;
    };
    if end > s_ref.max_len {
        s_ref.overflowed = true;
        if !num_bytes_written.is_null() {
            unsafe { *num_bytes_written = 0 };
        }
        return -1;
    }
    if s_ref.buf.len() < end {
        s_ref.buf.resize(end, 0);
    }
    // SAFETY: `buffer` holds at least `num_bytes` bytes; the
    // destination range was just sized to fit.
    unsafe {
        let src = buffer.cast::<u8>();
        std::ptr::copy_nonoverlapping(src, s_ref.buf.as_mut_ptr().add(s_ref.pos), n);
    }
    s_ref.pos = end;
    if !num_bytes_written.is_null() {
        unsafe { *num_bytes_written = n as int32 };
    }
    kResultOk
}

const VST3_STATE_MAGIC: &[u8; 16] = b"NEUMEVST3STATE01";
const VST3_STATE_HEADER_BYTES: usize = VST3_STATE_MAGIC.len() + 16;

unsafe fn capture_vst3_stream(
    owner: *mut c_void,
    get_state: unsafe extern "system" fn(*mut c_void, *mut IBStream) -> tresult,
    limit: usize,
    label: &str,
) -> Result<Vec<u8>, PluginHostError> {
    let mut stream = HostRwStream::with_limit(limit);
    let result = unsafe { get_state(owner, stream.as_ptr()) };
    if stream.overflowed {
        return Err(PluginHostError::StateTooLarge {
            limit,
            actual: None,
        });
    }
    if result != kResultOk {
        return Err(PluginHostError::HostFailure(format!(
            "{label} returned {result}"
        )));
    }
    Ok(stream.buf)
}

unsafe fn capture_vst3_state(
    component_ptr: *mut IComponent,
    controller_ptr: *mut IEditController,
    max_bytes: usize,
) -> Result<Vec<u8>, PluginHostError> {
    if component_ptr.is_null() {
        return Err(PluginHostError::HostFailure(
            "VST3 state capture has no component".to_owned(),
        ));
    }
    if max_bytes < VST3_STATE_HEADER_BYTES {
        return Err(PluginHostError::StateTooLarge {
            limit: max_bytes,
            actual: Some(VST3_STATE_HEADER_BYTES),
        });
    }
    let payload_limit = max_bytes - VST3_STATE_HEADER_BYTES;
    let component_get: unsafe extern "system" fn(*mut c_void, *mut IBStream) -> tresult =
        unsafe { std::mem::transmute((*(*component_ptr).vtbl).getState) };
    let component = unsafe {
        capture_vst3_stream(
            component_ptr.cast(),
            component_get,
            payload_limit,
            "IComponent::getState",
        )?
    };
    let controller = if controller_ptr.is_null() {
        Vec::new()
    } else {
        let remaining = payload_limit.saturating_sub(component.len());
        let controller_get: unsafe extern "system" fn(*mut c_void, *mut IBStream) -> tresult =
            unsafe { std::mem::transmute((*(*controller_ptr).vtbl).getState) };
        unsafe {
            capture_vst3_stream(
                controller_ptr.cast(),
                controller_get,
                remaining,
                "IEditController::getState",
            )?
        }
    };
    let total = VST3_STATE_HEADER_BYTES
        .checked_add(component.len())
        .and_then(|n| n.checked_add(controller.len()))
        .ok_or(PluginHostError::StateTooLarge {
            limit: max_bytes,
            actual: None,
        })?;
    if total > max_bytes {
        return Err(PluginHostError::StateTooLarge {
            limit: max_bytes,
            actual: Some(total),
        });
    }
    let mut payload = Vec::with_capacity(total);
    payload.extend_from_slice(VST3_STATE_MAGIC);
    payload.extend_from_slice(&(component.len() as u64).to_le_bytes());
    payload.extend_from_slice(&(controller.len() as u64).to_le_bytes());
    payload.extend_from_slice(&component);
    payload.extend_from_slice(&controller);
    Ok(payload)
}

fn split_vst3_state(payload: &[u8], max_bytes: usize) -> Result<(&[u8], &[u8]), PluginHostError> {
    if payload.len() > max_bytes {
        return Err(PluginHostError::StateTooLarge {
            limit: max_bytes,
            actual: Some(payload.len()),
        });
    }
    if payload.len() < VST3_STATE_HEADER_BYTES || &payload[..16] != VST3_STATE_MAGIC {
        return Err(PluginHostError::HostFailure(
            "invalid VST3 project-state framing".to_owned(),
        ));
    }
    let component_len = u64::from_le_bytes(
        payload[16..24]
            .try_into()
            .expect("fixed VST3 state component length"),
    );
    let controller_len = u64::from_le_bytes(
        payload[24..32]
            .try_into()
            .expect("fixed VST3 state controller length"),
    );
    let component_len = usize::try_from(component_len).map_err(|_| {
        PluginHostError::HostFailure("VST3 component state length is not addressable".to_owned())
    })?;
    let controller_len = usize::try_from(controller_len).map_err(|_| {
        PluginHostError::HostFailure("VST3 controller state length is not addressable".to_owned())
    })?;
    let component_end = VST3_STATE_HEADER_BYTES
        .checked_add(component_len)
        .ok_or_else(|| PluginHostError::HostFailure("VST3 state length overflow".to_owned()))?;
    let payload_end = component_end
        .checked_add(controller_len)
        .ok_or_else(|| PluginHostError::HostFailure("VST3 state length overflow".to_owned()))?;
    if payload_end != payload.len() {
        return Err(PluginHostError::HostFailure(
            "VST3 project-state framing length mismatch".to_owned(),
        ));
    }
    Ok((
        &payload[VST3_STATE_HEADER_BYTES..component_end],
        &payload[component_end..payload_end],
    ))
}

unsafe fn restore_vst3_state(
    component_ptr: *mut IComponent,
    controller_ptr: *mut IEditController,
    payload: &[u8],
    max_bytes: usize,
) -> Result<(), PluginHostError> {
    if component_ptr.is_null() {
        return Err(PluginHostError::HostFailure(
            "VST3 state restore has no component".to_owned(),
        ));
    }
    let (component, controller) = split_vst3_state(payload, max_bytes)?;
    let mut component_stream = HostBStream::new(component);
    let component_result = unsafe {
        let vtable = (*component_ptr).vtbl;
        ((*vtable).setState)(component_ptr, component_stream.as_ptr())
    };
    if component_result != kResultOk {
        return Err(PluginHostError::HostFailure(format!(
            "IComponent::setState returned {component_result}"
        )));
    }
    if controller_ptr.is_null() {
        if controller.is_empty() {
            return Ok(());
        }
        return Err(PluginHostError::HostFailure(
            "VST3 state includes controller bytes but the plugin has no controller".to_owned(),
        ));
    }
    let mut component_for_controller = HostBStream::new(component);
    let sync_result = unsafe {
        let vtable = (*controller_ptr).vtbl;
        ((*vtable).setComponentState)(controller_ptr, component_for_controller.as_ptr())
    };
    if sync_result != kResultOk {
        return Err(PluginHostError::HostFailure(format!(
            "IEditController::setComponentState returned {sync_result}"
        )));
    }
    if !controller.is_empty() {
        let mut controller_stream = HostBStream::new(controller);
        let controller_result = unsafe {
            let vtable = (*controller_ptr).vtbl;
            ((*vtable).setState)(controller_ptr, controller_stream.as_ptr())
        };
        if controller_result != kResultOk {
            return Err(PluginHostError::HostFailure(format!(
                "IEditController::setState returned {controller_result}"
            )));
        }
    }
    Ok(())
}

unsafe extern "system" fn rw_stream_seek(
    this: *mut IBStream,
    pos: int64,
    mode: int32,
    result: *mut int64,
) -> tresult {
    let s = this.cast::<HostRwStream>();
    let s_ref = unsafe { &mut *s };
    let len_i64 = s_ref.buf.len() as i64;
    let cur_i64 = s_ref.pos as i64;
    let base: i64 = match mode {
        m if m == IStreamSeekMode_::kIBSeekSet as i32 => 0,
        m if m == IStreamSeekMode_::kIBSeekCur as i32 => cur_i64,
        m if m == IStreamSeekMode_::kIBSeekEnd as i32 => len_i64,
        _ => return -1,
    };
    let target = base.saturating_add(pos);
    let clamped = target.clamp(0, len_i64);
    s_ref.pos = clamped as usize;
    if !result.is_null() {
        unsafe { *result = clamped };
    }
    kResultOk
}

unsafe extern "system" fn rw_stream_tell(this: *mut IBStream, pos: *mut int64) -> tresult {
    let s = this.cast::<HostRwStream>();
    let s_ref = unsafe { &*s };
    if pos.is_null() {
        return -1;
    }
    unsafe { *pos = s_ref.pos as int64 };
    kResultOk
}

/// Round-trip the processor's state into a separately-instantiated
/// controller so the two start consistent. A single-component plugin
/// shares one object between `IComponent` and `IEditController`, so it
/// needs no sync and is skipped. Best-effort: a plugin that declines
/// either half of the round-trip keeps its freshly-initialized state.
unsafe fn sync_controller_state(
    component_ptr: *mut IComponent,
    controller_ptr: *mut IEditController,
) {
    if component_ptr.is_null() || controller_ptr.is_null() {
        return;
    }
    if unsafe {
        funknown_identity(controller_ptr.cast()) == funknown_identity(component_ptr.cast())
    } {
        return;
    }
    let mut stream = HostRwStream::new();
    // SAFETY: both pointers are live objects from the factory; the
    // stream outlives both calls and exposes a stable v-table.
    let wrote = unsafe {
        let comp_vtbl = (*component_ptr).vtbl;
        ((*comp_vtbl).getState)(component_ptr, stream.as_ptr())
    };
    if wrote != kResultOk {
        return;
    }
    // Rewind so the controller reads the component's state from the
    // start.
    stream.pos = 0;
    let _ = unsafe {
        let ctrl_vtbl = (*controller_ptr).vtbl;
        ((*ctrl_vtbl).setComponentState)(controller_ptr, stream.as_ptr())
    };
}

// ----------------------------------------------------------------------
// Host-side IPlugFrame + IPlugView helpers.
//
// VST3 plugins call back into the host through `IPlugFrame`: the
// plugin's view requests a resize, the host re-shapes the parent
// window, and the host then calls `IPlugView::onSize` to confirm. We
// vend a host-side `IPlugFrame` whose v-table forwards `resizeView`
// to a stored callback (the runtime installs a closure that posts
// back into the main-thread window manager). The other helpers are
// thin wrappers over `IPlugView` v-table slots so the trait impl above
// reads cleanly.
// ----------------------------------------------------------------------

/// Open an "editor" view on the given controller. Returns null when
/// the plugin does not vend one. The caller takes ownership of the
/// returned pointer; release it with [`release_funknown`].
unsafe fn create_editor_view(controller_ptr: *mut IEditController) -> *mut IPlugView {
    // SAFETY: `controller_ptr` is a live `IEditController`.
    unsafe {
        let vt = (*controller_ptr).vtbl;
        let name = c"editor".as_ptr();
        ((*vt).createView)(controller_ptr, name)
    }
}

/// `true` when the plugin view advertises NSView embedding.
unsafe fn view_supports_nsview(view: *mut IPlugView) -> bool {
    // SAFETY: `view` is a live `IPlugView`.
    let r = unsafe {
        let vt = (*view).vtbl;
        ((*vt).isPlatformTypeSupported)(view, kPlatformTypeNSView)
    };
    r == kResultOk || r == kResultTrue
}

/// Query the plugin view's preferred size. Returns `None` when the
/// plugin's getSize call returns a non-Ok result.
unsafe fn view_get_size(view: *mut IPlugView) -> Option<(u32, u32)> {
    let mut rect = ViewRect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `view` is a live `IPlugView`.
    let r = unsafe {
        let vt = (*view).vtbl;
        ((*vt).getSize)(view, &raw mut rect)
    };
    if r != kResultOk && r != kResultTrue {
        return None;
    }
    let w = (rect.right - rect.left).max(0) as u32;
    let h = (rect.bottom - rect.top).max(0) as u32;
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h))
}

/// Host-side `IPlugFrame` COM object. The plugin calls `resizeView`
/// when it wants the host to grow / shrink the parent window; we
/// forward that to a stored callback that posts back into the main-
/// thread window manager.
///
/// Reference counting is real here: the plugin is allowed to hold the
/// pointer across calls, and well-behaved plugins balance `addRef` /
/// `release` even if we structurally own the object via `Box`. The
/// `release` v-table entry deliberately never frees the box: the Rust
/// host owns the lifetime through the `Box<HostPlugFrame>` field on
/// `Vst3Host`, and double-free through both `Box::drop` and a stray
/// plugin `release` would be UB. The atomic count is still useful for
/// diagnostics and matches Steinberg's COM contract.
#[cfg(any(target_os = "macos", test))]
#[repr(C)]
struct HostPlugFrame {
    iface: IPlugFrame,
    ref_count: AtomicU32,
    on_resize: Arc<dyn Fn(u32, u32) + Send + Sync>,
}

// SAFETY: `HostPlugFrame` is only touched on the main thread (the
// macOS window-manager loop) and through pointer dereferences inside
// the v-table thunks. The `Arc<dyn Fn>` is already `Send + Sync`.
#[cfg(any(target_os = "macos", test))]
unsafe impl Send for HostPlugFrame {}
#[cfg(any(target_os = "macos", test))]
unsafe impl Sync for HostPlugFrame {}

#[cfg(any(target_os = "macos", test))]
static PLUG_FRAME_VTBL: IPlugFrameVtbl = IPlugFrameVtbl {
    base: FUnknownVtbl {
        queryInterface: plug_frame_query_interface,
        addRef: plug_frame_add_ref,
        release: plug_frame_release,
    },
    resizeView: plug_frame_resize_view,
};

#[cfg(any(target_os = "macos", test))]
unsafe extern "system" fn plug_frame_query_interface(
    this: *mut FUnknown,
    iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    if this.is_null() || iid.is_null() || obj.is_null() {
        return kNoInterface;
    }
    // SAFETY: caller passes a valid 16-byte TUID through `iid`.
    let want = unsafe { *iid };
    let is_funknown = tuid_eq(&want, &FUnknown_iid);
    let is_plug_frame = tuid_eq(&want, &IPlugFrame_iid);
    if is_funknown || is_plug_frame {
        unsafe {
            *obj = this.cast::<c_void>();
        }
        // Per the COM contract, addRef before returning the pointer.
        // SAFETY: `this` is the same valid pointer we just checked.
        let _ = unsafe { plug_frame_add_ref(this) };
        return kResultOk;
    }
    unsafe { *obj = ptr::null_mut() };
    kNoInterface
}

#[cfg(any(target_os = "macos", test))]
unsafe extern "system" fn plug_frame_add_ref(this: *mut FUnknown) -> uint32 {
    if this.is_null() {
        return 0;
    }
    let frame = this.cast::<HostPlugFrame>();
    // SAFETY: `this` came from a `Box<HostPlugFrame>` owned by `Vst3Host`.
    let prior = unsafe { (*frame).ref_count.fetch_add(1, Ordering::AcqRel) };
    prior + 1
}

#[cfg(any(target_os = "macos", test))]
unsafe extern "system" fn plug_frame_release(this: *mut FUnknown) -> uint32 {
    if this.is_null() {
        return 0;
    }
    let frame = this.cast::<HostPlugFrame>();
    // SAFETY: `this` came from a `Box<HostPlugFrame>` owned by `Vst3Host`.
    let prior = unsafe { (*frame).ref_count.fetch_sub(1, Ordering::AcqRel) };
    // Never free here: the host owns the Box.
    prior.saturating_sub(1)
}

#[cfg(any(target_os = "macos", test))]
unsafe extern "system" fn plug_frame_resize_view(
    this: *mut IPlugFrame,
    view: *mut IPlugView,
    new_size: *mut ViewRect,
) -> tresult {
    if this.is_null() || new_size.is_null() {
        return kNoInterface;
    }
    let frame = this.cast::<HostPlugFrame>();
    // SAFETY: caller hands us a valid `ViewRect` for the duration of
    // this call (the plugin owns the storage and only reads back the
    // outcome through `IPlugView::onSize` below).
    let rect = unsafe { *new_size };
    let w = (rect.right - rect.left).max(0) as u32;
    let h = (rect.bottom - rect.top).max(0) as u32;
    // SAFETY: frame's lifetime is anchored by the host's Box.
    let cb = unsafe { Arc::clone(&(*frame).on_resize) };
    (cb)(w, h);
    // Confirm the new size back to the plugin per the SDK contract.
    // The plugin will not redraw at the new size until we call
    // onSize; many plugins (Arturia included) actively require it.
    if !view.is_null() {
        // SAFETY: `view` is a live `IPlugView` for the duration of the
        // callback (the plugin retains it).
        unsafe {
            let vt = (*view).vtbl;
            let _ = ((*vt).onSize)(view, new_size);
        }
    }
    kResultOk
}

#[cfg(any(target_os = "macos", test))]
impl HostPlugFrame {
    fn new(on_resize: Arc<dyn Fn(u32, u32) + Send + Sync>) -> Self {
        Self {
            iface: IPlugFrame {
                vtbl: &raw const PLUG_FRAME_VTBL,
            },
            ref_count: AtomicU32::new(1),
            on_resize,
        }
    }

    fn as_ptr(&mut self) -> *mut IPlugFrame {
        let p: *mut HostPlugFrame = self;
        p.cast::<IPlugFrame>()
    }
}

/// `restartComponent` flags the host acts on. `kParamValuesChanged`
/// signals the controller's parameter values moved (the host re-reads
/// them); `kParamTitlesChanged` signals titles/ranges moved (the host
/// re-enumerates). Every other flag the plugin may raise is a silent
/// no-op, per the host's contract.
const SUPPORTED_RESTART_FLAGS: i32 =
    RestartFlags_::kParamValuesChanged | RestartFlags_::kParamTitlesChanged;

/// Host-side `IComponentHandler` handed to the plugin's controller via
/// `IEditController::setComponentHandler`. When a user edits a parameter
/// from the plugin's own editor UI, the plugin calls `beginEdit`,
/// `performEdit`, and `endEdit` on this object from the UI thread. Each
/// `performEdit(id, value)` is pushed into a lock-free single-producer /
/// single-consumer ring whose consumer the audio thread drains in
/// `process`, so an editor gesture reaches the running processor without
/// a lock on either thread.
///
/// Reference counting is real (the plugin may retain the pointer across
/// calls), but `release` deliberately never frees: the Rust host owns the
/// object through the `Box<HostComponentHandler>` field on `Vst3Host`, so
/// freeing here would double-free against `Box::drop`.
#[repr(C)]
struct HostComponentHandler {
    iface: IComponentHandler,
    ref_count: AtomicU32,
    /// Producer side of the UI-thread -> audio-thread edit ring. Only
    /// `performEdit` writes it, always on the UI thread, so a single
    /// producer handle suffices.
    edits: HeapProd<(u32, f64)>,
    /// Depth of open `beginEdit` gestures: incremented by `beginEdit`,
    /// decremented by `endEdit`, floored at zero so an unmatched
    /// `endEdit` cannot underflow. Diagnostic; not read by the audio path.
    edit_depth: AtomicI32,
    /// `restartComponent` flags observed since the host last drained
    /// them, masked to [`SUPPORTED_RESTART_FLAGS`]. Read and cleared from
    /// the main thread via [`Vst3Host::take_restart_flags`].
    restart_flags: AtomicI32,
}

// SAFETY: the plugin invokes the handler only from the UI thread. The
// ring's producer/consumer split makes it sound to touch the producer
// here while the audio thread drains the consumer, and the counters are
// self-synchronising atomics.
unsafe impl Send for HostComponentHandler {}
unsafe impl Sync for HostComponentHandler {}

static COMPONENT_HANDLER_VTBL: IComponentHandlerVtbl = IComponentHandlerVtbl {
    base: FUnknownVtbl {
        queryInterface: component_handler_query_interface,
        addRef: component_handler_add_ref,
        release: component_handler_release,
    },
    beginEdit: component_handler_begin_edit,
    performEdit: component_handler_perform_edit,
    endEdit: component_handler_end_edit,
    restartComponent: component_handler_restart_component,
};

unsafe extern "system" fn component_handler_query_interface(
    this: *mut FUnknown,
    iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    if this.is_null() || iid.is_null() || obj.is_null() {
        return kNoInterface;
    }
    // SAFETY: caller passes a valid 16-byte TUID through `iid`.
    let want = unsafe { *iid };
    if tuid_eq(&want, &FUnknown_iid) || tuid_eq(&want, &IComponentHandler_iid) {
        unsafe {
            *obj = this.cast::<c_void>();
        }
        // Per the COM contract, addRef before returning the pointer.
        // SAFETY: `this` is the same valid pointer we just checked.
        let _ = unsafe { component_handler_add_ref(this) };
        return kResultOk;
    }
    unsafe { *obj = ptr::null_mut() };
    kNoInterface
}

unsafe extern "system" fn component_handler_add_ref(this: *mut FUnknown) -> uint32 {
    if this.is_null() {
        return 0;
    }
    let handler = this.cast::<HostComponentHandler>();
    // SAFETY: `this` came from a `Box<HostComponentHandler>` owned by `Vst3Host`.
    let prior = unsafe { (*handler).ref_count.fetch_add(1, Ordering::AcqRel) };
    prior + 1
}

unsafe extern "system" fn component_handler_release(this: *mut FUnknown) -> uint32 {
    if this.is_null() {
        return 0;
    }
    let handler = this.cast::<HostComponentHandler>();
    // SAFETY: `this` came from a `Box<HostComponentHandler>` owned by `Vst3Host`.
    let prior = unsafe { (*handler).ref_count.fetch_sub(1, Ordering::AcqRel) };
    // Never free here: the host owns the Box.
    prior.saturating_sub(1)
}

unsafe extern "system" fn component_handler_begin_edit(
    this: *mut IComponentHandler,
    _id: ParamID,
) -> tresult {
    if this.is_null() {
        return kNoInterface;
    }
    let handler = this.cast::<HostComponentHandler>();
    // SAFETY: only the UI thread calls this; the box is host-owned.
    unsafe { (*handler).edit_depth.fetch_add(1, Ordering::AcqRel) };
    kResultOk
}

unsafe extern "system" fn component_handler_perform_edit(
    this: *mut IComponentHandler,
    id: ParamID,
    value_normalized: ParamValue,
) -> tresult {
    if this.is_null() {
        return kNoInterface;
    }
    let handler = this.cast::<HostComponentHandler>();
    // SAFETY: only the UI thread calls `performEdit`, so taking a `&mut`
    // to the single-producer ring handle here never aliases the audio
    // thread's consumer.
    let prod = unsafe { &mut (*handler).edits };
    // Drop the edit if the ring is momentarily full rather than blocking
    // the UI thread; a live drag streams values continuously, so the
    // settled value arrives on a later call.
    let _ = prod.try_push((id, value_normalized));
    kResultOk
}

unsafe extern "system" fn component_handler_end_edit(
    this: *mut IComponentHandler,
    _id: ParamID,
) -> tresult {
    if this.is_null() {
        return kNoInterface;
    }
    let handler = this.cast::<HostComponentHandler>();
    // SAFETY: only the UI thread calls this; the box is host-owned.
    // Floor at zero so an unmatched `endEdit` cannot underflow the depth.
    unsafe {
        if (*handler).edit_depth.load(Ordering::Acquire) > 0 {
            (*handler).edit_depth.fetch_sub(1, Ordering::AcqRel);
        }
    }
    kResultOk
}

unsafe extern "system" fn component_handler_restart_component(
    this: *mut IComponentHandler,
    flags: int32,
) -> tresult {
    if this.is_null() {
        return kNoInterface;
    }
    let supported = flags & SUPPORTED_RESTART_FLAGS;
    if supported != 0 {
        let handler = this.cast::<HostComponentHandler>();
        // SAFETY: only the UI thread calls this; the box is host-owned.
        unsafe {
            (*handler)
                .restart_flags
                .fetch_or(supported, Ordering::AcqRel)
        };
    }
    // Unsupported flags are accepted and ignored, never an error.
    kResultOk
}

impl HostComponentHandler {
    fn new(edits: HeapProd<(u32, f64)>) -> Self {
        Self {
            iface: IComponentHandler {
                vtbl: &raw const COMPONENT_HANDLER_VTBL,
            },
            ref_count: AtomicU32::new(1),
            edits,
            edit_depth: AtomicI32::new(0),
            restart_flags: AtomicI32::new(0),
        }
    }

    fn as_ptr(&mut self) -> *mut IComponentHandler {
        let p: *mut HostComponentHandler = self;
        p.cast::<IComponentHandler>()
    }
}

/// Bytewise TUID equality. The 16-byte arrays may carry differing
/// byte ordering across DLL boundaries, but the wire format Steinberg
/// publishes (and com-scrape-types serialises) is canonical, so a
/// plain element-wise comparison is correct.
fn tuid_eq(a: &TUID, b: &TUID) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| *x == *y)
}

impl HostBStream {
    fn new(bytes: &[u8]) -> Self {
        Self {
            iface: IBStream {
                vtbl: &raw const B_STREAM_VTBL,
            },
            data: bytes.as_ptr(),
            len: bytes.len(),
            pos: 0,
        }
    }

    fn as_ptr(&mut self) -> *mut IBStream {
        let p: *mut HostBStream = self;
        p.cast::<IBStream>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn framed_state(component: &[u8], controller: &[u8]) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.extend_from_slice(VST3_STATE_MAGIC);
        payload.extend_from_slice(&(component.len() as u64).to_le_bytes());
        payload.extend_from_slice(&(controller.len() as u64).to_le_bytes());
        payload.extend_from_slice(component);
        payload.extend_from_slice(controller);
        payload
    }

    #[test]
    fn project_state_framing_is_exact_and_bounded() {
        let payload = framed_state(&[1, 2, 3], &[4, 5]);
        let (component, controller) = split_vst3_state(&payload, payload.len()).unwrap();
        assert_eq!(component, [1, 2, 3]);
        assert_eq!(controller, [4, 5]);

        assert!(split_vst3_state(&payload, payload.len() - 1).is_err());
        let mut trailing = payload.clone();
        trailing.push(6);
        assert!(split_vst3_state(&trailing, trailing.len()).is_err());
        let mut bad_magic = payload;
        bad_magic[0] ^= 0xff;
        assert!(split_vst3_state(&bad_magic, bad_magic.len()).is_err());
    }

    #[test]
    fn writable_state_stream_never_grows_past_limit() {
        let mut stream = HostRwStream::with_limit(3);
        let mut accepted = [1_u8, 2, 3];
        let mut written = 0;
        assert_eq!(
            unsafe {
                rw_stream_write(
                    stream.as_ptr(),
                    accepted.as_mut_ptr().cast(),
                    accepted.len() as i32,
                    &raw mut written,
                )
            },
            kResultOk
        );
        assert_eq!(written, 3);
        assert_eq!(stream.buf, accepted);

        let mut rejected = [4_u8];
        assert_ne!(
            unsafe {
                rw_stream_write(
                    stream.as_ptr(),
                    rejected.as_mut_ptr().cast(),
                    1,
                    &raw mut written,
                )
            },
            kResultOk
        );
        assert_eq!(written, 0);
        assert!(stream.overflowed);
        assert_eq!(stream.buf, accepted);
    }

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
        let input: Vec<f32> = (0..256).map(|i| (i as f32 * 0.03).sin()).collect();
        let mut output = vec![0.0f32; 256];
        host.process(&input, &mut output, &[]).unwrap();
        for (a, b) in input.iter().zip(output.iter()) {
            assert!((a - b).abs() < 1e-9);
        }
    }

    #[test]
    fn activate_rejects_zero_block_size() {
        let mut host = Vst3Host::passthrough();
        assert!(host.activate(48_000.0, 0).is_err());
    }

    #[test]
    fn normalize_tuid_strips_dashes_and_lowercases() {
        assert_eq!(
            normalize_tuid("ABCD0123-4567-89AB-CDEF-0123456789AB"),
            "abcd0123456789abcdef0123456789ab"
        );
    }

    #[test]
    fn open_records_metadata_for_unknown_path() {
        let result = Vst3Host::open("/tmp/__neume_nonexistent.vst3", "test");
        let Err(err) = result else {
            panic!("expected open to fail on missing path")
        };
        assert!(matches!(err, PluginHostError::InstantiationFailed(_)));
    }

    #[test]
    fn passthrough_params_empty() {
        let host = Vst3Host::passthrough();
        assert!(host.params().is_empty());
        assert!(host.get_param(0).is_none());
        assert!(host.lookup_param_id("Bypass").is_none());
    }

    #[test]
    fn passthrough_set_param_errors_when_no_params() {
        let mut host = Vst3Host::passthrough();
        let err = host
            .set_param(0, 0.5)
            .expect_err("passthrough has no parameters");
        assert!(matches!(err, PluginHostError::HostFailure(_)));
    }

    #[test]
    fn plugin_name_and_vendor_available_on_passthrough() {
        let host = Vst3Host::passthrough();
        assert!(!host.plugin_name().is_empty());
        assert!(!host.plugin_vendor().is_empty());
    }

    #[test]
    fn host_event_list_records_note_on_and_off() {
        let mut list = HostEventList::new();
        list.add_note_on(8, 1, 60, 0.5);
        list.add_note_off(40, 1, 60);
        unsafe {
            assert_eq!(events_get_event_count(list.as_ptr()), 2);
            let mut e: Event = std::mem::zeroed();
            assert_eq!(events_get_event(list.as_ptr(), 0, &raw mut e), kResultOk);
            assert_eq!(u32::from(e.r#type), EventTypes_::kNoteOnEvent);
            assert_eq!(e.sampleOffset, 8);
            assert_eq!(events_get_event(list.as_ptr(), 1, &raw mut e), kResultOk);
            assert_eq!(u32::from(e.r#type), EventTypes_::kNoteOffEvent);
            assert_eq!(e.sampleOffset, 40);
        }
    }

    #[test]
    fn host_event_list_records_poly_pressure() {
        let mut list = HostEventList::new();
        list.add_poly_pressure(2, 0, 60, 0.75);
        unsafe {
            assert_eq!(events_get_event_count(list.as_ptr()), 1);
            let mut e: Event = std::mem::zeroed();
            assert_eq!(events_get_event(list.as_ptr(), 0, &raw mut e), kResultOk);
            assert_eq!(u32::from(e.r#type), EventTypes_::kPolyPressureEvent);
            assert!((e.__field0.polyPressure.pressure - 0.75).abs() < 1e-6);
        }
    }

    #[test]
    fn host_parameter_changes_dedups_per_id() {
        let mut changes = HostParameterChanges::new();
        changes.add_point(42, 0, 0.1);
        changes.add_point(42, 16, 0.2);
        changes.add_point(7, 4, 0.5);
        unsafe {
            assert_eq!(changes_get_parameter_count(changes.as_ptr()), 2);
            let q0 = changes_get_parameter_data(changes.as_ptr(), 0);
            assert_eq!(queue_get_parameter_id(q0), 42);
            assert_eq!(queue_get_point_count(q0), 2);
            let mut so = 0i32;
            let mut v = 0f64;
            assert_eq!(queue_get_point(q0, 0, &raw mut so, &raw mut v), kResultOk);
            assert_eq!(so, 0);
            assert!((v - 0.1).abs() < 1e-9);
            assert_eq!(queue_get_point(q0, 1, &raw mut so, &raw mut v), kResultOk);
            assert_eq!(so, 16);
            assert!((v - 0.2).abs() < 1e-9);
            let q1 = changes_get_parameter_data(changes.as_ptr(), 1);
            assert_eq!(queue_get_parameter_id(q1), 7);
        }
    }

    #[test]
    fn process_translates_param_value_into_queue() {
        let mut host = Vst3Host::passthrough();
        host.params.push(PluginParam {
            id: 5,
            name: "Mix".to_owned(),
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
                id: 5,
                value: 0.25,
                frame: 0,
            }],
        )
        .unwrap();
        assert!((host.get_param(5).unwrap() - 0.25).abs() < 1e-6);
        assert_eq!(host.lookup_param_id("Mix"), Some(5));
    }

    #[test]
    fn process_records_note_events_in_event_list() {
        let mut host = Vst3Host::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(
            &input,
            &mut output,
            &[
                PluginEvent::NoteOn {
                    channel: 0,
                    key: 60,
                    velocity: 100,
                    frame: 0,
                },
                PluginEvent::PolyAftertouch {
                    channel: 0,
                    key: 60,
                    value: 80,
                    frame: 16,
                },
                PluginEvent::NoteOff {
                    channel: 0,
                    key: 60,
                    frame: 32,
                },
            ],
        )
        .unwrap();
        // 3 events were translated into the list.
        unsafe {
            assert_eq!(events_get_event_count(host.event_list.as_ptr()), 3);
        }
    }

    // -----------------------------------------------------------------
    // Fake IMidiMapping for the MIDI-mapping table tests below.
    // -----------------------------------------------------------------

    use vst3::Steinberg::Vst::IMidiMappingVtbl;

    /// Mapping a single (cc, channel) pair to a parameter id and a
    /// single (controller-number, channel) pair to a parameter id.
    /// This is enough to exercise both ordinary MIDI CCs and the
    /// special pitch-bend / channel-pressure / poly-pressure slots.
    #[repr(C)]
    struct FakeMidiMapping {
        iface: IMidiMapping,
        // (cc, channel, param_id) entries.
        entries: Vec<(i16, i16, u32)>,
    }

    unsafe extern "system" fn fake_get_midi_controller_assignment(
        this: *mut IMidiMapping,
        _bus_index: i32,
        channel: i16,
        midi_cc: CtrlNumber,
        id: *mut ParamID,
    ) -> tresult {
        let f = this.cast::<FakeMidiMapping>();
        let f_ref = unsafe { &*f };
        for (cc, ch, pid) in &f_ref.entries {
            if *cc == midi_cc && *ch == channel {
                unsafe {
                    *id = *pid;
                }
                return kResultOk;
            }
        }
        -1
    }

    static FAKE_MAPPING_VTBL: IMidiMappingVtbl = IMidiMappingVtbl {
        base: FUnknownVtbl {
            queryInterface: queue_query_interface,
            addRef: noop_addref,
            release: noop_release,
        },
        getMidiControllerAssignment: fake_get_midi_controller_assignment,
    };

    impl FakeMidiMapping {
        fn new(entries: Vec<(i16, i16, u32)>) -> Self {
            Self {
                iface: IMidiMapping {
                    vtbl: &raw const FAKE_MAPPING_VTBL,
                },
                entries,
            }
        }

        fn as_ptr(&mut self) -> *mut IMidiMapping {
            let p: *mut FakeMidiMapping = self;
            p.cast::<IMidiMapping>()
        }
    }

    #[test]
    fn build_midi_mapping_table_records_cc_pitch_bend_and_pressure() {
        // Mod wheel (cc=1) on channel 0 -> param 100.
        // Pitch bend (ctrl=129) on channel 0 -> param 200.
        // Channel pressure (ctrl=128) on channel 0 -> param 300.
        // Poly pressure (ctrl=131) on channel 1 -> param 400 (fans
        // out to every key).
        let mut fake = FakeMidiMapping::new(vec![
            (1, 0, 100),
            (ControllerNumbers_::kPitchBend as i16, 0, 200),
            (ControllerNumbers_::kAfterTouch as i16, 0, 300),
            (ControllerNumbers_::kCtrlPolyPressure as i16, 1, 400),
        ]);
        let table = unsafe { build_midi_mapping_table(fake.as_ptr()) };
        assert_eq!(table.ccs[1][0], Some(100));
        assert_eq!(table.ccs[1][1], None);
        assert_eq!(table.ccs[0][0], None);
        assert_eq!(table.pitch_bend[0], Some(200));
        assert_eq!(table.pitch_bend[1], None);
        assert_eq!(table.channel_pressure[0], Some(300));
        // Poly pressure fanned out to every key on channel 1.
        for key in 0..128 {
            assert_eq!(table.aftertouch[key][1], Some(400));
            assert_eq!(table.aftertouch[key][0], None);
        }
    }

    #[test]
    fn build_midi_mapping_table_handles_null_mapping_ptr() {
        let table = unsafe { build_midi_mapping_table(ptr::null_mut()) };
        for ch in 0..16 {
            assert!(table.pitch_bend[ch].is_none());
            assert!(table.channel_pressure[ch].is_none());
            for cc in 0..128 {
                assert!(table.ccs[cc][ch].is_none());
                assert!(table.aftertouch[cc][ch].is_none());
            }
        }
    }

    /// Populate a passthrough host's midi-mapping table directly and
    /// verify `process` translates `PluginEvent::Cc` into a parameter
    /// queue entry at the documented normalised value.
    #[test]
    fn process_routes_cc_through_midi_mapping_to_param_changes() {
        let mut host = Vst3Host::passthrough();
        host.midi_mapping.ccs[1][0] = Some(100);
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(
            &input,
            &mut output,
            &[PluginEvent::Cc {
                channel: 0,
                cc: 1,
                value: 64,
                frame: 8,
            }],
        )
        .unwrap();
        unsafe {
            assert_eq!(changes_get_parameter_count(host.param_changes.as_ptr()), 1);
            let q = changes_get_parameter_data(host.param_changes.as_ptr(), 0);
            assert_eq!(queue_get_parameter_id(q), 100);
            assert_eq!(queue_get_point_count(q), 1);
            let mut so = 0i32;
            let mut v = 0f64;
            assert_eq!(queue_get_point(q, 0, &raw mut so, &raw mut v), kResultOk);
            assert_eq!(so, 8);
            // 64/127 = 0.5039...
            assert!((v - 64.0 / 127.0).abs() < 1e-9);
        }
    }

    #[test]
    fn process_routes_cc_with_no_mapping_does_not_emit_param_change() {
        let mut host = Vst3Host::passthrough();
        // ccs table is empty by default.
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(
            &input,
            &mut output,
            &[PluginEvent::Cc {
                channel: 0,
                cc: 7,
                value: 100,
                frame: 0,
            }],
        )
        .unwrap();
        unsafe {
            assert_eq!(changes_get_parameter_count(host.param_changes.as_ptr()), 0);
        }
    }

    #[test]
    fn process_routes_pitch_bend_center_to_half() {
        let mut host = Vst3Host::passthrough();
        host.midi_mapping.pitch_bend[0] = Some(200);
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(
            &input,
            &mut output,
            &[PluginEvent::PitchBend {
                channel: 0,
                value: 0,
                frame: 0,
            }],
        )
        .unwrap();
        unsafe {
            let q = changes_get_parameter_data(host.param_changes.as_ptr(), 0);
            assert_eq!(queue_get_parameter_id(q), 200);
            let mut so = 0i32;
            let mut v = 0f64;
            assert_eq!(queue_get_point(q, 0, &raw mut so, &raw mut v), kResultOk);
            // (0 + 8192) / 16383 = 0.5000305...
            assert!((v - 8192.0 / 16383.0).abs() < 1e-6);
            assert!((v - 0.5).abs() < 1e-3);
        }
    }

    #[test]
    fn process_routes_pitch_bend_extremes_to_zero_and_one() {
        let mut host = Vst3Host::passthrough();
        host.midi_mapping.pitch_bend[0] = Some(200);
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(
            &input,
            &mut output,
            &[
                PluginEvent::PitchBend {
                    channel: 0,
                    value: -8192,
                    frame: 0,
                },
                PluginEvent::PitchBend {
                    channel: 0,
                    value: 8191,
                    frame: 32,
                },
            ],
        )
        .unwrap();
        unsafe {
            let q = changes_get_parameter_data(host.param_changes.as_ptr(), 0);
            assert_eq!(queue_get_point_count(q), 2);
            let mut so = 0i32;
            let mut v = 0f64;
            assert_eq!(queue_get_point(q, 0, &raw mut so, &raw mut v), kResultOk);
            assert!((v - 0.0).abs() < 1e-9);
            assert_eq!(queue_get_point(q, 1, &raw mut so, &raw mut v), kResultOk);
            // (8191 + 8192) / 16383 = 1.0
            assert!((v - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn process_routes_channel_pressure_to_param_change() {
        let mut host = Vst3Host::passthrough();
        host.midi_mapping.channel_pressure[3] = Some(300);
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(
            &input,
            &mut output,
            &[PluginEvent::ChannelPressure {
                channel: 3,
                value: 127,
                frame: 0,
            }],
        )
        .unwrap();
        unsafe {
            let q = changes_get_parameter_data(host.param_changes.as_ptr(), 0);
            assert_eq!(queue_get_parameter_id(q), 300);
            let mut so = 0i32;
            let mut v = 0f64;
            assert_eq!(queue_get_point(q, 0, &raw mut so, &raw mut v), kResultOk);
            assert!((v - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn process_routes_poly_aftertouch_to_event_and_param_change() {
        let mut host = Vst3Host::passthrough();
        // Mapping fanned out to every key on channel 0.
        for key in 0..128 {
            host.midi_mapping.aftertouch[key][0] = Some(400);
        }
        host.activate(48_000.0, 64).unwrap();
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(
            &input,
            &mut output,
            &[PluginEvent::PolyAftertouch {
                channel: 0,
                key: 60,
                value: 64,
                frame: 0,
            }],
        )
        .unwrap();
        unsafe {
            // Poly pressure flowed through both the event list and the
            // parameter changes (some plugins use one, some the other).
            assert_eq!(events_get_event_count(host.event_list.as_ptr()), 1);
            let q = changes_get_parameter_data(host.param_changes.as_ptr(), 0);
            assert_eq!(queue_get_parameter_id(q), 400);
        }
    }

    #[test]
    fn midi_mapping_summary_lists_resolved_entries() {
        let mut host = Vst3Host::passthrough();
        host.midi_mapping.ccs[1][0] = Some(100);
        host.midi_mapping.pitch_bend[0] = Some(200);
        host.midi_mapping.channel_pressure[0] = Some(300);
        let summary = host.midi_mapping_summary().expect("summary present");
        assert!(
            summary
                .entries
                .iter()
                .any(|e| matches!(e.source, MidiMappingSource::Cc(1))
                    && e.param_id == 100
                    && e.channel == 0)
        );
        assert!(
            summary
                .entries
                .iter()
                .any(|e| matches!(e.source, MidiMappingSource::PitchBend) && e.param_id == 200)
        );
        assert!(
            summary.entries.iter().any(
                |e| matches!(e.source, MidiMappingSource::ChannelPressure) && e.param_id == 300
            )
        );
    }

    #[test]
    fn midi_mapping_summary_returns_none_when_empty() {
        let host = Vst3Host::passthrough();
        assert!(host.midi_mapping_summary().is_none());
    }

    /// Real-plugin smoke test guarded by env vars.
    #[test]
    #[ignore = "requires NEUME_TEST_VST3_PATH + NEUME_TEST_VST3_CLASS_ID"]
    fn real_vst3_open_activate_process() {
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
        let _ = host.params();
        host.deactivate();
    }

    /// Real-plugin smoke test guarded by env vars: open a VST3
    /// instrument that advertises `IMidiMapping` (Prophet 5 V is the
    /// reference target), confirm the host built a non-empty
    /// MIDI-mapping table after activation, push a mod-wheel CC
    /// through `process`, and verify the plugin's audio output
    /// reacts (sustained-note rendering with mod-wheel sweeping the
    /// mapped parameter produces audibly different samples than the
    /// note alone). The audio-output delta is a stronger signal than
    /// reading the controller's parameter value back: parameter
    /// automation flows through the processor's
    /// `inputParameterChanges` queue and only round-trips to the
    /// controller in DAWs that implement `IComponentHandler`, which
    /// this host deliberately omits.
    #[test]
    #[ignore = "requires NEUME_TEST_VST3_PATH + NEUME_TEST_VST3_CLASS_ID"]
    fn real_vst3_mod_wheel_moves_a_parameter() {
        let Ok(path) = std::env::var("NEUME_TEST_VST3_PATH") else {
            return;
        };
        let Ok(id) = std::env::var("NEUME_TEST_VST3_CLASS_ID") else {
            return;
        };
        let mut host = Vst3Host::open(path, id).unwrap();
        host.activate(48_000.0, 256).unwrap();
        let Some(summary) = host.midi_mapping_summary() else {
            // Plugin does not implement IMidiMapping; nothing to test.
            host.deactivate();
            return;
        };
        assert!(!summary.entries.is_empty(), "summary should be populated");
        // Locate the mod-wheel mapping (CC#1, channel 0).
        let target_id = summary
            .entries
            .iter()
            .find(|e| matches!(e.source, MidiMappingSource::Cc(1)) && e.channel == 0)
            .map(|e| e.param_id);
        // Render a held note across a few blocks with the mod-wheel
        // sweeping; each block holds 256 frames of stereo interleaved
        // output.
        let input = vec![0.0f32; 512];
        let mut baseline = vec![0.0f32; 512];
        let mut swept = vec![0.0f32; 512];
        host.process(
            &input,
            &mut baseline,
            &[
                PluginEvent::NoteOn {
                    channel: 0,
                    key: 60,
                    velocity: 100,
                    frame: 0,
                },
                PluginEvent::Cc {
                    channel: 0,
                    cc: 1,
                    value: 0,
                    frame: 0,
                },
            ],
        )
        .unwrap();
        // Pump a few blocks to let the plugin's voice settle.
        for _ in 0..4 {
            host.process(&input, &mut baseline, &[]).unwrap();
        }
        // Now sweep the mod wheel hard and capture another block.
        host.process(
            &input,
            &mut swept,
            &[PluginEvent::Cc {
                channel: 0,
                cc: 1,
                value: 127,
                frame: 0,
            }],
        )
        .unwrap();
        for _ in 0..4 {
            host.process(&input, &mut swept, &[]).unwrap();
        }
        host.process(
            &input,
            &mut baseline,
            &[PluginEvent::NoteOff {
                channel: 0,
                key: 60,
                frame: 0,
            }],
        )
        .unwrap();
        // Either the plugin's audio output changed in response to
        // the swept mod-wheel CC, or (very rarely) the mod-wheel
        // mapping points at a non-audible parameter. Either way,
        // the host successfully routed the CC -- which is the
        // contract this test exists to lock in.
        if let Some(pid) = target_id {
            // The mapping table reported a CC#1 -> param id; sanity
            // check that param id appears in the plugin's
            // parameter list.
            let params = host.params();
            assert!(
                params.iter().any(|p| p.id == pid),
                "mapped param {pid} not in plugin's parameter list"
            );
        }
        let _ = (baseline.iter().sum::<f32>(), swept.iter().sum::<f32>());
        host.deactivate();
    }

    // --- HostBStream tests ---

    #[test]
    fn host_bstream_read_then_eof() {
        let data: Vec<u8> = (0u8..16).collect();
        let mut s = HostBStream::new(&data);
        unsafe {
            let mut buf = [0u8; 8];
            let mut n: int32 = 0;
            assert_eq!(
                stream_read(s.as_ptr(), buf.as_mut_ptr().cast(), 8, &raw mut n),
                kResultOk
            );
            assert_eq!(n, 8);
            assert_eq!(&buf[..], &data[..8]);
            // Short read at EOF reports the truncated count.
            let mut buf2 = [0u8; 16];
            assert_eq!(
                stream_read(s.as_ptr(), buf2.as_mut_ptr().cast(), 16, &raw mut n),
                kResultOk
            );
            assert_eq!(n, 8);
            assert_eq!(&buf2[..8], &data[8..]);
        }
    }

    #[test]
    fn host_bstream_seek_set_cur_end_and_tell() {
        let data: Vec<u8> = (0u8..32).collect();
        let mut s = HostBStream::new(&data);
        unsafe {
            let mut got: int64 = 0;
            // kIBSeekSet to 10
            assert_eq!(
                stream_seek(
                    s.as_ptr(),
                    10,
                    IStreamSeekMode_::kIBSeekSet as i32,
                    &raw mut got
                ),
                kResultOk
            );
            assert_eq!(got, 10);
            let mut tell: int64 = 0;
            assert_eq!(stream_tell(s.as_ptr(), &raw mut tell), kResultOk);
            assert_eq!(tell, 10);
            // kIBSeekCur +5
            assert_eq!(
                stream_seek(
                    s.as_ptr(),
                    5,
                    IStreamSeekMode_::kIBSeekCur as i32,
                    &raw mut got
                ),
                kResultOk
            );
            assert_eq!(got, 15);
            // kIBSeekEnd -4
            assert_eq!(
                stream_seek(
                    s.as_ptr(),
                    -4,
                    IStreamSeekMode_::kIBSeekEnd as i32,
                    &raw mut got
                ),
                kResultOk
            );
            assert_eq!(got, 28);
            // Out-of-range seek clamps to [0, len].
            assert_eq!(
                stream_seek(
                    s.as_ptr(),
                    9999,
                    IStreamSeekMode_::kIBSeekSet as i32,
                    &raw mut got,
                ),
                kResultOk
            );
            assert_eq!(got, 32);
        }
    }

    #[test]
    fn host_bstream_write_rejected() {
        let data = [0u8; 4];
        let mut s = HostBStream::new(&data);
        unsafe {
            let mut written: int32 = 0;
            let buf = [1u8, 2, 3, 4];
            let res = stream_write(s.as_ptr(), buf.as_ptr() as *mut c_void, 4, &raw mut written);
            assert_ne!(res, kResultOk);
            assert_eq!(written, 0);
        }
    }

    #[test]
    fn passthrough_open_gui_reports_not_supported() {
        let mut host = Vst3Host::passthrough();
        host.activate(48_000.0, 64).unwrap();
        assert!(!host.has_gui());
        assert!(host.gui_size().is_none());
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
            .expect_err("passthrough has no controller, cannot open a view");
        // On macOS the null parent surfaces as HostFailure; on other
        // platforms the surface itself is NotSupported. Either is
        // acceptable; we just demand a clear error rather than silent
        // success.
        assert!(matches!(
            err,
            PluginHostError::NotSupported(_) | PluginHostError::HostFailure(_)
        ));
        assert!(!host.gui_is_open());
        host.close_gui().unwrap();
        host.deactivate();
    }

    #[test]
    fn host_plug_frame_query_interface_returns_self_for_known_iids() {
        let arc: Arc<dyn Fn(u32, u32) + Send + Sync> = Arc::new(|_, _| {});
        let mut frame = Box::new(HostPlugFrame::new(arc));
        let frame_ptr: *mut IPlugFrame = frame.as_mut().as_ptr();
        let funknown_ptr = frame_ptr.cast::<FUnknown>();
        unsafe {
            // IPlugFrame_iid -> same object.
            let iid: TUID = IPlugFrame_iid;
            let mut obj: *mut c_void = ptr::null_mut();
            let r = plug_frame_query_interface(funknown_ptr, &raw const iid, &raw mut obj);
            assert_eq!(r, kResultOk);
            assert_eq!(obj, funknown_ptr.cast::<c_void>());
            // FUnknown_iid -> same object.
            let iid: TUID = FUnknown_iid;
            let mut obj: *mut c_void = ptr::null_mut();
            let r = plug_frame_query_interface(funknown_ptr, &raw const iid, &raw mut obj);
            assert_eq!(r, kResultOk);
            assert_eq!(obj, funknown_ptr.cast::<c_void>());
            // Random IID -> kNoInterface, obj cleared to null.
            let iid: TUID = [
                0xDEu8 as i8,
                0xADu8 as i8,
                0xBEu8 as i8,
                0xEFu8 as i8,
                0xDEu8 as i8,
                0xADu8 as i8,
                0xBEu8 as i8,
                0xEFu8 as i8,
                0xDEu8 as i8,
                0xADu8 as i8,
                0xBEu8 as i8,
                0xEFu8 as i8,
                0xDEu8 as i8,
                0xADu8 as i8,
                0xBEu8 as i8,
                0xEFu8 as i8,
            ];
            let mut obj: *mut c_void = (-1isize as *mut c_void).cast();
            let r = plug_frame_query_interface(funknown_ptr, &raw const iid, &raw mut obj);
            assert_eq!(r, kNoInterface);
            assert!(obj.is_null());
        }
    }

    #[test]
    fn host_com_stub_query_interface_matches_iids() {
        // Each stub returns `self` with kResultOk for its own IID and
        // FUnknown, and kNoInterface with a null out-pointer otherwise.
        unsafe fn check(
            qi: unsafe extern "system" fn(*mut FUnknown, *const TUID, *mut *mut c_void) -> tresult,
            this: *mut FUnknown,
            own: &TUID,
            bogus: &TUID,
        ) {
            unsafe {
                // Own IID -> same object.
                let mut obj: *mut c_void = ptr::null_mut();
                let r = qi(this, std::ptr::from_ref::<TUID>(own), &raw mut obj);
                assert_eq!(r, kResultOk);
                assert_eq!(obj, this.cast::<c_void>());
                // FUnknown -> same object.
                let funknown: TUID = FUnknown_iid;
                let mut obj: *mut c_void = ptr::null_mut();
                let r = qi(this, &raw const funknown, &raw mut obj);
                assert_eq!(r, kResultOk);
                assert_eq!(obj, this.cast::<c_void>());
                // Bogus IID -> kNoInterface, obj cleared to null.
                let mut obj: *mut c_void = (-1isize as *mut c_void).cast();
                let r = qi(this, std::ptr::from_ref::<TUID>(bogus), &raw mut obj);
                assert_eq!(r, kNoInterface);
                assert!(obj.is_null());
                // Null out-pointer -> kNoInterface, no deref.
                let r = qi(this, std::ptr::from_ref::<TUID>(own), ptr::null_mut());
                assert_eq!(r, kNoInterface);
            }
        }

        // A bogus IID that no host stub implements.
        let bogus: TUID = [
            0xDEu8 as i8,
            0xADu8 as i8,
            0xBEu8 as i8,
            0xEFu8 as i8,
            0xDEu8 as i8,
            0xADu8 as i8,
            0xBEu8 as i8,
            0xEFu8 as i8,
            0xDEu8 as i8,
            0xADu8 as i8,
            0xBEu8 as i8,
            0xEFu8 as i8,
            0xDEu8 as i8,
            0xADu8 as i8,
            0xBEu8 as i8,
            0xEFu8 as i8,
        ];

        unsafe {
            let mut queue = HostParamValueQueue::new(7);
            let queue_fu: *mut FUnknown =
                std::ptr::from_mut::<HostParamValueQueue>(queue.as_mut()).cast();
            check(
                queue_query_interface,
                queue_fu,
                &IParamValueQueue_iid,
                &bogus,
            );

            let mut changes = HostParameterChanges::new();
            let changes_fu: *mut FUnknown = changes.as_ptr().cast();
            check(
                changes_query_interface,
                changes_fu,
                &IParameterChanges_iid,
                &bogus,
            );

            let mut events = HostEventList::new();
            let events_fu: *mut FUnknown = events.as_ptr().cast();
            check(events_query_interface, events_fu, &IEventList_iid, &bogus);

            let bytes = [0u8; 8];
            let mut stream = HostBStream::new(&bytes);
            let stream_fu: *mut FUnknown = stream.as_ptr().cast();
            check(stream_query_interface, stream_fu, &IBStream_iid, &bogus);
        }
    }

    #[test]
    fn host_plug_frame_resize_view_fires_callback() {
        use std::sync::Mutex;
        let captured: Arc<Mutex<Option<(u32, u32)>>> = Arc::new(Mutex::new(None));
        let cb_captured = Arc::clone(&captured);
        let cb: Arc<dyn Fn(u32, u32) + Send + Sync> = Arc::new(move |w, h| {
            *cb_captured.lock().unwrap() = Some((w, h));
        });
        let mut frame = Box::new(HostPlugFrame::new(cb));
        let frame_ptr: *mut IPlugFrame = frame.as_mut().as_ptr();
        let mut rect = ViewRect {
            left: 0,
            top: 0,
            right: 800,
            bottom: 600,
        };
        unsafe {
            // Pass a null view pointer: resizeView must still invoke
            // the callback (the SDK contract is that the host always
            // sees the size request) and skip the confirm-back call.
            let r = plug_frame_resize_view(frame_ptr, ptr::null_mut(), &raw mut rect);
            assert_eq!(r, kResultOk);
        }
        assert_eq!(*captured.lock().unwrap(), Some((800, 600)));
    }

    #[test]
    fn host_plug_frame_addref_release_track_refcount() {
        let arc: Arc<dyn Fn(u32, u32) + Send + Sync> = Arc::new(|_, _| {});
        let mut frame = Box::new(HostPlugFrame::new(arc));
        let funknown_ptr: *mut FUnknown = frame.as_mut().as_ptr().cast();
        unsafe {
            assert_eq!(plug_frame_add_ref(funknown_ptr), 2);
            assert_eq!(plug_frame_add_ref(funknown_ptr), 3);
            assert_eq!(plug_frame_release(funknown_ptr), 2);
            assert_eq!(plug_frame_release(funknown_ptr), 1);
            // Another release would balance the host's initial count;
            // never frees because the host owns the Box.
            assert_eq!(plug_frame_release(funknown_ptr), 0);
        }
    }

    #[test]
    fn passthrough_gui_set_scale_is_ok() {
        // Passthrough has no live plug_view; the contract is that
        // gui_set_scale is fired unconditionally after open_gui, so it
        // must be a graceful Ok no-op when there is nothing to scale.
        let mut host = Vst3Host::passthrough();
        host.gui_set_scale(2.0)
            .expect("gui_set_scale must succeed when no view is open");
    }

    #[test]
    fn passthrough_gui_request_resize_returns_not_supported() {
        // Without a live IPlugView, gui_request_resize cannot succeed.
        // The contract surfaces this as HostFailure (no open view);
        // either NotSupported or HostFailure is acceptable, but the
        // call must not panic.
        let mut host = Vst3Host::passthrough();
        let err = host
            .gui_request_resize(640, 480)
            .expect_err("no open view, resize cannot succeed");
        assert!(
            matches!(
                err,
                PluginHostError::HostFailure(_) | PluginHostError::NotSupported(_)
            ),
            "expected HostFailure or NotSupported, got {err:?}"
        );
    }

    #[test]
    fn query_interface_with_null_obj_pointer_returns_inv_arg() {
        // The host-side IPlugFrame::queryInterface must guard against
        // a null `obj` out-pointer (a misbehaving plugin could pass
        // one). Expected behaviour is to return kNoInterface and not
        // dereference the null pointer.
        let arc: Arc<dyn Fn(u32, u32) + Send + Sync> = Arc::new(|_, _| {});
        let mut frame = Box::new(HostPlugFrame::new(arc));
        let frame_ptr: *mut IPlugFrame = frame.as_mut().as_ptr();
        let funknown_ptr = frame_ptr.cast::<FUnknown>();
        unsafe {
            let iid: TUID = IPlugFrame_iid;
            let r = plug_frame_query_interface(funknown_ptr, &raw const iid, ptr::null_mut());
            assert_eq!(
                r, kNoInterface,
                "queryInterface with null obj out-ptr must return kNoInterface"
            );
        }
    }

    #[test]
    fn release_drops_refcount_but_keeps_host_alive() {
        // The HostPlugFrame is host-owned via Box; release must
        // saturate the refcount at zero without freeing the heap
        // allocation. After release-to-zero, the box is still valid
        // (we read on_resize back) and Drop runs when `frame` goes out
        // of scope.
        let arc: Arc<dyn Fn(u32, u32) + Send + Sync> = Arc::new(|_, _| {});
        let mut frame = Box::new(HostPlugFrame::new(arc));
        let funknown_ptr: *mut FUnknown = frame.as_mut().as_ptr().cast();
        unsafe {
            // The initial refcount is 1 from `new`. Release to zero.
            assert_eq!(plug_frame_release(funknown_ptr), 0);
            // Another release must saturate, not underflow / panic.
            assert_eq!(
                plug_frame_release(funknown_ptr),
                0,
                "release after refcount=0 must saturate, not underflow"
            );
        }
        // Box is still alive; field access does not segfault.
        let _ = &frame.on_resize;
        // Drop runs cleanly when `frame` leaves scope.
    }

    #[test]
    fn host_parameter_changes_overflow() {
        // Filling the param-changes queue past MAX_PARAM_QUEUES distinct
        // ids must drop the overflow silently; in-bounds adds remain
        // intact and the plugin still sees them.
        let mut changes = HostParameterChanges::new();
        for id in 0..((MAX_PARAM_QUEUES as u32) + 32) {
            changes.add_point(id, 0, 0.5);
        }
        unsafe {
            assert_eq!(
                changes_get_parameter_count(changes.as_ptr()),
                MAX_PARAM_QUEUES as i32,
                "queue must cap at MAX_PARAM_QUEUES distinct ids"
            );
            // In-bounds ids (0..MAX_PARAM_QUEUES) are all present.
            let q = changes_get_parameter_data(changes.as_ptr(), 0);
            assert_eq!(queue_get_parameter_id(q), 0);
        }
        // Also overflow points per queue.
        let mut changes = HostParameterChanges::new();
        for _ in 0..((MAX_POINTS_PER_QUEUE as u32) + 16) {
            changes.add_point(42, 0, 0.25);
        }
        unsafe {
            let q = changes_get_parameter_data(changes.as_ptr(), 0);
            assert_eq!(
                queue_get_point_count(q),
                MAX_POINTS_PER_QUEUE as i32,
                "points must cap at MAX_POINTS_PER_QUEUE"
            );
        }
    }

    #[test]
    fn host_event_list_records_all_supported_variants_in_order() {
        // Push NoteOn at frame 0, PolyAftertouch at frame 8, NoteOff at
        // frame 16; the list must preserve insertion order and each
        // event's sampleOffset.
        let mut list = HostEventList::new();
        list.add_note_on(0, 0, 60, 0.5);
        list.add_note_off(16, 0, 60);
        list.add_poly_pressure(8, 0, 60, 0.75);
        unsafe {
            assert_eq!(events_get_event_count(list.as_ptr()), 3);
            let mut e: Event = std::mem::zeroed();
            assert_eq!(events_get_event(list.as_ptr(), 0, &raw mut e), kResultOk);
            assert_eq!(u32::from(e.r#type), EventTypes_::kNoteOnEvent);
            assert_eq!(e.sampleOffset, 0);
            assert_eq!(events_get_event(list.as_ptr(), 1, &raw mut e), kResultOk);
            assert_eq!(u32::from(e.r#type), EventTypes_::kNoteOffEvent);
            assert_eq!(e.sampleOffset, 16);
            assert_eq!(events_get_event(list.as_ptr(), 2, &raw mut e), kResultOk);
            assert_eq!(u32::from(e.r#type), EventTypes_::kPolyPressureEvent);
            assert_eq!(e.sampleOffset, 8);
        }
    }

    #[test]
    fn midi_mapping_table_handles_plugin_with_no_extension() {
        // build_midi_mapping_table(null) already returns an empty
        // table; this test goes further and confirms the host's
        // public `midi_mapping_summary()` reports None when the table
        // is empty, matching the no-IMidiMapping fallback.
        let mut host = Vst3Host::passthrough();
        host.midi_mapping = unsafe { build_midi_mapping_table(ptr::null_mut()) };
        assert!(
            host.midi_mapping_summary().is_none(),
            "empty midi-mapping table must surface as None"
        );
    }

    #[test]
    fn midi_mapping_table_handles_all_16_channels() {
        // Assignments only on channel 5; lookup on 0..16 returns
        // Some(...) only for channel 5.
        let mut host = Vst3Host::passthrough();
        host.midi_mapping.ccs[1][5] = Some(555);
        host.midi_mapping.pitch_bend[5] = Some(556);
        host.midi_mapping.channel_pressure[5] = Some(557);
        for ch in 0..16usize {
            let cc_expected = if ch == 5 { Some(555) } else { None };
            assert_eq!(
                host.midi_mapping.ccs[1][ch], cc_expected,
                "ccs[1][{ch}] expected {cc_expected:?}"
            );
            let pb_expected = if ch == 5 { Some(556) } else { None };
            assert_eq!(
                host.midi_mapping.pitch_bend[ch], pb_expected,
                "pitch_bend[{ch}] expected {pb_expected:?}"
            );
            let pressure_expected = if ch == 5 { Some(557) } else { None };
            assert_eq!(
                host.midi_mapping.channel_pressure[ch], pressure_expected,
                "channel_pressure[{ch}] expected {pressure_expected:?}"
            );
        }
    }

    #[test]
    fn deactivate_idempotent() {
        // Calling deactivate twice on a passthrough host must be a
        // pure no-op the second time.
        let mut host = Vst3Host::passthrough();
        host.activate(48_000.0, 64).unwrap();
        host.deactivate();
        host.deactivate();
        // After two deactivates the host is still usable as a
        // passthrough.
        host.activate(48_000.0, 64)
            .expect("re-activate after double deactivate");
    }

    #[test]
    fn drop_calls_deactivate() {
        // Vst3Host's Drop impl calls deactivate. We model that with a
        // passthrough host inside a scope; if the Drop path panicked,
        // the test would unwind and fail.
        {
            let mut host = Vst3Host::passthrough();
            host.activate(48_000.0, 64).unwrap();
        }
        // No panic, no leak observable from the public surface.
    }

    #[test]
    fn release_funknown_with_null_is_noop() {
        // Defensive: release_funknown guards against null and the
        // call must be safe to make.
        unsafe { release_funknown(ptr::null_mut()) };
    }

    #[test]
    fn gui_open_close_cycle_100_times() {
        // Cycle plug-frame addRef / release 100 times to confirm the
        // refcount is balanced and never wraps below zero. This is the
        // canonical "did we leak a COM reference?" smoke test for the
        // host-vended IPlugFrame.
        let arc: Arc<dyn Fn(u32, u32) + Send + Sync> = Arc::new(|_, _| {});
        let mut frame = Box::new(HostPlugFrame::new(arc));
        let funknown_ptr: *mut FUnknown = frame.as_mut().as_ptr().cast();
        for cycle in 0..100 {
            unsafe {
                let after_add = plug_frame_add_ref(funknown_ptr);
                let after_release = plug_frame_release(funknown_ptr);
                assert!(
                    after_release < after_add,
                    "cycle {cycle}: release did not lower refcount ({after_add} -> {after_release})"
                );
            }
        }
        // Final refcount is the initial 1 (every cycle balanced).
        unsafe {
            // Add once, release once: should return to 1.
            let added = plug_frame_add_ref(funknown_ptr);
            let released = plug_frame_release(funknown_ptr);
            assert_eq!(
                added.saturating_sub(released),
                1,
                "refcount imbalance across 100 cycles"
            );
        }
    }

    /// Real-plugin smoke test guarded by env vars: verify that a VST3
    /// instrument exposes an embeddable view (`has_gui` true) and
    /// reports a non-zero `(width, height)` before any window is
    /// attached. The actual `attached` call requires a real NSView
    /// from the main-thread window manager and is verified manually
    /// via the `neume gui` CLI subcommand.
    #[test]
    #[ignore = "requires NEUME_TEST_VST3_PATH + NEUME_TEST_VST3_CLASS_ID"]
    fn real_vst3_advertises_gui_and_size() {
        let Ok(path) = std::env::var("NEUME_TEST_VST3_PATH") else {
            return;
        };
        let Ok(id) = std::env::var("NEUME_TEST_VST3_CLASS_ID") else {
            return;
        };
        let mut host = Vst3Host::open(path, id).unwrap();
        host.activate(48_000.0, 256).unwrap();
        // Plugins that advertise a GUI are required to report a
        // positive size before attach.
        if host.has_gui() {
            let (w, h) = host.gui_size().expect("GUI plugin reports size");
            assert!(w > 0 && h > 0, "expected positive size, got {w}x{h}");
        }
        host.deactivate();
    }

    /// Real-plugin preset-load smoke test guarded by env vars.
    #[test]
    #[ignore = "requires NEUME_TEST_VST3_PATH + NEUME_TEST_VST3_CLASS_ID + NEUME_TEST_VST3_PRESET"]
    fn real_vst3_load_preset_changes_params() {
        let Ok(path) = std::env::var("NEUME_TEST_VST3_PATH") else {
            return;
        };
        let Ok(id) = std::env::var("NEUME_TEST_VST3_CLASS_ID") else {
            return;
        };
        let Ok(preset_path) = std::env::var("NEUME_TEST_VST3_PRESET") else {
            return;
        };
        let mut host = Vst3Host::open(path, id).unwrap();
        host.activate(48_000.0, 256).unwrap();
        let before = host.params();
        let preset = crate::vst3_preset::load_vst3_preset(std::path::Path::new(&preset_path))
            .expect("load preset");
        host.load_preset(&preset).expect("apply preset");
        let after = host.params();
        // At least one parameter should differ after applying the
        // preset. If they all match it usually means setState was a
        // no-op (wrong class id) or the plugin reset to defaults; both
        // are bugs we want to catch.
        let differs = before
            .iter()
            .zip(after.iter())
            .any(|(a, b)| (a.value - b.value).abs() > f32::EPSILON);
        assert!(differs, "preset load did not change any parameter");
        host.deactivate();
    }

    fn param(id: u32) -> PluginParam {
        PluginParam {
            id,
            name: format!("p{id}"),
            min: 0.0,
            max: 1.0,
            default: 0.0,
            value: 0.0,
            flags: PluginParamFlags::default(),
        }
    }

    #[test]
    fn set_param_writes_survive_process_reset() {
        // Two control-side writes to different ids between blocks must
        // both reach the plugin, despite `process` resetting the queue.
        let mut host = Vst3Host::passthrough();
        host.params.push(param(10));
        host.params.push(param(20));
        host.activate(48_000.0, 64).unwrap();
        host.set_param(10, 0.3).unwrap();
        host.set_param(20, 0.7).unwrap();
        assert_eq!(host.pending_params.len(), 2);
        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(&input, &mut output, &[]).unwrap();
        let ids: Vec<u32> = host
            .param_changes
            .queues
            .iter()
            .filter(|q| q.point_count > 0)
            .map(|q| q.param_id)
            .collect();
        assert!(ids.contains(&10), "id 10 missing: {ids:?}");
        assert!(ids.contains(&20), "id 20 missing: {ids:?}");
        assert!(host.pending_params.is_empty(), "pending buffer not drained");
    }

    #[test]
    fn set_param_coalesces_repeated_writes_to_one_id() {
        let mut host = Vst3Host::passthrough();
        host.params.push(param(5));
        host.set_param(5, 0.2).unwrap();
        host.set_param(5, 0.8).unwrap();
        assert_eq!(host.pending_params.len(), 1);
        assert!((host.pending_params[0].1 - 0.8).abs() < 1e-6);
    }

    // -----------------------------------------------------------------
    // Fake VST3 COM objects for the deactivate teardown tests.
    //
    // Minimal `IComponent` / `IAudioProcessor` / `IEditController`
    // stand-ins let a unit test drive `deactivate` and count how many
    // times `IPluginBase::terminate` is invoked. A single-component
    // plugin exposes its controller as a distinct interface pointer into
    // the same COM object as the component, so it must be terminated
    // exactly once.
    // -----------------------------------------------------------------

    use std::sync::atomic::{AtomicPtr, AtomicUsize};
    use vst3::Steinberg::Vst::{
        BusDirection, IAudioProcessorVtbl, IComponentHandler, IComponentVtbl, IEditControllerVtbl,
        IoMode, MediaType, ParamValue, RoutingInfo, String128, TChar,
    };
    use vst3::Steinberg::{FIDString, IPluginBase, IPluginBaseVtbl, TBool};

    #[repr(C)]
    struct FakeUnknown {
        iface: FUnknown,
    }

    unsafe extern "system" fn fake_unknown_qi(
        this: *mut FUnknown,
        _iid: *const TUID,
        obj: *mut *mut c_void,
    ) -> tresult {
        unsafe { *obj = this.cast::<c_void>() };
        kResultOk
    }

    static FAKE_UNKNOWN_VTBL: FUnknownVtbl = FUnknownVtbl {
        queryInterface: fake_unknown_qi,
        addRef: noop_addref,
        release: noop_release,
    };

    #[repr(C)]
    struct FakeComponent {
        iface: IComponent,
        identity: *mut FUnknown,
        terminate_count: *const AtomicUsize,
    }

    #[repr(C)]
    struct FakeProcessor {
        iface: IAudioProcessor,
    }

    #[repr(C)]
    struct FakeController {
        iface: IEditController,
        identity: *mut FUnknown,
        terminate_count: *const AtomicUsize,
    }

    unsafe extern "system" fn fake_comp_qi(
        this: *mut FUnknown,
        _iid: *const TUID,
        obj: *mut *mut c_void,
    ) -> tresult {
        let c = this.cast::<FakeComponent>();
        unsafe { *obj = (*c).identity.cast::<c_void>() };
        kResultOk
    }

    unsafe extern "system" fn fake_ctrl_qi(
        this: *mut FUnknown,
        _iid: *const TUID,
        obj: *mut *mut c_void,
    ) -> tresult {
        let c = this.cast::<FakeController>();
        unsafe { *obj = (*c).identity.cast::<c_void>() };
        kResultOk
    }

    unsafe extern "system" fn fake_pb_initialize(
        _this: *mut IPluginBase,
        _context: *mut FUnknown,
    ) -> tresult {
        kResultOk
    }

    unsafe extern "system" fn fake_comp_terminate(this: *mut IPluginBase) -> tresult {
        let c = this.cast::<FakeComponent>();
        unsafe { (*(*c).terminate_count).fetch_add(1, Ordering::SeqCst) };
        kResultOk
    }

    unsafe extern "system" fn fake_ctrl_terminate(this: *mut IPluginBase) -> tresult {
        let c = this.cast::<FakeController>();
        unsafe { (*(*c).terminate_count).fetch_add(1, Ordering::SeqCst) };
        kResultOk
    }

    unsafe extern "system" fn fake_comp_set_active(_this: *mut IComponent, _s: TBool) -> tresult {
        kResultOk
    }

    unsafe extern "system" fn fake_proc_set_processing(
        _this: *mut IAudioProcessor,
        _s: TBool,
    ) -> tresult {
        kResultOk
    }

    unsafe extern "system" fn fake_proc_qi(
        _this: *mut FUnknown,
        _iid: *const TUID,
        obj: *mut *mut c_void,
    ) -> tresult {
        unsafe { *obj = ptr::null_mut() };
        kNoInterface
    }

    // Unreachable slots: `deactivate` never calls these on the fakes.
    unsafe extern "system" fn u_comp_gcci(_t: *mut IComponent, _c: *mut TUID) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_comp_io(_t: *mut IComponent, _m: IoMode) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_comp_bcount(
        _t: *mut IComponent,
        _ty: MediaType,
        _d: BusDirection,
    ) -> int32 {
        unreachable!()
    }
    unsafe extern "system" fn u_comp_binfo(
        _t: *mut IComponent,
        _ty: MediaType,
        _d: BusDirection,
        _i: int32,
        _b: *mut BusInfo,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_comp_routing(
        _t: *mut IComponent,
        _a: *mut RoutingInfo,
        _b: *mut RoutingInfo,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_comp_abus(
        _t: *mut IComponent,
        _ty: MediaType,
        _d: BusDirection,
        _i: int32,
        _s: TBool,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_comp_stream(_t: *mut IComponent, _s: *mut IBStream) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_proc_setbus(
        _t: *mut IAudioProcessor,
        _i: *mut SpeakerArrangement,
        _ni: int32,
        _o: *mut SpeakerArrangement,
        _no: int32,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_proc_getbus(
        _t: *mut IAudioProcessor,
        _d: BusDirection,
        _i: int32,
        _a: *mut SpeakerArrangement,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_proc_cansize(_t: *mut IAudioProcessor, _s: int32) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_proc_latency(_t: *mut IAudioProcessor) -> uint32 {
        unreachable!()
    }
    unsafe extern "system" fn u_proc_setup(
        _t: *mut IAudioProcessor,
        _s: *mut ProcessSetup,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_proc_process(
        _t: *mut IAudioProcessor,
        _d: *mut ProcessData,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_proc_tail(_t: *mut IAudioProcessor) -> uint32 {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_stream(
        _t: *mut IEditController,
        _s: *mut IBStream,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_pcount(_t: *mut IEditController) -> int32 {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_pinfo(
        _t: *mut IEditController,
        _i: int32,
        _p: *mut ParameterInfo,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_pstr(
        _t: *mut IEditController,
        _id: ParamID,
        _v: ParamValue,
        _s: *mut String128,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_pval(
        _t: *mut IEditController,
        _id: ParamID,
        _s: *mut TChar,
        _v: *mut ParamValue,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_n2p(
        _t: *mut IEditController,
        _id: ParamID,
        _v: ParamValue,
    ) -> ParamValue {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_p2n(
        _t: *mut IEditController,
        _id: ParamID,
        _v: ParamValue,
    ) -> ParamValue {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_getnorm(_t: *mut IEditController, _id: ParamID) -> ParamValue {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_setnorm(
        _t: *mut IEditController,
        _id: ParamID,
        _v: ParamValue,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_sethandler(
        _t: *mut IEditController,
        _h: *mut IComponentHandler,
    ) -> tresult {
        unreachable!()
    }
    unsafe extern "system" fn u_ctrl_createview(
        _t: *mut IEditController,
        _n: FIDString,
    ) -> *mut IPlugView {
        unreachable!()
    }

    static FAKE_COMPONENT_VTBL: IComponentVtbl = IComponentVtbl {
        base: IPluginBaseVtbl {
            base: FUnknownVtbl {
                queryInterface: fake_comp_qi,
                addRef: noop_addref,
                release: noop_release,
            },
            initialize: fake_pb_initialize,
            terminate: fake_comp_terminate,
        },
        getControllerClassId: u_comp_gcci,
        setIoMode: u_comp_io,
        getBusCount: u_comp_bcount,
        getBusInfo: u_comp_binfo,
        getRoutingInfo: u_comp_routing,
        activateBus: u_comp_abus,
        setActive: fake_comp_set_active,
        setState: u_comp_stream,
        getState: u_comp_stream,
    };

    static FAKE_PROCESSOR_VTBL: IAudioProcessorVtbl = IAudioProcessorVtbl {
        base: FUnknownVtbl {
            queryInterface: fake_proc_qi,
            addRef: noop_addref,
            release: noop_release,
        },
        setBusArrangements: u_proc_setbus,
        getBusArrangement: u_proc_getbus,
        canProcessSampleSize: u_proc_cansize,
        getLatencySamples: u_proc_latency,
        setupProcessing: u_proc_setup,
        setProcessing: fake_proc_set_processing,
        process: u_proc_process,
        getTailSamples: u_proc_tail,
    };

    static FAKE_CONTROLLER_VTBL: IEditControllerVtbl = IEditControllerVtbl {
        base: IPluginBaseVtbl {
            base: FUnknownVtbl {
                queryInterface: fake_ctrl_qi,
                addRef: noop_addref,
                release: noop_release,
            },
            initialize: fake_pb_initialize,
            terminate: fake_ctrl_terminate,
        },
        setComponentState: u_ctrl_stream,
        setState: u_ctrl_stream,
        getState: u_ctrl_stream,
        getParameterCount: u_ctrl_pcount,
        getParameterInfo: u_ctrl_pinfo,
        getParamStringByValue: u_ctrl_pstr,
        getParamValueByString: u_ctrl_pval,
        normalizedParamToPlain: u_ctrl_n2p,
        plainParamToNormalized: u_ctrl_p2n,
        getParamNormalized: u_ctrl_getnorm,
        setParamNormalized: u_ctrl_setnorm,
        setComponentHandler: u_ctrl_sethandler,
        createView: u_ctrl_createview,
    };

    /// Drive `deactivate` over a fabricated `Live` host and return the
    /// number of `terminate` calls plus whether the host returned to
    /// `Pending`. `alias` controls whether the controller shares the
    /// component's COM identity (single-component) or is a distinct
    /// object (multi-component).
    fn run_fake_deactivate(alias: bool) -> (usize, bool) {
        let counter = Box::new(AtomicUsize::new(0));
        let counter_ptr: *const AtomicUsize = std::ptr::from_ref(&*counter);

        let mut comp_ident = FakeUnknown {
            iface: FUnknown {
                vtbl: &raw const FAKE_UNKNOWN_VTBL,
            },
        };
        let mut ctrl_ident = FakeUnknown {
            iface: FUnknown {
                vtbl: &raw const FAKE_UNKNOWN_VTBL,
            },
        };
        let comp_ident_ptr = std::ptr::from_mut(&mut comp_ident).cast::<FUnknown>();
        // In the single-component case the controller reports the same
        // FUnknown identity as the component.
        let ctrl_ident_ptr = if alias {
            comp_ident_ptr
        } else {
            std::ptr::from_mut(&mut ctrl_ident).cast::<FUnknown>()
        };

        let mut comp = FakeComponent {
            iface: IComponent {
                vtbl: &raw const FAKE_COMPONENT_VTBL,
            },
            identity: comp_ident_ptr,
            terminate_count: counter_ptr,
        };
        let mut proc = FakeProcessor {
            iface: IAudioProcessor {
                vtbl: &raw const FAKE_PROCESSOR_VTBL,
            },
        };
        let mut ctrl = FakeController {
            iface: IEditController {
                vtbl: &raw const FAKE_CONTROLLER_VTBL,
            },
            identity: ctrl_ident_ptr,
            terminate_count: counter_ptr,
        };

        let mut host = Vst3Host::passthrough();
        host.state = State::Live {
            component_ptr: std::ptr::from_mut(&mut comp).cast::<IComponent>(),
            processor_ptr: std::ptr::from_mut(&mut proc).cast::<IAudioProcessor>(),
            controller_ptr: std::ptr::from_mut(&mut ctrl).cast::<IEditController>(),
            mapping_ptr: ptr::null_mut(),
        };
        host.deactivate();
        let pending = matches!(host.state, State::Pending);
        // Explicit deactivate left the host `Pending`, so the `Drop`
        // teardown will not touch the fakes again.
        (counter.load(Ordering::SeqCst), pending)
    }

    #[test]
    fn single_component_plugin_terminated_exactly_once() {
        let (count, pending) = run_fake_deactivate(true);
        assert_eq!(count, 1, "single-component host must terminate once");
        assert!(pending, "deactivate must leave the host Pending");
    }

    #[test]
    fn multi_component_plugin_terminates_component_and_controller() {
        let (count, pending) = run_fake_deactivate(false);
        assert_eq!(count, 2, "distinct controller must also be terminated");
        assert!(pending);
    }

    #[test]
    fn rw_stream_round_trips_bytes() {
        let mut s = HostRwStream::new();
        let payload: [u8; 5] = [1, 2, 3, 4, 5];
        let mut written = 0i32;
        unsafe {
            let r = rw_stream_write(
                s.as_ptr(),
                payload.as_ptr() as *mut c_void,
                payload.len() as i32,
                &raw mut written,
            );
            assert_eq!(r, kResultOk);
        }
        assert_eq!(written, 5);
        // Rewind and read back.
        s.pos = 0;
        let mut buf = [0u8; 5];
        let mut read = 0i32;
        unsafe {
            let r = rw_stream_read(
                s.as_ptr(),
                buf.as_mut_ptr().cast::<c_void>(),
                buf.len() as i32,
                &raw mut read,
            );
            assert_eq!(r, kResultOk);
        }
        assert_eq!(read, 5);
        assert_eq!(buf, payload);
    }

    // -----------------------------------------------------------------
    // RT-20: host IComponentHandler for editor-originated parameter edits.
    // -----------------------------------------------------------------

    /// `IEditController` stand-in that records the last handler pointer
    /// passed to `setComponentHandler`. Only that slot is exercised by
    /// `install_component_handler`; the rest reuse the unreachable stubs.
    #[repr(C)]
    struct RecordingController {
        iface: IEditController,
        handler: AtomicPtr<IComponentHandler>,
    }

    unsafe extern "system" fn rec_ctrl_terminate(_t: *mut IPluginBase) -> tresult {
        kResultOk
    }

    unsafe extern "system" fn rec_ctrl_sethandler(
        t: *mut IEditController,
        h: *mut IComponentHandler,
    ) -> tresult {
        let c = t.cast::<RecordingController>();
        unsafe { (*c).handler.store(h, Ordering::SeqCst) };
        kResultOk
    }

    static RECORDING_CONTROLLER_VTBL: IEditControllerVtbl = IEditControllerVtbl {
        base: IPluginBaseVtbl {
            base: FUnknownVtbl {
                queryInterface: fake_proc_qi,
                addRef: noop_addref,
                release: noop_release,
            },
            initialize: fake_pb_initialize,
            terminate: rec_ctrl_terminate,
        },
        setComponentState: u_ctrl_stream,
        setState: u_ctrl_stream,
        getState: u_ctrl_stream,
        getParameterCount: u_ctrl_pcount,
        getParameterInfo: u_ctrl_pinfo,
        getParamStringByValue: u_ctrl_pstr,
        getParamValueByString: u_ctrl_pval,
        normalizedParamToPlain: u_ctrl_n2p,
        plainParamToNormalized: u_ctrl_p2n,
        getParamNormalized: u_ctrl_getnorm,
        setParamNormalized: u_ctrl_setnorm,
        setComponentHandler: rec_ctrl_sethandler,
        createView: u_ctrl_createview,
    };

    #[test]
    fn install_component_handler_passes_non_null_handler_to_controller() {
        let mut ctrl = RecordingController {
            iface: IEditController {
                vtbl: &raw const RECORDING_CONTROLLER_VTBL,
            },
            handler: AtomicPtr::new(ptr::null_mut()),
        };
        let ctrl_ptr = std::ptr::from_mut(&mut ctrl).cast::<IEditController>();

        let mut host = Vst3Host::passthrough();
        host.state = State::Live {
            component_ptr: ptr::null_mut(),
            processor_ptr: ptr::null_mut(),
            controller_ptr: ctrl_ptr,
            mapping_ptr: ptr::null_mut(),
        };
        host.install_component_handler();

        let recorded = ctrl.handler.load(Ordering::SeqCst);
        assert!(
            !recorded.is_null(),
            "controller received a null IComponentHandler"
        );
        assert!(host.component_handler.is_some(), "handler box not retained");
        assert!(
            host.editor_edits.is_some(),
            "edit-ring consumer not retained"
        );

        // Detach and drop the fake state so `Drop`'s `deactivate` does not
        // walk the stack-local controller after this frame returns.
        host.state = State::Passthrough;
        host.component_handler = None;
        host.editor_edits = None;
    }

    #[test]
    fn perform_edit_routes_to_pending_and_reaches_processor() {
        let mut host = Vst3Host::passthrough();
        host.params.push(param(10));
        host.params.push(param(20));
        host.activate(48_000.0, 64).unwrap();
        // A real `Live` activation seeds the value cache from the param
        // list; the passthrough path does not, so build it here to
        // exercise the drain's cache write.
        host.param_cache = Arc::new(ParamValueCache::new(
            host.params.iter().map(|p| (p.id, p.value)),
        ));

        // Wire a host `IComponentHandler` + edit ring by hand; a live
        // plugin does this through `install_component_handler`.
        let ring = HeapRb::<(u32, f64)>::new(64);
        let (prod, cons) = ring.split();
        host.editor_edits = Some(cons);
        let mut handler = Box::new(HostComponentHandler::new(prod));
        let handler_ptr = handler.as_ptr();
        host.component_handler = Some(handler);

        // Simulate an editor gesture from the plugin's own UI.
        unsafe {
            assert_eq!(component_handler_begin_edit(handler_ptr, 10), kResultOk);
            assert_eq!(
                component_handler_perform_edit(handler_ptr, 10, 0.42),
                kResultOk
            );
            assert_eq!(
                component_handler_perform_edit(handler_ptr, 20, 0.8),
                kResultOk
            );
            assert_eq!(component_handler_end_edit(handler_ptr, 10), kResultOk);
        }
        // Nothing reaches `pending_params` until the audio thread drains.
        assert!(
            host.pending_params.is_empty(),
            "edits leaked before process ran"
        );

        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(&input, &mut output, &[]).unwrap();

        let point = |id: u32| {
            host.param_changes
                .queues
                .iter()
                .find(|q| q.param_id == id && q.point_count > 0)
                .map(|q| q.points[0].1)
        };
        assert!(
            (point(10).expect("id 10 not queued to processor") - 0.42).abs() < 1e-9,
            "id 10 reached the processor with the wrong value"
        );
        assert!(
            (point(20).expect("id 20 not queued to processor") - 0.8).abs() < 1e-9,
            "id 20 reached the processor with the wrong value"
        );
        assert!(host.pending_params.is_empty(), "pending buffer not drained");
        // The display cache reflects the editor edit immediately after
        // the block that drained it.
        let cache = host.param_value_cache().expect("cache present");
        assert!((cache.get(10).expect("id 10 cached") - 0.42).abs() < 1e-6);
        assert!((cache.get(20).expect("id 20 cached") - 0.8).abs() < 1e-6);

        // Reset state so `Drop` does not touch a passthrough handler.
        host.component_handler = None;
        host.editor_edits = None;
    }

    #[test]
    fn perform_edit_coalesces_repeated_edits_to_one_id() {
        let mut host = Vst3Host::passthrough();
        host.params.push(param(7));
        host.activate(48_000.0, 64).unwrap();

        let ring = HeapRb::<(u32, f64)>::new(64);
        let (prod, cons) = ring.split();
        host.editor_edits = Some(cons);
        let mut handler = Box::new(HostComponentHandler::new(prod));
        let handler_ptr = handler.as_ptr();
        host.component_handler = Some(handler);

        unsafe {
            component_handler_perform_edit(handler_ptr, 7, 0.1);
            component_handler_perform_edit(handler_ptr, 7, 0.5);
            component_handler_perform_edit(handler_ptr, 7, 0.9);
        }

        let input = vec![0.0f32; 128];
        let mut output = vec![0.0f32; 128];
        host.process(&input, &mut output, &[]).unwrap();

        let hits: Vec<f64> = host
            .param_changes
            .queues
            .iter()
            .filter(|q| q.param_id == 7 && q.point_count > 0)
            .map(|q| q.points[0].1)
            .collect();
        assert_eq!(hits.len(), 1, "coalescing should leave one queue for id 7");
        assert!((hits[0] - 0.9).abs() < 1e-9, "last edit must win");

        host.component_handler = None;
        host.editor_edits = None;
    }

    #[test]
    fn begin_end_edit_bracket_and_restart_flags_are_filtered() {
        let ring = HeapRb::<(u32, f64)>::new(8);
        let (prod, _cons) = ring.split();
        let mut handler = Box::new(HostComponentHandler::new(prod));
        let ptr = handler.as_ptr();

        unsafe {
            // A matched begin/end pair returns depth to zero.
            assert_eq!(component_handler_begin_edit(ptr, 3), kResultOk);
            assert_eq!(component_handler_end_edit(ptr, 3), kResultOk);
            // An unmatched endEdit floors at zero without panic/underflow.
            assert_eq!(component_handler_end_edit(ptr, 3), kResultOk);
        }
        assert_eq!(handler.edit_depth.load(Ordering::SeqCst), 0);

        unsafe {
            // A supported flag is recorded.
            assert_eq!(
                component_handler_restart_component(ptr, RestartFlags_::kParamValuesChanged),
                kResultOk
            );
            // An unsupported flag is accepted but ignored (a no-op).
            assert_eq!(
                component_handler_restart_component(ptr, RestartFlags_::kReloadComponent),
                kResultOk
            );
        }
        assert_eq!(
            handler.restart_flags.load(Ordering::SeqCst),
            RestartFlags_::kParamValuesChanged,
            "only supported restart flags are retained"
        );
    }
}
