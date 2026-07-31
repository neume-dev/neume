//! ABC view over a native, executable notation subset.
//!
//! Every Neume voice becomes one ABC tune with real note and rest tokens.
//! Tune titles carry human-facing voice names. An `N:` structural carrier
//! retains independent bus identity and complement because ABC has no native
//! routing or section concept. Opaque Neume expressions are rejected instead
//! of being disguised as successful translation.

use neume_core::MidiEvent;
use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, Schema, SchemaBuilder, Vertex};

use crate::bridges::abc::abc_tune_to_pattern;
use crate::registry::{Language, LanguageError, Registry};

use super::foreign_common::{ForeignViewSpec, merge_metadata, metadata_from_schema, voice_marker};
use super::native_pattern::{pattern_to_grid, require_native_voices};
use super::{ProgramView, VoiceView};

const METADATA_SPEC: ForeignViewSpec = ForeignViewSpec {
    carrier_vertex_kinds: &["noCommentText"],
    carrier_prefixes: &[],
};

pub(crate) fn protocol() -> Protocol {
    Protocol {
        name: "abc".into(),
        schema_theory: "ThAbc".into(),
        instance_theory: "ThAbcInstance".into(),
        ..Protocol::default()
    }
}

/// Emit a program as real ABC tunes.
///
/// # Errors
///
/// Returns an explicit loss error for opaque expressions or invalid carrier
/// identifiers, and a parse error if schema construction or canonical emission
/// fails.
pub fn emit(program: &ProgramView) -> Result<String, LanguageError> {
    let patterns = require_native_voices(Language::Abc, program)?;
    let mut builder = SchemaBuilder::new(&protocol())
        .vertex("root", "source_file", None)
        .map_err(schema_error)?
        .vertex("file", "file_structure", None)
        .map_err(schema_error)?
        .edge("root", "file", "child_of", None)
        .map_err(schema_error)?;
    let mut counter = 0usize;
    for (index, (voice, pattern)) in program.voices.iter().zip(&patterns).enumerate() {
        builder = emit_tune(
            builder,
            index + 1,
            voice,
            pattern,
            program.bpm,
            (index == 0).then_some(program.complement.as_slice()),
            &mut counter,
        )?;
    }
    let schema = builder.build_abstract().map_err(schema_error)?;
    let policy = LayoutPolicy {
        line_break_after: vec!["|".into()],
        ..LayoutPolicy::default()
    };
    let bytes = Registry::global()
        .inner()
        .pretty_with_protocol("abc", &schema, &policy)
        .map_err(|error| LanguageError::Parse(format!("pretty: {error}")))?;
    String::from_utf8(bytes).map_err(|error| LanguageError::Parse(error.to_string()))
}

fn emit_tune(
    mut builder: SchemaBuilder,
    reference: usize,
    voice: &VoiceView,
    pattern: &neume_core::Pattern<MidiEvent>,
    bpm: Option<u32>,
    complement: Option<&[String]>,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let tune = next_id(counter, "tune");
    let header = next_id(counter, "header");
    let reference_line = next_id(counter, "reference");
    builder = builder
        .vertex(&tune, "tune", None)
        .map_err(schema_error)?
        .edge("file", &tune, "child_of", None)
        .map_err(schema_error)?
        .vertex(&header, "tune_header", None)
        .map_err(schema_error)?
        .edge(&tune, &header, "child_of", None)
        .map_err(schema_error)?
        .vertex(&reference_line, "reference_number_line", None)
        .map_err(schema_error)?
        .edge(&header, &reference_line, "child_of", None)
        .map_err(schema_error)?
        .constraint(
            &reference_line,
            "literal-value",
            &format!("X:{reference}\n"),
        );
    builder = emit_header(builder, &header, "tune_title", "T:", &voice.name, counter)?;
    builder = emit_header(builder, &header, "meter", "M:", "4/4", counter)?;
    let grid = pattern_to_grid(pattern);
    let denominator = (neume_core::ticks::BAR / grid[0].duration_ticks).max(1);
    builder = emit_header(
        builder,
        &header,
        "unit_note_length",
        "L:",
        &format!("1/{denominator}"),
        counter,
    )?;
    if let Some(bpm) = bpm {
        builder = emit_header(
            builder,
            &header,
            "tempo",
            "Q:",
            &format!("1/4={bpm}"),
            counter,
        )?;
    }
    builder = emit_header(
        builder,
        &header,
        "notes",
        "N:",
        &voice_marker(Language::Abc, voice)?,
        counter,
    )?;
    for line in complement.into_iter().flatten() {
        builder = emit_header(
            builder,
            &header,
            "notes",
            "N:",
            &super::foreign_common::complement_marker(Language::Abc, line)?,
            counter,
        )?;
    }
    builder = emit_header(builder, &header, "key", "K:", "C", counter)?;

    let body = next_id(counter, "body");
    builder = builder
        .vertex(&body, "tune_body", None)
        .map_err(schema_error)?
        .edge(&tune, &body, "child_of", None)
        .map_err(schema_error)?;
    for step in grid {
        builder = emit_step(builder, &body, step.event.as_ref(), counter)?;
    }
    let generic_bar = next_id(counter, "generic_bar");
    let bar = next_id(counter, "bar");
    builder = builder
        .vertex(&generic_bar, "generic_bar_line", None)
        .map_err(schema_error)?
        .edge(&body, &generic_bar, "child_of", None)
        .map_err(schema_error)?
        .vertex(&bar, "bar_line", None)
        .map_err(schema_error)?
        .edge(&generic_bar, &bar, "child_of", None)
        .map_err(schema_error)?
        .constraint(&bar, "literal-value", "|");
    Ok(builder)
}

