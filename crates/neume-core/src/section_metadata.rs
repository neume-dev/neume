//! Section / composition metadata: title, composer, performer, etc.
//!
//! A free-form key-value record carrying the human-readable metadata
//! that every notation DSL exposes through a top-level header block.
//! Recognised keys have first-class accessors; unrecognised keys round
//! trip through the `extra` map.
//!
//! ## Foreign-DSL coverage
//!
//! * Lilypond `\header { title = "..." composer = "..." }`
//! * ABC `T:`, `C:` (composer), `O:` (origin), `R:` (rhythm), `Z:` (transcription)
//! * MusicXML `<work>`, `<identification>`, `<creator type="composer">`
//! * MIDI track-name and copyright meta events
//! * Reaper RPP project header
//!
//! ## Algebra
//!
//! [`SectionMetadata`] is the monoid `Map String (Last (Maybe String))`
//! (left-biased on conflicting keys). The empty record is the identity;
//! [`SectionMetadata::merge`] is the binary operation; associativity
//! and identity laws hold (and are tested).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Human-readable metadata for a section / composition / album.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionMetadata {
    /// Title of the piece.
    pub title: Option<String>,
    /// Subtitle.
    pub subtitle: Option<String>,
    /// Composer name.
    pub composer: Option<String>,
    /// Performer / arranger name.
    pub performer: Option<String>,
    /// Hint for the instrument the piece is scored for (e.g. "piano",
    /// "string quartet", "drumkit"). Free-form text; renderers
    /// interpret it as advice, not as a hard binding.
    pub instrument_hint: Option<String>,
    /// Copyright string.
    pub copyright: Option<String>,
    /// All other key-value entries the foreign-DSL bridge captured.
    /// `BTreeMap` so iteration order is deterministic (which lets
    /// round-trip tests assert on byte-equality of emitted metadata).
    pub extra: BTreeMap<String, String>,
}

impl SectionMetadata {
    /// Identity element: every recognised field empty, no extras.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            title: None,
            subtitle: None,
            composer: None,
            performer: None,
            instrument_hint: None,
            copyright: None,
            extra: BTreeMap::new(),
        }
    }

    /// Set the title (chainable builder style).
    #[must_use]
    pub fn with_title(mut self, t: impl Into<String>) -> Self {
        self.title = Some(t.into());
        self
    }

    /// Set the composer.
    #[must_use]
    pub fn with_composer(mut self, c: impl Into<String>) -> Self {
        self.composer = Some(c.into());
        self
    }

    /// Set the subtitle.
    #[must_use]
    pub fn with_subtitle(mut self, s: impl Into<String>) -> Self {
        self.subtitle = Some(s.into());
        self
    }

    /// Set the performer.
    #[must_use]
    pub fn with_performer(mut self, p: impl Into<String>) -> Self {
        self.performer = Some(p.into());
        self
    }

    /// Set the instrument hint.
    #[must_use]
    pub fn with_instrument_hint(mut self, h: impl Into<String>) -> Self {
        self.instrument_hint = Some(h.into());
        self
    }

    /// Set the copyright string.
    #[must_use]
    pub fn with_copyright(mut self, c: impl Into<String>) -> Self {
        self.copyright = Some(c.into());
        self
    }

    /// Insert one free-form key-value pair.
    pub fn insert_extra(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.extra.insert(key.into(), value.into());
    }

    /// Whether every recognised field is `None` and `extra` is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.subtitle.is_none()
            && self.composer.is_none()
            && self.performer.is_none()
            && self.instrument_hint.is_none()
            && self.copyright.is_none()
            && self.extra.is_empty()
    }

    /// Monoid merge — right-biased on conflicting fields.
    ///
    /// A field's value in the result is `other.field` if present,
    /// else `self.field`. `extra` entries from `other` overwrite
    /// matching keys in `self` (right-biased on the per-key level,
    /// preserving the union of distinct keys).
    ///
    /// "Right-biased" is the Haskell `Last`-monoid convention: when
    /// rendering multiple headers in sequence (file-level header +
    /// section-level override), later headers should refine earlier
    /// ones, not be ignored by them.
    #[must_use]
    pub fn merge(self, other: Self) -> Self {
        let mut extra = self.extra;
        for (k, v) in other.extra {
            extra.insert(k, v);
        }
        Self {
            title: other.title.or(self.title),
            subtitle: other.subtitle.or(self.subtitle),
            composer: other.composer.or(self.composer),
            performer: other.performer.or(self.performer),
            instrument_hint: other.instrument_hint.or(self.instrument_hint),
            copyright: other.copyright.or(self.copyright),
            extra,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_left_identity() {
        let m = SectionMetadata::empty().with_title("X");
        let id = SectionMetadata::empty();
        let merged = id.merge(m.clone());
        assert_eq!(merged, m);
    }

    #[test]
    fn empty_is_right_identity() {
        let m = SectionMetadata::empty().with_title("X");
        let id = SectionMetadata::empty();
        let merged = m.clone().merge(id);
        assert_eq!(merged, m);
    }

    #[test]
    fn merge_is_associative() {
        let a = SectionMetadata::empty()
            .with_title("Original")
            .with_composer("Alice");
        let b = SectionMetadata::empty().with_subtitle("Sub");
        let c = SectionMetadata::empty().with_performer("Bob");
        let ab_c = a.clone().merge(b.clone()).merge(c.clone());
        let a_bc = a.merge(b.merge(c));
        assert_eq!(ab_c, a_bc);
    }

    #[test]
    fn merge_is_right_biased_on_conflict() {
        let left = SectionMetadata::empty().with_title("Old");
        let right = SectionMetadata::empty().with_title("New");
        let merged = left.merge(right);
        assert_eq!(merged.title, Some("New".to_owned()));
    }

    #[test]
    fn merge_preserves_unconflicting_fields() {
        let left = SectionMetadata::empty()
            .with_title("T")
            .with_composer("C");
        let right = SectionMetadata::empty()
            .with_subtitle("S")
            .with_performer("P");
        let merged = left.merge(right);
        assert_eq!(merged.title, Some("T".to_owned()));
        assert_eq!(merged.subtitle, Some("S".to_owned()));
        assert_eq!(merged.composer, Some("C".to_owned()));
        assert_eq!(merged.performer, Some("P".to_owned()));
    }

    #[test]
    fn extra_merges_with_right_overrides() {
        let mut left = SectionMetadata::empty();
        left.insert_extra("origin", "France");
        left.insert_extra("note", "first edition");
        let mut right = SectionMetadata::empty();
        right.insert_extra("origin", "Germany");
        right.insert_extra("tags", "minuet");
        let merged = left.merge(right);
        assert_eq!(merged.extra.get("origin"), Some(&"Germany".to_owned()));
        assert_eq!(merged.extra.get("note"), Some(&"first edition".to_owned()));
        assert_eq!(merged.extra.get("tags"), Some(&"minuet".to_owned()));
    }

    #[test]
    fn is_empty_distinguishes_identity() {
        assert!(SectionMetadata::empty().is_empty());
        assert!(!SectionMetadata::empty().with_title("X").is_empty());
        let mut m = SectionMetadata::empty();
        m.insert_extra("k", "v");
        assert!(!m.is_empty());
    }
}
