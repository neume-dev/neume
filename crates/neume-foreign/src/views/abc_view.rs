//! Panproto pretty helpers for the ABC score route.

use panproto_schema::{Protocol, SchemaBuilder};

use crate::registry::LanguageError;

pub(crate) fn protocol() -> Protocol {
    Protocol {
        name: "abc".into(),
        schema_theory: "ThAbc".into(),
        instance_theory: "ThAbcInstance".into(),
        ..Protocol::default()
    }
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

pub(crate) fn next_id(counter: &mut usize, prefix: &str) -> String {
    let id = format!("{prefix}_{}", *counter);
    *counter += 1;
    id
}

fn schema_error(error: impl std::fmt::Display) -> LanguageError {
    LanguageError::Parse(format!("schema: {error}"))
}
