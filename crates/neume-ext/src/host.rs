//! Fuel-metered Wasmtime component host.

use std::sync::{Arc, Mutex};

use neume_core::{MidiEvent, Pattern, StreamStep, TimePattern};
use neume_ext_contract::{Manifest, ManifestError};
use neume_pattern_transform::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
    PatternTransformRegistry,
};
use thiserror::Error;
use wasmtime::component::{Component, InstancePre, Linker};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder, Trap};

use crate::abi::{decode_apply, decode_step, encode_apply, encode_unfold};
/// Extension loading or generator-execution failure.
#[derive(Debug, Error)]
pub enum ExtError {
    /// The metadata-only component manifest violates its contract.
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    /// Runtime engine configuration failed.
    #[error("could not configure extension runtime: {0}")]
    Engine(String),
    /// Component bytes are invalid.
    #[error("could not compile extension component: {0}")]
    Compile(String),
    /// The component requests ambient imports or has incompatible imports.
    #[error("extension imports are not permitted: {0}")]
    Imports(String),
    /// A required export is missing or has the wrong WIT type.
    #[error("extension ABI mismatch: {0}")]
    Export(String),
    /// A resource or payload bound was exceeded.
    #[error("extension resource limit: {0}")]
    Limit(String),
    /// Deterministic wire data is invalid.
    #[error("extension ABI payload error: {0}")]
    Abi(String),
    /// Guest execution trapped or returned an explicit error.
    #[error("extension execution failed: {0}")]
    Execution(String),
}

/// Resource ceilings applied independently to every component call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostLimits {
    /// Largest accepted component binary.
    pub max_component_bytes: usize,
    /// Maximum linear-memory size per memory.
    pub max_memory_bytes: usize,
    /// Maximum table elements per table.
    pub max_table_elements: usize,
    /// Maximum core instances created in one store.
    pub max_instances: usize,
    /// Maximum encoded request or response bytes.
    pub max_call_bytes: usize,
    /// Maximum events accepted or returned.
    pub max_events: usize,
    /// Maximum arguments at any list/tuple level.
    pub max_args: usize,
    /// Maximum recursive `PatternTransformArg` depth.
    pub max_arg_depth: usize,
    /// Maximum generator-state bytes.
    pub max_state_bytes: usize,
}

impl Default for HostLimits {
    fn default() -> Self {
        Self {
            max_component_bytes: 16 * 1024 * 1024,
            max_memory_bytes: 16 * 1024 * 1024,
            max_table_elements: 4_096,
            max_instances: 64,
            max_call_bytes: 8 * 1024 * 1024,
            max_events: 100_000,
            max_args: 1_024,
            max_arg_depth: 16,
            max_state_bytes: 1024 * 1024,
        }
    }
}

impl HostLimits {
    fn validate(&self) -> Result<(), ExtError> {
        if self.max_component_bytes == 0
            || self.max_memory_bytes < 65_536
            || self.max_instances == 0
            || self.max_call_bytes == 0
            || self.max_events == 0
            || self.max_args == 0
            || self.max_state_bytes == 0
        {
            return Err(ExtError::Limit(
                "all limits must be positive and memory must permit one Wasm page".to_owned(),
            ));
        }
        Ok(())
    }
}

struct StoreData {
    limits: StoreLimits,
}

struct PreparedComponent {
    engine: Engine,
    instance: InstancePre<StoreData>,
    fuel: u64,
    limits: HostLimits,
}

/// Wasmtime engine configured for deterministic, authority-free components.
pub struct ExtensionHost {
    engine: Engine,
    fuel_per_call: u64,
    limits: HostLimits,
}

impl ExtensionHost {
    /// Construct a host with default resource ceilings and fuel metering.
    #[must_use]
    pub fn new(fuel_per_call: u64) -> Self {
        Self::with_limits(fuel_per_call, HostLimits::default())
            .expect("static Wasmtime configuration is valid")
    }

    /// Construct a host with explicit resource ceilings.
    ///
    /// # Errors
    ///
    /// Returns [`ExtError::Limit`] for invalid ceilings or
    /// [`ExtError::Engine`] when Wasmtime rejects deterministic configuration.
    pub fn with_limits(fuel_per_call: u64, limits: HostLimits) -> Result<Self, ExtError> {
        limits.validate()?;
        let mut config = Config::new();
        config.consume_fuel(true);
        config.wasm_component_model(true);
        config.cranelift_nan_canonicalization(true);
        let engine = Engine::new(&config).map_err(|error| ExtError::Engine(error.to_string()))?;
        Ok(Self {
            engine,
            fuel_per_call,
            limits,
        })
    }

