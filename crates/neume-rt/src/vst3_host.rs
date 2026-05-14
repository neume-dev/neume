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
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(clippy::ptr_as_ptr)]
#![allow(clippy::borrow_as_ptr)]
#![allow(clippy::ref_as_ptr)]
#![allow(clippy::unnecessary_cast)]
#![allow(clippy::similar_names)]
#![allow(clippy::needless_lifetimes)]
#![allow(clippy::redundant_closure)]
#![allow(clippy::items_after_statements)]
#![allow(clippy::single_match_else)]
#![allow(clippy::unit_arg)]
#![allow(clippy::drop_non_drop)]
#![allow(clippy::forget_non_drop)]
#![allow(clippy::match_single_binding)]
#![allow(clippy::manual_let_else)]
#![allow(clippy::cast_possible_truncation)]
#![allow(clippy::cast_sign_loss)]
#![allow(clippy::cast_possible_wrap)]
#![allow(clippy::cast_lossless)]
#![allow(clippy::too_many_lines)]

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr;

use vst3::Steinberg::Vst::{
    AudioBusBuffers, AudioBusBuffers__type0, Event, Event__type0, Event_::EventTypes_,
    IAudioProcessor, IAudioProcessor_iid, IComponent, IComponent_iid, IEditController,
    IEditController_iid, IEventList, IEventListVtbl, IParamValueQueue, IParamValueQueueVtbl,
    IParameterChanges, IParameterChangesVtbl, NoteOffEvent, NoteOnEvent, ParameterInfo,
    ParameterInfo_::ParameterFlags_, PolyPressureEvent, ProcessData, ProcessSetup,
};
use vst3::Steinberg::{
    FUnknown, FUnknownVtbl, IPluginFactory, PClassInfo, TUID, int16, int32, kResultOk, tresult,
    uint32,
};

use crate::plugin::vst3_bundle_binary;
use crate::plugin_host::{
    PluginEvent, PluginHost, PluginHostError, PluginParam, PluginParamFlags,
};

// VST3 process-mode and sample-size constants (from
// `Steinberg::Vst::ProcessModes` and `Steinberg::Vst::SymbolicSampleSizes`).
const PROCESS_MODE_REALTIME: i32 = 0;
const SAMPLE_SIZE_32: i32 = 0;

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
    input_l: Vec<f32>,
    input_r: Vec<f32>,
    output_l: Vec<f32>,
    output_r: Vec<f32>,
    /// Cached parameter list. Stores normalized values in `value`.
    params: Vec<PluginParam>,
    /// Host-side COM objects driven from the audio thread.
    param_changes: Box<HostParameterChanges>,
    event_list: Box<HostEventList>,
}

