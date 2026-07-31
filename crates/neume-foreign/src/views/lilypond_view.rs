//! Lilypond view: fully grammar-driven, both directions.
//!
//! ## Emit
//!
//! `emit` builds a single
//! [`panproto_schema::AbstractSchema`] for the entire Lilypond
//! program: the `\version` preamble, optional `\tempo`, every
//! `\new Voice = "label" { music }` block, the music tokens
//! inside each, and runs it through
//! [`panproto_parse::ParserRegistry::pretty_with_protocol`]. There
//! is no `format!`, no `push_str`, no string-level wrapper
//! assembly. Every byte of the output is produced by the grammar's
//! pretty driver from a typed Schema.
//!
//! ## Parse
//!
//! `parse` runs the same registered grammar over foreign source,
//! walks the parsed [`panproto_schema::Schema`] for sibling
//! `named_context` and `expression_block` pairs under `lilypond_program`, and
//! reconstructs a [`ProgramView`]. Mini-notation voice bodies are
//! recovered by running
//! [`crate::bridges::lilypond_to_pattern`] on the music block and
//! re-encoding via
//! [`crate::bridges::tidal_mini::pattern_to_mini_string_for_bus`]
//! (bus-aware so melodic voices come back as pitched tokens,
//! not drum aliases). Opaque expression bodies are rejected because
//! they have no executable Lilypond representation in this view.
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

use super::foreign_common::{
    ForeignViewSpec, complement_marker, merge_metadata, metadata_from_schema, voice_marker,
};
use super::native_pattern::require_native_voices;
use super::{ProgramView, VoiceView};

const METADATA_SPEC: ForeignViewSpec = ForeignViewSpec {
    carrier_vertex_kinds: &["comment"],
    carrier_prefixes: &["%"],
};

/// The fixed Lilypond version string we emit in the preamble.
const LILYPOND_VERSION: &str = "2.24.0";

