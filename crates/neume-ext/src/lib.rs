//! Sandboxed WebAssembly components exposed through neume's existing lens
//! abstraction.
//!
//! Extensions have no host imports. Every call receives a deterministic,
//! versioned byte encoding of its events, lens arguments, and [`LensCtx`],
//! runs in a fresh fuel-metered store, and returns validated MIDI events.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod abi;
mod host;
mod manifest;

// Parse and type-check the published WIT contract at build time. Runtime
// lookup remains dynamic because `unfold` is optional by manifest.
#[allow(dead_code, missing_docs)]
mod wit_contract {
    wasmtime::component::bindgen!({
        path: "wit",
        world: "transform",
    });
}

pub use host::{
    ExtError, ExtensionHost, GeneratorStep, HostLimits, LoadedExtension, WasmGenerator, WasmLens,
};
pub use manifest::{GeneratorManifest, LensManifest, MANIFEST_SCHEMA_VERSION, Manifest};

pub use neume_lens::{Lens, LensArg, LensCtx, LensError, LensRegistry};
