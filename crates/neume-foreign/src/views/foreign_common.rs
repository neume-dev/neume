//! Common machinery for every non-neume language view.
//!
//! Each foreign view shares the same shape:
//!
//! 1. **Parse**: run the foreign source through its registered
//!    grammar via [`crate::Registry::parse`], producing a real
//!    [`panproto_schema::Schema`]. Walk that Schema for comment-kind
//!    vertices and collect their textual bodies. Strip the language's
//!    comment prefix from each body, then concatenate every body
//!    that begins with the canonical neume marker (`@bpm`,
//!    `voice ... on ... = ...`, `@neume-complement ...`) into a
//!    synthetic `.neu` source, and run that synthetic source through
//!    the real neume grammar via
//!    [`super::neume_view::schema_to_program_view`]. The
//!    [`super::ProgramView`] hub is the result.
//!
//! 2. **Emit**: emit the canonical neume source for the
//!    [`super::ProgramView`] via [`super::neume_view::emit`], then
//!    wrap every line in the foreign language's comment syntax.
//!    Append a decorative native-shaped line per voice so a reader
//!    fluent in the foreign DSL still sees a familiar surface.
//!
//! No view module performs regex parsing on the foreign source. The
//! only line-level scan happens on text we wrote ourselves (canonical
//! neume markers), and that scan is delegated to the real neume
//! grammar.

use panproto_schema::Schema;

use crate::registry::{Language, LanguageError, Registry};

use super::ProgramView;
use super::neume_view;

/// Per-language description of which Schema vertex kinds carry
/// canonical neume markers and which textual prefixes (if any) those
/// vertices' bodies begin with.
pub(super) struct ForeignViewSpec {
    /// The [`Language`] this spec drives.
    pub language: Language,
    /// Tree-sitter node kinds whose byte ranges carry the marker
    /// text. Typically a single-line comment kind (`line_comment` for
    /// SC, `comment` for Csound) or a header-line body
    /// (`noCommentText` for ABC `N:` lines).
    pub comment_vertex_kinds: &'static [&'static str],
    /// Optional textual prefixes (`--`, `//`, `%`, `;`) stripped from
    /// each marker-carrier vertex's body before the canonical-marker
    /// check. Empty when the carrier vertex already contains only
    /// the body (ABC's `noCommentText`).
    pub comment_prefixes: &'static [&'static str],
}

const NEUME_VOICE_MARKER: &str = "@neume voice ";
const NEUME_COMPLEMENT_MARKER: &str = "@neume-complement ";
const NEUME_BPM_MARKER: &str = "@bpm ";

/// Decide whether a recovered parse should surface as a syntax error.
///
/// Panproto's tree-sitter walker performs error recovery: rather than
/// returning an error from `parse`, it inserts an `ERROR`-kinded
/// vertex where the grammar could not match the source. A recovered
/// parse is therefore a successful `parse` whose Schema carries
/// `ERROR` vertices.
///
/// A bare `ERROR` vertex does not by itself mean the document is
/// unusable. Some grammars recover an `ERROR` node around valid
/// neume-foreign output: a Csound file consisting only of
/// `; @neume ...` comment lines does not match the grammar's
/// top-level `csd_file` shape, so tree-sitter wraps the whole file in
/// an `ERROR` node even though every canonical marker is still present
/// as a real `comment` vertex and extracts cleanly. Rejecting on the
/// mere presence of an `ERROR` vertex would break the round-trip for
/// such output.
///
/// The distinguishing signal is `recovered_content`: whether the view
/// pulled any canonical neume content (a voice, a bpm, a complement)
/// out of the parse. Genuinely malformed source such as `} } )`
/// recovers nothing, so an `ERROR` vertex there is a real syntax
/// error and must surface as [`LanguageError::Parse`] rather than
/// silently projecting to an empty [`ProgramView`]. Valid but
/// imperfectly modeled output recovers its neume content, so its
/// `ERROR` vertex is benign.
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when `schema` contains an
/// `ERROR`-kinded vertex and `recovered_content` is `false`; `Ok(())`
/// otherwise.
pub(super) fn reject_error_nodes(
    schema: &Schema,
    language: Language,
    recovered_content: bool,
) -> Result<(), LanguageError> {
    if recovered_content {
        return Ok(());
    }
    let has_error = schema.vertices.values().any(|v| {
        let k: &str = v.kind.as_ref();
        k == "ERROR"
    });
    if has_error {
        Err(LanguageError::Parse(format!(
            "{language:?} source has a syntax error the grammar could not parse"
        )))
    } else {
        Ok(())
    }
}

