//! VST3 plugin host.
//!
//! [`Vst3Host`] implements [`PluginHost`] for the VST3 plugin format
//! via the `vst3` raw bindings. The host opens a VST3 bundle,
//! retrieves its `IPluginFactory`, creates an `IComponent` instance,
//! queries `IAudioProcessor`, drives the `setupProcessing` ->
//! `setActive(true)` -> `setProcessing(true)` lifecycle, and routes
//! audio + events per block via `IAudioProcessor::process`.
//!
//! This module is allow-listed for `unsafe_code` because VST3
//! plugins are loaded through `libloading` and `GetPluginFactory` is
//! a raw C-ABI symbol; the host also juggles COM-style pointers
//! through `IComponent` and `IAudioProcessor` virtual tables.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr;

use vst3::Steinberg::Vst::{
    AudioBusBuffers, AudioBusBuffers__type0, IAudioProcessor, IAudioProcessor_iid,
    IComponent, IComponent_iid, ProcessData, ProcessSetup,
};
use vst3::Steinberg::{IPluginFactory, PClassInfo, TUID, kResultOk};

use crate::plugin::vst3_bundle_binary;
use crate::plugin_host::{PluginEvent, PluginHost, PluginHostError};

// VST3 process-mode and sample-size constants (from
// `Steinberg::Vst::ProcessModes` and `Steinberg::Vst::SymbolicSampleSizes`).
// Mirror the upstream enum so we do not depend on the runtime module
// being re-exported by this version of the `vst3` crate.
const PROCESS_MODE_REALTIME: i32 = 0;
const SAMPLE_SIZE_32: i32 = 0;

/// VST3 plugin host.
pub struct Vst3Host {
    state: State,
    path: PathBuf,
    class_id: String,
    sample_rate: f32,
    max_block_size: usize,
    /// De-interleaved input scratch sized to `max_block_size`.
    input_l: Vec<f32>,
    input_r: Vec<f32>,
    output_l: Vec<f32>,
    output_r: Vec<f32>,
}

enum State {
    /// No real plugin; `process` copies input to output.
    Passthrough,
    /// Bundle has been located and the class id confirmed in the
    /// factory, but instantiation is deferred to `activate`.
    Pending,
    /// Component + audio processor are live.
    Live {
        component_ptr: *mut IComponent,
        processor_ptr: *mut IAudioProcessor,
        // Library handle is leaked at activate time so the dylib
        // stays mapped for the lifetime of the runtime.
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
        // Validate the bundle has the class. We call vst3_load_entry,
        // which loads + enumerates + drops. If the class id is
        // present in the returned descriptors, the path is valid.
        let descriptors = unsafe { crate::plugin::vst3_load_entry(&path) }
            .map_err(|e| {
                PluginHostError::InstantiationFailed(format!(
                    "vst3_load_entry({}): {e}",
                    path.display()
                ))
            })?;
        let target = normalize_tuid(&class_id);
        let known = descriptors
            .iter()
            .any(|d| normalize_tuid(&d.id) == target);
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
            sample_rate: 0.0,
            max_block_size: 0,
            input_l: Vec::new(),
            input_r: Vec::new(),
            output_l: Vec::new(),
            output_r: Vec::new(),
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
            sample_rate: 0.0,
            max_block_size: 0,
            input_l: Vec::new(),
            input_r: Vec::new(),
            output_l: Vec::new(),
            output_r: Vec::new(),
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
                let (component_ptr, processor_ptr) = unsafe {
                    activate_pending(
                        &self.path,
                        &self.class_id,
                        sample_rate,
                        max_block_size,
                    )?
                };
                self.state = State::Live {
                    component_ptr,
                    processor_ptr,
                };
                Ok(())
            }
        }
    }

    fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        _events: &[PluginEvent],
    ) -> Result<(), PluginHostError> {
        if input.len() != output.len() {
            return Err(PluginHostError::HostFailure(format!(
                "input/output length mismatch: {} vs {}",
                input.len(),
                output.len()
            )));
        }
        let frames = input.len() / 2;
        match self.state {
            State::Passthrough => {
                output.copy_from_slice(input);
                Ok(())
            }
            State::Pending => Err(PluginHostError::NotActivated),
            State::Live { processor_ptr, .. } => unsafe {
                process_live(ProcessLiveArgs {
                    processor_ptr,
                    input_l: &mut self.input_l,
                    input_r: &mut self.input_r,
                    output_l: &mut self.output_l,
                    output_r: &mut self.output_r,
                    interleaved_in: input,
                    interleaved_out: output,
                    frames,
                })
            },
        }
    }

    fn deactivate(&mut self) {
        let prior = std::mem::replace(&mut self.state, State::Passthrough);
        if let State::Live {
            component_ptr,
            processor_ptr,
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
                if !processor_ptr.is_null() {
                    // Release on the FUnknown side of the
                    // processor and component interfaces.
                    release_funknown(processor_ptr.cast());
                }
                if !component_ptr.is_null() {
                    release_funknown(component_ptr.cast());
                }
            }
        }
        self.sample_rate = 0.0;
        self.max_block_size = 0;
    }
}

