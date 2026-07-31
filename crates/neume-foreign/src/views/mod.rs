//! Bidirectional language-view bridges.
//!
//! Each language ([`Language`]) is registered with
//! [`panproto_parse::ParserRegistry`] (foreign grammars via the
//! `group-music` feature; native neume via
//! [`crate::registry::Registry::new`]). Every view's parse goes
//! through that grammar's real tree-sitter parser into a
//! [`panproto_schema::Schema`]; every view's emit goes through the
//! corresponding `emit_with_protocol` / `pretty_with_protocol` path.
//!
//! [`ProgramView`] is the canonical hub the views meet at: a
//! language-agnostic projection of the parsed Schema down to the
//! information that travels between languages (global bpm, voice
//! declarations, and explicit unprojected lines). Translation is
//! `parse -> ProgramView -> emit`. Full foreign emitters reject
//! unprojected lines and opaque bodies they cannot execute.
//!
//! # Hard invariants for every view module in this directory
//!
//! These rules are inviolable. Any PR that adds code to a `*_view`
//! module under this `views/` tree, or to any `bridges/` module
//! consumed by these views, must satisfy them. Breaking them is a
//! correctness regression, not a style nit: the workspace's
//! cross-language fidelity on the declared executable subset relies
//! on this discipline.
//!
//! 1. **Never pattern-match on foreign source text.** No
//!    `s.starts_with("setcps")`, no `s.contains("\\new")`, no
//!    `s.strip_prefix("p ")`, no regex against `.hs`/`.ly`/`.scd`/
//!    `.csd` bytes. Foreign source is parsed through
//!    [`crate::Registry::parse`] into a
//!    [`panproto_schema::Schema`]; classification, navigation, and
//!    extraction all walk that schema.
//!
//! 2. **Never assemble foreign source by string concatenation.** No
//!    `format!("\\new Voice = \"{name}\" {{ ... }}")`, no
//!    `out.push_str("setcps (")`. Foreign emission builds a
//!    [`panproto_schema::SchemaBuilder`] and runs it through
//!    [`panproto_parse::ParserRegistry::pretty_with_protocol`].
//!    The grammar's pretty driver is the *only* component
//!    permitted to produce foreign-language byte output.
//!
//! 3. **The single allowed exception is encoding into
//!    `literal-value` constraints.** The schema's
//!    `SchemaBuilder::constraint(.., "literal-value", &str)` API
//!    takes a `String`; building that string (e.g. Haskell-quoting
//!    `"foo"` from `foo`) is encoding into the schema, not parsing
//!    a foreign source. Keep such helpers small, named
//!    descriptively, and contained to a single function per
//!    use-case.
//!
//! The `notes/playback-highlight-plan.md` file's architecture
//! section restates these as the R2/R3 invariants the workspace
//! has been pursuing since the language-view layer landed.

mod foreign_common;
mod native_pattern;

pub mod abc_view;
pub mod csound_view;
pub mod lilypond_view;
pub mod neume_view;
pub mod supercollider_view;
pub mod tidal_mini_view;
pub mod tidal_view;
pub mod voice_spans;

use crate::registry::{Language, LanguageError};

/// Canonical, language-agnostic program shape that every view
/// emits/parses. The hub form: the neume `Program` projected to its
/// view-relevant invariants.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProgramView {
    /// Global tempo from `@bpm`. `None` when absent.
    pub bpm: Option<u32>,
    /// Voice declarations in source order.
    pub voices: Vec<VoiceView>,
    /// Lines outside the selected semantic view. Stateless foreign
    /// emission returns [`LanguageError::UnencodableComplement`] when
    /// this is nonempty.
    pub complement: Vec<String>,
}

/// One `voice NAME on BUS = <body>` declaration.
///
/// `body` is the entire right-hand side verbatim, exactly as the user
/// typed it. It may be a mini-notation literal (`"bd ~ bd ~"`), a let
/// reference (`kick_4ofloor`), or a full transform-chain expression
/// (`(kick_4ofloor |> repeat(80) |> fade_in(0, 4, 0))`). Storing the
/// Neume preserves every body shape. Foreign views accept only body
/// shapes for which they implement native executable semantics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceView {
    /// Voice identifier.
    pub name: String,
    /// Bus the voice plays on.
    pub bus: String,
    /// Right-hand side of the voice declaration, verbatim.
    pub body: String,
}

/// Emit a [`ProgramView`] as source text in the given language.
///
/// # Errors
///
/// Returns [`LanguageError`] when a foreign grammar's schema build or
/// pretty-print pass fails. Native neume emission is infallible and
/// always yields `Ok`.
pub fn emit_view(language: Language, pv: &ProgramView) -> Result<String, LanguageError> {
    match language {
        Language::Neume => Ok(neume_view::emit(pv)),
        Language::Lilypond => lilypond_view::emit(pv),
        Language::Abc => abc_view::emit(pv),
        Language::SuperCollider => supercollider_view::emit(pv),
        Language::Csound => csound_view::emit(pv),
        Language::TidalMini => tidal_mini_view::emit(pv),
        Language::Tidal => tidal_view::emit(pv),
        Language::MusicXml | Language::Smf | Language::Scl => Err(LanguageError::Parse(
            "score interchange formats use Registry schema parse and emit".to_owned(),
        )),
    }
}

/// Parse source text in the given language back into a [`ProgramView`].
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when the language's grammar
/// rejects `src`. Empty input is a valid empty program and yields
/// `Ok(ProgramView::default())`, distinct from a parse failure.
pub fn parse_view(language: Language, src: &str) -> Result<ProgramView, LanguageError> {
    match language {
        Language::Neume => neume_view::parse(src),
        Language::Lilypond => lilypond_view::parse(src),
        Language::Abc => abc_view::parse(src),
        Language::SuperCollider => supercollider_view::parse(src),
        Language::Csound => csound_view::parse(src),
        Language::TidalMini => tidal_mini_view::parse(src),
        Language::Tidal => tidal_view::parse(src),
        Language::MusicXml | Language::Smf | Language::Scl => Err(LanguageError::Parse(
            "score interchange formats use Registry schema parse and emit".to_owned(),
        )),
    }
}

/// Translate `src` from `from` to `to` by going through the
/// [`ProgramView`] hub.
///
/// # Errors
///
/// Returns [`LanguageError`] when parsing `src` in `from` fails or
/// emitting the hub program in `to` fails. On error the caller still
/// holds the original `src`, so a failed translation never destroys
/// it.
pub fn translate(from: Language, to: Language, src: &str) -> Result<String, LanguageError> {
    let pv = parse_view(from, src)?;
    emit_view(to, &pv)
}

#[cfg(test)]
mod laws;
