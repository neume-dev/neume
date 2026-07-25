//! Panproto ownership boundary for Neume's generalized structural values.
//!
//! This crate owns Panproto schemas and wire adapters. Structural and runtime
//! crates remain Panproto-independent and expose only their native Rust
//! carriers.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod identity;

pub use identity::{
    IdentityBridgeError, IdentityKind, PanprotoIdentity, decode_identity, encode_identity,
    identity_protocol, identity_schema, validate_identity_schema,
};
