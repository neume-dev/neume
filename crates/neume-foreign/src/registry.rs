//! Registry of every DSL parser the workspace knows about.
//!
//! Backed by `panproto_parse::ParserRegistry`. The five music foreign
//! DSLs and the Tidal host (`lang-haskell`) auto-populate from the
//! `panproto-grammars` group-music feature; the native neume grammar
//! is registered explicitly at construction time via
//! [`ParserRegistry::register_external_grammar`], using the
//! `tree_sitter::Language` exported by `neume-grammar` together with
//! the grammar's vendored `grammar.json` / `node-types.json`.
//!
//! Registration is the gateway that makes everything else
//! panproto-native: once `parse_with_protocol("neume", …)` returns a
//! real `panproto_schema::Schema`, voice extraction, cross-language
//! translation, and lens-law-checked bridges all become operations on
//! Schemas instead of strings.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use panproto_parse::ParserRegistry;
use panproto_schema::Schema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tree_sitter::{ParseOptions, Parser};

/// Wall-clock budget for a single grammar parse.
///
/// Certain malformed inputs put a tree-sitter LR parser into an
/// error-recovery state that fans out across hundreds of alternatives
/// per byte and never terminates in practical time, while every
/// well-formed input finishes in microseconds. A parse that exceeds
/// this budget is cancelled and reported as [`LanguageError::Parse`].
/// The value mirrors the native neume walker's watchdog in
/// `neume_dsl::walk::parse`.
const PARSE_BUDGET: Duration = Duration::from_millis(500);

/// Every source language and score format the workspace can parse and emit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// Native neume `.neu` source.
    Neume,
    /// Lilypond music notation.
    Lilypond,
    /// ABC notation.
    Abc,
    /// SuperCollider audio language.
    SuperCollider,
    /// Csound audio DSL.
    Csound,
    /// Tidal Cycles mini-notation: the island grammar inside `s "..."`
    /// / `n "..."` / `note "..."` strings.
    TidalMini,
    /// Full Tidal Cycles: Haskell host language with embedded
    /// mini-notation strings.
    Tidal,
    /// MusicXML partwise score interchange.
    MusicXml,
    /// Standard MIDI File score interchange.
    Smf,
    /// Scala tuning scale.
    Scl,
}

impl Language {
    /// The panproto-grammars protocol name for this language.
    #[must_use]
    pub fn protocol_name(self) -> &'static str {
        match self {
            Self::Neume => "neume",
            Self::Lilypond => "lilypond",
            Self::Abc => "abc",
            Self::SuperCollider => "supercollider",
            Self::Csound => "csound",
            Self::TidalMini => "tidal_mini",
            Self::Tidal => "haskell",
            Self::MusicXml => "musicxml",
            Self::Smf => "smf",
            Self::Scl => "scl",
        }
    }

    /// All languages in canonical order.
    #[must_use]
    pub fn all() -> [Self; 10] {
        [
            Self::Neume,
            Self::Lilypond,
            Self::Abc,
            Self::SuperCollider,
            Self::Csound,
            Self::TidalMini,
            Self::Tidal,
            Self::MusicXml,
            Self::Smf,
            Self::Scl,
        ]
    }

    /// Grammar-backed textual languages supported by [`crate::views`].
    #[must_use]
    pub fn grammar_all() -> [Self; 7] {
        [
            Self::Neume,
            Self::Lilypond,
            Self::Abc,
            Self::SuperCollider,
            Self::Csound,
            Self::TidalMini,
            Self::Tidal,
        ]
    }

    const fn uses_dedicated_parser(self) -> bool {
        matches!(self, Self::MusicXml | Self::Smf | Self::Scl)
    }
}

