//! Per-view voice-span extraction for the TUI's playback-highlight
//! overlay.
//!
//! When the active language view is non-Neume, the displayed source
//! is foreign text (SC, Csound, ABC, Lilypond, Tidal, TidalMini).
//! The TUI's playback-highlight overlay needs to know which byte
//! range in *that* foreign text corresponds to each voice, so it
//! can paint the "now playing" style when an event in that voice
//! fires.
//!
//! [`extract_voice_spans_for_language`] is the dispatch entry point:
//! given a [`Language`] and the source bytes in that language, it
//! returns `(voice_name, SourceSpan)` pairs that map every voice
//! into its byte range in the displayed source.
//!
//! ## Per-language strategy
//!
//! * **Neume** — delegate to [`super::neume_view::extract_voice_spans`].
//! * **SuperCollider / Csound / ABC** — parse through the grammar,
//!   walk for the language's marker-carrier vertex kind, slice the
//!   recorded byte range, parse the `@neume voice NAME on BUS = ...`
//!   marker text inside to recover the voice name. Per-event spans
//!   tokenise the quoted `"MINI"` body inside each marker line and
//!   shift the relative offsets to absolute byte positions.
//! * **TidalMini** — the view is a documented one-voice lossy
//!   projection. The whole source is the single anonymous voice's
//!   span; per-event spans tokenise the source directly.
//! * **Tidal Cycles** — Strudel-parity. Walk the Haskell host AST
//!   for every `p "name"` / `d1..d16` binding; locate the
//!   `s "MINI"` (or `n`/`note`/`sound`/`midinote`) call inside the
//!   binding range; per-event spans tokenise that mini-string and
//!   shift the offsets to absolute byte positions.
//! * **Lilypond** — walk the lilypond AST for every
//!   `\new Voice = "name__bus" { music }` block. Per-event spans
//!   cover each non-rest `symbol` (pitch letter) plus its octave
//!   punctuation and duration integer, in source order.

use std::collections::BTreeMap;

use neume_core::SourceSpan;
use panproto_schema::Schema;

use crate::registry::{Language, Registry};

use super::neume_view;

/// Fine-grained per-event source spans, keyed by voice name. The
/// inner `Vec<SourceSpan>` is parallel to the voice's pattern events
/// in source/tick order: the i-th span is the byte range of the i-th
/// event-producing token in the displayed source.
///
/// Same shape as [`neume_dsl::voice_spans::VoiceEventSpans`], minted
/// here so the dispatch entry point
/// [`extract_voice_event_spans_for_language`] can return it without a
/// dependency cycle.
pub type VoiceEventSpans = BTreeMap<String, Vec<SourceSpan>>;

/// Extract `(voice_name, source_span)` pairs from `src`, interpreted
/// in `language`. Returns an empty vector when the language is not
/// yet covered (Lilypond / Tidal) or when the source fails to parse.
#[must_use]
pub fn extract_voice_spans_for_language(
    language: Language,
    src: &str,
) -> Vec<(String, SourceSpan)> {
    if src.trim().is_empty() {
        return Vec::new();
    }
    match language {
        Language::Neume => neume_view::extract_voice_spans(src),
        Language::SuperCollider => marker_comment_spans(language, src, &["line_comment"], "//"),
        Language::Csound => marker_comment_spans(language, src, &["comment"], ";"),
        Language::Abc => marker_comment_spans(language, src, &["noCommentText"], ""),
        Language::TidalMini => single_anonymous_voice_span(src),
        Language::Tidal => tidal_voice_spans(src),
        Language::Lilypond => lilypond_voice_spans(src),
        Language::MusicXml | Language::Smf | Language::Scl => Vec::new(),
    }
}

/// Per-language fine-grained span dispatch. Same shape as
/// [`extract_voice_spans_for_language`] but returns per-token spans
/// for views with a mini-notation surface (currently Tidal Cycles).
/// Other languages return an empty map; callers should fall back to
/// the voice-level coarse highlight.
#[must_use]
pub fn extract_voice_event_spans_for_language(language: Language, src: &str) -> VoiceEventSpans {
    if src.trim().is_empty() {
        return VoiceEventSpans::new();
    }
    match language {
        Language::Neume => {
            // Neume per-event spans live in neume-dsl; the dispatch
            // here mirrors that for completeness.
            neume_dsl::voice_spans::voice_event_spans(src)
                .into_iter()
                .collect()
        }
        Language::Tidal => tidal_voice_event_spans(src),
        Language::TidalMini => tidal_mini_voice_event_spans(src),
        Language::SuperCollider => {
            marker_comment_event_spans(language, src, &["line_comment"], "//")
        }
        Language::Csound => marker_comment_event_spans(language, src, &["comment"], ";"),
        Language::Abc => marker_comment_event_spans(language, src, &["noCommentText"], ""),
        Language::Lilypond => lilypond_voice_event_spans(src),
        Language::MusicXml | Language::Smf | Language::Scl => VoiceEventSpans::new(),
    }
}

