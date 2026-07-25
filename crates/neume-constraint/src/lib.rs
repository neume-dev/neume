//! Windowed multi-voice constraint checking.
//!
//! The crate is intentionally independent of genre registries and surface
//! syntax. Rules are serializable data, while the checker consumes the
//! concrete `BTreeMap<String, Pattern<MidiEvent>>` already produced by the
//! scheduler. Genre, CLI, and TUI crates can depend on this foundation without
//! creating a reverse dependency cycle.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod checker;
mod model;
mod sweep;

pub use checker::{check, check_in_edo, classify_motion, metric_displacement};
pub use model::{
    RULE_SET_SCHEMA_VERSION, Rule, RuleSet, Simultaneity, Violation, ViolationKind, VoiceId,
};
pub use sweep::simultaneities;