enum State {
    /// No real plugin; `process` copies input to output.
    Passthrough,
    /// Bundle has been located and the class id confirmed in the
    /// factory, but instantiation is deferred to `activate`.
    Pending,
    /// Component + audio processor are live. Controller is `null`
    /// when the plugin does not expose `IEditController`.
    Live {
        component_ptr: *mut IComponent,
        processor_ptr: *mut IAudioProcessor,
        controller_ptr: *mut IEditController,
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
                plugin_name = d.name.clone();
                plugin_vendor = d.vendor.clone();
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
            input_l: Vec::new(),
            input_r: Vec::new(),
            output_l: Vec::new(),
            output_r: Vec::new(),
            params: Vec::new(),
            param_changes: HostParameterChanges::new(),
            event_list: HostEventList::new(),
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
            input_l: Vec::new(),
            input_r: Vec::new(),
            output_l: Vec::new(),
            output_r: Vec::new(),
            params: Vec::new(),
            param_changes: HostParameterChanges::new(),
            event_list: HostEventList::new(),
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

    fn ensure_buffers(&mut self, block: usize) {
        if self.input_l.len() < block {
            self.input_l.resize(block, 0.0);
            self.input_r.resize(block, 0.0);
            self.output_l.resize(block, 0.0);
            self.output_r.resize(block, 0.0);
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
        self.sample_rate = sample_rate;
        self.max_block_size = max_block_size;
        self.ensure_buffers(max_block_size);

        match self.state {
            State::Passthrough => Ok(()),
            State::Live { .. } => Err(PluginHostError::ActivationFailed(
                "already activated".to_owned(),
            )),
            State::Pending => {
                let (component_ptr, processor_ptr, controller_ptr, params) = unsafe {
                    activate_pending(
                        &self.path,
                        &self.class_id,
                        sample_rate,
                        max_block_size,
                    )?
                };
                self.params = params;
                self.state = State::Live {
                    component_ptr,
                    processor_ptr,
                    controller_ptr,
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
                        .add_point(id, frame as i32, value as f64);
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
                    self.event_list.add_poly_pressure(
                        frame as i32,
                        i16::from(channel),
                        i16::from(key),
                        f32::from(value) / 127.0,
                    );
                }
                PluginEvent::Cc { .. }
                | PluginEvent::PitchBend { .. }
                | PluginEvent::ChannelPressure { .. } => {
                    // VST3 routes MIDI CC, pitch bend, and channel
                    // pressure through IMidiMapping -> parameter
                    // events. Each plugin chooses its own controller
                    // -> parameter mapping; without per-plugin
                    // configuration we cannot know which parameter
                    // id to target. The host accepts the events but
                    // does not forward them. (Hosts that wire these
                    // up call `set_param` instead with the user's
                    // chosen mapping.)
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
                process_live(
                    processor_ptr,
                    &mut self.input_l,
                    &mut self.input_r,
                    &mut self.output_l,
                    &mut self.output_r,
                    input,
                    output,
                    frames,
                    &mut *self.param_changes,
                    &mut *self.event_list,
                )
            },
        }
    }

    fn deactivate(&mut self) {
        let prior = std::mem::replace(&mut self.state, State::Passthrough);
        if let State::Live {
            component_ptr,
            processor_ptr,
            controller_ptr,
        } = prior
        {
            unsafe {
                if !processor_ptr.is_null() {
                    let vtbl = (*processor_ptr).vtbl;
                    ((*vtbl).setProcessing)(processor_ptr, 0);
                }
                if !component_ptr.is_null() {
                    let cvtbl = (*component_ptr).vtbl;
                    ((*cvtbl).setActive)(component_ptr, 0);
                }
                if !controller_ptr.is_null() && controller_ptr as *mut c_void != component_ptr as *mut c_void {
                    release_funknown(controller_ptr as *mut _);
                }
                if !processor_ptr.is_null() {
                    release_funknown(processor_ptr as *mut _);
                }
                if !component_ptr.is_null() {
                    release_funknown(component_ptr as *mut _);
                }
            }
        }
        self.sample_rate = 0.0;
        self.max_block_size = 0;
    }

    fn params(&self) -> Vec<PluginParam> {
        // Refresh the live values for every cached entry if a
        // controller is available. This keeps the snapshot accurate
        // even when automation has run inside `process` (the cached
        // entries are updated there too, but a host-side caller
        // that toggled state directly through the controller will
        // also see it here).
        let mut out = self.params.clone();
        if let State::Live { controller_ptr, .. } = self.state {
            if !controller_ptr.is_null() {
                let vt = unsafe { (*controller_ptr).vtbl };
                for p in &mut out {
                    let v = unsafe { ((*vt).getParamNormalized)(controller_ptr, p.id) };
                    p.value = v as f32;
                }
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
        if let State::Live { controller_ptr, .. } = self.state {
            if !controller_ptr.is_null() {
                let vt = unsafe { (*controller_ptr).vtbl };
                let r = unsafe {
                    ((*vt).setParamNormalized)(controller_ptr, id, v as f64)
                };
                if r != kResultOk {
                    return Err(PluginHostError::HostFailure(format!(
                        "IEditController::setParamNormalized({id}) failed (result {r})"
                    )));
                }
            }
        }
        // Also schedule the change to take effect on the next audio
        // block so the audio processor side sees it.
        self.param_changes.add_point(id, 0, v as f64);
        Ok(())
    }

    fn get_param(&self, id: u32) -> Option<f32> {
        // Prefer the live controller value if present.
        if let State::Live { controller_ptr, .. } = self.state {
            if !controller_ptr.is_null()
                && self.params.iter().any(|p| p.id == id)
            {
                let vt = unsafe { (*controller_ptr).vtbl };
                let v = unsafe { ((*vt).getParamNormalized)(controller_ptr, id) };
                return Some(v as f32);
            }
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
}

/// Call `FUnknown::release` through the v-table. Safe to call on
/// any pointer to a struct whose first field is the `FUnknown`
/// v-table.
unsafe fn release_funknown(this: *mut c_void) {
    if this.is_null() {
        return;
    }
    let funknown = this as *mut FUnknown;
    let vtbl = (*funknown).vtbl;
    ((*vtbl).release)(funknown);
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
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

unsafe fn activate_pending(
    path: &Path,
    class_id: &str,
    sample_rate: f32,
    max_block_size: usize,
) -> Result<
    (
        *mut IComponent,
        *mut IAudioProcessor,
        *mut IEditController,
        Vec<PluginParam>,
    ),
    PluginHostError,
> {
    // Load the bundle binary and leak the library handle so the
    // dylib stays mapped for the runtime's lifetime.
    let dylib_path = vst3_bundle_binary(path).ok_or_else(|| {
        PluginHostError::ActivationFailed(format!(
            "no executable in VST3 bundle `{}`",
            path.display()
        ))
    })?;
    let lib = libloading::Library::new(&dylib_path).map_err(|e| {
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
    // GetPluginFactory: returns *mut IPluginFactory.
    type GetFactory = unsafe extern "C" fn() -> *mut IPluginFactory;
    let get_factory: libloading::Symbol<GetFactory> = unsafe {
        lib.get(b"GetPluginFactory")
    }
    .map_err(|e| {
        PluginHostError::ActivationFailed(format!("GetPluginFactory: {e}"))
    })?;
    let factory_ptr = unsafe { get_factory() };
    if factory_ptr.is_null() {
        return Err(PluginHostError::ActivationFailed(
            "GetPluginFactory returned null".to_owned(),
        ));
    }
    // Leak the library so the function pointer + factory remain
    // valid for the host's lifetime.
    std::mem::forget(get_factory);
    let _ = Box::leak(Box::new(lib));

    // Find the class index whose id matches `class_id`.
    let f_vtbl = (*factory_ptr).vtbl;
    let count = ((*f_vtbl).countClasses)(factory_ptr) as i32;
    let target = normalize_tuid(class_id);
    let mut tuid: TUID = [0; 16];
    let mut matched = false;
    for i in 0..count {
        let mut info: PClassInfo = std::mem::zeroed();
        if ((*f_vtbl).getClassInfo)(factory_ptr, i, &mut info) != kResultOk {
            continue;
        }
        let mut hex = String::with_capacity(32);
        for b in info.cid {
            use std::fmt::Write;
            let _ = write!(hex, "{:02x}", b as u8);
        }
        if hex == target {
            tuid = info.cid;
            matched = true;
            break;
        }
    }
    if !matched {
        return Err(PluginHostError::ActivationFailed(format!(
            "class id `{class_id}` not found in VST3 factory"
        )));
    }
    // Create an IComponent instance.
    let mut comp_obj: *mut c_void = ptr::null_mut();
    let iid_component: TUID = IComponent_iid;
    let result = ((*f_vtbl).createInstance)(
        factory_ptr,
        tuid.as_ptr(),
        iid_component.as_ptr(),
        &mut comp_obj as *mut *mut c_void,
    );
    if result != kResultOk || comp_obj.is_null() {
        return Err(PluginHostError::ActivationFailed(format!(
            "IPluginFactory::createInstance failed (result {result})"
        )));
    }
    let component_ptr = comp_obj as *mut IComponent;
    let comp_vtbl = (*component_ptr).vtbl;
    let _ = ((*comp_vtbl).base.initialize)(component_ptr as *mut _, ptr::null_mut());

    // Query IAudioProcessor via the FUnknown layer.
    let iid_processor: TUID = IAudioProcessor_iid;
    let mut proc_obj: *mut c_void = ptr::null_mut();
    let funknown_ptr = component_ptr as *mut FUnknown;
    let f_vt = (*funknown_ptr).vtbl;
    let result = ((*f_vt).queryInterface)(
        funknown_ptr,
        &iid_processor as *const TUID,
        &mut proc_obj as *mut *mut c_void,
    );
    if result != kResultOk || proc_obj.is_null() {
        release_funknown(component_ptr as *mut _);
        return Err(PluginHostError::ActivationFailed(
            "queryInterface(IAudioProcessor) failed".to_owned(),
        ));
    }
    let processor_ptr = proc_obj as *mut IAudioProcessor;
    let proc_vtbl = (*processor_ptr).vtbl;

    // Query IEditController. Try sharing the same object via
    // queryInterface first (single-component plugins). If that
    // fails, try creating the controller as a separate class.
    let iid_controller: TUID = IEditController_iid;
    let mut ctrl_obj: *mut c_void = ptr::null_mut();
    let _ = ((*f_vt).queryInterface)(
        funknown_ptr,
        &iid_controller as *const TUID,
        &mut ctrl_obj as *mut *mut c_void,
    );
    let mut controller_ptr = ctrl_obj as *mut IEditController;
    if controller_ptr.is_null() {
        // Try a separate controller class via IComponent::getControllerClassId.
        let mut ctrl_cid: TUID = [0; 16];
        let r = ((*comp_vtbl).getControllerClassId)(component_ptr, ctrl_cid.as_mut_ptr() as *mut TUID);
        if r == kResultOk {
            let mut ctrl_inst: *mut c_void = ptr::null_mut();
            let r2 = ((*f_vtbl).createInstance)(
                factory_ptr,
                ctrl_cid.as_ptr(),
                iid_controller.as_ptr(),
                &mut ctrl_inst as *mut *mut c_void,
            );
            if r2 == kResultOk && !ctrl_inst.is_null() {
                controller_ptr = ctrl_inst as *mut IEditController;
                // initialize() the freshly-created controller with a
                // null host context. Production hosts pass a real
                // IHostApplication implementation; null is accepted
                // by every well-behaved VST3 controller as long as
                // the controller does not need host services.
                let ctrl_vt = (*controller_ptr).vtbl;
                let _ = ((*ctrl_vt).base.initialize)(
                    controller_ptr as *mut _,
                    ptr::null_mut(),
                );
            }
        }
    }

    // setupProcessing.
    let mut setup = ProcessSetup {
        processMode: PROCESS_MODE_REALTIME,
        symbolicSampleSize: SAMPLE_SIZE_32,
        maxSamplesPerBlock: max_block_size as i32,
        sampleRate: f64::from(sample_rate),
    };
    let result = ((*proc_vtbl).setupProcessing)(processor_ptr, &mut setup);
    if result != kResultOk {
        if !controller_ptr.is_null() && controller_ptr as *mut c_void != component_ptr as *mut c_void {
            release_funknown(controller_ptr as *mut _);
        }
        release_funknown(processor_ptr as *mut _);
        release_funknown(component_ptr as *mut _);
        return Err(PluginHostError::ActivationFailed(format!(
            "setupProcessing failed (result {result})"
        )));
    }
    // setActive(true).
    ((*comp_vtbl).setActive)(component_ptr, 1);
    // setProcessing(true).
    ((*proc_vtbl).setProcessing)(processor_ptr, 1);

    // Enumerate parameters off the controller.
    let mut params = Vec::new();
    if !controller_ptr.is_null() {
        let ctrl_vt = (*controller_ptr).vtbl;
        let pcount = ((*ctrl_vt).getParameterCount)(controller_ptr) as i32;
        for idx in 0..pcount {
            let mut info: ParameterInfo = std::mem::zeroed();
            if ((*ctrl_vt).getParameterInfo)(controller_ptr, idx, &mut info) != kResultOk {
                continue;
            }
            let name = string128_to_string(&info.title);
            let value = ((*ctrl_vt).getParamNormalized)(controller_ptr, info.id) as f32;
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
    }

    Ok((component_ptr, processor_ptr, controller_ptr, params))
}

#[allow(clippy::too_many_arguments)]
unsafe fn process_live(
    processor_ptr: *mut IAudioProcessor,
    input_l: &mut Vec<f32>,
    input_r: &mut Vec<f32>,
    output_l: &mut Vec<f32>,
    output_r: &mut Vec<f32>,
    interleaved_in: &[f32],
    interleaved_out: &mut [f32],
    frames: usize,
    param_changes: &mut HostParameterChanges,
    event_list: &mut HostEventList,
) -> Result<(), PluginHostError> {
    if input_l.len() < frames {
        input_l.resize(frames, 0.0);
        input_r.resize(frames, 0.0);
        output_l.resize(frames, 0.0);
        output_r.resize(frames, 0.0);
    }
    for i in 0..frames {
        input_l[i] = interleaved_in[2 * i];
        input_r[i] = interleaved_in[2 * i + 1];
    }
    let mut in_chans: [*mut f32; 2] = [input_l.as_mut_ptr(), input_r.as_mut_ptr()];
    let mut out_chans: [*mut f32; 2] = [output_l.as_mut_ptr(), output_r.as_mut_ptr()];
    let mut input_bus = AudioBusBuffers {
        numChannels: 2,
        silenceFlags: 0,
        __field0: AudioBusBuffers__type0 {
            channelBuffers32: in_chans.as_mut_ptr(),
        },
    };
    let mut output_bus = AudioBusBuffers {
        numChannels: 2,
        silenceFlags: 0,
        __field0: AudioBusBuffers__type0 {
            channelBuffers32: out_chans.as_mut_ptr(),
        },
    };
    let mut data = ProcessData {
        processMode: PROCESS_MODE_REALTIME,
        symbolicSampleSize: SAMPLE_SIZE_32,
        numSamples: frames as i32,
        numInputs: 1,
        numOutputs: 1,
        inputs: &mut input_bus,
        outputs: &mut output_bus,
        inputParameterChanges: param_changes.as_ptr(),
        outputParameterChanges: ptr::null_mut(),
        inputEvents: event_list.as_ptr(),
        outputEvents: ptr::null_mut(),
        processContext: ptr::null_mut(),
    };
    let proc_vtbl = unsafe { (*processor_ptr).vtbl };
    let result = unsafe { ((*proc_vtbl).process)(processor_ptr, &mut data) };
    if result != kResultOk {
        return Err(PluginHostError::HostFailure(format!(
            "IAudioProcessor::process failed (result {result})"
        )));
    }
    for i in 0..frames {
        interleaved_out[2 * i] = output_l[i];
        interleaved_out[2 * i + 1] = output_r[i];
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
    _this: *mut FUnknown,
    _iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    *obj = _this as *mut c_void;
    kResultOk
}

unsafe extern "system" fn noop_addref(_this: *mut FUnknown) -> uint32 {
    1
}

unsafe extern "system" fn noop_release(_this: *mut FUnknown) -> uint32 {
    1
}

unsafe extern "system" fn queue_get_parameter_id(this: *mut IParamValueQueue) -> u32 {
    let q = this as *mut HostParamValueQueue;
    (*q).param_id
}

unsafe extern "system" fn queue_get_point_count(this: *mut IParamValueQueue) -> int32 {
    let q = this as *mut HostParamValueQueue;
    (*q).point_count as int32
}

unsafe extern "system" fn queue_get_point(
    this: *mut IParamValueQueue,
    index: int32,
    sample_offset: *mut int32,
    value: *mut f64,
) -> tresult {
    let q = this as *mut HostParamValueQueue;
    if index < 0 || (index as usize) >= (*q).point_count {
        return -1;
    }
    let (so, v) = (*q).points[index as usize];
    *sample_offset = so;
    *value = v;
    kResultOk
}

unsafe extern "system" fn queue_add_point(
    this: *mut IParamValueQueue,
    sample_offset: int32,
    value: f64,
    out_index: *mut int32,
) -> tresult {
    let q = this as *mut HostParamValueQueue;
    if (*q).point_count >= MAX_POINTS_PER_QUEUE {
        return -1;
    }
    let idx = (*q).point_count;
    (*q).points[idx] = (sample_offset, value);
    (*q).point_count += 1;
    if !out_index.is_null() {
        *out_index = idx as int32;
    }
    kResultOk
}

impl HostParamValueQueue {
    fn new(param_id: u32) -> Box<Self> {
        Box::new(Self {
            iface: IParamValueQueue {
                vtbl: &PARAM_QUEUE_VTBL,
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
    _this: *mut FUnknown,
    _iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    *obj = _this as *mut c_void;
    kResultOk
}

unsafe extern "system" fn changes_get_parameter_count(this: *mut IParameterChanges) -> int32 {
    let h = this as *mut HostParameterChanges;
    (*h).queues.len() as int32
}

unsafe extern "system" fn changes_get_parameter_data(
    this: *mut IParameterChanges,
    index: int32,
) -> *mut IParamValueQueue {
    let h = this as *mut HostParameterChanges;
    if index < 0 || (index as usize) >= (*h).queues.len() {
        return ptr::null_mut();
    }
    let q = (&mut (*h).queues)[index as usize].as_mut() as *mut HostParamValueQueue;
    q as *mut IParamValueQueue
}

unsafe extern "system" fn changes_add_parameter_data(
    this: *mut IParameterChanges,
    id: *const u32,
    out_index: *mut int32,
) -> *mut IParamValueQueue {
    let h = this as *mut HostParameterChanges;
    let param_id = *id;
    // Re-use an existing queue for the same id if present.
    for (i, q) in (*h).queues.iter_mut().enumerate() {
        if q.param_id == param_id {
            if !out_index.is_null() {
                *out_index = i as int32;
            }
            return q.as_mut() as *mut HostParamValueQueue as *mut IParamValueQueue;
        }
    }
    if (*h).queues.len() >= MAX_PARAM_QUEUES {
        return ptr::null_mut();
    }
    let mut new_q = HostParamValueQueue::new(param_id);
    let raw = new_q.as_mut() as *mut HostParamValueQueue as *mut IParamValueQueue;
    let idx = (*h).queues.len();
    (*h).queues.push(new_q);
    if !out_index.is_null() {
        *out_index = idx as int32;
    }
    raw
}

impl HostParameterChanges {
    fn new() -> Box<Self> {
        Box::new(Self {
            iface: IParameterChanges {
                vtbl: &PARAM_CHANGES_VTBL,
            },
            queues: Vec::with_capacity(MAX_PARAM_QUEUES),
        })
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
        self as *mut HostParameterChanges as *mut IParameterChanges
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
    _this: *mut FUnknown,
    _iid: *const TUID,
    obj: *mut *mut c_void,
) -> tresult {
    *obj = _this as *mut c_void;
    kResultOk
}

unsafe extern "system" fn events_get_event_count(this: *mut IEventList) -> int32 {
    let e = this as *mut HostEventList;
    (*e).events.len() as int32
}

unsafe extern "system" fn events_get_event(
    this: *mut IEventList,
    index: int32,
    out: *mut Event,
) -> tresult {
    let e = this as *mut HostEventList;
    if index < 0 || (index as usize) >= (*e).events.len() {
        return -1;
    }
    *out = (&(*e).events)[index as usize];
    kResultOk
}

unsafe extern "system" fn events_add_event(this: *mut IEventList, ev: *mut Event) -> tresult {
    let e = this as *mut HostEventList;
    if (*e).events.len() >= MAX_EVENTS_PER_BLOCK {
        return -1;
    }
    (*e).events.push(*ev);
    kResultOk
}

impl HostEventList {
    fn new() -> Box<Self> {
        Box::new(Self {
            iface: IEventList {
                vtbl: &EVENT_LIST_VTBL,
            },
            events: Vec::with_capacity(MAX_EVENTS_PER_BLOCK),
        })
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
        self as *mut HostEventList as *mut IEventList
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
        let err = match result {
            Ok(_) => panic!("expected open to fail on missing path"),
            Err(e) => e,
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
            assert_eq!(events_get_event(list.as_ptr(), 0, &mut e), kResultOk);
            assert_eq!(u32::from(e.r#type), EventTypes_::kNoteOnEvent as u32);
            assert_eq!(e.sampleOffset, 8);
            assert_eq!(events_get_event(list.as_ptr(), 1, &mut e), kResultOk);
            assert_eq!(u32::from(e.r#type), EventTypes_::kNoteOffEvent as u32);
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
            assert_eq!(events_get_event(list.as_ptr(), 0, &mut e), kResultOk);
            assert_eq!(u32::from(e.r#type), EventTypes_::kPolyPressureEvent as u32);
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
            assert_eq!(queue_get_point(q0, 0, &mut so, &mut v), kResultOk);
            assert_eq!(so, 0);
            assert!((v - 0.1).abs() < 1e-9);
            assert_eq!(queue_get_point(q0, 1, &mut so, &mut v), kResultOk);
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
}