/// Generic walker for languages that carry the canonical
/// `@neume voice NAME on BUS = BODY` marker inside a single-line
/// comment node (SC, Csound) or a header-line body node (ABC).
///
/// `vertex_kinds` lists the tree-sitter node kinds whose byte range
/// holds the marker text. `prefix` is the comment-syntax prefix
/// stripped from the byte slice before the marker-detection: `"//"`
/// for SC, `";"` for Csound, `""` (empty) for ABC's `noCommentText`
/// which already contains only the body of the `N:` line.
fn marker_comment_spans(
    language: Language,
    src: &str,
    vertex_kinds: &[&str],
    prefix: &str,
) -> Vec<(String, SourceSpan)> {
    if src.trim().is_empty() {
        return Vec::new();
    }
    let reg = Registry::global();
    let schema = match reg.parse(language, src.as_bytes(), "spans") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let src_bytes = src.as_bytes();
    let mut hits: Vec<(usize, String, SourceSpan)> = Vec::new();
    for (id, v) in schema.vertices.iter() {
        let k: &str = v.kind.as_ref();
        if !vertex_kinds.iter().any(|c| *c == k) {
            continue;
        }
        let Some(start) = byte_of(&schema, id, "start-byte") else {
            continue;
        };
        let Some(end) = byte_of(&schema, id, "end-byte") else {
            continue;
        };
        let su = start as usize;
        let eu = end as usize;
        if eu <= su || eu > src_bytes.len() {
            continue;
        }
        let raw = match std::str::from_utf8(&src_bytes[su..eu]) {
            Ok(s) => s,
            Err(_) => continue,
        };
        // Some grammars (notably Haskell, ABC) bundle adjacent
        // marker lines into one vertex. Split on `\n` so each
        // `@neume voice ...` line is matched individually; the span
        // for that line is the slice of bytes the line actually
        // occupies inside the vertex.
        let mut line_byte = su;
        for line in raw.split('\n') {
            let body = strip_prefix_and_trim(line, prefix);
            if let Some(name) = parse_voice_name(body) {
                let line_start = u32::try_from(line_byte).ok();
                let line_end = u32::try_from(line_byte + line.len()).ok();
                if let (Some(s), Some(e)) = (line_start, line_end) {
                    if let Some(span) = SourceSpan::new(s, e) {
                        hits.push((line_byte, name, span));
                    }
                }
            }
            // +1 for the consumed newline.
            line_byte += line.len() + 1;
        }
    }
    hits.sort_by_key(|(b, _, _)| *b);
    hits.into_iter().map(|(_, n, s)| (n, s)).collect()
}

/// Strip leading whitespace and (optionally) the language's
/// comment-syntax prefix from `line`. Returns the remaining
/// whitespace-trimmed body.
fn strip_prefix_and_trim(line: &str, prefix: &str) -> String {
    let trimmed = line.trim_start();
    if !prefix.is_empty() {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return rest.trim().to_owned();
        }
    }
    trimmed.trim().to_owned()
}

/// If `body` begins with `@neume voice NAME on BUS = BODY`, return
/// `NAME`. Otherwise return `None`.
fn parse_voice_name(body: String) -> Option<String> {
    let rest = body.strip_prefix("@neume voice ")?;
    let name_end = rest.find(' ')?;
    let name = rest[..name_end].to_owned();
    if name.is_empty() { None } else { Some(name) }
}

/// Per-event span walker for languages that carry the canonical
/// `@neume voice NAME on BUS = "MINI"` marker inside a comment-line
/// vertex. For every recognised marker line, locate the inner mini
/// body (the bytes between the first `"` and the matching `"`),
/// tokenise it with [`neume_dsl::mini::linear_event_token_offsets`],
/// and shift the relative offsets to absolute byte positions in the
/// displayed source. Voices whose body is not a quoted mini literal
/// (let-references, lens chains) populate no per-event spans; the
/// overlay falls back to the voice-level coarse highlight.
fn marker_comment_event_spans(
    language: Language,
    src: &str,
    vertex_kinds: &[&str],
    prefix: &str,
) -> VoiceEventSpans {
    if src.trim().is_empty() {
        return VoiceEventSpans::new();
    }
    let reg = Registry::global();
    let schema = match reg.parse(language, src.as_bytes(), "spans") {
        Ok(s) => s,
        Err(_) => return VoiceEventSpans::new(),
    };
    let src_bytes = src.as_bytes();
    let mut out = VoiceEventSpans::new();
    for (id, v) in schema.vertices.iter() {
        let k: &str = v.kind.as_ref();
        if !vertex_kinds.iter().any(|c| *c == k) {
            continue;
        }
        let Some(start) = byte_of(&schema, id, "start-byte") else {
            continue;
        };
        let Some(end) = byte_of(&schema, id, "end-byte") else {
            continue;
        };
        let su = start as usize;
        let eu = end as usize;
        if eu <= su || eu > src_bytes.len() {
            continue;
        }
        let raw = match std::str::from_utf8(&src_bytes[su..eu]) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let mut line_byte = su;
        for line in raw.split('\n') {
            let body = strip_prefix_and_trim(line, prefix);
            if let Some(name) = parse_voice_name(body.clone()) {
                if let Some(spans) = mini_event_spans_in_line(line, line_byte) {
                    if !spans.is_empty() {
                        out.entry(name).or_default().extend(spans);
                    }
                }
            }
            line_byte += line.len() + 1;
        }
    }
    out
}

