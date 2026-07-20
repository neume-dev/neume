//! Source-byte span extraction for `voice` declarations.
//!
//! ## Why this lives here
//!
//! This module is the gold-standard path for the TUI's strudel-style
//! "currently playing" highlight when the editor pane is showing native
//! `.neu` source. It walks the **same tree-sitter grammar** that
//! `neume_dsl::parse` uses — `neume_grammar::LANGUAGE` — and reads
//! byte offsets directly from the tree-sitter `Node` API. There is no
//! intermediate Schema, no `panproto_parse::ParserRegistry`, no
//! aggregated grammar registration cost.
//!
//! Concretely: a call to [`voice_spans`] sets up a tree-sitter
//! [`tree_sitter::Parser`] with the native neume language, parses the
//! source once, and walks the resulting [`tree_sitter::Tree`] for
//! every `voice_decl` named node. Each node's byte range becomes the
//! span; its `name` field is read off as the voice identifier.
//!
//! Why not reuse [`crate::walk::parse`]? That entry point builds the
//! full evaluated `Program` AST — type checks, theory checks,
//! diagnostics. It throws away byte positions in the process: the AST
//! `Stmt::VoiceDecl` struct carries `name`, `bus`, and a body
//! `Expr`, but no source coordinates (see `crates/neume-dsl/src/ast.rs`).
//! Adding byte ranges to every AST variant for one consumer would be
//! invasive; a focused walker is the smaller, cheaper, and more
//! independently-testable choice.
//!
//! ## Why not go through `panproto_parse::ParserRegistry`
//!
//! The TUI's source pane is on the 33ms render path. Routing voice-
//! span extraction through `ParserRegistry::global()` would tie the
//! render path to the aggregated panproto registry's grammar-load
//! cost (see panproto issue #114: every consumer of the `grammars`
//! feature transitively activates `panproto-grammars/default`,
//! pulling in 11 mainstream-programming grammars beyond the 9 we
//! actually use). For the native neume case there is no need to
//! involve panproto at all — `neume-grammar` already exports the
//! tree-sitter `Language` directly.
//!
//! The foreign-view path (Lilypond, Tidal, etc.) still goes through
//! the panproto registry today because each foreign view requires a
//! different grammar; that path is the natural place to bear the
//! aggregated-registry cost while panproto issue #114 is open and the
//! per-grammar-tree-sitter alternative is unscoped. See
//! `notes/playback-highlight-plan.md` for the dispatch architecture.
//!
//! ## Output shape
//!
//! Each entry is a `(voice_name, SourceSpan)` pair. The span is the
//! byte range of the full `voice NAME on BUS = BODY` declaration —
//! the coarse granularity the TUI uses for its first cut of the
//! highlight: when any of a voice's events fires during playback,
//! the whole voice line lights up. The data type does not change
//! when a future refinement attaches per-mini-token spans; consumers
//! of [`voice_spans`] can swap the granularity in place.
//!
//! ## Determinism
//!
//! The walker visits nodes in tree-sitter's source-order traversal,
//! so the returned vector is already in `.neu`-source order. No
//! sort is required downstream.

use std::collections::BTreeMap;

use tree_sitter::{Node, ParseOptions, Parser, Tree};

use neume_core::SourceSpan;

use crate::mini::linear_event_token_offsets;

/// Per-voice fine-grained token spans, keyed by voice name. The
/// inner `Vec<SourceSpan>` is parallel to that voice's pattern
/// events in source/tick order: the i-th span is the byte range of
/// the i-th event's source token.
///
/// Voices whose body is a linear mini-notation literal populate
/// per-token spans here. Voices whose body uses complex
/// mini-notation (brackets, multipliers, slowdowns) or is an
/// expression (let-references, lens chains, combinators) are
/// absent from this map — the TUI then falls back to the
/// voice-level coarse highlight returned by [`voice_spans`].
pub type VoiceEventSpans = BTreeMap<String, Vec<SourceSpan>>;

/// Parse `source` with the native neume tree-sitter grammar and
/// return every `voice` declaration's `(name, source_span)` pair in
/// source order.
///
/// Returns an empty vector if tree-sitter fails to set the language
/// (an extremely unlikely linkage failure in a debug build) or if
/// the parser cannot produce a tree for the input. Syntax errors in
/// the source are tolerated: the walker descends into recoverable
/// `ERROR` nodes so partial declarations still contribute spans.
/// The TUI's strudel-style highlight should degrade gracefully
/// while the user is mid-edit, not vanish entirely on the first
/// keystroke that breaks the syntax.
#[must_use]
pub fn voice_spans(source: &str) -> Vec<(String, SourceSpan)> {
    // Early-return for trivial input. Tree-sitter has been observed
    // to exhibit pathological memory growth on `""` / whitespace-only
    // inputs against the neume grammar in debug builds; skipping
    // the parse for those cases keeps the TUI's reparse step cheap
    // for the user-mid-edit case where the buffer is briefly empty.
    if source.trim().is_empty() {
        return Vec::new();
    }
    let Some(tree) = parse_to_tree(source) else {
        return Vec::new();
    };
    let mut out: Vec<(String, SourceSpan)> = Vec::new();
    let src_bytes = source.as_bytes();
    walk_for_voice_decls(tree.root_node(), src_bytes, &mut out);
    out
}

