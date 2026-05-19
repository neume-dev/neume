//! Bidirectional language-view bridges: every supported foreign DSL
//! has a deterministic, total emit/parse pair against a canonical
//! [`ProgramView`].
//!
//! # Semantics
//!
//! Neume is the hub: every foreign view is a reversible syntactic
//! shell around the canonical neume `voice NAME on BUS = "PATTERN"`
//! shape plus the global `@bpm`. Switching views in the TUI is
//! `parse(active_view, source_text) -> ProgramView` followed by
//! `emit(target_view, program_view) -> source_text`. Round-tripping
//! through any sequence of views is the identity on canonical
//! content; lines that no view recognises become entries in
//! [`ProgramView::complement`] and are re-emitted verbatim as
//! native-syntax comments so the user's authoring intent is never
//! dropped.
//!
//! # Mathematical content
//!
//! The pair `(parse, emit)` is a Galois insertion: `emit ∘ parse` is
//! the identity on ProgramView modulo whitespace, and `parse ∘ emit`
//! is the identity on the well-typed subset of source text. Every
//! per-language module ships proptest harnesses that witness both
//! directions.

pub mod abc_view;
pub mod csound_view;
pub mod lilypond_view;
pub mod neume_view;
pub mod supercollider_view;
pub mod tidal_mini_view;
pub mod tidal_view;

use crate::registry::ForeignLanguage;

/// Canonical, language-agnostic program shape that every view
/// emits/parses. The hub form: the neume `Program` projected to its
/// view-relevant invariants.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProgramView {
    /// Global tempo from `@bpm`. `None` when absent.
    pub bpm: Option<u32>,
    /// Voice declarations in source order.
    pub voices: Vec<VoiceView>,
    /// Lines a given view cannot recognise. Carried verbatim across
    /// view switches so user-authored content outside the canonical
    /// subset is never silently dropped.
    pub complement: Vec<String>,
}

/// One `voice NAME on BUS = "PATTERN"` declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceView {
    /// Voice identifier.
    pub name: String,
    /// Bus the voice plays on.
    pub bus: String,
    /// Verbatim mini-notation string between the canonical
    /// double-quotes (without the quotes themselves).
    pub pattern: String,
}

/// The total set of editor views, mirroring the TUI menu.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum EditorView {
    /// Native neume source.
    Native,
    /// One of the foreign DSL views.
    Foreign(ForeignLanguage),
}

/// Emit a [`ProgramView`] as source text in the given editor view.
///
/// Every view's emitter is deterministic and total: the output is
/// the canonical native-syntax rendering of `pv`. Calling the
/// matching `parse_view` on the result returns a [`ProgramView`]
/// equal to `pv`.
#[must_use]
pub fn emit_view(view: EditorView, pv: &ProgramView) -> String {
    match view {
        EditorView::Native => neume_view::emit(pv),
        EditorView::Foreign(ForeignLanguage::Lilypond) => lilypond_view::emit(pv),
        EditorView::Foreign(ForeignLanguage::Abc) => abc_view::emit(pv),
        EditorView::Foreign(ForeignLanguage::SuperCollider) => supercollider_view::emit(pv),
        EditorView::Foreign(ForeignLanguage::Csound) => csound_view::emit(pv),
        EditorView::Foreign(ForeignLanguage::TidalMini) => tidal_mini_view::emit(pv),
        EditorView::Foreign(ForeignLanguage::Tidal) => tidal_view::emit(pv),
    }
}

/// Parse source text in the given editor view back into a
/// [`ProgramView`].
///
/// Total: every input string returns a `ProgramView`. Lines that do
/// not match the view's recognised shape become entries in the
/// returned `complement` Vec.
#[must_use]
pub fn parse_view(view: EditorView, src: &str) -> ProgramView {
    match view {
        EditorView::Native => neume_view::parse(src),
        EditorView::Foreign(ForeignLanguage::Lilypond) => lilypond_view::parse(src),
        EditorView::Foreign(ForeignLanguage::Abc) => abc_view::parse(src),
        EditorView::Foreign(ForeignLanguage::SuperCollider) => supercollider_view::parse(src),
        EditorView::Foreign(ForeignLanguage::Csound) => csound_view::parse(src),
        EditorView::Foreign(ForeignLanguage::TidalMini) => tidal_mini_view::parse(src),
        EditorView::Foreign(ForeignLanguage::Tidal) => tidal_view::parse(src),
    }
}

/// Translate `src` from `from_view` to `to_view`. The canonical
/// fold: parse to the hub representation, then emit in the target
/// language.
#[must_use]
pub fn translate(from_view: EditorView, to_view: EditorView, src: &str) -> String {
    let pv = parse_view(from_view, src);
    emit_view(to_view, &pv)
}

#[cfg(test)]
mod laws;
