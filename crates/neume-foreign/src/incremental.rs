//! Retained parse and schema-derived span projections for foreign editors.
//!
//! This module optimizes the editor projection path only. It does not alter
//! parse, emit, or optic-law evidence. Semantic reparses still pass through
//! [`crate::Registry`] at the explicit compilation boundary.

use std::collections::BTreeSet;
use std::ops::Range;
use std::time::{Duration, Instant};

use neume_core::SourceSpan;
use tree_sitter::{InputEdit, ParseOptions, Parser, Point, Tree};

use crate::views::voice_spans::{
    VoiceEventSpans, extract_voice_event_spans_for_language, extract_voice_spans_for_language,
};
use crate::{Language, LanguageError, Registry};

/// Byte range reported by one incremental grammar update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedByteRange {
    /// Inclusive start byte.
    pub start: usize,
    /// Exclusive end byte.
    pub end: usize,
}

impl From<Range<usize>> for ChangedByteRange {
    fn from(range: Range<usize>) -> Self {
        Self {
            start: range.start,
            end: range.end,
        }
    }
}

/// Projection work performed for one source update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IncrementalProjectionUpdate {
    /// Source bytes did not change.
    Unchanged,
    /// Grammar topology stayed stable and only one event projection changed.
    Local {
        /// Changed grammar byte ranges.
        changed_ranges: Vec<ChangedByteRange>,
        /// Voice whose schema-derived span projection contained the edit.
        affected_voice: String,
        /// Number of coarse voice projections reused.
        reused_voice_projections: usize,
        /// Number of event projections reused.
        reused_event_projections: usize,
    },
    /// The edit crossed a cached projection boundary, so projections were
    /// rebuilt through the existing schema walkers.
    Full {
        /// Changed grammar byte ranges.
        changed_ranges: Vec<ChangedByteRange>,
    },
}

/// Deterministic counters for tests, benchmarks, and editor telemetry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IncrementalEditStats {
    /// Source updates accepted by the retained parser.
    pub edits: usize,
    /// Updates handled by the bounded local projection path.
    pub local_projection_updates: usize,
    /// Updates that required the existing complete projection walkers.
    pub full_projection_rebuilds: usize,
    /// Coarse voice projections retained across local updates.
    pub reused_voice_projections: usize,
    /// Fine event projections retained across local updates.
    pub reused_event_projections: usize,
}

/// Retained grammar tree and schema-derived span projections for one editor.
///
/// The fast path is deliberately narrow. It applies only when an edit remains
/// inside one cached event token and the incremental grammar tree keeps the
/// same named-node topology. Other edits fall back to the existing complete
/// schema projection, preserving correctness while keeping repeated local
/// token edits bounded.
pub struct IncrementalForeignDocument {
    language: Language,
    source: String,
    parser: Parser,
    tree: Tree,
    voice_spans: Vec<(String, SourceSpan)>,
    voice_event_spans: VoiceEventSpans,
    stats: IncrementalEditStats,
}

impl IncrementalForeignDocument {
    /// Create retained editor state for one grammar-backed language.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError::LanguageNotRegistered`] for dedicated binary
    /// formats, and [`LanguageError::Parse`] if the grammar cannot initialize
    /// or produce its first tree.
    pub fn new(language: Language, source: &str) -> Result<Self, LanguageError> {
        let grammar = Registry::global()
            .grammar_language(language)
            .ok_or(LanguageError::LanguageNotRegistered(language))?;
        let mut parser = Parser::new();
        parser
            .set_language(&grammar)
            .map_err(|error| LanguageError::Parse(error.to_string()))?;
        let tree = parse_tree(&mut parser, source, None)?;
        Ok(Self {
            language,
            source: source.to_owned(),
            parser,
            tree,
            voice_spans: extract_voice_spans_for_language(language, source),
            voice_event_spans: extract_voice_event_spans_for_language(language, source),
            stats: IncrementalEditStats::default(),
        })
    }

    /// Language parsed by this retained document.
    #[must_use]
    pub const fn language(&self) -> Language {
        self.language
    }

    /// Current source bytes.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Current coarse voice projections.
    #[must_use]
    pub fn voice_spans(&self) -> &[(String, SourceSpan)] {
        &self.voice_spans
    }

    /// Current fine event projections.
    #[must_use]
    pub const fn voice_event_spans(&self) -> &VoiceEventSpans {
        &self.voice_event_spans
    }

    /// Accumulated deterministic work counters.
    #[must_use]
    pub const fn stats(&self) -> IncrementalEditStats {
        self.stats
    }