/// Set up a tree-sitter parser with `neume_grammar::LANGUAGE` and
/// parse `source`. Returns `None` on linkage failure (the language
/// pointer is invalid for this tree-sitter ABI) or on a parser
/// timeout/cancellation — both of which are degenerate cases that
/// indicate misconfiguration, not user input we should crash on.
fn parse_to_tree(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    if parser
        .set_language(&neume_grammar::LANGUAGE.into())
        .is_err()
    {
        return None;
    }
    // Cap tree-sitter exploration with a wall-clock deadline. Error
    // recovery on certain malformed inputs (mid-edit buffers) can
    // otherwise fan out across hundreds of alternatives per byte and
    // leak gigabytes. Well-formed parses finish in microseconds.
    let bytes = source.as_bytes();
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
    let mut watchdog = move |_state: &tree_sitter::ParseState| -> std::ops::ControlFlow<()> {
        if std::time::Instant::now() >= deadline {
            std::ops::ControlFlow::Break(())
        } else {
            std::ops::ControlFlow::Continue(())
        }
    };
    let opts = ParseOptions::new().progress_callback(&mut watchdog);
    parser.parse_with_options(&mut |off, _pos| &bytes[off..], None, Some(opts))
}

/// Depth-first walk over `node`'s subtree. Pushes a `(name, span)`
/// entry into `out` for every named `voice_decl` node whose `name`
/// field resolves to a valid UTF-8 identifier with a non-empty byte
/// range.
///
/// We descend into every named child (rather than special-casing
/// only the top-level `source_file` -> `voice_decl` path) so future
/// grammar extensions that nest `voice_decl` inside module bodies
/// or section blocks don't silently drop those voices from the
/// highlight. The cost is proportional to AST size and runs only
/// when the user is editing native `.neu` source; in practice it's
/// well under a millisecond for the microhouse-scale fixtures the
/// TUI exercises.
fn walk_for_voice_decls(node: Node<'_>, src_bytes: &[u8], out: &mut Vec<(String, SourceSpan)>) {
    if node.kind() == "voice_decl" {
        if let Some(entry) = voice_decl_entry(node, src_bytes) {
            out.push(entry);
        }
        // A well-formed `voice_decl` doesn't contain a nested
        // `voice_decl`; skip descent to keep the visited-node count
        // bounded by the number of top-level decls.
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk_for_voice_decls(child, src_bytes, out);
    }
}

/// Build a `(name, source_span)` entry for a single `voice_decl`
/// node, or return `None` if the node's required fields don't
/// resolve. The shape mirrors `Stmt::VoiceDecl` in the AST: a
/// `name` identifier field plus the surrounding declaration byte
/// range.
///
/// `bus` and `body` are deliberately not read here — the only
/// consumer of this output (the TUI's playback highlight) needs the
/// voice name to look up the schedule entry, and the span to know
/// what to paint. The `bus` and `body` are reachable from the
/// declaration's other fields when downstream consumers need them.
fn voice_decl_entry(node: Node<'_>, src_bytes: &[u8]) -> Option<(String, SourceSpan)> {
    let name_node = node.child_by_field_name("name")?;
    let name_bytes = src_bytes.get(name_node.start_byte()..name_node.end_byte())?;
    let name = std::str::from_utf8(name_bytes).ok()?.to_owned();
    if name.is_empty() {
        return None;
    }
    // start_byte / end_byte on a tree-sitter Node are usize and
    // monotone (end > start for any non-empty node), so the cast to
    // u32 is safe for any realistic source-file size; SourceSpan
    // rejects the inverted/empty case anyway.
    let start = u32::try_from(node.start_byte()).ok()?;
    let end = u32::try_from(node.end_byte()).ok()?;
    let span = SourceSpan::new(start, end)?;
    Some((name, span))
}