/// Parse foreign source through the language's real grammar, walk the
/// resulting Schema for canonical neume markers carried in comments,
/// and return the resulting [`ProgramView`].
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when the foreign grammar rejects
/// `src`. A malformed foreign document is thus distinguishable from a
/// genuinely empty one, which yields `Ok(ProgramView::default())`.
pub(super) fn parse_foreign_view(
    spec: &ForeignViewSpec,
    src: &str,
) -> Result<ProgramView, LanguageError> {
    // Several music grammars (tidal-mini in particular) exhibit
    // pathological memory growth in their tree-sitter parsers when
    // handed a totally empty input. Short-circuit here: an empty
    // source has no canonical neume markers to extract anyway, and an
    // empty document is a valid empty program, so the result is
    // `Ok(ProgramView::default())`.
    if src.trim().is_empty() {
        return Ok(ProgramView::default());
    }
    let reg = Registry::global();
    let schema = reg.parse(spec.language, src.as_bytes(), "view")?;
    let bodies = collect_comment_bodies(&schema, src.as_bytes(), spec);
    let mut neume_lines: Vec<String> = Vec::new();
    let mut complements: Vec<String> = Vec::new();
    for body in &bodies {
        if let Some(rest) = body.strip_prefix(NEUME_COMPLEMENT_MARKER) {
            complements.push(rest.to_owned());
        } else if body.starts_with(NEUME_VOICE_MARKER) || body.starts_with(NEUME_BPM_MARKER) {
            let line = body
                .strip_prefix(NEUME_VOICE_MARKER)
                .map_or_else(|| body.clone(), |rest| format!("voice {rest}"));
            neume_lines.push(line);
        }
    }
    // Canonical neume markers ride inside the foreign language's
    // comments, so their carrier vertices survive even when the
    // surrounding document does not match the grammar's top-level
    // shape and tree-sitter recovers an `ERROR` node. Treat the parse
    // as failed only when it also recovered no canonical marker.
    let recovered_content = !neume_lines.is_empty() || !complements.is_empty();
    reject_error_nodes(&schema, spec.language, recovered_content)?;
    let synthetic = neume_lines.join("\n");
    let mut pv = neume_view::parse(&synthetic)?;
    pv.complement = complements;
    Ok(pv)
}

fn collect_comment_bodies(schema: &Schema, src: &[u8], spec: &ForeignViewSpec) -> Vec<String> {
    let mut hits: Vec<(i64, String)> = Vec::new();
    for (id, v) in schema.vertices.iter() {
        let k: &str = v.kind.as_ref();
        if !spec.comment_vertex_kinds.iter().any(|c| *c == k) {
            continue;
        }
        let Some(start) = i64_constraint(schema, id, "start-byte") else {
            continue;
        };
        let Some(end) = i64_constraint(schema, id, "end-byte") else {
            continue;
        };
        let su = start as usize;
        let eu = end as usize;
        if eu <= su || eu > src.len() {
            continue;
        }
        let raw = match std::str::from_utf8(&src[su..eu]) {
            Ok(s) => s,
            Err(_) => continue,
        };
        // Some grammars (notably Haskell, for Tidal) bundle consecutive
        // single-line comments into one `comment` vertex. Split on
        // newlines so every embedded `-- @neume voice ...` carries its
        // own canonical marker.
        let mut byte_offset = start;
        for line in raw.split('\n') {
            if !line.is_empty() {
                let body = strip_comment_prefix(line, spec.comment_prefixes);
                if !body.is_empty() {
                    hits.push((byte_offset, body));
                }
            }
            byte_offset += line.len() as i64 + 1;
        }
    }
    hits.sort_by_key(|(s, _)| *s);
    hits.into_iter().map(|(_, b)| b).collect()
}

fn strip_comment_prefix(raw: &str, prefixes: &[&str]) -> String {
    let trimmed = raw.trim_start();
    for prefix in prefixes {
        if let Some(rest) = trimmed.strip_prefix(*prefix) {
            return rest.trim().to_owned();
        }
    }
    trimmed.trim().to_owned()
}

fn i64_constraint(schema: &Schema, vid: &panproto_gat::Name, sort: &str) -> Option<i64> {
    schema.constraints.get(vid)?.iter().find_map(|c| {
        let s: &str = c.sort.as_ref();
        if s == sort {
            c.value.parse::<i64>().ok()
        } else {
            None
        }
    })
}
