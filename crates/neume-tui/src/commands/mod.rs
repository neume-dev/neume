//! Ex-style command registry: tokenization, dispatch, completion.
//!
//! Commands are looked up by their leading word; the rest of the line
//! is forwarded to the handler as a slice of string tokens. The
//! registry is intentionally string-based so the same handler can be
//! invoked from a hot-key, from `:`-bar input, or from a key-bind
//! macro.

pub mod composition;
pub mod genres;
pub mod group;
pub mod improv;
pub mod midi;
pub mod midi_clock;
pub mod olog;
pub mod plugin;
pub mod registry;