/// Inside a single marker line (`// @neume voice kick on drums =
/// "bd ~ bd ~"`), locate the inner mini-notation between the first
/// `"` and the next `"`, tokenise it, and return absolute byte spans
/// for each event-producing token. Returns `None` when no quoted
/// body is present (e.g. an expression body like
/// `... = (kick_4ofloor |> repeat(80))`).
fn mini_event_spans_in_line(line: &str, line_byte: usize) -> Option<Vec<SourceSpan>> {
    let open_rel = line.find('"')?;
    let inner_rel = open_rel + 1;
    let after = &line[inner_rel..];
    let close_after_rel = after.find('"')?;
    let inner_end_rel = inner_rel + close_after_rel;
    if inner_end_rel <= inner_rel {
        return None;
    }
    let inner = &line[inner_rel..inner_end_rel];
    let token_offsets = neume_dsl::mini::linear_event_token_offsets(inner)?;
    let inner_abs_start = line_byte + inner_rel;
    let mut spans: Vec<SourceSpan> = Vec::with_capacity(token_offsets.len());
    for (rs, re) in token_offsets {
        let abs_start = inner_abs_start + rs;
        let abs_end = inner_abs_start + re;
        let Ok(s) = u32::try_from(abs_start) else {
            continue;
        };
        let Ok(e) = u32::try_from(abs_end) else {
            continue;
        };
        if let Some(span) = SourceSpan::new(s, e) {
            spans.push(span);
        }
    }
    Some(spans)
}

/// `Language::TidalMini` per-event spans: the entire source is the
/// single `"unnamed"` voice's mini-notation body. Tokenise the
/// source directly and map each event-producing token's byte range.
fn tidal_mini_voice_event_spans(src: &str) -> VoiceEventSpans {
    let Some(offsets) = neume_dsl::mini::linear_event_token_offsets(src) else {
        return VoiceEventSpans::new();
    };
    if offsets.is_empty() {
        return VoiceEventSpans::new();
    }
    let mut spans: Vec<SourceSpan> = Vec::with_capacity(offsets.len());
    for (s, e) in offsets {
        let Ok(start) = u32::try_from(s) else {
            continue;
        };
        let Ok(end) = u32::try_from(e) else {
            continue;
        };
        if let Some(span) = SourceSpan::new(start, end) {
            spans.push(span);
        }
    }
    let mut out = VoiceEventSpans::new();
    if !spans.is_empty() {
        out.insert("unnamed".to_owned(), spans);
    }
    out
}

/// For `Language::TidalMini`: the entire source is one anonymous
/// voice, matching the view's parse which returns
/// `VoiceView { name: "unnamed", ... }`.
fn single_anonymous_voice_span(src: &str) -> Vec<(String, SourceSpan)> {
    if src.is_empty() {
        return Vec::new();
    }
    let end = match u32::try_from(src.len()) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };
    match SourceSpan::new(0, end) {
        Some(span) => vec![("unnamed".to_owned(), span)],
        None => Vec::new(),
    }
}

fn byte_of(schema: &Schema, vid: &panproto_gat::Name, sort: &str) -> Option<i64> {
    schema.constraints.get(vid)?.iter().find_map(|c| {
        let s: &str = c.sort.as_ref();
        if s == sort {
            c.value.parse::<i64>().ok()
        } else {
            None
        }
    })
}

// ---------------------------------------------------------------
// Tidal Cycles — per-binding voice + per-token spans.
//
// Strudel pioneered the "currently playing" token highlight for
// Tidal mini-notation: while the transport advances, the editor
// paints the source-text token corresponding to the firing event.
// We reproduce the same UX for the TUI's Tidal view: each
// `p "name" $ s "MINI" # ctrl "..."` binding maps to one voice;
// the binding's full byte range is the coarse highlight, and the
// mini-string inner tokens are the fine-grained per-event spans.
//
// Walks the parsed Haskell Schema for occurrences of the channel
// markers (`p` user-named binding and the `d1`..`d16` stock
// channels). For each binding:
//
//   * Resolve the user-visible name: for `p "foo"` it is the first
//     string in the binding's range; for `dN` it is the literal
//     `dN` identifier.
//   * Find the smallest containing top-level expression / statement
//     and use its byte range as the voice's coarse span.
//   * Within the same range, find the first `s "MINI"` (or `n`,
//     `note`, `sound`, `midinote`) call's string argument; the
//     inner byte range of that string is where the mini-notation
//     lives. Per-event spans are
//     [`neume_dsl::mini::linear_event_token_offsets`] shifted by
//     the inner-start byte.
// ---------------------------------------------------------------

const TIDAL_PATTERN_SOURCE_FNS: &[&str] = &["s", "n", "note", "sound", "midinote"];

fn tidal_voice_spans(src: &str) -> Vec<(String, SourceSpan)> {
    let bindings = match tidal_bindings(src) {
        Some(b) => b,
        None => return Vec::new(),
    };
    let mut out: Vec<(String, SourceSpan)> = Vec::new();
    for b in &bindings {
        if let Some(span) = SourceSpan::new(b.range_start, b.range_end) {
            out.push((b.name.clone(), span));
        }
    }
    out
}

fn tidal_voice_event_spans(src: &str) -> VoiceEventSpans {
    let bindings = match tidal_bindings(src) {
        Some(b) => b,
        None => return VoiceEventSpans::new(),
    };
    let mut out = VoiceEventSpans::new();
    for b in &bindings {
        let Some((mini_inner_start, mini_text)) = &b.mini else {
            continue;
        };
        let Some(rel) = neume_dsl::mini::linear_event_token_offsets(mini_text) else {
            continue;
        };
        if rel.is_empty() {
            continue;
        }
        let mut spans: Vec<SourceSpan> = Vec::with_capacity(rel.len());
        for (rs, re) in rel {
            let abs_start = *mini_inner_start as usize + rs;
            let abs_end = *mini_inner_start as usize + re;
            let Ok(s) = u32::try_from(abs_start) else {
                continue;
            };
            let Ok(e) = u32::try_from(abs_end) else {
                continue;
            };
            if let Some(span) = SourceSpan::new(s, e) {
                spans.push(span);
            }
        }
        if !spans.is_empty() {
            out.insert(b.name.clone(), spans);
        }
    }
    out
}