    /// Apply a new complete editor buffer using a single inferred text edit.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError::Parse`] if the retained grammar parser exceeds
    /// its budget or fails to return an updated tree.
    pub fn update(
        &mut self,
        new_source: &str,
    ) -> Result<IncrementalProjectionUpdate, LanguageError> {
        if new_source == self.source {
            return Ok(IncrementalProjectionUpdate::Unchanged);
        }
        let edit = TextEdit::between(&self.source, new_source);
        let old_topology = self.tree.root_node().to_sexp();
        self.tree.edit(&edit.input_edit);
        let new_tree = parse_tree(&mut self.parser, new_source, Some(&self.tree))?;
        let changed_ranges = changed_ranges(&self.tree, &new_tree, &edit);
        let topology_stable = old_topology == new_tree.root_node().to_sexp();

        let local = if topology_stable && !new_tree.root_node().has_error() {
            self.local_event_target(&edit)
        } else {
            None
        };

        self.stats.edits += 1;
        let update = if let Some((voice, event_index)) = local {
            let reused_voice_projections = self.voice_spans.len().saturating_sub(1);
            let event_count = self.voice_event_spans.values().map(Vec::len).sum::<usize>();
            let reused_event_projections = event_count.saturating_sub(1);
            remap_projection_spans(
                &mut self.voice_spans,
                &mut self.voice_event_spans,
                &voice,
                event_index,
                &edit,
            );
            self.stats.local_projection_updates += 1;
            self.stats.reused_voice_projections += reused_voice_projections;
            self.stats.reused_event_projections += reused_event_projections;
            IncrementalProjectionUpdate::Local {
                changed_ranges,
                affected_voice: voice,
                reused_voice_projections,
                reused_event_projections,
            }
        } else {
            self.voice_spans = extract_voice_spans_for_language(self.language, new_source);
            self.voice_event_spans =
                extract_voice_event_spans_for_language(self.language, new_source);
            self.stats.full_projection_rebuilds += 1;
            IncrementalProjectionUpdate::Full { changed_ranges }
        };
        self.source.clear();
        self.source.push_str(new_source);
        self.tree = new_tree;
        Ok(update)
    }

    fn local_event_target(&self, edit: &TextEdit) -> Option<(String, usize)> {
        let start = u32::try_from(edit.start_byte).ok()?;
        let old_end = u32::try_from(edit.old_end_byte).ok()?;
        let mut found = None;
        for (voice, spans) in &self.voice_event_spans {
            for (index, span) in spans.iter().enumerate() {
                if span.byte_start <= start
                    && start < span.byte_end
                    && old_end <= span.byte_end
                    && found.replace((voice.clone(), index)).is_some()
                {
                    return None;
                }
            }
        }
        found
    }
}

struct TextEdit {
    start_byte: usize,
    old_end_byte: usize,
    new_end_byte: usize,
    input_edit: InputEdit,
}

impl TextEdit {
    fn between(old: &str, new: &str) -> Self {
        let prefix = common_prefix(old.as_bytes(), new.as_bytes());
        let suffix = common_suffix(&old.as_bytes()[prefix..], &new.as_bytes()[prefix..]);
        let old_end = old.len() - suffix;
        let new_end = new.len() - suffix;
        Self {
            start_byte: prefix,
            old_end_byte: old_end,
            new_end_byte: new_end,
            input_edit: InputEdit {
                start_byte: prefix,
                old_end_byte: old_end,
                new_end_byte: new_end,
                start_position: point_at(old, prefix),
                old_end_position: point_at(old, old_end),
                new_end_position: point_at(new, new_end),
            },
        }
    }

    fn delta(&self) -> i64 {
        self.new_end_byte as i64 - self.old_end_byte as i64
    }
}

fn common_prefix(left: &[u8], right: &[u8]) -> usize {
    let mut length = left
        .iter()
        .zip(right)
        .take_while(|(left, right)| left == right)
        .count();
    while length > 0
        && (std::str::from_utf8(&left[..length]).is_err()
            || std::str::from_utf8(&right[..length]).is_err())
    {
        length -= 1;
    }
    length
}

fn common_suffix(left: &[u8], right: &[u8]) -> usize {
    let limit = left.len().min(right.len());
    let mut length = (0..limit)
        .take_while(|offset| left[left.len() - 1 - offset] == right[right.len() - 1 - offset])
        .count();
    while length > 0
        && (std::str::from_utf8(&left[left.len() - length..]).is_err()
            || std::str::from_utf8(&right[right.len() - length..]).is_err())
    {
        length -= 1;
    }
    length
}

fn point_at(source: &str, byte: usize) -> Point {
    let prefix = &source.as_bytes()[..byte];
    let row = prefix.iter().filter(|byte| **byte == b'\n').count();
    let column = prefix
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(prefix.len(), |newline| prefix.len() - newline - 1);
    Point::new(row, column)
}

fn parse_tree(
    parser: &mut Parser,
    source: &str,
    old_tree: Option<&Tree>,
) -> Result<Tree, LanguageError> {
    let deadline = Instant::now() + Duration::from_millis(100);
    let mut watchdog = move |_state: &tree_sitter::ParseState| -> std::ops::ControlFlow<()> {
        if Instant::now() >= deadline {
            std::ops::ControlFlow::Break(())
        } else {
            std::ops::ControlFlow::Continue(())
        }
    };
    let options = ParseOptions::new().progress_callback(&mut watchdog);
    parser
        .parse_with_options(
            &mut |offset, _point| &source.as_bytes()[offset..],
            old_tree,
            Some(options),
        )
        .ok_or_else(|| LanguageError::Parse("incremental grammar parse exceeded budget".to_owned()))
}

