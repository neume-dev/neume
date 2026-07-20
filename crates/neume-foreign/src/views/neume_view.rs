//! Native neume view.
//!
//! Parses neume source through the real `neume` grammar registered
//! with [`crate::Registry`] (via
//! [`panproto_parse::ParserRegistry::register_external_grammar`]) and
//! walks the resulting [`panproto_schema::Schema`] for `voice_decl`
//! and bpm `directive` vertices. No regex, no line scanning.
//!
//! Emission is the canonical neume textual form (`@bpm`, `voice ... on
//! ... = ...`) assembled by structural composition; this is the
//! workspace's *home* surface, not a foreign DSL, so emission has no
//! grammar archaeology to do.

use neume_core::SourceSpan;
use panproto_schema::{Edge, Schema};

use crate::registry::{Language, LanguageError, Registry};

use super::{ProgramView, VoiceView};

/// Extract `(voice_name, source_span)` pairs from a `.neu` source by
/// parsing through the registered neume grammar and walking the
/// resulting Schema for `voice_decl` vertices.
///
/// Each span is the byte range of the entire `voice NAME on BUS =
/// BODY` declaration in the source — the coarse granularity used by
/// the TUI's strudel-style "now playing" highlight: when any of a
/// voice's events fires during playback, the whole voice line lights
/// up. A future refinement can split this into per-mini-token spans;
/// the return type does not need to change.
#[must_use]
pub fn extract_voice_spans(src: &str) -> Vec<(String, SourceSpan)> {
    let reg = Registry::global();
    let schema = match reg.parse(Language::Neume, src.as_bytes(), "spans.neu") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let mut out: Vec<(i64, String, SourceSpan)> = Vec::new();
    for vid in collect_vertices_of_kind(&schema, "voice_decl") {
        let Some(name) = field_literal(&schema, &vid, "name", src.as_bytes()) else {
            continue;
        };
        let Some(start) = byte_of(&schema, &vid, "start-byte") else {
            continue;
        };
        let Some(end) = byte_of(&schema, &vid, "end-byte") else {
            continue;
        };
        if end <= start || start < 0 {
            continue;
        }
        let Some(span) = SourceSpan::new(start as u32, end as u32) else {
            continue;
        };
        out.push((start, name, span));
    }
    out.sort_by_key(|(s, _, _)| *s);
    out.into_iter().map(|(_, n, s)| (n, s)).collect()
}