struct TidalBinding {
    name: String,
    range_start: u32,
    range_end: u32,
    /// `(inner_start_byte, inner_text)` for the binding's
    /// `s "MINI"` (or `n`/`note`/`sound`/`midinote`) argument.
    /// `inner_start_byte` is the byte after the opening `"`; the
    /// length of `inner_text` is the byte range of the mini source.
    /// `None` when the binding has no recognised pattern-source
    /// call (e.g. a control-only line) or when the body isn't a
    /// simple `<fn> "<mini>"` shape.
    mini: Option<(u32, String)>,
}

fn tidal_bindings(src: &str) -> Option<Vec<TidalBinding>> {
    let reg = Registry::global();
    let schema = match reg.parse(Language::Tidal, src.as_bytes(), "spans.hs") {
        Ok(s) => s,
        Err(_) => return None,
    };
    let src_bytes = src.as_bytes();
    let anchors = tidal_binding_anchors(&schema);
    if anchors.is_empty() {
        return Some(Vec::new());
    }
    // Build per-binding ranges: each binding spans from its anchor
    // byte to the start of the next anchor (or EOF).
    let mut sorted = anchors;
    sorted.sort_by_key(|a| a.byte);
    let mut out: Vec<TidalBinding> = Vec::with_capacity(sorted.len());
    for (i, a) in sorted.iter().enumerate() {
        let next_start: i64 = sorted
            .get(i + 1)
            .map(|n| n.byte)
            .unwrap_or_else(|| src_bytes.len() as i64);
        let range = (a.byte, next_start);
        let name = match &a.kind {
            BindingKind::Dn(s) => s.clone(),
            BindingKind::PNamed => match first_string_in_range(&schema, src_bytes, range) {
                Some((_, _, body)) => body,
                None => continue,
            },
        };
        let mini = locate_pattern_string(&schema, src_bytes, range);
        let range_start = u32::try_from(range.0).ok()?;
        let mut range_end_byte = range.1;
        // Trim trailing whitespace / newline from the coarse range
        // so the highlighted line matches the user's source layout.
        while range_end_byte > range.0 {
            let prev = (range_end_byte - 1) as usize;
            if matches!(src_bytes.get(prev), Some(b'\n' | b' ' | b'\t' | b'\r')) {
                range_end_byte -= 1;
            } else {
                break;
            }
        }
        let range_end = u32::try_from(range_end_byte).ok()?;
        if range_end <= range_start {
            continue;
        }
        out.push(TidalBinding {
            name,
            range_start,
            range_end,
            mini,
        });
    }
    Some(out)
}

#[derive(Debug)]
struct BindingAnchor {
    kind: BindingKind,
    byte: i64,
}

#[derive(Debug)]
enum BindingKind {
    Dn(String),
    PNamed,
}

fn tidal_binding_anchors(schema: &Schema) -> Vec<BindingAnchor> {
    let mut out: Vec<BindingAnchor> = Vec::new();
    for (vid, constraints) in &schema.constraints {
        let lit = constraints.iter().find_map(|c| {
            let s: &str = c.sort.as_ref();
            if s == "literal-value" {
                Some(c.value.clone())
            } else {
                None
            }
        });
        let Some(lit) = lit else { continue };
        let kind = if lit == "p" {
            BindingKind::PNamed
        } else if is_dn_channel(&lit) {
            BindingKind::Dn(lit)
        } else {
            continue;
        };
        let Some(start) = byte_of(schema, vid, "start-byte") else {
            continue;
        };
        out.push(BindingAnchor { kind, byte: start });
    }
    out
}

fn is_dn_channel(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix('d') {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
    } else {
        false
    }
}

/// Return the byte ranges and inner text of the first `string`
/// vertex whose byte range falls inside `range`.
fn first_string_in_range(
    schema: &Schema,
    src: &[u8],
    range: (i64, i64),
) -> Option<(i64, i64, String)> {
    let mut best: Option<(i64, i64, String)> = None;
    for (vid, v) in schema.vertices.iter() {
        let k: &str = v.kind.as_ref();
        if k != "string" {
            continue;
        }
        let Some(s) = byte_of(schema, vid, "start-byte") else {
            continue;
        };
        let Some(e) = byte_of(schema, vid, "end-byte") else {
            continue;
        };
        if s < range.0 || e > range.1 {
            continue;
        }
        let su = s as usize;
        let eu = e as usize;
        if eu <= su || eu > src.len() {
            continue;
        }
        let inner_start = if src.get(su) == Some(&b'"') {
            su + 1
        } else {
            su
        };
        let inner_end = if eu > 0 && src.get(eu - 1) == Some(&b'"') {
            eu - 1
        } else {
            eu
        };
        if inner_end <= inner_start {
            continue;
        }
        let body = String::from_utf8_lossy(&src[inner_start..inner_end]).into_owned();
        match best {
            None => best = Some((s, e, body)),
            Some((bs, _, _)) if s < bs => best = Some((s, e, body)),
            _ => {}
        }
    }
    best
}