pub(crate) fn emit_header(
    mut builder: SchemaBuilder,
    header: &str,
    type_kind: &str,
    type_literal: &str,
    value: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let line = next_id(counter, "header_line");
    let type_id = next_id(counter, "header_type");
    let text = next_id(counter, "header_text");
    builder = builder
        .vertex(&line, "tune_header_info_line", None)
        .map_err(schema_error)?
        .edge(header, &line, "child_of", None)
        .map_err(schema_error)?
        .vertex(&type_id, type_kind, None)
        .map_err(schema_error)?
        .edge(&line, &type_id, "type", None)
        .map_err(schema_error)?
        .constraint(&type_id, "literal-value", type_literal)
        .vertex(&text, "noCommentText", None)
        .map_err(schema_error)?
        .edge(&line, &text, "child_of", None)
        .map_err(schema_error)?
        .constraint(&text, "literal-value", value);
    Ok(builder)
}

fn emit_step(
    mut builder: SchemaBuilder,
    body: &str,
    event: Option<&MidiEvent>,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let construct = next_id(counter, "construct");
    let note = next_id(counter, "note");
    builder = builder
        .vertex(&construct, "note_construct", None)
        .map_err(schema_error)?
        .edge(body, &construct, "child_of", None)
        .map_err(schema_error)?
        .vertex(&note, "note", None)
        .map_err(schema_error)?
        .edge(&construct, &note, "child_of", None)
        .map_err(schema_error)?;
    let Some(event) = event else {
        let rest = next_id(counter, "rest");
        return builder
            .vertex(&rest, "rest", None)
            .map_err(schema_error)?
            .edge(&note, &rest, "child_of", None)
            .map_err(schema_error)
            .map(|builder| builder.constraint(&rest, "literal-value", "z"));
    };
    let (alteration, letter, octave) = midi_to_abc(event.pitch());
    if let Some(alteration) = alteration {
        let id = next_id(counter, "alteration");
        builder = builder
            .vertex(&id, "alteration", None)
            .map_err(schema_error)?
            .edge(&note, &id, "child_of", None)
            .map_err(schema_error)?
            .constraint(&id, "literal-value", alteration);
    }
    let letter_id = next_id(counter, "letter");
    builder = builder
        .vertex(&letter_id, "note_letter", None)
        .map_err(schema_error)?
        .edge(&note, &letter_id, "child_of", None)
        .map_err(schema_error)?
        .constraint(&letter_id, "literal-value", &letter.to_string());
    if !octave.is_empty() {
        let octave_id = next_id(counter, "octave");
        builder = builder
            .vertex(&octave_id, "octave", None)
            .map_err(schema_error)?
            .edge(&note, &octave_id, "child_of", None)
            .map_err(schema_error)?
            .constraint(&octave_id, "literal-value", &octave);
    }
    Ok(builder)
}

pub(crate) fn midi_to_abc(pitch: u8) -> (Option<&'static str>, char, String) {
    let (letter, alteration) = match pitch % 12 {
        0 => ('C', None),
        1 => ('C', Some("^")),
        2 => ('D', None),
        3 => ('D', Some("^")),
        4 => ('E', None),
        5 => ('F', None),
        6 => ('F', Some("^")),
        7 => ('G', None),
        8 => ('G', Some("^")),
        9 => ('A', None),
        10 => ('A', Some("^")),
        11 => ('B', None),
        _ => unreachable!(),
    };
    let octave = i16::from(pitch) / 12 - 4;
    if octave >= 1 {
        (
            alteration,
            letter.to_ascii_lowercase(),
            "'".repeat((octave - 1) as usize),
        )
    } else {
        (alteration, letter, ",".repeat((-octave) as usize))
    }
}

