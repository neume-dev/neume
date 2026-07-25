//! Tuning-aware realization of event-decoration ornaments.
//!
//! The crate keeps ornament vocabulary at the edge of `neume-core`.
//! [`OrnamentRegistry`] maps the free [`neume_core::EventDecoration`] monoid
//! into the [`neume_core::OrnamentGesture`] monoid. Discrete ornaments emit
//! sub-notes, continuous ornaments emit the existing
//! [`neume_core::PitchBendEvent`] carrier, and mixed ornaments may emit both.

mod builtins;
mod registry;

pub use builtins::BuiltinOrnament;
pub use registry::{OrnamentRealize, OrnamentRegistry};