/// Fine-grained per-event token spans, keyed by voice name.
///
/// For every voice whose body is a single linear mini-notation
/// literal (`"bd ~ bd ~"`, `"c4 e4 g4 c5"`), this returns the
/// absolute byte ranges of each event-producing token in source
/// order. The Vec aligns with that voice's pattern events: when
/// `neume_dsl::schedule` materialises the body into a
/// `Pattern<MidiEvent>` with N events, the corresponding Vec here
/// has N entries, in the same tick / source order.
///
/// Voices whose body uses non-linear mini constructs (`[...]`,
/// `*`, `/`) or whose body is an expression (let-references, lens
/// pipelines, combinators) do not appear in the returned map. The
/// caller falls back to [`voice_spans`] for a voice-level highlight
/// in those cases.
///
/// ## Architecture
///
/// 1. Tree-sitter walks the source once for every `voice_decl`.
/// 2. For each, the `body` child is inspected: if it is a
///    `mini_string`, the inner content (between the quotes) is
///    submitted to [`crate::mini::linear_event_token_offsets`].
/// 3. The returned `(rel_start, rel_end)` offsets are shifted by
///    the mini-string's opening-quote byte position + 1 to produce
///    absolute spans in `.neu` coordinates.
///
/// No panproto registry is touched. The TUI render path stays on
/// pure tree-sitter + neume-grammar; see the upstream-bloat note
/// at the top of this module.
///
/// ## Cross-language note
///
/// When a foreign view (Tidal, tidal_mini, ABC-as-comment-marker,
/// Csound-as-comment-marker, SuperCollider-as-comment-marker) is
/// active, the TUI's source pane displays foreign text but the
/// canonical neume body is preserved *verbatim* inside that
/// foreign text. The per-event token offsets *within the body
/// string* are identical to the neume case — only the body's
/// absolute byte position in the displayed source is different.
/// A view-aware projection therefore re-uses this function's
/// output by shifting every relative span by the body's start in
/// the active view. See `notes/playback-highlight-plan.md` for the
/// architecture.
///
/// Lilypond and (eventually) MusicXML views translate the body to
/// real music notation; they require a separate per-event emit
/// projection map (also documented in the plan).
#[must_use]
pub fn voice_event_spans(source: &str) -> VoiceEventSpans {
    if source.trim().is_empty() {
        return BTreeMap::new();
    }
    let Some(tree) = parse_to_tree(source) else {
        return BTreeMap::new();
    };
    let mut out: VoiceEventSpans = BTreeMap::new();
    let src_bytes = source.as_bytes();
    collect_voice_event_spans(tree.root_node(), src_bytes, &mut out);
    out
}

fn collect_voice_event_spans(node: Node<'_>, src_bytes: &[u8], out: &mut VoiceEventSpans) {
    if node.kind() == "voice_decl" {
        if let Some((name, spans)) = voice_decl_event_spans(node, src_bytes) {
            if !spans.is_empty() {
                out.insert(name, spans);
            }
        }
        // Well-formed voice_decl has no nested voice_decl; skip
        // recursion for the same reason as [`walk_for_voice_decls`].
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_voice_event_spans(child, src_bytes, out);
    }
}

