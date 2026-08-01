#![doc = include_str!("../README.md")]

mod bounds;
mod digest;
mod model;
mod patch;

pub use bounds::{
    MAX_ARRANGEMENT_PLACEMENTS, MAX_ASSETS, MAX_AUTOMATION_LANES, MAX_AUTOMATION_POINTS, MAX_CLIPS,
    MAX_DEVICE_PARAMETERS, MAX_DEVICES, MAX_DOCUMENT_BYTES, MAX_METER_CHANGES, MAX_MIDI_NOTES,
    MAX_PATCH_OPERATIONS, MAX_SCENES, MAX_SESSION_PLACEMENTS, MAX_TEMPO_CHANGES, MAX_TEXT_BYTES,
    MAX_TRACKS, SchemaError,
};
pub use digest::{ScopeDigest, SetRevisionDigest, Sha256Digest};
pub use model::*;
pub use patch::{PatchError, PatchOperation, SetPatch};

/// Current JSON schema generation.
pub const SET_BOUNDARY_SCHEMA_VERSION: u32 = 1;