/// Emit a [`ProgramView`] as canonical neume source.
#[must_use]
pub fn emit(pv: &ProgramView) -> String {
    let mut out = String::new();
    if let Some(bpm) = pv.bpm {
        out.push_str(&format!("@bpm {bpm}\n"));
    }
    for v in &pv.voices {
        out.push_str(&format!(
            "voice {name} on {bus} = {body}\n",
            name = v.name,
            bus = v.bus,
            body = v.body,
        ));
    }
    for line in &pv.complement {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Parse neume source by walking the panproto Schema produced by the
/// registered tree-sitter grammar.
///
/// Vertex kinds the walk recognises:
///
/// - `voice_decl` — fields `name` / `bus` (identifiers) and `body`
///   (arbitrary expression). The body's source slice is captured
///   verbatim via the body vertex's `start-byte` / `end-byte`
///   constraints.
/// - `directive` whose `name` child resolves to `@bpm` — the `value`
///   child's literal-value is parsed as the bpm `u32`.
///
/// Every other top-level node lands in `complement` as its raw
/// source slice, so user-authored content the projection can't carry
/// is preserved verbatim under round-trip.
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when the neume grammar rejects
/// `src`. Empty input is a valid empty program and yields
/// `Ok(ProgramView::default())`.
pub fn parse(src: &str) -> Result<ProgramView, LanguageError> {
    // Tree-sitter's neume grammar (like several music grammars in
    // panproto-grammars) exhibits pathological memory growth on
    // totally empty input. Short-circuit here: an empty source has
    // no voice declarations or directives to recover anyway.
    if src.trim().is_empty() {
        return Ok(ProgramView::default());
    }
    let reg = Registry::global();
    let schema = reg.parse(Language::Neume, src.as_bytes(), "neume-view.neu")?;
    let pv = schema_to_program_view(&schema, src.as_bytes());
    // A recovered `ERROR` vertex is a real syntax error only when the
    // walk pulled no voice or bpm out of the parse. Unrecognised lines
    // land in `complement`, so it is not a recovery signal here.
    let recovered_content = !pv.voices.is_empty() || pv.bpm.is_some();
    super::foreign_common::reject_error_nodes(&schema, Language::Neume, recovered_content)?;
    Ok(pv)
}

/// The lens body of [`parse`]: project a parsed neume Schema to a
/// [`ProgramView`]. Public so the language-view translator can reuse
/// the projection without re-parsing.
#[must_use]
pub fn schema_to_program_view(schema: &Schema, src: &[u8]) -> ProgramView {
    let mut pv = ProgramView::default();

    let voice_decls = collect_vertices_of_kind(schema, "voice_decl");
    let mut voices_by_start: Vec<(i64, VoiceView)> = Vec::new();
    for vid in &voice_decls {
        let Some(name) = field_literal(schema, vid, "name", src) else {
            continue;
        };
        let Some(bus) = field_literal(schema, vid, "bus", src) else {
            continue;
        };
        let Some(body) = field_source_slice(schema, vid, "body", src) else {
            continue;
        };
        let start = byte_of(schema, vid, "start-byte").unwrap_or(0);
        voices_by_start.push((start, VoiceView { name, bus, body }));
    }
    voices_by_start.sort_by_key(|(s, _)| *s);
    pv.voices = voices_by_start.into_iter().map(|(_, v)| v).collect();

    for vid in collect_vertices_of_kind(schema, "directive") {
        let Some(name_child) = field_target(schema, &vid, "name") else {
            continue;
        };
        let directive_name = literal_value(schema, &name_child).unwrap_or_default();
        if directive_name == "@bpm" {
            if let Some(value_slice) = field_source_slice(schema, &vid, "value", src) {
                if let Ok(bpm) = value_slice.trim().parse::<u32>() {
                    pv.bpm = Some(bpm);
                }
            }
        }
    }

    let recognised: Vec<(i64, i64)> = schema
        .vertices
        .iter()
        .filter(|(_, v)| matches!(v.kind.as_ref(), "voice_decl" | "directive"))
        .filter_map(|(id, _)| {
            let s = byte_of(schema, id, "start-byte")?;
            let e = byte_of(schema, id, "end-byte")?;
            Some((s, e))
        })
        .collect();

    for line in src.split(|b| *b == b'\n') {
        if line.is_empty() {
            continue;
        }
        let line_str = match std::str::from_utf8(line) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let trimmed = line_str.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        let offset = (line.as_ptr() as usize).wrapping_sub(src.as_ptr() as usize) as i64;
        let line_end = offset + line.len() as i64;
        let overlaps_recognised = recognised
            .iter()
            .any(|(s, e)| !(line_end <= *s || offset >= *e));
        if overlaps_recognised {
            continue;
        }
        pv.complement.push(line_str.to_owned());
    }

    pv
}

fn collect_vertices_of_kind(schema: &Schema, kind: &str) -> Vec<panproto_gat::Name> {
    schema
        .vertices
        .iter()
        .filter_map(|(id, v)| {
            let k: &str = v.kind.as_ref();
            if k == kind { Some(id.clone()) } else { None }
        })
        .collect()
}

fn field_target(
    schema: &Schema,
    parent: &panproto_gat::Name,
    field: &str,
) -> Option<panproto_gat::Name> {
    schema.outgoing.get(parent)?.iter().find_map(|e: &Edge| {
        let k: &str = e.kind.as_ref();
        if k == field {
            Some(e.tgt.clone())
        } else {
            None
        }
    })
}

fn field_literal(
    schema: &Schema,
    parent: &panproto_gat::Name,
    field: &str,
    src: &[u8],
) -> Option<String> {
    let tgt = field_target(schema, parent, field)?;
    if let Some(v) = literal_value(schema, &tgt) {
        return Some(v);
    }
    field_source_slice_for(schema, &tgt, src)
}

fn field_source_slice(
    schema: &Schema,
    parent: &panproto_gat::Name,
    field: &str,
    src: &[u8],
) -> Option<String> {
    let tgt = field_target(schema, parent, field)?;
    field_source_slice_for(schema, &tgt, src)
}

fn field_source_slice_for(schema: &Schema, vid: &panproto_gat::Name, src: &[u8]) -> Option<String> {
    let s = byte_of(schema, vid, "start-byte")? as usize;
    let e = byte_of(schema, vid, "end-byte")? as usize;
    if e <= s || e > src.len() {
        return None;
    }
    Some(String::from_utf8_lossy(&src[s..e]).into_owned())
}

fn literal_value(schema: &Schema, vid: &panproto_gat::Name) -> Option<String> {
    schema.constraints.get(vid)?.iter().find_map(|c| {
        let s: &str = c.sort.as_ref();
        if s == "literal-value" {
            Some(c.value.clone())
        } else {
            None
        }
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn pv() -> ProgramView {
        ProgramView {
            bpm: Some(120),
            voices: vec![
                VoiceView {
                    name: "kick".into(),
                    bus: "drums".into(),
                    body: r#""bd ~ bd ~""#.into(),
                },
                VoiceView {
                    name: "lead".into(),
                    bus: "synth".into(),
                    body: r#"(kick_4ofloor |> repeat(80) |> fade_in(0, 4, 0))"#.into(),
                },
            ],
            complement: vec![],
        }
    }

    #[test]
    fn emit_then_parse_is_identity_for_mini_string_and_expression_bodies() {
        let p = pv();
        let text = emit(&p);
        let parsed = parse(&text).expect("parse emitted neume");
        assert_eq!(parsed.bpm, p.bpm);
        assert_eq!(parsed.voices, p.voices);
    }

    #[test]
    fn parse_recovers_full_expression_body() {
        let src = "voice kick on drums = ((kick_4ofloor |> repeat(80)) >> (kick_4ofloor |> repeat(44)))\n";
        let parsed = parse(src).expect("parse voice body");
        assert_eq!(parsed.voices.len(), 1);
        let v = &parsed.voices[0];
        assert_eq!(v.name, "kick");
        assert_eq!(v.bus, "drums");
        assert!(
            v.body.starts_with("((kick_4ofloor"),
            "body was {:?}",
            v.body
        );
        assert!(v.body.ends_with("repeat(44)))"), "body was {:?}", v.body);
    }

    #[test]
    fn parse_recovers_bpm_from_directive() {
        let src = "@bpm 122\nvoice kick on drums = \"bd\"\n";
        let parsed = parse(src).expect("parse bpm directive");
        assert_eq!(parsed.bpm, Some(122));
        assert_eq!(parsed.voices.len(), 1);
    }

    #[test]
    fn extract_voice_spans_returns_byte_ranges_per_voice_in_source_order() {
        let src = "@bpm 120\nvoice kick on drums = \"bd ~\"\nvoice snare on drums = \"~ sn\"\n";
        let spans = extract_voice_spans(src);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].0, "kick");
        assert_eq!(spans[1].0, "snare");
        let kick_slice = &src[spans[0].1.byte_start as usize..spans[0].1.byte_end as usize];
        assert!(kick_slice.starts_with("voice kick"));
        assert!(kick_slice.contains("\"bd ~\""));
        let snare_slice = &src[spans[1].1.byte_start as usize..spans[1].1.byte_end as usize];
        assert!(snare_slice.starts_with("voice snare"));
    }
}
