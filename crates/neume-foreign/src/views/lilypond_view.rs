//! Panproto pretty helpers for the LilyPond score route.

use panproto_schema::{Protocol, SchemaBuilder};

pub(crate) fn lilypond_protocol() -> Protocol {
    Protocol {
        name: "lilypond".into(),
        schema_theory: "ThLilypond".into(),
        instance_theory: "ThLilypondInstance".into(),
        ..Protocol::default()
    }
}

pub(crate) fn next_id(counter: &mut usize) -> String {
    let id = format!("n{counter}");
    *counter += 1;
    id
}

pub(crate) fn emit_escaped_word(
    builder: SchemaBuilder,
    parent: &str,
    literal: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let id = next_id(counter);
    Ok(builder
        .vertex(&id, "escaped_word", None)
        .map_err(|error| format!("schema: {error}"))?
        .edge(parent, &id, "child_of", None)
        .map_err(|error| format!("schema: {error}"))?
        .constraint(&id, "literal-value", literal))
}

pub(crate) fn emit_symbol(
    builder: SchemaBuilder,
    parent: &str,
    literal: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let id = next_id(counter);
    Ok(builder
        .vertex(&id, "symbol", None)
        .map_err(|error| format!("schema: {error}"))?
        .edge(parent, &id, "child_of", None)
        .map_err(|error| format!("schema: {error}"))?
        .constraint(&id, "literal-value", literal))
}

pub(crate) fn emit_punctuation(
    builder: SchemaBuilder,
    parent: &str,
    literal: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let id = next_id(counter);
    Ok(builder
        .vertex(&id, "punctuation", None)
        .map_err(|error| format!("schema: {error}"))?
        .edge(parent, &id, "child_of", None)
        .map_err(|error| format!("schema: {error}"))?
        .constraint(&id, "literal-value", literal))
}

pub(crate) fn emit_unsigned_integer(
    builder: SchemaBuilder,
    parent: &str,
    literal: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let id = next_id(counter);
    Ok(builder
        .vertex(&id, "unsigned_integer", None)
        .map_err(|error| format!("schema: {error}"))?
        .edge(parent, &id, "child_of", None)
        .map_err(|error| format!("schema: {error}"))?
        .constraint(&id, "literal-value", literal))
}

pub(crate) fn emit_quoted_string(
    builder: SchemaBuilder,
    parent: &str,
    literal: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, String> {
    let string = next_id(counter);
    let fragment = next_id(counter);
    Ok(builder
        .vertex(&string, "string", None)
        .map_err(|error| format!("schema: {error}"))?
        .edge(parent, &string, "child_of", None)
        .map_err(|error| format!("schema: {error}"))?
        .vertex(&fragment, "string_fragment", None)
        .map_err(|error| format!("schema: {error}"))?
        .edge(&string, &fragment, "child_of", None)
        .map_err(|error| format!("schema: {error}"))?
        .constraint(&fragment, "literal-value", literal))
}

pub(super) fn split_label(label: &str) -> (String, String) {
    (label.to_owned(), "drums".to_owned())
}
