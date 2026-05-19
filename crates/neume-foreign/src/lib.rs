//! # neume-foreign
//!
//! Foreign-DSL AST-to-AST bridges for neume.
//!
//! Pulls the music-language tree-sitter grammars from `panproto-grammars`
//! (Lilypond, ABC, SuperCollider, Csound, Tidal-mini), exposes a
//! [`registry`] that wraps `panproto_parse::ParserRegistry`, and ships
//! per-language [`bridge`] modules with `panproto-lens`-based AST-to-AST
//! translations to/from the neume core Schemas.
//!
//! ## No string emission
//!
//! Every bridge performs its translation purely through
//! `panproto_parse::parse_with_protocol` (foreign source → Schema) and
//! `panproto_lens` operations (Schema → Schema). Emission back to text
//! goes through `panproto_parse::emit_with_protocol`, which is
//! grammar-driven, not string-concatenated. The crate's `lib.rs` and
//! every `bridges/` module are free of string-concatenation calls
//! (`format!`, `String::push_str`, `write!` against strings).

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod registry;
pub mod bridge;
pub mod bridges;
pub mod target_schemas;
pub mod views;

pub use bridges::{
    abc_to_pattern, csound_to_instruments, lilypond_to_pattern, pattern_to_lilypond,
    supercollider_to_synthdefs, tidal_mini_to_pattern, tidal_to_patterns,
};
pub use registry::{ForeignLanguage, ForeignRegistry};
pub use target_schemas::{
    midi_event_schema, neume_protocol, pattern_schema, section_schema, voice_schema,
};
