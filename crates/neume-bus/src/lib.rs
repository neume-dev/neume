//! # neume-bus
//!
//! Wiring-diagram-typed buses for neume. Replaces the opaque
//! [`BusTargetKind`](https://docs.rs/neume-dsl) enum + string-routed
//! dispatch with:
//!
//! - [`PortKind`]: typed event kinds carried on a port (MIDI, OSC, CV,
//!   Audio, user-defined).
//! - [`Port`]: a named port with a `PortKind` annotation.
//! - [`TypedBus`]: an Operad value whose leaves are routing endpoints and
//!   whose internal nodes are `Series` / `Parallel` composition operators.
//!   `Series(a, b)` connects `a`'s output to `b`'s input; `Parallel(a, b)`
//!   sends both `a` and `b` to a common downstream sink.
//!
//! The `TypedBus` operad satisfies the same algebraic axioms as the
//! [`neume_cat::instances::temporal_media`] operad (right-associativity of
//! `Series` and `Parallel`, commutativity of `Parallel`); the typed-port
//! discipline is layered on top as a separate validation pass and does
//! not change the operad's algebraic content. The shared axioms make
//! `TypedBus` a colored variant of the temporal-media operad.
//!
//! Type checking (e.g. preventing a MIDI source from being composed into
//! an audio input port) is performed by [`TypedBus::type_check`]; the
//! operad axioms hold independently of typing, so `check_model` for the
//! algebraic axioms is the rigorous baseline and `type_check` is the
//! safety layer above it.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod bus;
pub mod port;
pub mod schema;

pub use bus::{TypeError, TypedBus, TypedBusOperad};
pub use port::{PORT_KIND_VARIANTS, Port, PortKind};
pub use schema::{neume_bus_protocol, port_schema, typed_bus_schema};
