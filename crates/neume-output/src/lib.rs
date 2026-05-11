//! File-format writers for neume patterns.
//!
//! Today the crate ships writers for Standard MIDI File (Type 0),
//! LilyPond `.ly`, MusicXML 4.0, and Reaper `.rpp`. Each writer lives
//! in its own module so consumers can import only the formats they
//! need.

#![doc(html_root_url = "https://docs.rs/neume-output/0.1.0")]

pub mod control;
pub mod lilypond;
pub mod midi;
pub mod musicxml;
pub mod rpp;

pub use crate::control::{ControlEvent, ControlPattern};
pub use crate::lilypond::{LilyPondOptions, write_lilypond, write_multi_staff_lilypond};
pub use crate::midi::{MidiWriteError, write_midi};
pub use crate::musicxml::{
    MusicXmlError, MusicXmlOptions, write_multi_voice_musicxml, write_musicxml,
};
pub use crate::rpp::{RppOptions, write_rpp};
