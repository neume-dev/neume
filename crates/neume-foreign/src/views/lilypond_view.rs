//! Lilypond view — fully grammar-driven, both directions.
//!
//! ## Emit
//!
//! `emit` builds a single
//! [`panproto_schema::AbstractSchema`] for the entire Lilypond
//! program — `\version` preamble, optional `\tempo`, every
//! `\new Voice = "label" { music }` block, the music tokens
//! inside each — and runs it through
//! [`panproto_parse::ParserRegistry::pretty_with_protocol`]. There
//! is no `format!`, no `push_str`, no string-level wrapper
//! assembly. Every byte of the output is produced by the grammar's
//! pretty driver from a typed Schema.
//!
//! ## Parse
//!
//! `parse` runs the same registered grammar over foreign source,
//! walks the parsed [`panproto_schema::Schema`] for `named_context`
//! + `expression_block` sibling pairs under `lilypond_program`, and
//! reconstructs a [`ProgramView`]. Mini-notation voice bodies are
//! recovered by running
//! [`crate::bridges::lilypond_to_pattern`] on the music block and
//! re-encoding via
//! [`crate::bridges::tidal_mini::pattern_to_mini_string_for_bus`]
//! (bus-aware so melodic voices come back as pitched tokens,
//! not drum aliases). Expression bodies ride in a
//! `\neumeExpression "<body>"` sentinel inside the expression
//! block.
//!
//! ## History
//!
//! At panproto v0.48.1 the pretty driver dropped the `=` and
//! `string` children of `named_context`, blocking the
//! single-SchemaBuilder approach; the view layer worked around it
//! by composing the `\new Voice = "label" { ... }` wrapper with
//! `format!`. That was filed as panproto issue #113 and fixed in
//! v0.50.0; this module then collapsed to the single-pass form
//! below, matching the architectural ideal documented in
//! `notes/playback-highlight-plan.md` (R2: no string emission on
//! foreign-DSL paths).

use neume_core::Pattern;
use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, Schema, SchemaBuilder};

use crate::bridges::lilypond::lilypond_to_pattern;
use crate::bridges::lilypond_emit::{midi_pitch_to_lilypond, ticks_to_lilypond_duration};
use crate::bridges::tidal_mini::{pattern_to_mini_string_for_bus, tidal_mini_to_pattern};
use crate::registry::{Language, LanguageError, Registry};

use super::{ProgramView, VoiceView};

/// Separator that joins voice name and bus inside the
/// `\new Voice = "<name>__<bus>"` label. The bus is then recovered
/// on parse by splitting at the last occurrence of this token.
const VOICE_NAME_BUS_SEP: &str = "__";

/// The fixed Lilypond version string we emit in the preamble.
const LILYPOND_VERSION: &str = "2.24.0";

/// Protocol descriptor for the registered Lilypond grammar.
fn lilypond_protocol() -> Protocol {
    Protocol {
        name: "lilypond".into(),
        schema_theory: "ThLilypond".into(),
        instance_theory: "ThLilypondInstance".into(),
        ..Protocol::default()
    }
}

/// Emit a [`ProgramView`] as Lilypond source via one SchemaBuilder
/// → `pretty_with_protocol` pass.
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when schema construction or the
/// grammar's pretty pass fails.
pub fn emit(pv: &ProgramView) -> Result<String, LanguageError> {
    emit_inner(pv).map_err(LanguageError::Parse)
}

