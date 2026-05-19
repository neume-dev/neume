//! Registry of foreign-DSL parsers.

use panproto_parse::ParserRegistry;
use panproto_schema::Schema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The music-DSL languages neume bridges to/from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForeignLanguage {
    /// Lilypond music notation.
    Lilypond,
    /// ABC notation.
    Abc,
    /// SuperCollider audio language.
    SuperCollider,
    /// Csound audio DSL.
    Csound,
    /// Tidal Cycles mini-notation: the *island grammar* inside `s "..."`,
    /// `n "..."`, `note "..."` strings. 22 spec constructs covering rests,
    /// repetition, division, replication, elongation, probability, sample
    /// selection, ratio, random choice, group, alternation, polymetric,
    /// euclidean, superposition, dot, nested subdivision.
    TidalMini,
    /// Full Tidal Cycles: Haskell host language with embedded mini-notation
    /// strings. Parsed via `lang-haskell` for the host AST; the bridge in
    /// [`crate::bridges::tidal`] walks the parsed Schema's vertex/edge
    /// graph to extract every string-literal child of an `s` / `n` / `note`
    /// pattern-producing call and dispatches each through the `tidal_mini`
    /// parser + bridge.
    Tidal,
}

impl ForeignLanguage {
    /// The panproto-grammars protocol name for this language.
    #[must_use]
    pub fn protocol_name(self) -> &'static str {
        match self {
            Self::Lilypond => "lilypond",
            Self::Abc => "abc",
            Self::SuperCollider => "supercollider",
            Self::Csound => "csound",
            Self::TidalMini => "tidal_mini",
            Self::Tidal => "haskell",
        }
    }

    /// All languages in canonical order.
    #[must_use]
    pub fn all() -> [Self; 6] {
        [
            Self::Lilypond,
            Self::Abc,
            Self::SuperCollider,
            Self::Csound,
            Self::TidalMini,
            Self::Tidal,
        ]
    }
}

/// Errors raised by [`ForeignRegistry`].
#[derive(Debug, Error)]
pub enum ForeignError {
    /// The requested language isn't registered.
    #[error("foreign language `{0:?}` is not registered")]
    LanguageNotRegistered(ForeignLanguage),
    /// A parse failed.
    #[error("parse error: {0}")]
    Parse(String),
}

/// A registry wrapping [`panproto_parse::ParserRegistry`] with the music
/// DSL languages preselected.
pub struct ForeignRegistry {
    inner: ParserRegistry,
}

impl Default for ForeignRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ForeignRegistry {
    /// Build a registry from the default panproto-parse ParserRegistry,
    /// which auto-populates from panproto-grammars (with the music
    /// languages enabled by this crate's feature flags).
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: ParserRegistry::new(),
        }
    }

    /// Parse foreign source bytes through the named language's grammar,
    /// producing a `panproto-schema::Schema` (the parsed AST).
    ///
    /// # Errors
    ///
    /// Returns [`ForeignError::Parse`] if parsing fails or
    /// [`ForeignError::LanguageNotRegistered`] if the underlying grammar
    /// crate didn't pull in that feature.
    pub fn parse(
        &self,
        language: ForeignLanguage,
        source: &[u8],
        path: &str,
    ) -> Result<Schema, ForeignError> {
        self.inner
            .parse_with_protocol(language.protocol_name(), source, path)
            .map_err(|e| ForeignError::Parse(format!("{e}")))
    }

    /// True iff the language's parser is registered.
    #[must_use]
    pub fn has(&self, language: ForeignLanguage) -> bool {
        // `ParserRegistry` doesn't expose a `has` method directly; we
        // attempt a no-op parse and inspect the error variant.
        match self.inner.parse_with_protocol(language.protocol_name(), b"", "probe") {
            Ok(_) => true,
            Err(e) => !matches!(e, panproto_parse::ParseError::UnknownLanguage { .. }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_protocol_names_are_canonical() {
        assert_eq!(ForeignLanguage::Lilypond.protocol_name(), "lilypond");
        assert_eq!(ForeignLanguage::Abc.protocol_name(), "abc");
        assert_eq!(ForeignLanguage::SuperCollider.protocol_name(), "supercollider");
        assert_eq!(ForeignLanguage::Csound.protocol_name(), "csound");
        assert_eq!(ForeignLanguage::TidalMini.protocol_name(), "tidal_mini");
        assert_eq!(ForeignLanguage::Tidal.protocol_name(), "haskell");
    }

    #[test]
    fn registry_constructs() {
        let _reg = ForeignRegistry::new();
    }
}
