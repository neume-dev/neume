//! Local-first project specifications, deterministic locks, and metadata
//! resolution for Neume applications.
//!
//! This crate is the single owner of declarative project environment data. It
//! references source roots, component manifests, profiles, assets, adapter
//! configuration, and compile-time native packages. It never owns mutable
//! mixer, transport, plugin, or session state.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod model;
mod resolve;

pub use model::{
    AudioProfileBinding, ComponentReference, ContentKind, ContentReference, FieldProvenance,
    LockedAudioProfileBinding, LockedComponent, LockedContent, LockedNativePackage,
    NativePackageReference, NativePackageSource, PROJECT_LOCK_SCHEMA_VERSION,
    PROJECT_SPECIFICATION_SCHEMA_VERSION, ProjectLock, ProjectLockStatus, ProjectMetadata,
    ProjectSpecification, ProvenanceSource, ResolvedField,
};
pub use resolve::{
    ProjectError, VerifiedAudioProfile, generate_lock, inspect_project, load_lock,
    load_specification, load_verified_audio_profile, save_lock, verify_lock,
};