    /// Compile, link without host imports, and validate declared exports.
    ///
    /// # Errors
    ///
    /// Returns a manifest, compilation, import, resource, or ABI error.
    pub fn load(&self, wasm: &[u8], manifest: &Manifest) -> Result<LoadedExtension, ExtError> {
        manifest.validate()?;
        if wasm.len() > self.limits.max_component_bytes {
            return Err(ExtError::Limit(format!(
                "component has {} bytes; limit is {}",
                wasm.len(),
                self.limits.max_component_bytes
            )));
        }
        let component = Component::new(&self.engine, wasm)
            .map_err(|error| ExtError::Compile(error.to_string()))?;

        // This linker intentionally has no definitions. Any WASI, filesystem,
        // clock, random, network, or other host import therefore fails here.
        let linker = Linker::<StoreData>::new(&self.engine);
        let instance = linker
            .instantiate_pre(&component)
            .map_err(|error| ExtError::Imports(error.to_string()))?;
        let prepared = Arc::new(PreparedComponent {
            engine: self.engine.clone(),
            instance,
            fuel: self.fuel_per_call,
            limits: self.limits.clone(),
        });

        validate_exports(&prepared, manifest.generator.is_some())?;
        let transforms = manifest
            .transforms
            .iter()
            .map(|transform| {
                Arc::new(WasmTransform {
                    name: transform.name.clone(),
                    component: Arc::clone(&prepared),
                })
            })
            .collect();
        let generator = manifest.generator.as_ref().map(|generator| WasmGenerator {
            name: generator.name.clone(),
            component: prepared,
        });
        Ok(LoadedExtension {
            transforms,
            generator,
        })
    }
}

/// A validated component and the transform/generator handles it declares.
pub struct LoadedExtension {
    transforms: Vec<Arc<WasmTransform>>,
    generator: Option<WasmGenerator>,
}

impl LoadedExtension {
    /// Loaded transform handles in deterministic manifest order.
    #[must_use]
    pub fn transforms(&self) -> &[Arc<WasmTransform>] {
        &self.transforms
    }

    /// Optional stateful generator handle.
    #[must_use]
    pub const fn generator(&self) -> Option<&WasmGenerator> {
        self.generator.as_ref()
    }

    /// Insert every loaded transform through the existing object-safe registry.
    ///
    /// # Errors
    ///
    /// Returns [`PatternTransformError`] if a transform exposes an invalid
    /// stable registry name.
    pub fn register_into(
        &self,
        registry: &mut PatternTransformRegistry,
    ) -> Result<(), PatternTransformError> {
        for transform in &self.transforms {
            let transform: Arc<dyn PatternTransform> = transform.clone();
            registry.insert(transform)?;
        }
        Ok(())
    }
}

/// A component export wired directly to neume's existing [`PatternTransform`] trait.
#[derive(Clone)]
pub struct WasmTransform {
    name: String,
    component: Arc<PreparedComponent>,
}

impl std::fmt::Debug for WasmTransform {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WasmTransform")
            .field("name", &self.name)
            .field("fuel", &self.component.fuel)
            .finish_non_exhaustive()
    }
}

impl PatternTransform for WasmTransform {
    fn name(&self) -> &str {
        &self.name
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, i64), PatternTransformError> {
        let request = encode_apply(&self.name, pattern, args, context, &self.component.limits)
            .map_err(|error| transform_failure(&self.name, error.to_string()))?;
        let response = invoke(&self.component, "apply", request)
            .map_err(|error| transform_failure(&self.name, error))?;
        decode_apply(&response, &self.name, &self.component.limits)
            .map_err(|error| transform_failure(&self.name, error.to_string()))
    }
}

fn transform_failure(name: &str, message: String) -> PatternTransformError {
    PatternTransformError::Inapplicable {
        transform: name.to_owned(),
        message,
    }
}

/// One successful component `unfold` result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorStep {
    /// Events emitted for the requested window.
    pub events: Vec<MidiEvent>,
    /// Opaque state passed to the next call.
    pub next_state: Vec<u8>,
    /// Positive progress made by this step.
    pub step_ticks: i64,
}

/// Optional component generator exported through `unfold`.
#[derive(Clone)]
pub struct WasmGenerator {
    name: String,
    component: Arc<PreparedComponent>,
}

impl WasmGenerator {
    /// Generator's manifest name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Execute one bounded state transition.
    ///
    /// # Errors
    ///
    /// Returns [`ExtError`] on invalid windows, traps, explicit guest errors,
    /// invalid events, or resource-limit violations.
    pub fn unfold(
        &self,
        state: &[u8],
        from_tick: i64,
        until_tick: i64,
    ) -> Result<GeneratorStep, ExtError> {
        let request = encode_unfold(state, from_tick, until_tick, &self.component.limits)?;
        let response = invoke(&self.component, "unfold", request).map_err(ExtError::Execution)?;
        decode_step(&response, from_tick, until_tick, &self.component.limits)
    }

