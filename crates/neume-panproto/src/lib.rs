//! Panproto ownership boundary for Neume's generalized structural values.
//!
//! This crate owns Panproto schemas and wire adapters. Structural and runtime
//! crates remain Panproto-independent and expose only their native Rust
//! carriers.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod context;
mod identity;

pub use context::{
    ContextBridgeError, context_protocol, context_schema, decode_analysis_frame_ref,
    decode_ensemble_capabilities, decode_model_ref, decode_model_requirements,
    decode_musical_context, decode_package_ref, decode_seed_path, decode_temporal_context,
    decode_theory_ref, decode_tuning_reference, encode_analysis_frame_ref,
    encode_ensemble_capabilities, encode_model_ref, encode_model_requirements,
    encode_musical_context, encode_package_ref, encode_seed_path, encode_temporal_context,
    encode_theory_ref, encode_tuning_reference, validate_context_schema,
};
pub use identity::{
    IdentityBridgeError, IdentityKind, PanprotoIdentity, decode_identity, encode_identity,
    identity_protocol, identity_schema, validate_identity_schema,
};
