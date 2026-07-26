//! # neume-foreign
//!
//! Cross-language AST bridges. Every supported DSL, including native
//! neume, is registered with `panproto_parse::ParserRegistry` and
//! parsed through its real tree-sitter grammar into a
//! `panproto_schema::Schema`. The native `neume` grammar is wired in
//! at construction time via
//! [`panproto_parse::ParserRegistry::register_external_grammar`]; the
//! foreign-music grammars (Lilypond, ABC, SuperCollider, Csound,
//! tidal_mini) come from the `panproto-grammars` `group-music`
//! feature; the Tidal host grammar is `lang-haskell`.
//! MusicXML, Standard MIDI File, and Scala tuning files use dedicated
//! structural decoders that build schemas in the canonical `neume_core`
//! protocol and retain a parse-emit complement.
//!
//! ## Optic surface
//!
//! Every grammar-backed language exposes the parse / decorate / emit
//! relationship as a first-class [`panproto_lens::Protolens`] via
//! [`Registry::grammar_bridge`]. That value binds the exact Protolens
//! descriptor to the same protocol's operational
//! [`panproto_parse::ParseEmitLens`] and a typed capability record.
//! MusicXML, SMF, and SCL instead carry explicit `Unavailable` optic
//! evidence because their dedicated structural decoders are not
//! Panproto grammars.
//!
//! The capability record keeps three claims separate: Panproto's
//! grammar-shape round trip, exact/canonical syntax preservation, and
//! semantic [`views::ProgramView`] equivalence. ABC and full Tidal use
//! schema-driven canonical repairs for Panproto's beam-boundary and
//! Haskell-application defects. Tidal-mini carries its external program
//! state in a typed, state-based complement. Standalone emission rejects
//! programs whose complement it cannot encode.
//!
//! ## No regex on foreign source
//!
//! Parsing of every language goes through the registered grammar and
//! walks the resulting Schema. The only line-level scanning that
//! remains is on text we wrote ourselves (canonical
//! `@neume voice ... on ... = ...` markers carried inside comment
//! vertices), and even that scan delegates to the real neume grammar.
//!
//! ## Grammar-driven emission
//!
//! As of panproto v0.65.0, every
//! music grammar's `pretty_with_protocol` driver emits
//! reconstructible source from a hand-built
//! [`panproto_schema::AbstractSchema`]. The Lilypond view is the
//! reference implementation: [`views::lilypond_view::emit`] builds
//! the entire `\version` / `\tempo` / `\new Voice = "label" {
//! ... }` program as a single SchemaBuilder schema and runs it
//! through the grammar's pretty driver: no `format!`, no
//! `push_str`, no string-level wrapper assembly. The other foreign
//! views (Tidal full / tidal_mini / ABC / SuperCollider / Csound)
//! retain their comment-marker carriers because mini-notation IS
//! the canonical neume body and survives verbatim across those
//! bridges; the upstream fix unblocks rewriting those to full
//! SchemaBuilder when desired, but the existing emit path is
//! already grammar-correct (parse(emit(pv)) round-trips).

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod bridge;
pub mod bridges;
pub mod evidence;
pub mod importers;
pub mod registry;
pub mod target_schemas;
pub mod views;

pub use bridges::{
    ImportedScore, ImportedVoice, MusicXmlImplementationLoss, MusicXmlNotationLimit,
    MusicXmlRoundTripAudit, NotationHarmony, NotationVoice, StructuralMusicXmlComplement,
    StructuralMusicXmlDocument, StructuralMusicXmlError, StructuralMusicXmlImport,
    StructuralMusicXmlOptic, StructuralMusicXmlProjection, abc_to_pattern, csound_to_instruments,
    emit_structural_musicxml, lilypond_to_pattern, musicxml_to_pattern, parse_structural_musicxml,
    pattern_to_lilypond, smf_to_patterns, supercollider_to_synthdefs, tidal_mini_to_pattern,
    tidal_to_patterns,
};
pub use evidence::{
    BridgeCapabilities, BridgeEvidence, CapabilityEvidence, EVIDENCE_REVISION, EvidenceEquivalence,
    EvidenceError, EvidenceManifest, OpticBinding, PANPROTO_EVIDENCE_VERSION,
};
pub use importers::{ImportError, parse_musicxml, parse_scl, parse_smf, scl_to_tuning};
pub use registry::{GrammarBridge, Language, LanguageError, Registry};
pub use target_schemas::{
    midi_event_schema, neume_protocol, pattern_schema, section_schema, voice_schema,
};
