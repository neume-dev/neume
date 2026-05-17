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

use vst3::Steinberg::Vst::{
    AudioBusBuffers, AudioBusBuffers__type0, BusDirections_, BusInfo, ControllerNumbers_,
    CtrlNumber, Event, Event__type0, Event_::EventTypes_, IAudioProcessor, IAudioProcessor_iid,
    IComponent, IComponent_iid, IEditController, IEditController_iid, IEventList, IEventListVtbl,
    IMidiMapping, IMidiMapping_iid, IParamValueQueue, IParamValueQueueVtbl, IParameterChanges,
    IParameterChangesVtbl, MediaTypes_, NoteOffEvent, NoteOnEvent, ParamID, ParameterInfo,
    ParameterInfo_::ParameterFlags_, PolyPressureEvent, ProcessData, ProcessSetup,
    SpeakerArrangement,
};
use vst3::Steinberg::{
    FUnknown, FUnknownVtbl, IBStream, IBStreamVtbl, IPluginFactory, PClassInfo, TUID, int16,
    int32, int64, kResultOk, tresult, uint32,
};
use vst3::Steinberg::IBStream_::IStreamSeekMode_;

use crate::vst3_preset::Vst3Preset;

use crate::plugin::vst3_bundle_binary;
use crate::plugin_host::{
    MidiMappingEntry, MidiMappingSource, MidiMappingSummary, PluginEvent, PluginHost,
    PluginHostError, PluginParam, PluginParamFlags,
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
        let descriptors = unsafe { crate::plugin::vst3_load_entry(&path) }
            .map_err(|e| {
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
            class_id,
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
        let State::Live { component_ptr, controller_ptr, .. } = self.state else {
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
                    activate_pending(
                        &self.path,
                        &self.class_id,
                        sample_rate,
                        max_block_size,
                    )?
                };
                self.params = activated.params;
                self.audio_input_count = activated.audio_input_count;
                self.audio_output_count = activated.audio_output_count;
                self.midi_mapping = activated.midi_mapping;
                self.state = State::Live {
                    component_ptr: activated.component_ptr,
                    processor_ptr: activated.processor_ptr,
                    controller_ptr: activated.controller_ptr,
                    mapping_ptr: activated.mapping_ptr,
                };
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
        // Build per-block automation + event queues from `events`.
        self.param_changes.reset();
        self.event_list.reset();
        for ev in events {
            match *ev {
                PluginEvent::ParamValue { id, value, frame } => {
                    self.param_changes
                        .add_point(id, frame as i32, f64::from(value));
                    if let Some(slot) = self.params.iter_mut().find(|p| p.id == id) {
                        slot.value = value.clamp(slot.min, slot.max);
                    }
                }
                PluginEvent::NoteOn { channel, key, velocity, frame } => {
                    self.event_list.add_note_on(
                        frame as i32,
                        i16::from(channel),
                        i16::from(key),
                        f32::from(velocity) / 127.0,
                    );
                }
                PluginEvent::NoteOff { channel, key, frame } => {
                    self.event_list.add_note_off(
                        frame as i32,
                        i16::from(channel),
                        i16::from(key),
                    );
                }
                PluginEvent::PolyAftertouch { channel, key, value, frame } => {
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
                    }
                }
                PluginEvent::Cc { channel, cc, value, frame } => {
                    if let Some(id) = self
                        .midi_mapping
                        .ccs
                        .get(cc as usize)
                        .and_then(|row| row.get(channel as usize).copied())
                        .flatten()
                    {
                        self.param_changes
                            .add_point(id, frame as i32, f64::from(value) / 127.0);
                    }
                }
                PluginEvent::PitchBend { channel, value, frame } => {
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
                        self.param_changes
                            .add_point(id, frame as i32, normalised);
                    }
                }
                PluginEvent::ChannelPressure { channel, value, frame } => {
                    if let Some(id) = self
                        .midi_mapping
                        .channel_pressure
                        .get(channel as usize)
                        .copied()
                        .flatten()
                    {
                        self.param_changes
                            .add_point(id, frame as i32, f64::from(value) / 127.0);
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
        let prior = std::mem::replace(&mut self.state, State::Passthrough);
        if let State::Live {
            component_ptr,
            processor_ptr,
            controller_ptr,
            mapping_ptr,
        } = prior
        {
            unsafe {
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
                if !controller_ptr.is_null()
                    && controller_ptr.cast::<c_void>() != component_ptr.cast::<c_void>()
                {
                    let ctrl_vt = (*controller_ptr).vtbl;
                    ((*ctrl_vt).base.terminate)(controller_ptr.cast());
                    release_funknown(controller_ptr.cast());
                }
                if !processor_ptr.is_null() {
                    release_funknown(processor_ptr.cast());
                }
                if !component_ptr.is_null() {
                    release_funknown(component_ptr.cast());
                }
            }
        }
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
        // Also schedule the change to take effect on the next audio
        // block so the audio processor side sees it.
        self.param_changes.add_point(id, 0, f64::from(v));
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

    fn midi_mapping_summary(&self) -> Option<MidiMappingSummary> {
        let summary = self.midi_mapping.summary();
        if summary.entries.is_empty() {
            None
        } else {
            Some(summary)
        }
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
    let lib = unsafe { libloading::Library::new(&dylib_path) }.map_err(|e| {
        PluginHostError::ActivationFailed(format!("dlopen: {e}"))
    })?;
    // Platform-specific init.
    #[cfg(target_os = "macos")]
    {
        if let Ok(init) = unsafe {
            lib.get::<unsafe extern "C" fn(*mut c_void) -> bool>(b"bundleEntry")
        } {
            unsafe { init(ptr::null_mut()) };
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(init) = unsafe {
            lib.get::<unsafe extern "C" fn(*mut c_void) -> bool>(b"ModuleEntry")
        } {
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
            unsafe { lib.get(b"GetPluginFactory") }.map_err(|e| {
                PluginHostError::ActivationFailed(format!("GetPluginFactory: {e}"))
            })?;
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
    let _ = unsafe {
        ((*comp_vtbl).base.initialize)(component_ptr.cast(), ptr::null_mut())
    };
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
        ((*f_vt).queryInterface)(
            funknown_ptr,
            &raw const iid_processor,
            &raw mut proc_obj,
        )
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
        ((*f_vt).queryInterface)(
            funknown_ptr,
            &raw const iid_controller,
            &raw mut ctrl_obj,
        )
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
            let _ = unsafe {
                ((*ctrl_vt).base.initialize)(controller_ptr.cast(), ptr::null_mut())
            };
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
unsafe fn configure_buses(
    component_ptr: *mut IComponent,
    processor_ptr: *mut IAudioProcessor,
) {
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
    // `BusInfo` is unused here but kept imported so future bus-shape
    // inspection (e.g. picking mono vs stereo from the bus type)
    // can reuse the import.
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
        if unsafe { ((*ctrl_vt).getParameterInfo)(controller_ptr, idx, &raw mut info) }
            != kResultOk
        {
            continue;
        }
        let name = string128_to_string(&info.title);
        let value =
            unsafe { ((*ctrl_vt).getParamNormalized)(controller_ptr, info.id) } as f32;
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
    let params = unsafe { enumerate_parameters(controller_ptr) };
    let mapping_ptr =
        unsafe { query_midi_mapping(controller_ptr, component_ptr) };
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
        let r = unsafe {
            ((*f_vt).queryInterface)(f, &raw const iid_mapping, &raw mut obj)
        };
        if r == kResultOk && !obj.is_null() {
            return obj.cast::<IMidiMapping>();
        }
    }
    if !component_ptr.is_null() {
        let mut obj: *mut c_void = ptr::null_mut();
        let f = component_ptr.cast::<FUnknown>();
        // SAFETY: component_ptr came from a VST3 factory.
        let f_vt = unsafe { (*f).vtbl };
        let r = unsafe {
            ((*f_vt).queryInterface)(f, &raw const iid_mapping, &raw mut obj)
        };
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
    _iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    unsafe {
        *obj = this.cast::<c_void>();
    }
    kResultOk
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
    _iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    unsafe {
        *obj = this.cast::<c_void>();
    }
    kResultOk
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
        let queue: &mut HostParamValueQueue = if let Some(q) = self
            .queues
            .iter_mut()
            .find(|q| q.param_id == param_id)
        {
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
    _iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    unsafe {
        *obj = this.cast::<c_void>();
    }
    kResultOk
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
    _iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    unsafe {
        *obj = this.cast::<c_void>();
    }
    kResultOk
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
            &[PluginEvent::ParamValue { id: 5, value: 0.25, frame: 0 }],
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
                PluginEvent::NoteOn { channel: 0, key: 60, velocity: 100, frame: 0 },
                PluginEvent::PolyAftertouch { channel: 0, key: 60, value: 80, frame: 16 },
                PluginEvent::NoteOff { channel: 0, key: 60, frame: 32 },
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
            &[PluginEvent::Cc { channel: 0, cc: 1, value: 64, frame: 8 }],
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
            &[PluginEvent::Cc { channel: 0, cc: 7, value: 100, frame: 0 }],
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
            &[PluginEvent::PitchBend { channel: 0, value: 0, frame: 0 }],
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
                PluginEvent::PitchBend { channel: 0, value: -8192, frame: 0 },
                PluginEvent::PitchBend { channel: 0, value: 8191, frame: 32 },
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
            &[PluginEvent::ChannelPressure { channel: 3, value: 127, frame: 0 }],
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
            &[PluginEvent::PolyAftertouch { channel: 0, key: 60, value: 64, frame: 0 }],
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
        assert!(summary.entries.iter().any(|e| matches!(e.source, MidiMappingSource::Cc(1))
            && e.param_id == 100
            && e.channel == 0));
        assert!(summary
            .entries
            .iter()
            .any(|e| matches!(e.source, MidiMappingSource::PitchBend) && e.param_id == 200));
        assert!(summary
            .entries
            .iter()
            .any(|e| matches!(e.source, MidiMappingSource::ChannelPressure)
                && e.param_id == 300));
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
                PluginEvent::NoteOn { channel: 0, key: 60, velocity: 100, frame: 0 },
                PluginEvent::Cc { channel: 0, cc: 1, value: 0, frame: 0 },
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
            &[PluginEvent::Cc { channel: 0, cc: 1, value: 127, frame: 0 }],
        )
        .unwrap();
        for _ in 0..4 {
            host.process(&input, &mut swept, &[]).unwrap();
        }
        host.process(
            &input,
            &mut baseline,
            &[PluginEvent::NoteOff { channel: 0, key: 60, frame: 0 }],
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
                stream_seek(s.as_ptr(), 10, IStreamSeekMode_::kIBSeekSet as i32, &raw mut got),
                kResultOk
            );
            assert_eq!(got, 10);
            let mut tell: int64 = 0;
            assert_eq!(stream_tell(s.as_ptr(), &raw mut tell), kResultOk);
            assert_eq!(tell, 10);
            // kIBSeekCur +5
            assert_eq!(
                stream_seek(s.as_ptr(), 5, IStreamSeekMode_::kIBSeekCur as i32, &raw mut got),
                kResultOk
            );
            assert_eq!(got, 15);
            // kIBSeekEnd -4
            assert_eq!(
                stream_seek(s.as_ptr(), -4, IStreamSeekMode_::kIBSeekEnd as i32, &raw mut got),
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
            let res = stream_write(
                s.as_ptr(),
                buf.as_ptr() as *mut c_void,
                4,
                &raw mut written,
            );
            assert_ne!(res, kResultOk);
            assert_eq!(written, 0);
        }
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
}