/// Parse real ABC tunes into the shared program view.
///
/// # Errors
///
/// Returns a parse error when the grammar rejects the source or a tune cannot
/// be projected into the native note subset.
pub fn parse(source: &str) -> Result<ProgramView, LanguageError> {
    if source.trim().is_empty() {
        return Ok(ProgramView::default());
    }
    let schema = Registry::global().parse(Language::Abc, source.as_bytes(), "view.abc")?;
    let metadata = metadata_from_schema(&schema, source.as_bytes(), &METADATA_SPEC)?;
    let mut tunes = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "tune")
        .collect::<Vec<_>>();
    tunes.sort_by_key(|vertex| start_byte(&schema, vertex.id.as_ref()).unwrap_or(i64::MAX));
    let mut voices = Vec::new();
    let mut bpm = None;
    for (index, tune) in tunes.into_iter().enumerate() {
        let fields = tune_fields(&schema, tune);
        let name = fields
            .iter()
            .find_map(|(kind, value)| (kind == "tune_title").then(|| value.trim().to_owned()))
            .unwrap_or_else(|| format!("voice_{}", index + 1));
        let bus = metadata
            .voices
            .iter()
            .find(|identity| identity.name == name)
            .map_or_else(|| "synth".to_owned(), |identity| identity.bus.clone());
        if bpm.is_none() {
            bpm = fields.iter().find_map(|(kind, value)| {
                (kind == "tempo")
                    .then(|| value.rsplit('=').next()?.trim().parse::<u32>().ok())
                    .flatten()
            });
        }
        let pattern = abc_tune_to_pattern(&schema, tune.id.as_ref())
            .map_err(|error| LanguageError::Parse(error.to_string()))?;
        voices.push(VoiceView {
            name,
            bus: bus.clone(),
            body: super::native_pattern::events_to_body(pattern.events().to_vec(), &bus),
        });
    }
    super::foreign_common::reject_error_nodes(&schema, Language::Abc, !voices.is_empty())?;
    let native = ProgramView {
        bpm,
        voices,
        complement: Vec::new(),
    };
    merge_metadata(Language::Abc, native, metadata, true, true)
}

fn tune_fields(schema: &Schema, tune: &Vertex) -> Vec<(String, String)> {
    descendants(schema, tune.id.as_ref())
        .into_iter()
        .filter(|vertex| vertex.kind.as_ref() == "tune_header_info_line")
        .filter_map(|line| {
            let children = children(schema, line.id.as_ref());
            let kind = children
                .iter()
                .find(|child| child.kind.as_ref() != "noCommentText")?
                .kind
                .to_string();
            let value = children
                .iter()
                .find(|child| child.kind.as_ref() == "noCommentText")
                .and_then(|child| literal(schema, child.id.as_ref()))?;
            Some((kind, value))
        })
        .collect()
}

fn descendants<'a>(schema: &'a Schema, root: &str) -> Vec<&'a Vertex> {
    let mut output = Vec::new();
    let mut stack = vec![panproto_gat::Name::from(root)];
    let mut seen = std::collections::HashSet::new();
    while let Some(parent) = stack.pop() {
        for edge in schema.outgoing.get(&parent).into_iter().flatten() {
            if seen.insert(edge.tgt.clone())
                && let Some(vertex) = schema.vertices.get(&edge.tgt)
            {
                output.push(vertex);
                stack.push(edge.tgt.clone());
            }
        }
    }
    output
}

fn children<'a>(schema: &'a Schema, parent: &str) -> Vec<&'a Vertex> {
    schema
        .outgoing
        .get(&panproto_gat::Name::from(parent))
        .into_iter()
        .flatten()
        .filter_map(|edge| schema.vertices.get(&edge.tgt))
        .collect()
}

fn literal(schema: &Schema, vertex: &str) -> Option<String> {
    schema
        .constraints
        .get(&panproto_gat::Name::from(vertex))?
        .iter()
        .find(|constraint| constraint.sort.as_ref() == "literal-value")
        .map(|constraint| constraint.value.clone())
}

fn start_byte(schema: &Schema, vertex: &str) -> Option<i64> {
    schema
        .constraints
        .get(&panproto_gat::Name::from(vertex))?
        .iter()
        .find(|constraint| constraint.sort.as_ref() == "start-byte")?
        .value
        .parse()
        .ok()
}

pub(crate) fn next_id(counter: &mut usize, prefix: &str) -> String {
    let id = format!("{prefix}_{}", *counter);
    *counter += 1;
    id
}

fn schema_error(error: impl std::fmt::Display) -> LanguageError {
    LanguageError::Parse(format!("schema: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ProgramView {
        ProgramView {
            bpm: Some(96),
            voices: vec![
                VoiceView {
                    name: "bass".into(),
                    bus: "synth".into(),
                    body: "\"c2 ~ e2 g2\"".into(),
                },
                VoiceView {
                    name: "drums".into(),
                    bus: "drums".into(),
                    body: "\"bd ~ sn ~\"".into(),
                },
            ],
            complement: vec![],
        }
    }

    #[test]
    fn native_abc_contains_notes_and_round_trips() {
        let source = emit(&sample()).expect("emit ABC");
        assert!(source.contains('C'));
        assert!(source.contains('z'));
        assert_eq!(parse(&source).expect("parse ABC"), sample());
    }

    #[test]
    fn opaque_expression_is_not_claimed_as_translation() {
        let mut program = sample();
        program.voices[0].body = "motif |> repeat(4)".into();
        assert!(matches!(
            emit(&program),
            Err(LanguageError::UnencodableComplement {
                language: Language::Abc,
                ..
            })
        ));
    }
}