/// Locate the pattern-source string (`s "MINI"`, `n "MINI"`, ...)
/// inside `range`. Returns `(inner_start_byte, inner_text)`.
fn locate_pattern_string(schema: &Schema, src: &[u8], range: (i64, i64)) -> Option<(u32, String)> {
    let mut best: Option<(i64, u32, String)> = None;
    for fname in TIDAL_PATTERN_SOURCE_FNS {
        for fbyte in name_occurrences(schema, fname, range) {
            if let Some((s, _e, body)) = first_string_in_range(schema, src, (fbyte, range.1)) {
                let inner_start = if src.get(s as usize) == Some(&b'"') {
                    s as u32 + 1
                } else {
                    s as u32
                };
                match best {
                    None => best = Some((s, inner_start, body)),
                    Some((bs, _, _)) if s < bs => best = Some((s, inner_start, body)),
                    _ => {}
                }
            }
        }
    }
    best.map(|(_, start, body)| (start, body))
}

fn name_occurrences(schema: &Schema, name: &str, range: (i64, i64)) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    for (vid, constraints) in &schema.constraints {
        let matches = constraints.iter().any(|c| {
            let s: &str = c.sort.as_ref();
            s == "literal-value" && c.value == name
        });
        if !matches {
            continue;
        }
        let Some(start) = byte_of(schema, vid, "start-byte") else {
            continue;
        };
        if start < range.0 || start >= range.1 {
            continue;
        }
        out.push(start);
    }
    out
}

// ---------------------------------------------------------------
// Lilypond — `\new Voice = "name__bus" { music }` blocks.
//
// Lilypond's view does not carry voice markers in comments — it
// transcribes neume mini-notation into real notation. The block
// shape is canonical though: `\new Voice = "name__bus" { tokens }`
// where `tokens` is a stream of `symbol` vertices (pitch letters,
// rests) optionally followed by `punctuation` (octave shifts) and
// `unsigned_integer` (duration). Each non-rest pitch symbol is one
// firing event in source order — the lilypond AST is structured
// enough to give us per-note spans without re-tokenising text.
// ---------------------------------------------------------------

fn lilypond_voice_spans(src: &str) -> Vec<(String, SourceSpan)> {
    let blocks = match lilypond_voice_blocks(src) {
        Some(b) => b,
        None => return Vec::new(),
    };
    let mut out: Vec<(String, SourceSpan)> = Vec::new();
    for b in blocks {
        if let Some(span) = SourceSpan::new(b.range_start, b.range_end) {
            out.push((b.name.clone(), span));
        }
    }
    out
}

fn lilypond_voice_event_spans(src: &str) -> VoiceEventSpans {
    let blocks = match lilypond_voice_blocks(src) {
        Some(b) => b,
        None => return VoiceEventSpans::new(),
    };
    let mut out = VoiceEventSpans::new();
    for b in blocks {
        if !b.event_spans.is_empty() {
            out.insert(b.name, b.event_spans);
        }
    }
    out
}

struct LilypondVoiceBlock {
    name: String,
    range_start: u32,
    range_end: u32,
    event_spans: Vec<SourceSpan>,
}

fn lilypond_voice_blocks(src: &str) -> Option<Vec<LilypondVoiceBlock>> {
    let reg = Registry::global();
    let schema = match reg.parse(Language::Lilypond, src.as_bytes(), "spans.ly") {
        Ok(s) => s,
        Err(_) => return None,
    };
    // Find the lilypond_program root.
    let root_id = schema.vertices.iter().find_map(|(id, v)| {
        let k: &str = v.kind.as_ref();
        if k == "lilypond_program" {
            Some(id.clone())
        } else {
            None
        }
    })?;
    // Walk the root's children in source order; pair each
    // `named_context` (the `\new Voice = "name__bus"` head) with the
    // next sibling `expression_block` (its `{ music }`).
    let mut children: Vec<&panproto_schema::Vertex> = schema
        .outgoing
        .get(&root_id)
        .into_iter()
        .flat_map(|edges| edges.iter())
        .filter_map(|e| schema.vertices.get(&e.tgt))
        .collect();
    children.sort_by_key(|v| byte_of(&schema, &v.id, "start-byte").unwrap_or(0));
    let mut out: Vec<LilypondVoiceBlock> = Vec::new();
    let mut idx = 0;
    while idx < children.len() {
        let head = children[idx];
        let head_kind: &str = head.kind.as_ref();
        if head_kind != "named_context" {
            idx += 1;
            continue;
        }
        let label = lilypond_string_fragment(&schema, head.id.as_ref()).unwrap_or_default();
        let (name, _bus) = lilypond_split_label(&label);
        let block_opt = children.iter().skip(idx + 1).find_map(|c| {
            let k: &str = c.kind.as_ref();
            if k == "expression_block" {
                Some(*c)
            } else {
                None
            }
        });
        let Some(block) = block_opt else {
            idx += 1;
            continue;
        };
        // Coarse range: from the named_context's start to the
        // expression_block's end.
        let r0 = byte_of(&schema, &head.id, "start-byte").unwrap_or(0);
        let r1 = byte_of(&schema, &block.id, "end-byte").unwrap_or(0);
        let Ok(range_start) = u32::try_from(r0) else {
            idx += 1;
            continue;
        };
        let Ok(range_end) = u32::try_from(r1) else {
            idx += 1;
            continue;
        };
        if range_end <= range_start {
            idx += 1;
            continue;
        }
        let event_spans = lilypond_note_spans(&schema, block.id.as_ref(), src.as_bytes());
        out.push(LilypondVoiceBlock {
            name,
            range_start,
            range_end,
            event_spans,
        });
        idx += 1;
    }
    Some(out)
}