fn emit_inner(pv: &ProgramView) -> Result<String, String> {
    let proto = lilypond_protocol();
    let mut b = SchemaBuilder::new(&proto);
    let mut counter: usize = 0;
    b = b
        .vertex("root", "lilypond_program", None)
        .map_err(|e| format!("schema: {e}"))?;

    // \version "2.24.0"
    b = emit_escaped_word(b, "root", "\\version", &mut counter)?;
    b = emit_quoted_string(b, "root", LILYPOND_VERSION, &mut counter)?;

    // Optional \tempo 4 = <bpm>
    if let Some(bpm) = pv.bpm {
        b = emit_escaped_word(b, "root", "\\tempo", &mut counter)?;
        b = emit_unsigned_integer(b, "root", "4", &mut counter)?;
        b = emit_punctuation(b, "root", "=", &mut counter)?;
        b = emit_unsigned_integer(b, "root", &bpm.to_string(), &mut counter)?;
    }

    // Per-voice: named_context (\new Voice = "label") + expression_block ({music}).
    for v in &pv.voices {
        let label = format!(
            "{name}{sep}{bus}",
            name = v.name,
            sep = VOICE_NAME_BUS_SEP,
            bus = v.bus,
        );

        let nc_id = next_id(&mut counter);
        b = b
            .vertex(&nc_id, "named_context", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge("root", &nc_id, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?;
        b = emit_escaped_word(b, &nc_id, "\\new", &mut counter)?;
        b = emit_symbol(b, &nc_id, "Voice", &mut counter)?;
        b = emit_punctuation(b, &nc_id, "=", &mut counter)?;
        b = emit_quoted_string(b, &nc_id, &label, &mut counter)?;

        let blk_id = next_id(&mut counter);
        b = b
            .vertex(&blk_id, "expression_block", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge("root", &blk_id, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?;
        b = emit_voice_music(b, &blk_id, &v.body, &mut counter)?;
    }

    let schema = b.build_abstract().map_err(|e| format!("schema: {e}"))?;
    let bytes = Registry::global()
        .inner()
        .pretty_with_protocol("lilypond", &schema, &LayoutPolicy::default())
        .map_err(|e| format!("pretty: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("utf8: {e}"))
}

// ─────────────────────────────────────────────────────────────────────
//   SchemaBuilder helpers
// ─────────────────────────────────────────────────────────────────────

fn next_id(counter: &mut usize) -> String {
    let id = format!("n{counter}");
    *counter += 1;
    id
}

fn emit_escaped_word(
    b: SchemaBuilder,
    parent: &str,
    literal: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let id = next_id(counter);
    Ok(b.vertex(&id, "escaped_word", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge(parent, &id, "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .constraint(&id, "literal-value", literal))
}

fn emit_symbol(
    b: SchemaBuilder,
    parent: &str,
    literal: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let id = next_id(counter);
    Ok(b.vertex(&id, "symbol", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge(parent, &id, "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .constraint(&id, "literal-value", literal))
}

fn emit_punctuation(
    b: SchemaBuilder,
    parent: &str,
    literal: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let id = next_id(counter);
    Ok(b.vertex(&id, "punctuation", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge(parent, &id, "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .constraint(&id, "literal-value", literal))
}

fn emit_unsigned_integer(
    b: SchemaBuilder,
    parent: &str,
    literal: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let id = next_id(counter);
    Ok(b.vertex(&id, "unsigned_integer", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge(parent, &id, "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .constraint(&id, "literal-value", literal))
}

fn emit_quoted_string(
    b: SchemaBuilder,
    parent: &str,
    literal: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let str_id = next_id(counter);
    let frag_id = next_id(counter);
    Ok(b.vertex(&str_id, "string", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge(parent, &str_id, "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .vertex(&frag_id, "string_fragment", None)
        .map_err(|e| format!("schema: {e}"))?
        .edge(&str_id, &frag_id, "child_of", None)
        .map_err(|e| format!("schema: {e}"))?
        .constraint(&frag_id, "literal-value", literal))
}

/// Encode a voice body inside the given `expression_block` parent.
///
/// - When the body is a quoted mini-notation literal we resolve it
///   to a [`Pattern<MidiEvent>`] via the tidal_mini bridge, then
///   emit per-event pitch+rest+duration tokens directly into the
///   schema. The bus-aware drum/pitched disambiguation lives in
///   [`crate::bridges::tidal_mini::pattern_to_mini_string_for_bus`]
///   on the reverse direction; on emit we already have the typed
///   `Pattern`, so we just translate each event.
/// - Otherwise (an expression body like `(kick |> repeat(80))`) we
///   carry the body verbatim inside a `\neumeExpression "..."`
///   sentinel that survives Lilypond's parser as an
///   `escaped_word` + `string` pair.
fn emit_voice_music(
    mut b: SchemaBuilder,
    block_id: &str,
    body: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let trimmed = body.trim();
    if let Some(mini) = strip_quoted(trimmed) {
        if let Ok(pattern) = mini_string_to_pattern(mini) {
            if !pattern.is_empty() {
                return emit_pattern_into_block(b, block_id, &pattern, counter);
            }
        }
    }
    // Non-mini body: \neumeExpression "<body verbatim>"
    b = emit_escaped_word(b, block_id, "\\neumeExpression", counter)?;
    b = emit_quoted_string(b, block_id, trimmed, counter)?;
    Ok(b)
}

fn emit_pattern_into_block(
    mut b: SchemaBuilder,
    block_id: &str,
    pattern: &Pattern<neume_core::MidiEvent>,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    use neume_core::Event;
    use neume_core::ticks::{BAR, Ticks};
    let mut cursor: Ticks = 0;
    for ev in pattern.events().iter() {
        // Emit `r<n>` rests to bridge any gap before this event.
        let gap = ev.start_tick() - cursor;
        if gap > 0 {
            for n in decompose_to_lilypond_durations(gap) {
                b = emit_symbol(b, block_id, "r", counter)?;
                b = emit_unsigned_integer(b, block_id, &n.to_string(), counter)?;
            }
            cursor = ev.start_tick();
        }
        // Pitch letter (+ optional accidental suffix) + octave puncts + duration.
        let (letter, accidental, octave_punct) = midi_pitch_to_lilypond(ev.pitch);
        let mut symbol_literal = letter.to_string();
        if !accidental.is_empty() {
            symbol_literal.push_str(accidental);
        }
        b = emit_symbol(b, block_id, &symbol_literal, counter)?;
        for ch in octave_punct.chars() {
            b = emit_punctuation(b, block_id, &ch.to_string(), counter)?;
        }
        let dur_n = ticks_to_lilypond_duration(ev.duration_ticks());
        b = emit_unsigned_integer(b, block_id, &dur_n.to_string(), counter)?;
        cursor += ev.duration_ticks();
    }
    let _ = BAR; // keep the use; the helper below uses it.
    Ok(b)
}

/// Decompose a tick gap into a greedy sum of Lilypond power-of-two
/// durations (`1`, `2`, `4`, `8`, `16`, `32`).
fn decompose_to_lilypond_durations(gap_ticks: neume_core::ticks::Ticks) -> Vec<u32> {
    use neume_core::ticks::BAR;
    let mut out: Vec<u32> = Vec::new();
    let mut remaining = gap_ticks;
    for &n in &[1u32, 2, 4, 8, 16, 32] {
        let chunk = BAR / i64::from(n);
        while remaining >= chunk {
            out.push(n);
            remaining -= chunk;
        }
        if remaining == 0 {
            break;
        }
    }
    if out.is_empty() {
        out.push(ticks_to_lilypond_duration(gap_ticks));
    }
    out
}

fn mini_string_to_pattern(mini: &str) -> Result<Pattern<neume_core::MidiEvent>, String> {
    let schema = Registry::global()
        .parse(Language::TidalMini, mini.as_bytes(), "voice.mini")
        .map_err(|e| format!("parse: {e}"))?;
    tidal_mini_to_pattern(&schema).map_err(|e| format!("bridge: {e}"))
}

fn strip_quoted(s: &str) -> Option<&str> {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        Some(&s[1..s.len() - 1])
    } else {
        None
    }
}

// ─────────────────────────────────────────────────────────────────────
//   Parse
// ─────────────────────────────────────────────────────────────────────

/// Parse Lilypond source through the registered grammar and project
/// the parsed Schema's voice blocks back into a [`ProgramView`].
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when the Lilypond grammar rejects
/// `src`. Empty input yields `Ok(ProgramView::default())`.
pub fn parse(src: &str) -> Result<ProgramView, LanguageError> {
    let mut pv = ProgramView::default();
    if src.trim().is_empty() {
        return Ok(pv);
    }
    let reg = Registry::global();
    let schema = reg.parse(Language::Lilypond, src.as_bytes(), "view.ly")?;
    pv.bpm = extract_tempo_bpm(&schema);
    pv.voices = extract_voices(&schema, src.as_bytes());
    // A recovered `ERROR` vertex is a real syntax error only when no
    // voice or tempo was recovered from the parse.
    let recovered_content = !pv.voices.is_empty() || pv.bpm.is_some();
    super::foreign_common::reject_error_nodes(&schema, Language::Lilypond, recovered_content)?;
    Ok(pv)
}

fn extract_tempo_bpm(schema: &Schema) -> Option<u32> {
    let root_id = root_program_id(schema)?;
    let edges = schema.outgoing.get(&root_id)?;
    let mut found_tempo = false;
    let mut seen_eq = false;
    for e in edges {
        let v = schema.vertices.get(&e.tgt)?;
        let k: &str = v.kind.as_ref();
        if k == "escaped_word" && literal_value(schema, v.id.as_ref()).as_deref() == Some("\\tempo")
        {
            found_tempo = true;
            continue;
        }
        if !found_tempo {
            continue;
        }
        if k == "punctuation" && literal_value(schema, v.id.as_ref()).as_deref() == Some("=") {
            seen_eq = true;
            continue;
        }
        if seen_eq && k == "unsigned_integer" {
            if let Some(lit) = literal_value(schema, v.id.as_ref()) {
                if let Ok(n) = lit.parse::<u32>() {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn extract_voices(schema: &Schema, src: &[u8]) -> Vec<VoiceView> {
    let Some(root_id) = root_program_id(schema) else {
        return Vec::new();
    };
    let mut children: Vec<&panproto_schema::Vertex> = schema
        .outgoing
        .get(&root_id)
        .into_iter()
        .flat_map(|edges| edges.iter())
        .filter_map(|e| schema.vertices.get(&e.tgt))
        .collect();
    children.sort_by_key(|v| start_byte(schema, v.id.as_ref()).unwrap_or(0));

    let mut out: Vec<VoiceView> = Vec::new();
    let mut idx = 0;
    while idx < children.len() {
        let v = children[idx];
        let k: &str = v.kind.as_ref();
        if k != "named_context" {
            idx += 1;
            continue;
        }
        let label = string_fragment_of(schema, v.id.as_ref()).unwrap_or_default();
        let (name, bus) = split_label(&label);
        let block = children
            .iter()
            .skip(idx + 1)
            .find(|c| {
                let k: &str = c.kind.as_ref();
                k == "expression_block"
            })
            .copied();
        if let Some(block) = block {
            let body = block_to_voice_body(schema, block, src, &bus);
            out.push(VoiceView { name, bus, body });
        }
        idx += 1;
    }
    out
}

fn root_program_id(schema: &Schema) -> Option<panproto_gat::Name> {
    for (id, v) in schema.vertices.iter() {
        let k: &str = v.kind.as_ref();
        if k == "lilypond_program" {
            return Some(id.clone());
        }
    }
    None
}

fn string_fragment_of(schema: &Schema, parent: &str) -> Option<String> {
    let pid = panproto_gat::Name::from(parent);
    for e in schema.outgoing.get(&pid)? {
        let tgt = schema.vertices.get(&e.tgt)?;
        let tk: &str = tgt.kind.as_ref();
        if tk == "string" {
            if let Some(inner) = schema.outgoing.get(&e.tgt) {
                for inner_edge in inner {
                    if let Some(frag) = schema.vertices.get(&inner_edge.tgt) {
                        let fk: &str = frag.kind.as_ref();
                        if fk == "string_fragment" {
                            return literal_value(schema, frag.id.as_ref());
                        }
                    }
                }
            }
        }
    }
    None
}

fn block_to_voice_body(
    schema: &Schema,
    block: &panproto_schema::Vertex,
    src: &[u8],
    bus: &str,
) -> String {
    if let Some(verbatim) = neume_expression_body(schema, block) {
        return verbatim;
    }
    let sub_schema = sub_schema_for_block(schema, block);
    match lilypond_to_pattern(&sub_schema) {
        Ok(pattern) => format!(
            r#""{mini}""#,
            mini = pattern_to_mini_string_for_bus(&pattern, bus),
        ),
        Err(_) => source_slice(src, schema, block.id.as_ref()).unwrap_or_default(),
    }
}

fn neume_expression_body(schema: &Schema, block: &panproto_schema::Vertex) -> Option<String> {
    let bid = panproto_gat::Name::from(block.id.as_ref());
    let kids = schema.outgoing.get(&bid)?;
    let mut saw_marker = false;
    for e in kids {
        let v = schema.vertices.get(&e.tgt)?;
        let k: &str = v.kind.as_ref();
        match k {
            "escaped_word" => {
                if literal_value(schema, v.id.as_ref()).as_deref() == Some("\\neumeExpression") {
                    saw_marker = true;
                }
            }
            "string" if saw_marker => {
                if let Some(frag) = first_child_of_kind(schema, v.id.as_ref(), "string_fragment") {
                    return literal_value(schema, frag.id.as_ref());
                }
            }
            _ => {}
        }
    }
    None
}

fn first_child_of_kind<'a>(
    schema: &'a Schema,
    parent: &str,
    kind: &str,
) -> Option<&'a panproto_schema::Vertex> {
    let pid = panproto_gat::Name::from(parent);
    let edges = schema.outgoing.get(&pid)?;
    for e in edges {
        let v = schema.vertices.get(&e.tgt)?;
        let k: &str = v.kind.as_ref();
        if k == kind {
            return Some(v);
        }
    }
    None
}

fn sub_schema_for_block(schema: &Schema, block: &panproto_schema::Vertex) -> Schema {
    let mut sub = schema.clone();
    let block_id = block.id.clone();
    let to_keep: Vec<panproto_schema::Edge> = sub
        .outgoing
        .iter()
        .flat_map(|(_, edges)| edges.iter().cloned())
        .filter(|e| {
            let tgt_kind = sub
                .vertices
                .get(&e.tgt)
                .map(|v| {
                    let k: &str = v.kind.as_ref();
                    k.to_owned()
                })
                .unwrap_or_default();
            tgt_kind != "expression_block" || e.tgt == block_id
        })
        .collect();
    let mut new_edges = std::collections::HashMap::new();
    for e in &to_keep {
        if sub.edges.contains_key(e) {
            new_edges.insert(e.clone(), e.kind.clone());
        }
    }
    sub.edges = new_edges;
    sub.outgoing.clear();
    sub.incoming.clear();
    for (e, _) in sub.edges.iter() {
        sub.outgoing
            .entry(e.src.clone())
            .or_default()
            .push(e.clone());
        sub.incoming
            .entry(e.tgt.clone())
            .or_default()
            .push(e.clone());
    }
    sub
}

fn split_label(label: &str) -> (String, String) {
    if let Some(idx) = label.find(VOICE_NAME_BUS_SEP) {
        let name = label[..idx].to_owned();
        let bus = label[idx + VOICE_NAME_BUS_SEP.len()..].to_owned();
        return (name, bus);
    }
    (label.to_owned(), "drums".to_owned())
}

fn literal_value(schema: &Schema, vid: &str) -> Option<String> {
    let id = panproto_gat::Name::from(vid);
    schema.constraints.get(&id)?.iter().find_map(|c| {
        let s: &str = c.sort.as_ref();
        if s == "literal-value" {
            Some(c.value.clone())
        } else {
            None
        }
    })
}

fn start_byte(schema: &Schema, vid: &str) -> Option<i64> {
    let id = panproto_gat::Name::from(vid);
    schema.constraints.get(&id)?.iter().find_map(|c| {
        let s: &str = c.sort.as_ref();
        if s == "start-byte" {
            c.value.parse::<i64>().ok()
        } else {
            None
        }
    })
}

fn source_slice(src: &[u8], schema: &Schema, vid: &str) -> Option<String> {
    let id = panproto_gat::Name::from(vid);
    let cs = schema.constraints.get(&id)?;
    let s = cs.iter().find_map(|c| {
        let n: &str = c.sort.as_ref();
        if n == "start-byte" {
            c.value.parse::<usize>().ok()
        } else {
            None
        }
    })?;
    let e = cs.iter().find_map(|c| {
        let n: &str = c.sort.as_ref();
        if n == "end-byte" {
            c.value.parse::<usize>().ok()
        } else {
            None
        }
    })?;
    if e <= src.len() && s < e {
        return Some(String::from_utf8_lossy(&src[s..e]).into_owned());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emit_uses_grammar_pretty_for_full_program_not_just_inner_music() {
        let pv = ProgramView {
            bpm: Some(120),
            voices: vec![VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                body: r#""bd ~ bd ~""#.into(),
            }],
            complement: vec![],
        };
        let text = emit(&pv).expect("emit lilypond");
        eprintln!("EMITTED:\n{text}");
        // The wrapper tokens — \new, =, "kick__drums" — must
        // surface; v0.50.0 of panproto-parse is where this became
        // possible.
        assert!(text.contains("\\new"));
        assert!(text.contains("Voice"));
        assert!(text.contains('='));
        assert!(text.contains("kick__drums"));
        // The music tokens come out of the grammar too. The pretty
        // driver separates a pitch symbol from its octave-mark
        // punctuation with a space (`c ,`), so the assertion matches
        // that spacing; the note and its octave mark both surface.
        assert!(text.contains("c ,"));
        assert!(text.contains('r'));
        // Re-parsing the output through the same grammar must
        // surface a named_context — this catches the v0.48.1
        // regression where the wrapper was dropped.
        let parsed = Registry::global()
            .parse(Language::Lilypond, text.as_bytes(), "rt.ly")
            .unwrap();
        assert!(
            parsed.vertices.values().any(|v| {
                let k: &str = v.kind.as_ref();
                k == "named_context"
            }),
            "re-parse failed to find named_context in:\n{text}",
        );
    }

    #[test]
    fn round_trip_mini_string_voice() {
        let pv = ProgramView {
            bpm: Some(120),
            voices: vec![VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                body: r#""bd ~ bd ~""#.into(),
            }],
            complement: vec![],
        };
        let text = emit(&pv).expect("emit lilypond");
        let recovered = parse(&text).expect("parse lilypond");
        assert_eq!(recovered, pv, "round-trip failed:\n{text}");
    }

    #[test]
    fn round_trip_expression_body() {
        let pv = ProgramView {
            bpm: Some(120),
            voices: vec![VoiceView {
                name: "lead".into(),
                bus: "synth".into(),
                body: r#"(kick_4ofloor |> repeat(80) |> fade_in(0, 4, 0))"#.into(),
            }],
            complement: vec![],
        };
        let text = emit(&pv).expect("emit lilypond");
        let recovered = parse(&text).expect("parse lilypond");
        assert_eq!(recovered, pv, "expression body round-trip failed:\n{text}");
    }
}
