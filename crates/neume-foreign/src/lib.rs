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
//! MusicXML, SMF, and SCL expose [`StructuralBridge`] values instead.
//! Each bridge selects a typed structural view, records its retained
//! complement, and checks parse, emit, and reparse at that view.
//! Their evidence also separates limits of the notation from features
//! that the current implementation does not yet project.
//!
//! The capability record keeps three claims separate: Panproto's
//! grammar-shape round trip, exact/canonical syntax preservation, and
//! capability-specific semantic route laws. ABC and full Tidal use
//! schema-driven canonical repairs for Panproto's beam-boundary and
//! Haskell-application defects. Tidal-mini carries its external program
//! state in a typed, state-based complement. Standalone emission rejects
//! programs whose complement it cannot encode.
//!
//! ## Structural foreign source
//!
//! Parsing of every language goes through the registered grammar and
//! walks the resulting Schema. ABC notes, SuperCollider patterns,
//! Csound score events, Lilypond music, and Tidal connections are
//! projected from their native AST structures.
//!
//! ## Grammar-driven emission
//!
//! As of Panproto v0.71.0, every
//! music grammar's `pretty_with_protocol` driver emits
//! reconstructible source from a hand-built
//! [`panproto_schema::AbstractSchema`]. The Lilypond view is the
//! reference implementation: [`views::lilypond_view::emit`] builds
//! the entire `\version` / `\tempo` / `\new Voice = "label" {
//! ... }` program as a single SchemaBuilder schema and runs it
//! through the grammar's pretty driver: no `format!`, no
//! `push_str`, no string-level wrapper assembly. The other foreign
//! views build native target structures through the same schema path.
//! Stateless emission rejects opaque Neume voice expressions instead of
//! carrying musical bodies in comments or sentinels. Full views use
//! content-free sentinels for identity and routing metadata and may serialize
//! one-line unselected program state as inert complement carriers. Native
//! target AST structures remain the sole authority for selected music.
//!
//! ## Semantic score routes
//!
//! [`routes::score_codec`] selects only languages with a real annotated score
//! projection. [`routes::translate_score`] translates through
//! `Composition<AnnotatedMidiEvent>` while each codec retains its native
//! carrier, source layout, routing state, and declared nonnative fields in a
//! typed complement. Neume covers bounded visible multi-bar mini-patterns.
//! Csound covers canonical oscillator instruments and score events.
//! SuperCollider covers finite sequential `Pdef(Pbind(...))` event streams.
//! Custom orchestra code, synth graphs, infinite patterns, pattern transforms,
//! and target controls outside those subsets are rejected rather than treated
//! as opaque score bodies.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod bridge;
pub mod bridges;
pub mod evidence;
pub mod importers;
pub mod incremental;
pub mod registry;
pub mod routes;
pub mod structural_lenses;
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
    BridgeCapabilities, BridgeEvidence, CapabilityEvidence, DownstreamEvidence,
    DownstreamInvocation, DownstreamProvenance, DownstreamRunner, EVIDENCE_REVISION,
    EvidenceEquivalence, EvidenceError, EvidenceManifest, OpticBinding, PANPROTO_EVIDENCE_VERSION,
    SemanticRouteEvidence, StructuralLossEvidence,
};
pub use importers::{
    ImportError, ScalaIntervalView, ScalaScaleView, parse_musicxml, parse_scl, parse_smf,
    scl_to_tuning, scl_view,
};
pub use incremental::{
    ChangedByteRange, IncrementalEditStats, IncrementalForeignDocument,
    IncrementalProjectionUpdate, affected_voice_names,
};
pub use registry::{GrammarBridge, Language, LanguageError, Registry};
pub use structural_lenses::{StructuralBridge, StructuralFormatView, StructuralRoundTrip};
pub use target_schemas::{
    midi_event_schema, neume_protocol, pattern_schema, section_schema, voice_schema,
};
