//! # neume-bus
//!
//! Wiring-diagram-typed buses for neume. Replaces the opaque
//! [`BusTargetKind`](https://docs.rs/neume-dsl) enum + string-routed
//! dispatch with:
//!
//! - [`PortKind`]: typed event kinds carried on a port (MIDI, OSC, CV,
//!   Audio, user-defined).
//! - [`Port`]: a named port with a `PortKind` annotation.
//! - [`TypedBus`]: a colored-operad value whose leaves are routing endpoints and
//!   whose internal nodes are `Series` / `Parallel` composition operators.
//!   `Series(a, b)` connects `a`'s output to `b`'s input; `Parallel(a, b)`
//!   sends both `a` and `b` to a common downstream sink.
//!
//! [`TypedBusOperad`] implements [`neume_cat::ColoredOperad`]. Its colors are
//! [`PortKind`] values, its operation profile lists hole kinds from left to
//! right and the terminal output kind, and it supplies a distinct identity
//! hole for every color. Ill-typed substitution is outside the operadic
//! composition domain.
//!
//! Internal type checking (for example, preventing an already-built MIDI
//! branch from feeding an audio-only branch) is performed separately by
//! [`TypedBus::type_check`]. Canonical `Series` association and commutative
//! `Parallel` ordering are normalization-algebra properties, not operad laws.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod bus;
pub mod endpoint;
pub mod port;
pub mod schema;

pub use bus::{TypeError, TypedBus, TypedBusOperad};
pub use endpoint::{
    EndpointAccess, EndpointDescriptor, EndpointMetadataError, EndpointNamespace,
    EndpointNamespaceError, EndpointPath, EndpointPathError, EndpointRange, EndpointUnit,
    EndpointValue, EndpointValueKind, EndpointWriteError,
};
pub use port::{PORT_KIND_VARIANTS, Port, PortKind};
pub use schema::{neume_bus_protocol, port_schema, typed_bus_schema};
