//! Sandboxed WebAssembly components exposed through neume's existing transform
//! abstraction.
//!
//! Extensions have no host imports. Every call receives a deterministic,
//! versioned byte encoding of its events, transform arguments, and [`PatternTransformContext`],
//! runs in a fresh fuel-metered store, and returns validated MIDI events.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod abi;
mod activation;
mod host;

// Parse and type-check the published WIT contract at build time. Runtime
// lookup remains dynamic because `unfold` is optional by manifest.
#[allow(dead_code, missing_docs)]
mod wit_contract {
    wasmtime::component::bindgen!({
        path: "wit",
        world: "transform",
    });
}

pub use activation::{
    ActivatedExtensionKind, ActivatedExtensionMetadata, ActivatedExtensionOrigin,
    ActivatedExtensionTrust, ActivatedExtensionVersion, ActivationError,
    ProjectExtensionActivation, WasmGeneratorRegistry,
};
pub use host::{
    ExtError, ExtensionHost, GeneratorStep, HostLimits, LoadedExtension, WasmGenerator,
    WasmTransform,
};
pub use neume_pattern_transform::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
    PatternTransformRegistry,
};