/// Errors raised by [`Registry`].
#[derive(Debug, Error)]
pub enum LanguageError {
    /// The requested language isn't registered.
    #[error("foreign language `{0:?}` is not registered")]
    LanguageNotRegistered(Language),
    /// A parse failed.
    #[error("parse error: {0}")]
    Parse(String),
    /// Registration of an external grammar failed.
    #[error("grammar registration failed: {0}")]
    Register(String),
}

/// `'static` bytes for `neume-grammar`'s vendored grammar artifacts.
///
/// `include_bytes!` materialises file contents into rodata at compile
/// time, so the slices have a `'static` lifetime, which is what
/// [`ParserRegistry::register_external_grammar`] requires.
const NEUME_GRAMMAR_JSON: &[u8] = include_bytes!("../../neume-grammar/src/grammar.json");
const NEUME_NODE_TYPES_JSON: &[u8] = include_bytes!("../../neume-grammar/src/node-types.json");

/// A registry wrapping [`panproto_parse::ParserRegistry`] with every
/// music DSL parser (including native neume) preselected.
pub struct Registry {
    inner: ParserRegistry,
    /// The `tree_sitter::Language` behind each protocol name, keyed by
    /// the same name [`Language::protocol_name`] returns.
    ///
    /// [`ParserRegistry`] parses through a `Box<dyn AstParser>` that
    /// exposes no cancellation hook, so a hostile input can spin the
    /// calling thread indefinitely. This side table lets [`Self::parse`]
    /// pre-flight the same grammar on the same bytes under a wall-clock
    /// watchdog (`parse_with_options` + a progress callback that
    /// cancels at [`PARSE_BUDGET`]) before delegating to the registry,
    /// bounding every parse without a fork of panproto.
    grammars: HashMap<&'static str, tree_sitter::Language>,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    /// Build a registry from the default panproto-parse `ParserRegistry`
    /// (which auto-populates the music languages enabled by this crate's
    /// feature flags) and register the native neume grammar on top.
    ///
    /// Native registration uses
    /// [`ParserRegistry::register_external_grammar`] with the
    /// `tree_sitter::Language` exported by `neume-grammar` plus the
    /// crate's vendored `grammar.json` / `node-types.json`. Panicking
    /// on registration failure is intentional: a build whose neume
    /// grammar can't register would not parse a single `.neu` file
    /// anywhere downstream, so failing loudly at the registry's first
    /// use surfaces the misconfiguration immediately.
    #[must_use]
    pub fn new() -> Self {
        let mut inner = ParserRegistry::new();
        let language: tree_sitter::Language = neume_grammar::LANGUAGE.into();
        inner
            .register_external_grammar(
                "neume",
                vec!["neu"],
                language.clone(),
                NEUME_NODE_TYPES_JSON,
                None,
                Some(NEUME_GRAMMAR_JSON),
            )
            .expect("register neume grammar with panproto-parse");

        // Build the watchdog side table. `ParserRegistry::new`
        // populates the foreign music grammars from the same
        // `panproto_grammars::grammars()` source, keyed by
        // `grammar.name`; that name is exactly the protocol name
        // `parse_with_protocol` looks up, so it is also what
        // `Language::protocol_name` returns. The native neume grammar
        // is registered above rather than through that source, so it
        // is inserted here explicitly.
        let mut grammars: HashMap<&'static str, tree_sitter::Language> = HashMap::new();
        grammars.insert("neume", language);
        for grammar in panproto_grammars::grammars() {
            grammars.insert(grammar.name, grammar.language);
        }

        Self { inner, grammars }
    }

