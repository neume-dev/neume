//! Dedicated score and tuning importers.
//!
//! Binary and XML formats do not need a tree-sitter grammar. Their parsers
//! construct the same open `neume_core` protocol schemas used by the rest of
//! the workspace, and their bridge functions recover validated core events
//! from those schemas.

mod musicxml;
pub(crate) mod schema;
mod scl;
mod smf;

pub use musicxml::parse_musicxml;
pub(crate) use scl::emit_scl;
pub use scl::{ScalaIntervalView, ScalaScaleView, parse_scl, scl_to_tuning, scl_view};
pub use smf::parse_smf;

use thiserror::Error;

use neume_core::{Meter, Ticks};

/// One decoded meter and tempo segment before schema construction.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TimelineData {
    pub(crate) start: Ticks,
    pub(crate) end: Ticks,
    pub(crate) meter: Meter,
    pub(crate) bpm: f64,
}

/// Decoded score facts shared by the MusicXML and SMF importers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ScoreData {
    pub(crate) title: String,
    pub(crate) bpm: f64,
    pub(crate) meter: Meter,
    pub(crate) extent: Ticks,
    pub(crate) timeline: Vec<TimelineData>,
    pub(crate) voices: Vec<VoiceData>,
}

/// A decoded score voice before it is lifted into a panproto schema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VoiceData {
    pub(crate) name: String,
    pub(crate) notes: Vec<NoteData>,
    pub(crate) bends: Vec<BendData>,
}

/// One validated note in the canonical 480 PPQ import timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NoteData {
    pub(crate) start: i64,
    pub(crate) duration: i64,
    pub(crate) pitch: u8,
    pub(crate) velocity: u8,
    pub(crate) channel: u8,
}

/// One pitch-bend update or span in the canonical import timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BendData {
    pub(crate) start: i64,
    pub(crate) duration: i64,
    pub(crate) value: i16,
    pub(crate) channel: u8,
}

/// Errors produced by score and Scala tuning import.
#[derive(Debug, Error)]
pub enum ImportError {
    /// The source bytes do not form the requested file format.
    #[error("{format} import error: {message}")]
    Invalid {
        /// User-facing format name.
        format: &'static str,
        /// Precise decoding failure.
        message: String,
    },
    /// A decoded value cannot be represented by a validated neume event.
    #[error("imported event is invalid: {0}")]
    Event(#[from] neume_core::CoreError),
    /// The panproto schema constructor rejected the decoded graph.
    #[error("import schema error: {0}")]
    Schema(#[from] panproto_schema::SchemaError),
}

impl ImportError {
    pub(crate) fn invalid(format: &'static str, message: impl Into<String>) -> Self {
        Self::Invalid {
            format,
            message: message.into(),
        }
    }
}