    /// Adapt this generator to the existing coinductive [`TimePattern`].
    ///
    /// A guest failure terminates the stream with a zero-width step, matching
    /// `TimePattern::take`'s existing non-progress safety rule.
    ///
    /// # Errors
    ///
    /// Returns [`ExtError`] for empty/oversized state or non-positive slices.
    pub fn stream(
        &self,
        initial_state: Vec<u8>,
        slice_ticks: i64,
    ) -> Result<TimePattern<MidiEvent>, ExtError> {
        if initial_state.len() > self.component.limits.max_state_bytes {
            return Err(ExtError::Limit(
                "initial generator state is too large".to_owned(),
            ));
        }
        if slice_ticks <= 0 {
            return Err(ExtError::Abi(
                "generator slice_ticks must be positive".to_owned(),
            ));
        }
        let generator = self.clone();
        let state = Arc::new(Mutex::new(initial_state));
        Ok(TimePattern::stream(move |cursor| {
            let until = cursor.checked_add(slice_ticks).unwrap_or(i64::MAX);
            let current = match state.lock() {
                Ok(guard) => guard.clone(),
                Err(_) => {
                    return StreamStep {
                        events: Vec::new(),
                        step_ticks: 0,
                    };
                }
            };
            match generator.unfold(&current, cursor, until) {
                Ok(step) => {
                    if let Ok(mut guard) = state.lock() {
                        *guard = step.next_state;
                    }
                    StreamStep {
                        events: step.events,
                        step_ticks: step.step_ticks,
                    }
                }
                Err(_) => StreamStep {
                    events: Vec::new(),
                    step_ticks: 0,
                },
            }
        }))
    }
}

fn validate_exports(
    component: &Arc<PreparedComponent>,
    require_unfold: bool,
) -> Result<(), ExtError> {
    let mut store = new_store(component, u64::MAX)?;
    let instance = component
        .instance
        .instantiate(&mut store)
        .map_err(|error| validation_instance_error(&error))?;
    instance
        .get_typed_func::<(Vec<u8>,), (Result<Vec<u8>, String>,)>(&mut store, "apply")
        .map_err(|error| ExtError::Export(format!("invalid `apply` export: {error}")))?;
    if require_unfold {
        instance
            .get_typed_func::<(Vec<u8>,), (Result<Vec<u8>, String>,)>(&mut store, "unfold")
            .map_err(|error| ExtError::Export(format!("invalid `unfold` export: {error}")))?;
    }
    Ok(())
}

fn invoke(
    component: &Arc<PreparedComponent>,
    export: &str,
    request: Vec<u8>,
) -> Result<Vec<u8>, String> {
    let mut store = new_store(component, component.fuel).map_err(|error| error.to_string())?;
    let instance = component
        .instance
        .instantiate(&mut store)
        .map_err(|error| runtime_message(&error))?;
    let function = instance
        .get_typed_func::<(Vec<u8>,), (Result<Vec<u8>, String>,)>(&mut store, export)
        .map_err(|error| runtime_message(&error))?;
    let (result,) = function
        .call(&mut store, (request,))
        .map_err(|error| runtime_message(&error))?;
    result.map_err(|message| format!("guest returned error: {}", bounded_message(&message)))
}

fn new_store(component: &Arc<PreparedComponent>, fuel: u64) -> Result<Store<StoreData>, ExtError> {
    let limits = StoreLimitsBuilder::new()
        .memory_size(component.limits.max_memory_bytes)
        .table_elements(component.limits.max_table_elements)
        .instances(component.limits.max_instances)
        .tables(component.limits.max_instances)
        .memories(component.limits.max_instances)
        .trap_on_grow_failure(true)
        .build();
    let mut store = Store::new(&component.engine, StoreData { limits });
    store.limiter(|data| &mut data.limits);
    store
        .set_fuel(fuel)
        .map_err(|error| ExtError::Engine(error.to_string()))?;
    Ok(store)
}

fn runtime_message(error: &wasmtime::Error) -> String {
    if error.downcast_ref::<Trap>() == Some(&Trap::OutOfFuel) {
        "extension exhausted its fuel budget".to_owned()
    } else if is_resource_limit(error) {
        "extension exceeded its memory or instance resource limit".to_owned()
    } else {
        "extension trapped or violated the component ABI".to_owned()
    }
}

fn validation_instance_error(error: &wasmtime::Error) -> ExtError {
    if is_resource_limit(error) {
        ExtError::Limit(bounded_message(&format!("{error:#}")))
    } else {
        ExtError::Export(bounded_message(&format!("{error:#}")))
    }
}

fn is_resource_limit(error: &wasmtime::Error) -> bool {
    let detail = format!("{error:#}").to_ascii_lowercase();
    [
        "resource limit",
        "memory limit",
        "memory minimum size",
        "instance limit",
        "table limit",
        "failed to grow memory",
        "cannot grow memory",
        "when growing memory",
    ]
    .iter()
    .any(|needle| detail.contains(needle))
}

fn bounded_message(message: &str) -> String {
    const MAX: usize = 512;
    if message.len() <= MAX {
        message.to_owned()
    } else {
        let mut end = MAX;
        while !message.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}…", &message[..end])
    }
}