fn lilypond_string_fragment(schema: &Schema, parent: &str) -> Option<String> {
    let pid = panproto_gat::Name::from(parent);
    for e in schema.outgoing.get(&pid)? {
        let tgt = schema.vertices.get(&e.tgt)?;
        let tk: &str = tgt.kind.as_ref();
        if tk != "string" {
            continue;
        }
        for ie in schema.outgoing.get(&e.tgt).into_iter().flatten() {
            let frag = schema.vertices.get(&ie.tgt)?;
            let fk: &str = frag.kind.as_ref();
            if fk == "string_fragment" {
                return schema
                    .constraints
                    .get(frag.id.as_ref())?
                    .iter()
                    .find_map(|c| {
                        let s: &str = c.sort.as_ref();
                        if s == "literal-value" {
                            Some(c.value.clone())
                        } else {
                            None
                        }
                    });
            }
        }
    }
    None
}

fn lilypond_split_label(label: &str) -> (String, String) {
    // Mirror `lilypond_view::split_label`: bus is the suffix after
    // the last `__`; name is everything before it. Tolerates labels
    // without a `__`.
    if let Some(idx) = label.rfind("__") {
        (label[..idx].to_owned(), label[idx + 2..].to_owned())
    } else {
        (label.to_owned(), String::new())
    }
}

