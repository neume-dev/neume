//! File-format writers for neume patterns.
//!
//! Today the crate ships a Standard MIDI File (Type 0) writer
//! ([`midi::write_midi`]). MusicXML, LilyPond, RPP, and ALS writers
//! land alongside as their respective ports complete; each will live
//! in its own module so consumers can import only the formats they
//! need.

#![doc(html_root_url = "https://docs.rs/neume-output/0.0.0")]

pub mod control;
pub mod midi;

pub use crate::control::{ControlEvent, ControlPattern};
pub use crate::midi::{MidiWriteError, write_midi};