/// Protocol descriptor for the registered Lilypond grammar.
pub(crate) fn lilypond_protocol() -> Protocol {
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
    require_native_voices(Language::Lilypond, pv)?;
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
        let comment = next_id(&mut counter);
        b = b
            .vertex(&comment, "comment", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge("root", &comment, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?
            .constraint(
                &comment,
                "literal-value",
                &format!(
                    "% {}\n",
                    voice_marker(Language::Lilypond, v).map_err(|error| error.to_string())?
                ),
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
        b = emit_quoted_string(b, &nc_id, &v.name, &mut counter)?;

        let blk_id = next_id(&mut counter);
        b = b
            .vertex(&blk_id, "expression_block", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge("root", &blk_id, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?;
        b = emit_voice_music(b, &blk_id, &v.body, &mut counter)?;
    }
    for line in &pv.complement {
        let comment = next_id(&mut counter);
        b = b
            .vertex(&comment, "comment", None)
            .map_err(|e| format!("schema: {e}"))?
            .edge("root", &comment, "child_of", None)
            .map_err(|e| format!("schema: {e}"))?
            .constraint(
                &comment,
                "literal-value",
                &format!(
                    "% {}\n",
                    complement_marker(Language::Lilypond, line)
                        .map_err(|error| error.to_string())?
                ),
            );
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

pub(crate) fn next_id(counter: &mut usize) -> String {
    let id = format!("n{counter}");
    *counter += 1;
    id
}

pub(crate) fn emit_escaped_word(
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

pub(crate) fn emit_symbol(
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

pub(crate) fn emit_punctuation(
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

pub(crate) fn emit_unsigned_integer(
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

pub(crate) fn emit_quoted_string(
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
fn emit_voice_music(
    mut b: SchemaBuilder,
    block_id: &str,
    body: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let trimmed = body.trim();
    let mini = strip_quoted(trimmed).ok_or_else(|| "opaque Lilypond body".to_owned())?;
    let pattern = mini_string_to_pattern(mini)?;
    if pattern.is_empty() {
        b = emit_symbol(b, block_id, "r", counter)?;
        return emit_unsigned_integer(b, block_id, "1", counter);
    }
    emit_pattern_into_block(b, block_id, &pattern, counter)
}

fn emit_pattern_into_block(
    mut b: SchemaBuilder,
    block_id: &str,
    pattern: &Pattern<neume_core::MidiEvent>,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    use neume_core::ticks::{BAR, Ticks};
    let mut cursor: Ticks = 0;
    for ev in pattern.events() {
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
        let (letter, accidental, octave_punct) = midi_pitch_to_lilypond(ev.pitch());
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
/// A bare top-level expression block becomes `voice_1` on the `synth` bus,
/// which gives ordinary stdin snippets a stable shared-view identity.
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
    let metadata = metadata_from_schema(&schema, src.as_bytes(), &METADATA_SPEC)?;
    pv.bpm = extract_tempo_bpm(&schema);
    pv.voices = extract_voices(&schema, src.as_bytes(), &metadata.voices);
    // A recovered `ERROR` vertex is a real syntax error only when no
    // voice or tempo was recovered from the parse.
    let recovered_content = !pv.voices.is_empty() || pv.bpm.is_some();
    super::foreign_common::reject_error_nodes(&schema, Language::Lilypond, recovered_content)?;
    merge_metadata(Language::Lilypond, pv, metadata, true, false)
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
        if seen_eq
            && k == "unsigned_integer"
            && let Some(lit) = literal_value(schema, v.id.as_ref())
            && let Ok(n) = lit.parse::<u32>()
        {
            return Some(n);
        }
    }
    None
}

fn extract_voices(schema: &Schema, src: &[u8], identities: &[VoiceView]) -> Vec<VoiceView> {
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

    let mut out = Vec::new();
    let mut pending_identity = None;
    for child in children {
        match child.kind.as_ref() {
            "named_context" => {
                let label = string_fragment_of(schema, child.id.as_ref(), src).unwrap_or_default();
                pending_identity = Some(if label.is_empty() {
                    (String::new(), "drums".to_owned())
                } else {
                    split_label(&label)
                });
            }
            "string" => {
                if let Some(identity) = pending_identity.as_mut()
                    && let Some(label) = string_fragment_of(schema, child.id.as_ref(), src)
                {
                    *identity = split_label(&label);
                }
            }
            "expression_block" => {
                let (name, mut bus) = pending_identity
                    .take()
                    .unwrap_or_else(|| (format!("voice_{}", out.len() + 1), "synth".to_owned()));
                if let Some(identity) = identities.get(out.len()) {
                    bus.clone_from(&identity.bus);
                }
                let body = block_to_voice_body(schema, child, src, &bus);
                out.push(VoiceView { name, bus, body });
            }
            _ => {}
        }
    }
    out
}

fn root_program_id(schema: &Schema) -> Option<panproto_gat::Name> {
    for (id, v) in &schema.vertices {
        let k: &str = v.kind.as_ref();
        if k == "lilypond_program" {
            return Some(id.clone());
        }
    }
    None
}

fn string_fragment_of(schema: &Schema, parent: &str, src: &[u8]) -> Option<String> {
    let mut pending = schema
        .outgoing
        .get(&panproto_gat::Name::from(parent))?
        .iter()
        .map(|edge| edge.tgt.clone())
        .collect::<Vec<_>>();
    while let Some(id) = pending.pop() {
        let vertex = schema.vertices.get(&id)?;
        match vertex.kind.as_ref() {
            "string_fragment" => return literal_value(schema, id.as_ref()),
            "string" => {
                if let Some(value) = literal_value(schema, id.as_ref()) {
                    return Some(value.trim_matches('"').to_owned());
                }
                if let Some(value) = source_slice(src, schema, id.as_ref()) {
                    return Some(value.trim_matches('"').to_owned());
                }
            }
            _ => {}
        }
        pending.extend(
            schema
                .outgoing
                .get(&id)
                .into_iter()
                .flatten()
                .map(|edge| edge.tgt.clone()),
        );
    }
    None
}

fn block_to_voice_body(
    schema: &Schema,
    block: &panproto_schema::Vertex,
    src: &[u8],
    bus: &str,
) -> String {
    let sub_schema = sub_schema_for_block(schema, block);
    match lilypond_to_pattern(&sub_schema) {
        Ok(pattern) => format!(
            r#""{mini}""#,
            mini = pattern_to_mini_string_for_bus(&pattern, bus),
        ),
        Err(_) => source_slice(src, schema, block.id.as_ref()).unwrap_or_default(),
    }
}

fn sub_schema_for_block(schema: &Schema, block: &panproto_schema::Vertex) -> Schema {
    let mut sub = schema.clone();
    let block_id = block.id.clone();
    let to_keep: Vec<panproto_schema::Edge> = sub
        .outgoing
        .values()
        .flat_map(|edges| edges.iter().cloned())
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
    for e in sub.edges.keys() {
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

pub(super) fn split_label(label: &str) -> (String, String) {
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
        // The wrapper tokens (\new, =, human-facing voice label) must
        // surface; v0.50.0 of panproto-parse is where this became
        // possible.
        assert!(text.contains("\\new"));
        assert!(text.contains("Voice"));
        assert!(text.contains('='));
        assert!(text.contains("Voice = \"kick\""));
        assert!(text.contains("% @neume voice kick on drums = \"\""));
        // The music tokens come out of the grammar too. The pretty
        // driver separates a pitch symbol from its octave-mark
        // punctuation with a space (`c ,`), so the assertion matches
        // that spacing; the note and its octave mark both surface.
        assert!(text.contains("c ,"));
        assert!(text.contains('r'));
        // Re-parsing the output through the same grammar must
        // surface a named_context: this catches the v0.48.1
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
    fn native_voice_label_must_agree_with_identity_carrier() {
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
        let renamed = text.replace("Voice = \"kick\"", "Voice = \"lead\"");

        assert!(matches!(
            parse(&renamed),
            Err(LanguageError::Parse(detail))
                if detail.contains("native voice `lead` disagrees with identity carrier `kick`")
        ));
    }

    #[test]
    fn bare_top_level_music_becomes_a_default_voice() {
        let recovered = parse("{ c'4 d'4 e'4 }\n").expect("parse bare Lilypond music");
        assert_eq!(recovered.voices.len(), 1);
        assert_eq!(recovered.voices[0].name, "voice_1");
        assert_eq!(recovered.voices[0].bus, "synth");
        assert!(!recovered.voices[0].body.is_empty());
    }

    #[test]
    fn opaque_expression_is_not_claimed_as_lilypond_translation() {
        let pv = ProgramView {
            bpm: Some(120),
            voices: vec![VoiceView {
                name: "lead".into(),
                bus: "synth".into(),
                body: r"(kick_4ofloor |> repeat(80) |> fade_in(0, 4, 0))".into(),
            }],
            complement: vec![],
        };
        assert!(matches!(
            emit(&pv),
            Err(LanguageError::UnencodableComplement {
                language: Language::Lilypond,
                ..
            })
        ));
    }
}