    /// Process-wide singleton initialised on first use.
    ///
    /// Constructing a fresh [`ParserRegistry`] auto-populates every
    /// grammar enabled by the active feature set (200+ tree-sitter
    /// languages); doing that per-call inside view parsers makes
    /// every translation O(grammar_count). Callers that just want
    /// `parse`/`emit` should reuse the singleton via this accessor.
    #[must_use]
    pub fn global() -> &'static Self {
        static G: OnceLock<Registry> = OnceLock::new();
        G.get_or_init(Self::new)
    }

    /// Borrow the underlying [`ParserRegistry`] for callers that need
    /// methods (`parse_emit_protolens`, `pretty_with_protocol`, ...)
    /// not surfaced on `Registry` directly.
    #[must_use]
    pub fn inner(&self) -> &ParserRegistry {
        &self.inner
    }

    /// The parse / decorate / emit
    /// [`panproto_lens::Protolens`] for `language` under the given
    /// layout policy. This is the schema-level *dependent optic* that
    /// witnesses the round-trip relationship between source text and
    /// the language's abstract Schema; it composes with every other
    /// protolens in `panproto_lens` (vertically and horizontally) and
    /// makes the cross-language translation a value-level chain in
    /// the protolens 2-category.
    ///
    /// Operational round-trip still goes through
    /// [`Self::parse`] / [`Self::emit`] / [`Self::pretty`]; the
    /// `Protolens` returned here is the descriptive surface, not the
    /// runtime driver.
    pub fn parse_emit_protolens(
        &self,
        language: Language,
        policy: &panproto_parse::LayoutPolicy,
    ) -> Result<panproto_lens::Protolens, LanguageError> {
        if language.uses_dedicated_parser() {
            return Err(LanguageError::LanguageNotRegistered(language));
        }
        self.inner
            .parse_emit_protolens(language.protocol_name(), policy)
            .map_err(|e| LanguageError::Parse(format!("{e}")))
    }

    /// Grammar-driven pretty emission. Delegates to
    /// [`ParserRegistry::pretty_with_protocol`] with the language's
    /// protocol name.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`].
    pub fn pretty(
        &self,
        language: Language,
        schema: &panproto_schema::AbstractSchema,
        policy: &panproto_parse::LayoutPolicy,
    ) -> Result<Vec<u8>, LanguageError> {
        if language.uses_dedicated_parser() {
            return Err(LanguageError::LanguageNotRegistered(language));
        }
        self.inner
            .pretty_with_protocol(language.protocol_name(), schema, policy)
            .map_err(|e| LanguageError::Parse(format!("{e}")))
    }

    /// Parse foreign source bytes through the named language's grammar,
    /// producing a [`panproto_schema::Schema`] (the parsed AST).
    ///
    /// The parse is wall-clock bounded: before delegating to the
    /// underlying registry (whose `AstParser` exposes no cancellation
    /// hook) this runs the same grammar over the same bytes under a
    /// [`PARSE_BUDGET`] watchdog. Adversarial input that would drive
    /// tree-sitter's error recovery into a non-terminating blowup is
    /// cancelled and reported as [`LanguageError::Parse`] instead of
    /// hanging the calling thread. Well-formed input clears the
    /// watchdog in microseconds, so the delegated parse that follows is
    /// guaranteed to terminate just as quickly on the identical bytes.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError::Parse`] if parsing fails or exceeds the
    /// time budget, or [`LanguageError::LanguageNotRegistered`] if the
    /// underlying grammar crate didn't pull in that feature.
    pub fn parse(
        &self,
        language: Language,
        source: &[u8],
        path: &str,
    ) -> Result<Schema, LanguageError> {
        match language {
            Language::MusicXml => {
                return crate::importers::parse_musicxml(source)
                    .map_err(|error| LanguageError::Parse(error.to_string()));
            }
            Language::Smf => {
                return crate::importers::parse_smf(source)
                    .map_err(|error| LanguageError::Parse(error.to_string()));
            }
            Language::Scl => {
                return crate::importers::parse_scl(source)
                    .map_err(|error| LanguageError::Parse(error.to_string()));
            }
            _ => {}
        }
        self.guard_parse_budget(language, source)?;
        self.inner
            .parse_with_protocol(language.protocol_name(), source, path)
            .map_err(|e| LanguageError::Parse(format!("{e}")))
    }

    /// Cancel a runaway grammar parse before it reaches the registry.
    ///
    /// Constructs a private `tree_sitter::Parser` over `language`'s
    /// grammar and parses `source` under a progress callback that
    /// breaks once [`PARSE_BUDGET`] elapses. Tree-sitter returns `None`
    /// when the callback cancels the parse; that maps to
    /// [`LanguageError::Parse`]. A completed parse (`Some`) returns
    /// `Ok(())`, licensing the delegated parse in [`Self::parse`] to run
    /// the identical, now-proven-terminating work.
    ///
    /// If the grammar is absent from the watchdog table (an
    /// unregistered language), the guard is a no-op: [`Self::parse`]'s
    /// delegation surfaces the real registration error.
    fn guard_parse_budget(&self, language: Language, source: &[u8]) -> Result<(), LanguageError> {
        let Some(ts_language) = self.grammars.get(language.protocol_name()) else {
            return Ok(());
        };
        let mut parser = Parser::new();
        if parser.set_language(ts_language).is_err() {
            // The delegated parse installs the same grammar and will
            // report the failure; do not mask it as a timeout here.
            return Ok(());
        }
        let deadline = Instant::now() + PARSE_BUDGET;
        let mut watchdog = move |_state: &tree_sitter::ParseState| -> ControlFlow<()> {
            if Instant::now() >= deadline {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        };
        let opts = ParseOptions::new().progress_callback(&mut watchdog);
        match parser.parse_with_options(
            &mut |off, _pos| source.get(off..).unwrap_or(&[]),
            None,
            Some(opts),
        ) {
            Some(_) => Ok(()),
            None => Err(LanguageError::Parse(
                "parse exceeded time budget".to_owned(),
            )),
        }
    }

    /// Emit a [`Schema`] back to source bytes through the named
    /// language's grammar-driven emitter.
    ///
    /// This is the reverse of [`parse`](Self::parse): when `schema` is
    /// the result of `parse(lang, src, _)`, the round-trip
    /// `emit(lang, parse(lang, src, _))` reconstructs `src` modulo
    /// whitespace, with `emit ∘ parse = id` on the language's
    /// well-typed source subset (the section law of the parse-emit
    /// lens).
    ///
    /// # Errors
    ///
    /// As [`parse`](Self::parse).
    pub fn emit(&self, language: Language, schema: &Schema) -> Result<Vec<u8>, LanguageError> {
        if language == Language::Scl {
            return crate::importers::emit_scl(schema)
                .map_err(|error| LanguageError::Parse(error.to_string()));
        }
        if matches!(language, Language::MusicXml | Language::Smf) {
            return crate::importers::schema::emit_score_source(schema, language.protocol_name())
                .map_err(|error| LanguageError::Parse(error.to_string()));
        }
        self.inner
            .emit_with_protocol(language.protocol_name(), schema)
            .map_err(|e| LanguageError::Parse(format!("{e}")))
    }

    /// True iff the language's parser is registered.
    ///
    /// Implemented via [`ParserRegistry::detect_language`] on the
    /// language's canonical file extension: a registered language's
    /// extension shows up in the extension map and an unregistered
    /// one does not. No tree-sitter parser is invoked, which avoids
    /// the pathological memory consumption a few grammars exhibit
    /// when handed degenerate probes.
    #[must_use]
    pub fn has(&self, language: Language) -> bool {
        // Canonical file extensions for each grammar, taken from
        // panproto-grammars' grammar table. These are the
        // extensions the grammar advertises to
        // `ParserRegistry::detect_language`; using the wrong
        // extension makes `has` falsely return `false` even when
        // the grammar is registered. Verified against
        // `target/{debug,release}/build/panproto-grammars-*/out/grammar_table.rs`.
        let ext = match language {
            Language::Neume => "neu",
            Language::Lilypond => "ly",
            Language::Abc => "abc",
            Language::SuperCollider => "scd",
            // Csound advertises `orc`/`udo`/`sco`; the workspace's
            // common file shape is the orchestra (`.orc`).
            Language::Csound => "orc",
            // Tidal-mini advertises the hyphenated `tidal-mini`
            // extension; the underscore form is the protocol name
            // (used by `parse_with_protocol`) but not the
            // filesystem extension.
            Language::TidalMini => "tidal-mini",
            Language::Tidal => "hs",
            Language::MusicXml | Language::Smf | Language::Scl => return true,
        };
        let path = std::path::Path::new("probe").with_extension(ext);
        self.inner.detect_language(&path).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_protocol_names_are_canonical() {
        assert_eq!(Language::Neume.protocol_name(), "neume");
        assert_eq!(Language::Lilypond.protocol_name(), "lilypond");
        assert_eq!(Language::Abc.protocol_name(), "abc");
        assert_eq!(Language::SuperCollider.protocol_name(), "supercollider");
        assert_eq!(Language::Csound.protocol_name(), "csound");
        assert_eq!(Language::TidalMini.protocol_name(), "tidal_mini");
        assert_eq!(Language::Tidal.protocol_name(), "haskell");
        assert_eq!(Language::MusicXml.protocol_name(), "musicxml");
        assert_eq!(Language::Smf.protocol_name(), "smf");
        assert_eq!(Language::Scl.protocol_name(), "scl");
    }

    #[test]
    fn registry_constructs() {
        let _reg = Registry::global();
    }

    #[test]
    fn neume_grammar_is_registered() {
        let reg = Registry::global();
        assert!(reg.has(Language::Neume));
    }

    #[test]
    fn parse_trivial_neume_returns_a_schema_tagged_with_neume_protocol() {
        let reg = Registry::global();
        let schema = reg
            .parse(Language::Neume, b"@bpm 120\n", "trivial.neu")
            .expect("trivial .neu source parses");
        assert_eq!(schema.protocol, "neume");
    }

    #[test]
    fn every_language_has_a_watchdog_grammar() {
        // The watchdog side table must cover every `Language`, or that
        // language's parse would fall through to the unbounded registry
        // path. Each entry must also be installable in a parser.
        let reg = Registry::global();
        for lang in Language::all() {
            if lang.uses_dedicated_parser() {
                assert!(reg.has(lang));
                continue;
            }
            let ts_language = reg
                .grammars
                .get(lang.protocol_name())
                .unwrap_or_else(|| panic!("no watchdog grammar for {lang:?}"));
            let mut parser = tree_sitter::Parser::new();
            parser
                .set_language(ts_language)
                .unwrap_or_else(|_| panic!("watchdog grammar for {lang:?} does not install"));
        }
    }

    #[test]
    fn parse_bounds_adversarial_input() {
        // A stray neume token drives tree-sitter error recovery into a
        // fan-out that does not complete within 30s on the unbounded
        // path; the watchdog must cancel it and return `Err` well
        // inside a fixed budget.
        let reg = Registry::global();
        let start = std::time::Instant::now();
        let result = reg.parse(Language::Neume, b")", "adversarial.neu");
        let elapsed = start.elapsed();
        assert!(
            matches!(result, Err(LanguageError::Parse(_))),
            "adversarial input must return LanguageError::Parse, got {result:?}",
        );
        assert!(
            elapsed < std::time::Duration::from_secs(10),
            "bounded parse took {elapsed:?}; the watchdog did not fire",
        );
    }

    #[test]
    fn parse_voice_declaration_yields_non_empty_schema() {
        let reg = Registry::global();
        let src = b"voice kick on drums = \"bd ~ bd ~\"\n";
        let schema = reg
            .parse(Language::Neume, src, "kick.neu")
            .expect("voice declaration parses");
        assert!(
            !schema.vertices.is_empty(),
            "voice declaration must yield at least one schema vertex"
        );
    }
}