/// Call `FUnknown::release` through the v-table. Safe to call on
/// any pointer to a struct whose first field is the `FUnknown`
/// v-table (CLAP-style COM layout).
unsafe fn release_funknown(this: *mut std::ffi::c_void) {
    if this.is_null() {
        return;
    }
    let funknown = this.cast::<vst3::Steinberg::FUnknown>();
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

/// GetPluginFactory: returns *mut IPluginFactory.
type GetFactory = unsafe extern "C" fn() -> *mut IPluginFactory;

unsafe fn activate_pending(
    path: &Path,
    class_id: &str,
    sample_rate: f32,
    max_block_size: usize,
) -> Result<(*mut IComponent, *mut IAudioProcessor), PluginHostError> {
    // Load the bundle binary and leak the library handle so the
    // dylib stays mapped for the runtime's lifetime.
    let dylib_path = vst3_bundle_binary(path).ok_or_else(|| {
        PluginHostError::ActivationFailed(format!(
            "no executable in VST3 bundle `{}`",
            path.display()
        ))
    })?;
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
    // Detach the symbol's library lifetime and leak the library so
    // the function pointer + factory remain valid for the host's
    // lifetime. `Symbol` does not implement `Drop`, so we let it go
    // out of scope by binding it to `_`.
    let _ = get_factory;
    let _ = Box::leak(Box::new(lib));

    // Find the class index whose id matches `class_id`.
    let f_vtbl = unsafe { (*factory_ptr).vtbl };
    let count = unsafe { ((*f_vtbl).countClasses)(factory_ptr) };
    let target = normalize_tuid(class_id);
    let mut tuid: TUID = [0; 16];
    let mut matched = false;
    for i in 0..count {
        let mut info: PClassInfo = unsafe { std::mem::zeroed() };
        let info_ptr = &raw mut info;
        if unsafe { ((*f_vtbl).getClassInfo)(factory_ptr, i, info_ptr) } != kResultOk {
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
    // initialize(null_host_context). Cast through FUnknown vtable
    // because IComponent inherits IPluginBase.
    let _ = unsafe {
        ((*comp_vtbl).base.initialize)(component_ptr.cast(), ptr::null_mut())
    };

    // Query IAudioProcessor via the FUnknown layer.
    let iid_processor: TUID = IAudioProcessor_iid;
    let mut proc_obj: *mut c_void = ptr::null_mut();
    let funknown_ptr = component_ptr.cast::<vst3::Steinberg::FUnknown>();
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
    let processor_ptr = proc_obj.cast::<IAudioProcessor>();
    let proc_vtbl = unsafe { (*processor_ptr).vtbl };

    // setupProcessing.
    let mut setup = ProcessSetup {
        processMode: PROCESS_MODE_REALTIME,
        symbolicSampleSize: SAMPLE_SIZE_32,
        maxSamplesPerBlock: max_block_size as i32,
        sampleRate: f64::from(sample_rate),
    };
    let result = unsafe {
        ((*proc_vtbl).setupProcessing)(processor_ptr, &raw mut setup)
    };
    if result != kResultOk {
        unsafe {
            release_funknown(processor_ptr.cast());
            release_funknown(component_ptr.cast());
        }
        return Err(PluginHostError::ActivationFailed(format!(
            "setupProcessing failed (result {result})"
        )));
    }
    unsafe {
        // setActive(true).
        ((*comp_vtbl).setActive)(component_ptr, 1);
        // setProcessing(true).
        ((*proc_vtbl).setProcessing)(processor_ptr, 1);
    }

    Ok((component_ptr, processor_ptr))
}

struct ProcessLiveArgs<'a> {
    processor_ptr: *mut IAudioProcessor,
    input_l: &'a mut Vec<f32>,
    input_r: &'a mut Vec<f32>,
    output_l: &'a mut Vec<f32>,
    output_r: &'a mut Vec<f32>,
    interleaved_in: &'a [f32],
    interleaved_out: &'a mut [f32],
    frames: usize,
}

unsafe fn process_live(args: ProcessLiveArgs<'_>) -> Result<(), PluginHostError> {
    let ProcessLiveArgs {
        processor_ptr,
        input_l,
        input_r,
        output_l,
        output_r,
        interleaved_in,
        interleaved_out,
        frames,
    } = args;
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
    // Build channel pointer arrays. The plugin reads input_*
    // (constant during the call) and writes output_*; both have
    // capacity >= frames.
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
        inputs: &raw mut input_bus,
        outputs: &raw mut output_bus,
        inputParameterChanges: ptr::null_mut(),
        outputParameterChanges: ptr::null_mut(),
        inputEvents: ptr::null_mut(),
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
            panic!("expected open to fail on missing path");
        };
        assert!(matches!(err, PluginHostError::InstantiationFailed(_)));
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
        host.deactivate();
    }
}