fn changed_ranges(old_tree: &Tree, new_tree: &Tree, edit: &TextEdit) -> Vec<ChangedByteRange> {
    let mut ranges = old_tree
        .changed_ranges(new_tree)
        .map(|range| ChangedByteRange {
            start: range.start_byte,
            end: range.end_byte,
        })
        .collect::<Vec<_>>();
    if ranges.is_empty() {
        ranges.push(ChangedByteRange {
            start: edit.start_byte,
            end: edit.new_end_byte.max(edit.start_byte),
        });
    }
    ranges
}

fn remap_projection_spans(
    voice_spans: &mut [(String, SourceSpan)],
    event_spans: &mut VoiceEventSpans,
    affected_voice: &str,
    affected_event_index: usize,
    edit: &TextEdit,
) {
    for (voice, span) in voice_spans {
        let affected = voice == affected_voice && contains_edit(*span, edit);
        *span = remap_span(*span, edit, affected);
    }
    for (voice, spans) in event_spans {
        for (index, span) in spans.iter_mut().enumerate() {
            let affected = voice == affected_voice && index == affected_event_index;
            *span = remap_span(*span, edit, affected);
        }
    }
}

fn contains_edit(span: SourceSpan, edit: &TextEdit) -> bool {
    let Ok(start) = u32::try_from(edit.start_byte) else {
        return false;
    };
    let Ok(end) = u32::try_from(edit.old_end_byte) else {
        return false;
    };
    span.byte_start <= start && end <= span.byte_end
}

fn remap_span(span: SourceSpan, edit: &TextEdit, affected: bool) -> SourceSpan {
    let start = i64::from(span.byte_start);
    let end = i64::from(span.byte_end);
    let edit_start = edit.start_byte as i64;
    let old_end = edit.old_end_byte as i64;
    let delta = edit.delta();
    let (new_start, new_end) = if affected {
        (start, end + delta)
    } else if start >= old_end {
        (start + delta, end + delta)
    } else if end <= edit_start {
        (start, end)
    } else {
        (start, end + delta)
    };
    let new_start = u32::try_from(new_start.max(0)).unwrap_or(u32::MAX);
    let new_end = u32::try_from(new_end.max(i64::from(new_start))).unwrap_or(u32::MAX);
    SourceSpan::new(new_start, new_end).unwrap_or(span)
}

/// Return the voices whose cached coarse projections intersect a changed range.
#[must_use]
pub fn affected_voice_names(
    spans: &[(String, SourceSpan)],
    changed: &ChangedByteRange,
) -> BTreeSet<String> {
    spans
        .iter()
        .filter(|(_, span)| {
            (span.byte_start as usize) < changed.end && changed.start < span.byte_end as usize
        })
        .map(|(name, _)| name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIDAL: &str = "p \"kick\" $ s \"bd sd bd sd\"\np \"hat\" $ s \"hh ~ hh ~\"\n";

    #[test]
    fn local_event_edit_reuses_unaffected_schema_derived_projections() {
        let mut document = IncrementalForeignDocument::new(Language::Tidal, TIDAL).unwrap();
        let edited = TIDAL.replacen("sd", "clap", 1);
        let update = document.update(&edited).unwrap();
        assert!(matches!(
            update,
            IncrementalProjectionUpdate::Local {
                affected_voice,
                reused_voice_projections: 1,
                reused_event_projections: 5,
                ..
            } if affected_voice == "kick"
        ));
        assert_eq!(
            document.voice_spans(),
            extract_voice_spans_for_language(Language::Tidal, &edited)
        );
        assert_eq!(
            document.voice_event_spans(),
            &extract_voice_event_spans_for_language(Language::Tidal, &edited)
        );
        assert_eq!(document.stats().full_projection_rebuilds, 0);
    }

    #[test]
    fn structural_edit_falls_back_to_complete_projection() {
        let mut document = IncrementalForeignDocument::new(Language::Tidal, TIDAL).unwrap();
        let edited = format!("{TIDAL}p \"bass\" $ n \"c2 e2\"\n");
        assert!(matches!(
            document.update(&edited).unwrap(),
            IncrementalProjectionUpdate::Full { .. }
        ));
        assert_eq!(document.stats().full_projection_rebuilds, 1);
        assert_eq!(
            document.voice_spans(),
            extract_voice_spans_for_language(Language::Tidal, &edited)
        );
    }

    #[test]
    fn retained_editor_state_does_not_change_optic_evidence() {
        let before = Registry::global().evidence().clone();
        let mut document = IncrementalForeignDocument::new(Language::Tidal, TIDAL).unwrap();
        document.update(&TIDAL.replacen("sd", "hh", 1)).unwrap();
        assert_eq!(Registry::global().evidence(), &before);
    }
}