/// Project a single `voice_decl` to its `(name, Vec<event_span>)`
/// when its body is a linear mini-notation literal we can fully
/// resolve. Returns `None` for voices whose body is not a
/// `mini_string` (let-reference, lens chain, etc.) and for voices
/// whose mini-string uses non-linear constructs.
fn voice_decl_event_spans(node: Node<'_>, src_bytes: &[u8]) -> Option<(String, Vec<SourceSpan>)> {
    // Same name extraction as the coarse walker.
    let name_node = node.child_by_field_name("name")?;
    let name_bytes = src_bytes.get(name_node.start_byte()..name_node.end_byte())?;
    let name = std::str::from_utf8(name_bytes).ok()?.to_owned();
    if name.is_empty() {
        return None;
    }

    let body_node = node.child_by_field_name("body")?;
    if body_node.kind() != "mini_string" {
        return None;
    }

    // The mini_string includes the surrounding quotes. The inner
    // content starts at body_node.start_byte() + 1 (skipping the
    // opening quote) and ends at body_node.end_byte() - 1 (skipping
    // the closing quote). Defensive bounds check in case the
    // grammar produces a degenerate empty string node.
    let body_start = body_node.start_byte();
    let body_end = body_node.end_byte();
    if body_end < body_start + 2 {
        return None;
    }
    let inner_start = body_start + 1;
    let inner_end = body_end - 1;
    let inner_bytes = src_bytes.get(inner_start..inner_end)?;
    let inner_str = std::str::from_utf8(inner_bytes).ok()?;

    let offsets = linear_event_token_offsets(inner_str)?;
    let mut spans: Vec<SourceSpan> = Vec::with_capacity(offsets.len());
    for (rel_start, rel_end) in offsets {
        let abs_start = inner_start + rel_start;
        let abs_end = inner_start + rel_end;
        // The cast-and-construct is fallible only at extreme source
        // sizes (>4 GiB); we skip malformed entries rather than
        // panic so a pathological input degrades gracefully.
        let span = SourceSpan::new(u32::try_from(abs_start).ok()?, u32::try_from(abs_end).ok()?)?;
        spans.push(span);
    }
    Some((name, spans))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_source_returns_empty_vec() {
        assert!(voice_spans("").is_empty());
    }

    #[test]
    fn whitespace_only_source_returns_empty_vec() {
        assert!(voice_spans("\n   \n  \t\n").is_empty());
    }

    #[test]
    fn single_voice_returns_one_entry_with_full_decl_span() {
        let src = "voice kick on drums = \"bd ~ bd ~\"\n";
        let entries = voice_spans(src);
        assert_eq!(entries.len(), 1);
        let (name, span) = &entries[0];
        assert_eq!(name, "kick");
        let slice = &src[span.byte_start as usize..span.byte_end as usize];
        assert!(slice.starts_with("voice kick"));
        assert!(slice.contains("\"bd ~ bd ~\""));
    }

    #[test]
    fn multiple_voices_are_returned_in_source_order() {
        let src = "voice kick on drums = \"bd ~\"\n\
                   voice snare on drums = \"~ sn\"\n\
                   voice hat on drums = \"hh hh hh hh\"\n";
        let entries = voice_spans(src);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].0, "kick");
        assert_eq!(entries[1].0, "snare");
        assert_eq!(entries[2].0, "hat");
        // Each successive span starts after the previous one ends.
        assert!(entries[0].1.byte_end <= entries[1].1.byte_start);
        assert!(entries[1].1.byte_end <= entries[2].1.byte_start);
    }

    #[test]
    fn directives_and_let_bindings_do_not_introduce_phantom_voices() {
        let src = "@bpm 120\n\
                   @meter 4/4\n\
                   let kick_pat = \"bd ~ bd ~\"\n\
                   voice kick on drums = kick_pat\n";
        let entries = voice_spans(src);
        // Exactly one `voice_decl` node despite the `@bpm`, `@meter`,
        // and `let`-binding being lexically similar to declarations.
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "kick");
    }

    #[test]
    fn voice_event_spans_returns_per_token_byte_ranges_for_linear_mini_voices() {
        // `"bd ~ bd ~"` has two events (the two `bd` words). The
        // returned spans should slice to "bd" each.
        let src = "voice kick on drums = \"bd ~ bd ~\"\n";
        let map = voice_event_spans(src);
        let spans = map.get("kick").expect("kick voice present");
        assert_eq!(
            spans.len(),
            2,
            "two events from two bd tokens; got {spans:?}"
        );
        for span in spans {
            let s = &src[span.byte_start as usize..span.byte_end as usize];
            assert_eq!(
                s, "bd",
                "each event span should slice exactly the bd token; got {s:?}"
            );
        }
        // Spans should be source-order monotone.
        assert!(spans[0].byte_end <= spans[1].byte_start);
    }

    #[test]
    fn voice_event_spans_handles_pitched_tokens_with_octave_suffix() {
        let src = "voice lead on synth = \"c4 e4 g4 c5\"\n";
        let map = voice_event_spans(src);
        let spans = map.get("lead").expect("lead voice present");
        assert_eq!(spans.len(), 4);
        let tokens: Vec<&str> = spans
            .iter()
            .map(|s| &src[s.byte_start as usize..s.byte_end as usize])
            .collect();
        assert_eq!(tokens, vec!["c4", "e4", "g4", "c5"]);
    }

    #[test]
    fn voice_event_spans_omits_voices_with_non_linear_mini() {
        // Brackets, multipliers, slowdowns disable the linear path;
        // those voices fall through to the coarse highlight.
        let src = "voice a on drums = \"[bd sn] cp\"\n\
                   voice b on drums = \"bd*4\"\n\
                   voice c on drums = \"bd/2\"\n";
        let map = voice_event_spans(src);
        assert!(
            map.is_empty(),
            "non-linear mini should not populate per-event spans; got {map:?}"
        );
    }

    #[test]
    fn voice_event_spans_omits_voices_with_expression_bodies() {
        // An expression body is not a mini_string — the linear path
        // doesn't apply.
        let src = "let kick_pat = \"bd ~ bd ~\"\n\
                   voice kick on drums = kick_pat\n";
        let map = voice_event_spans(src);
        assert!(
            map.is_empty(),
            "expression body should not populate per-event spans; got {map:?}"
        );
    }

    #[test]
    fn partial_input_during_editing_still_returns_completed_voices() {
        // Mid-edit: trailing voice has an unbalanced quote. The walker
        // should still return the completed voice above it; the TUI
        // highlight should degrade gracefully, not vanish entirely.
        let src = "voice kick on drums = \"bd ~\"\n\
                   voice snare on drums = \"";
        let entries = voice_spans(src);
        assert!(
            entries.iter().any(|(name, _)| name == "kick"),
            "kick voice should survive partial-syntax recovery; got {entries:?}",
        );
    }
}