fn lilypond_note_spans(schema: &Schema, block_id: &str, src: &[u8]) -> Vec<SourceSpan> {
    let pid = panproto_gat::Name::from(block_id);
    let mut children: Vec<&panproto_schema::Vertex> = schema
        .outgoing
        .get(&pid)
        .into_iter()
        .flat_map(|edges| edges.iter())
        .filter_map(|e| schema.vertices.get(&e.tgt))
        .collect();
    children.sort_by_key(|v| byte_of(schema, &v.id, "start-byte").unwrap_or(0));

    let mut spans: Vec<SourceSpan> = Vec::new();
    let mut i = 0;
    while i < children.len() {
        let v = children[i];
        let k: &str = v.kind.as_ref();
        if k != "symbol" {
            i += 1;
            continue;
        }
        let lit = match schema.constraints.get(v.id.as_ref()).and_then(|cs| {
            cs.iter().find_map(|c| {
                let s: &str = c.sort.as_ref();
                if s == "literal-value" {
                    Some(c.value.clone())
                } else {
                    None
                }
            })
        }) {
            Some(s) => s,
            None => {
                i += 1;
                continue;
            }
        };
        // Walk forward consuming this note's octave punctuation and
        // optional duration integer; remember the end byte of the
        // last consumed sub-token so the span covers the full
        // visual note (e.g. `c, 4`, not just `c`).
        let start = byte_of(schema, &v.id, "start-byte").unwrap_or(0);
        let mut end = byte_of(schema, &v.id, "end-byte").unwrap_or(start);
        let mut j = i + 1;
        while j < children.len() {
            let nxt = children[j];
            let nk: &str = nxt.kind.as_ref();
            if nk == "punctuation" {
                let nlit = schema
                    .constraints
                    .get(nxt.id.as_ref())
                    .and_then(|cs| {
                        cs.iter().find_map(|c| {
                            let s: &str = c.sort.as_ref();
                            if s == "literal-value" {
                                Some(c.value.clone())
                            } else {
                                None
                            }
                        })
                    })
                    .unwrap_or_default();
                if nlit == "'" || nlit == "," {
                    end = byte_of(schema, &nxt.id, "end-byte").unwrap_or(end);
                    j += 1;
                    continue;
                }
                break;
            }
            if nk == "unsigned_integer" {
                end = byte_of(schema, &nxt.id, "end-byte").unwrap_or(end);
                j += 1;
                break;
            }
            break;
        }
        let is_rest = lit == "r" || lit == "R";
        if !is_rest {
            // Validate the byte span is in-range and emit.
            let Ok(s) = u32::try_from(start) else {
                i = j.max(i + 1);
                continue;
            };
            let Ok(e) = u32::try_from(end) else {
                i = j.max(i + 1);
                continue;
            };
            if let Some(span) = SourceSpan::new(s, e) {
                // Sanity: span must slice into the source.
                if (e as usize) <= src.len() && s < e {
                    spans.push(span);
                }
            }
        }
        i = j.max(i + 1);
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neume_dispatch_returns_native_voice_spans() {
        let src = "voice kick on drums = \"bd ~ bd ~\"\n\
                   voice snare on drums = \"~ sn ~ sn\"\n";
        let spans = extract_voice_spans_for_language(Language::Neume, src);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].0, "kick");
        assert_eq!(spans[1].0, "snare");
    }

    #[test]
    fn supercollider_marker_comments_yield_voice_spans() {
        let src = "// @neume voice kick on drums = \"bd ~ bd ~\"\n\
                   // @neume voice snare on drums = \"~ sn ~ sn\"\n";
        let spans = extract_voice_spans_for_language(Language::SuperCollider, src);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].0, "kick");
        assert_eq!(spans[1].0, "snare");
        let kick_slice = &src[spans[0].1.byte_start as usize..spans[0].1.byte_end as usize];
        assert!(kick_slice.contains("@neume voice kick"));
    }

    #[test]
    fn csound_marker_comments_yield_voice_spans() {
        let src = "; @neume voice kick on drums = \"bd ~ bd ~\"\n\
                   ; @neume voice snare on drums = \"~ sn ~ sn\"\n";
        let spans = extract_voice_spans_for_language(Language::Csound, src);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].0, "kick");
        assert_eq!(spans[1].0, "snare");
    }

    #[test]
    fn tidal_mini_returns_one_anonymous_voice_for_non_empty_source() {
        let spans = extract_voice_spans_for_language(Language::TidalMini, "bd ~ bd ~");
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].0, "unnamed");
    }

    #[test]
    fn empty_source_returns_no_spans_for_any_language() {
        for lang in Language::all() {
            assert!(
                extract_voice_spans_for_language(lang, "").is_empty(),
                "{lang:?} returned spans for an empty source",
            );
        }
    }

    #[test]
    fn lilypond_voice_spans_track_each_new_voice_block() {
        let src = "\\version \"2.24.0\"\n\
                   \\new Voice = \"kick__drums\" { c, 4 r 4 c, 4 r 4 }\n\
                   \\new Voice = \"snare__drums\" { r 4 d, 4 r 4 d, 4 }\n";
        let spans = extract_voice_spans_for_language(Language::Lilypond, src);
        let names: Vec<&str> = spans.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["kick", "snare"]);
    }

    #[test]
    fn lilypond_per_event_spans_skip_rests_and_cover_each_pitch_token() {
        let src = "\\version \"2.24.0\"\n\
                   \\new Voice = \"kick__drums\" { c, 4 r 4 c, 4 r 4 }\n";
        let map = extract_voice_event_spans_for_language(Language::Lilypond, src);
        let kick = map.get("kick").expect("kick spans");
        assert_eq!(kick.len(), 2, "two `c, 4` notes; rests skipped");
        for span in kick {
            let slice = &src[span.byte_start as usize..span.byte_end as usize];
            assert!(
                slice.starts_with("c"),
                "each per-event span should slice a pitch note; got {slice:?}",
            );
        }
    }

    #[test]
    fn tidal_voice_spans_track_each_p_binding() {
        let src = "p \"kick\" $ s \"bd ~ bd ~\" # bus \"drums\"\n\
                   p \"snare\" $ s \"~ sn ~ sn\" # bus \"drums\"\n";
        let spans = extract_voice_spans_for_language(Language::Tidal, src);
        assert_eq!(spans.len(), 2, "spans={spans:?}");
        assert_eq!(spans[0].0, "kick");
        assert_eq!(spans[1].0, "snare");
        let kick_slice = &src[spans[0].1.byte_start as usize..spans[0].1.byte_end as usize];
        assert!(kick_slice.starts_with("p \"kick\""));
        assert!(kick_slice.contains("bd ~ bd ~"));
    }

    #[test]
    fn tidal_voice_spans_track_dn_bindings() {
        let src = "d1 $ s \"bd sn cp hh\"\n\
                   d2 $ s \"~ ~ bd ~\"\n";
        let spans = extract_voice_spans_for_language(Language::Tidal, src);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].0, "d1");
        assert_eq!(spans[1].0, "d2");
    }

    #[test]
    fn tidal_per_event_spans_align_with_mini_tokens() {
        let src = "p \"kick\" $ s \"bd ~ bd ~\" # bus \"drums\"\n";
        let event_spans = extract_voice_event_spans_for_language(Language::Tidal, src);
        let kick = event_spans
            .get("kick")
            .unwrap_or_else(|| panic!("kick spans missing: {event_spans:?}"));
        assert_eq!(kick.len(), 2, "two `bd` tokens; got {kick:?}");
        for span in kick {
            let slice = &src[span.byte_start as usize..span.byte_end as usize];
            assert_eq!(slice, "bd");
        }
    }

    #[test]
    fn tidal_per_event_spans_handle_pitched_tokens() {
        let src = "p \"bass\" $ n \"c2 e2 g2 c3\" # bus \"synth\"\n";
        let event_spans = extract_voice_event_spans_for_language(Language::Tidal, src);
        let bass = event_spans.get("bass").expect("bass spans");
        assert_eq!(bass.len(), 4);
        let tokens: Vec<&str> = bass
            .iter()
            .map(|s| &src[s.byte_start as usize..s.byte_end as usize])
            .collect();
        assert_eq!(tokens, vec!["c2", "e2", "g2", "c3"]);
    }

    #[test]
    fn tidal_per_event_spans_omit_non_linear_mini() {
        // Brackets / multipliers / slowdowns are non-linear; the
        // mini walker declines, the per-event map omits this voice.
        let src = "p \"x\" $ s \"[bd sn] cp\"\n\
                   p \"y\" $ s \"bd*4\"\n";
        let event_spans = extract_voice_event_spans_for_language(Language::Tidal, src);
        assert!(
            event_spans.is_empty(),
            "non-linear mini should not populate per-event spans: {event_spans:?}",
        );
    }

    #[test]
    fn tidal_bindings_with_transforms_still_locate_mini_string() {
        // `fast 2`, `every 4 rev`, `jux`, etc. wrap the source-fn
        // call. The mini-string remains the first `s "..."`
        // occurrence inside the binding range, so the per-event
        // walker locates it through any transform stack.
        let src = "p \"kick\" $ fast 2 $ s \"bd ~ bd ~\" # gain \"0.8\"\n\
                   p \"snare\" $ every 4 rev $ s \"~ sn ~ sn\"\n\
                   p \"hat\" $ jux rev $ s \"hh hh hh hh\"\n";
        let spans = extract_voice_spans_for_language(Language::Tidal, src);
        assert_eq!(spans.len(), 3);
        let event_spans = extract_voice_event_spans_for_language(Language::Tidal, src);
        for name in ["kick", "snare", "hat"] {
            let s = event_spans
                .get(name)
                .unwrap_or_else(|| panic!("{name} spans missing: {event_spans:?}"));
            assert!(!s.is_empty(), "{name} should have per-event spans");
        }
    }

    #[test]
    fn tidal_bindings_with_multiline_controls_track_per_event_tokens() {
        // Real Tidal sets often span multiple lines with control
        // merges indented under the base pattern. The mini-string
        // still sits on the first physical line of the binding.
        let src = "p \"kick\" $ s \"bd ~ bd ~\"\n  # gain \"0.8\"\n  # pan \"0.5\"\np \"snare\" $ s \"~ sn ~ sn\"\n";
        let event_spans = extract_voice_event_spans_for_language(Language::Tidal, src);
        let kick = event_spans.get("kick").expect("kick spans");
        assert_eq!(kick.len(), 2);
        for span in kick {
            assert_eq!(&src[span.byte_start as usize..span.byte_end as usize], "bd");
        }
        let snare = event_spans.get("snare").expect("snare spans");
        assert_eq!(snare.len(), 2);
        for span in snare {
            assert_eq!(&src[span.byte_start as usize..span.byte_end as usize], "sn");
        }
    }

    #[test]
    fn supercollider_per_event_spans_align_with_mini_tokens_inside_markers() {
        let src = "// @neume voice kick on drums = \"bd ~ bd ~\"\n\
                   // @neume voice snare on drums = \"~ sn ~ sn\"\n";
        let map = extract_voice_event_spans_for_language(Language::SuperCollider, src);
        let kick = map.get("kick").expect("kick spans");
        assert_eq!(kick.len(), 2);
        for span in kick {
            assert_eq!(&src[span.byte_start as usize..span.byte_end as usize], "bd");
        }
        let snare = map.get("snare").expect("snare spans");
        assert_eq!(snare.len(), 2);
        for span in snare {
            assert_eq!(&src[span.byte_start as usize..span.byte_end as usize], "sn");
        }
    }

    #[test]
    fn csound_per_event_spans_align_with_mini_tokens_inside_markers() {
        let src = "; @neume voice kick on drums = \"bd ~ bd ~\"\n";
        let map = extract_voice_event_spans_for_language(Language::Csound, src);
        let kick = map.get("kick").expect("kick spans");
        assert_eq!(kick.len(), 2);
        for span in kick {
            assert_eq!(&src[span.byte_start as usize..span.byte_end as usize], "bd");
        }
    }

    #[test]
    fn abc_per_event_spans_align_with_mini_tokens_inside_markers() {
        // ABC carries the marker text in `noCommentText` after an
        // `N:` header. We hand it the raw marker line directly via
        // the SchemaBuilder-driven emit (the same shape parsed back
        // from the abc grammar).
        let abc_src = "X:1\nN: @neume voice kick on drums = \"bd ~ bd ~\"\nK:C\n";
        let map = extract_voice_event_spans_for_language(Language::Abc, abc_src);
        let kick = map.get("kick").expect("kick spans");
        assert_eq!(kick.len(), 2);
        for span in kick {
            assert_eq!(
                &abc_src[span.byte_start as usize..span.byte_end as usize],
                "bd"
            );
        }
    }

    #[test]
    fn tidal_mini_per_event_spans_tokenise_whole_source_under_unnamed_voice() {
        let src = "bd ~ bd ~";
        let map = extract_voice_event_spans_for_language(Language::TidalMini, src);
        let spans = map.get("unnamed").expect("unnamed spans");
        assert_eq!(spans.len(), 2);
        for span in spans {
            assert_eq!(&src[span.byte_start as usize..span.byte_end as usize], "bd");
        }
    }

    #[test]
    fn tidal_mini_per_event_spans_handle_pitched_tokens() {
        let src = "c4 e4 g4 c5";
        let map = extract_voice_event_spans_for_language(Language::TidalMini, src);
        let spans = map.get("unnamed").expect("unnamed spans");
        assert_eq!(spans.len(), 4);
        let tokens: Vec<&str> = spans
            .iter()
            .map(|s| &src[s.byte_start as usize..s.byte_end as usize])
            .collect();
        assert_eq!(tokens, vec!["c4", "e4", "g4", "c5"]);
    }

    #[test]
    fn tidal_voice_spans_disambiguate_dn_and_pname_in_same_source() {
        let src = "d1 $ s \"bd bd\"\np \"lead\" $ n \"c4 e4\"\nd3 $ s \"hh hh\"\n";
        let spans = extract_voice_spans_for_language(Language::Tidal, src);
        let names: Vec<&str> = spans.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["d1", "lead", "d3"], "spans={spans:?}");
    }
}
