//! Algebraic spine of the neume composition system.
//!
//! This crate defines the immutable data types that every other neume
//! crate consumes: [`Event`], [`Pattern`], [`Voice`], [`Section`],
//! [`Composition`], and [`Album`], plus the timing constants and
//! meter helpers that anchor everything in absolute ticks.
//!
//! The crate is pure data and pure functions. It does no I/O, no
//! parsing, no scheduling. Every transformation method returns a new
//! value; the receiver is never mutated. `serde` derives are present
//! on every public type so panproto schema construction is a direct
//! call, with no manual conversion step.

#![doc(html_root_url = "https://docs.rs/neume-core/0.1.0")]

pub mod album;
pub mod composition;
pub mod context;
pub mod event;
pub mod pattern;
pub mod section;
pub mod ticks;
pub mod voice;

pub use crate::album::Album;
pub use crate::composition::Composition;
pub use crate::context::{HarmonicContext, RhythmicContext};
pub use crate::event::Event;
pub use crate::pattern::Pattern;
pub use crate::section::Section;
pub use crate::ticks::{BAR, EIGHTH, HALF, Meter, PPQ, QUARTER, SIXTEENTH, Ticks, WHOLE};
pub use crate::voice::Voice;

/// Errors produced by `neume-core` constructors.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    /// A field landed outside its admissible range; for example a MIDI
    /// pitch above 127 or a velocity of 0.
    #[error("invalid field `{field}`: {reason}")]
    InvalidField {
        /// Name of the field that failed validation.
        field: &'static str,
        /// Human-readable reason; matches the axiom messages from the
        /// reference Python implementation.
        reason: String,
    },
}

/// Result alias used across the crate.
pub type Result<T> = std::result::Result<T, CoreError>;
