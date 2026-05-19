//! File-format writers for neume patterns.
//!
//! Ships writers for Standard MIDI File (Type 0), MusicXML 4.0, and
//! Reaper `.rpp`. Lilypond emission lives in `neume-foreign::pattern_to_lilypond`
//! (grammar-driven AST emission via panproto-parse).

#![doc(html_root_url = "https://docs.rs/neume-output/0.1.0")]

pub mod control;
pub mod midi;
pub mod musicxml;
pub mod rpp;

pub use crate::control::{ControlEvent, ControlPattern};
pub use crate::midi::{MidiWriteError, write_midi};
pub use crate::musicxml::{
    MusicXmlError, MusicXmlOptions, write_multi_voice_musicxml, write_musicxml,
};
pub use crate::rpp::{RppOptions, write_rpp};
