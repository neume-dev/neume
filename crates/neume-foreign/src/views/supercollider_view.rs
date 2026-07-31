//! SuperCollider view over executable `Pdef` and `Pbind` structures.
//!
//! The bridge emits tempo and event streams as native SuperCollider code and
//! reconstructs the music from those structures. Grammar-parsed comments
//! retain lens identity and complement only. They never supply event bodies.

use neume_core::MidiEvent;
use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, Schema, SchemaBuilder, Vertex};

use crate::registry::{Language, LanguageError, Registry};

use super::foreign_common::{
    ForeignViewSpec, complement_marker, merge_metadata, metadata_from_schema, voice_marker,
};
use super::native_pattern::{
    beats_to_ticks, events_to_body, pattern_to_grid, require_native_voices, ticks_to_beats,
};
use super::{ProgramView, VoiceView};

const METADATA_SPEC: ForeignViewSpec = ForeignViewSpec {
    carrier_vertex_kinds: &["line_comment"],
    carrier_prefixes: &["//"],
};

fn protocol() -> Protocol {
    Protocol {
        name: "supercollider".into(),
        schema_theory: "ThSupercollider".into(),
        instance_theory: "ThSupercolliderInstance".into(),
        ..Protocol::default()
    }
}

/// Emit executable SuperCollider patterns.
///
/// # Errors
///
/// Returns an explicit loss error for opaque expressions or identifiers that
/// cannot be represented as SuperCollider symbols.
pub fn emit(program: &ProgramView) -> Result<String, LanguageError> {
    let patterns = require_native_voices(Language::SuperCollider, program)?;
    for voice in &program.voices {
        require_symbol(&voice.name)?;
        require_symbol(&voice.bus)?;
    }
    let mut builder = SchemaBuilder::new(&protocol())
        .vertex("root", "source_file", None)
        .map_err(schema_error)?;
    let mut counter = 0usize;
    if let Some(bpm) = program.bpm {
        let tempo = emit_tempo(&mut builder, bpm, &mut counter)?;
        builder = builder
            .edge("root", &tempo, "child_of", None)
            .map_err(schema_error)?;
    }
    for (voice, pattern) in program.voices.iter().zip(&patterns) {
        builder = emit_comment(
            builder,
            &voice_marker(Language::SuperCollider, voice)?,
            &mut counter,
        )?;
        let call = emit_voice(&mut builder, voice, pattern, &mut counter)?;
        builder = builder
            .edge("root", &call, "child_of", None)
            .map_err(schema_error)?;
    }
    for line in &program.complement {
        builder = emit_comment(
            builder,
            &complement_marker(Language::SuperCollider, line)?,
            &mut counter,
        )?;
    }
    let schema = builder.build_abstract().map_err(schema_error)?;
    let bytes = Registry::global()
        .inner()
        .pretty_with_protocol("supercollider", &schema, &LayoutPolicy::default())
        .map_err(|error| LanguageError::Parse(format!("pretty: {error}")))?;
    String::from_utf8(bytes).map_err(|error| LanguageError::Parse(error.to_string()))
}

fn emit_comment(
    builder: SchemaBuilder,
    payload: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let comment = next_id(counter, "metadata");
    builder
        .vertex(&comment, "line_comment", None)
        .map_err(schema_error)?
        .edge("root", &comment, "child_of", None)
        .map_err(schema_error)
        .map(|builder| builder.constraint(&comment, "literal-value", &format!("// {payload}\n")))
}

fn emit_tempo(
    builder: &mut SchemaBuilder,
    bpm: u32,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let class = class_vertex(builder, "TempoClock", counter)?;
    let default = method_call(builder, &class, "default", counter)?;
    let tempo = method_call(builder, &default, "tempo", counter)?;
    let value = number_literal(builder, f64::from(bpm) / 60.0, counter)?;
    let binary = next_id(counter, "binary");
    take(builder, |builder| {
        builder
            .vertex(&binary, "binary_expression", None)
            .map_err(schema_error)?
            .edge(&binary, &tempo, "left", None)
            .map_err(schema_error)?
            .edge(&binary, &value, "right", None)
            .map_err(schema_error)
            .map(|builder| builder.constraint(&binary, "field:operator", "="))
    })?;
    Ok(binary)
}

fn emit_voice(
    builder: &mut SchemaBuilder,
    voice: &VoiceView,
    pattern: &neume_core::Pattern<MidiEvent>,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let grid = pattern_to_grid(pattern);
    let mut durations = Vec::with_capacity(grid.len());
    let mut pitches = Vec::with_capacity(grid.len());
    for step in grid {
        let beats = ticks_to_beats(step.duration_ticks);
        if let Some(event) = step.event {
            durations.push(number_literal(builder, beats, counter)?);
            pitches.push(number_literal(builder, f64::from(event.pitch()), counter)?);
        } else {
            let duration = number_literal(builder, beats, counter)?;
            durations.push(class_call(builder, "Rest", &[duration], counter)?);
            pitches.push(number_literal(builder, 60.0, counter)?);
        }
    }
    let duration_sequence = pseq(builder, &durations, counter)?;
    let pitch_sequence = pseq(builder, &pitches, counter)?;
    let args = vec![
        symbol_literal(builder, "dur", counter)?,
        duration_sequence,
        symbol_literal(builder, "midinote", counter)?,
        pitch_sequence,
        symbol_literal(builder, "amp", counter)?,
        number_literal(builder, 0.2, counter)?,
        symbol_literal(builder, "neumeBus", counter)?,
        symbol_literal(builder, &voice.bus, counter)?,
    ];
    let pbind = class_call(builder, "Pbind", &args, counter)?;
    let name = symbol_literal(builder, &voice.name, counter)?;
    let pdef = class_call(builder, "Pdef", &[name, pbind], counter)?;
    method_call(builder, &pdef, "play", counter)
}

fn pseq(
    builder: &mut SchemaBuilder,
    values: &[String],
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let collection = next_id(counter, "collection");
    take(builder, |builder| {
        let mut builder = builder
            .vertex(&collection, "collection", None)
            .map_err(schema_error)?;
        for value in values {
            builder = builder
                .edge(&collection, value, "child_of", None)
                .map_err(schema_error)?;
        }
        Ok::<SchemaBuilder, LanguageError>(builder)
    })?;
    let infinity = builtin_variable(builder, "inf", counter)?;
    class_call(builder, "Pseq", &[collection, infinity], counter)
}

fn class_call(
    builder: &mut SchemaBuilder,
    class_name: &str,
    arguments: &[String],
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let class = class_vertex(builder, class_name, counter)?;
    let list = next_id(counter, "arguments");
    take(builder, |builder| {
        let mut builder = builder
            .vertex(&list, "parameter_call_list", None)
            .map_err(schema_error)?;
        for argument in arguments {
            let wrapper = next_id(counter, "argument");
            builder = builder
                .vertex(&wrapper, "unnamed_argument", None)
                .map_err(schema_error)?
                .edge(&list, &wrapper, "child_of", None)
                .map_err(schema_error)?
                .edge(&wrapper, argument, "child_of", None)
                .map_err(schema_error)?;
        }
        Ok::<SchemaBuilder, LanguageError>(builder)
    })?;
    let call = next_id(counter, "call");
    take(builder, |builder| {
        builder
            .vertex(&call, "function_call", None)
            .map_err(schema_error)?
            .edge(&call, &class, "receiver", None)
            .map_err(schema_error)?
            .edge(&call, &list, "arguments", None)
            .map_err(schema_error)
    })?;
    Ok(call)
}

fn method_call(
    builder: &mut SchemaBuilder,
    receiver: &str,
    name: &str,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let identifier = identifier_vertex(builder, name, counter)?;
    let call = next_id(counter, "method");
    take(builder, |builder| {
        builder
            .vertex(&call, "function_call", None)
            .map_err(schema_error)?
            .edge(&call, receiver, "receiver", None)
            .map_err(schema_error)?
            .edge(&call, &identifier, "name", None)
            .map_err(schema_error)
    })?;
    Ok(call)
}

fn class_vertex(
    builder: &mut SchemaBuilder,
    value: &str,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    leaf(builder, "class", value, counter)
}

fn identifier_vertex(
    builder: &mut SchemaBuilder,
    value: &str,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    leaf(builder, "identifier", value, counter)
}

fn builtin_variable(
    builder: &mut SchemaBuilder,
    value: &str,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let builtin = leaf(builder, "builtin_var", value, counter)?;
    let variable = next_id(counter, "variable");
    take(builder, |builder| {
        builder
            .vertex(&variable, "variable", None)
            .map_err(schema_error)?
            .edge(&variable, &builtin, "child_of", None)
            .map_err(schema_error)
    })?;
    Ok(variable)
}

fn symbol_literal(
    builder: &mut SchemaBuilder,
    value: &str,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let symbol = leaf(builder, "symbol", &format!("\\{value}"), counter)?;
    let literal = next_id(counter, "literal");
    take(builder, |builder| {
        builder
            .vertex(&literal, "literal", None)
            .map_err(schema_error)?
            .edge(&literal, &symbol, "child_of", None)
            .map_err(schema_error)
    })?;
    Ok(literal)
}

fn number_literal(
    builder: &mut SchemaBuilder,
    value: f64,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let value = if value.fract().abs() < f64::EPSILON {
        format!("{value:.0}")
    } else {
        let mut value = format!("{value:.6}");
        while value.ends_with('0') {
            value.pop();
        }
        value
    };
    let scalar_kind = if value.contains('.') {
        "float"
    } else {
        "integer"
    };
    let scalar = leaf(builder, scalar_kind, &value, counter)?;
    let number = next_id(counter, "number");
    let literal = next_id(counter, "literal");
    take(builder, |builder| {
        builder
            .vertex(&number, "number", None)
            .map_err(schema_error)?
            .edge(&number, &scalar, "child_of", None)
            .map_err(schema_error)?
            .vertex(&literal, "literal", None)
            .map_err(schema_error)?
            .edge(&literal, &number, "child_of", None)
            .map_err(schema_error)
    })?;
    Ok(literal)
}

fn leaf(
    builder: &mut SchemaBuilder,
    kind: &str,
    value: &str,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let id = next_id(counter, kind);
    take(builder, |builder| {
        builder
            .vertex(&id, kind, None)
            .map_err(schema_error)
            .map(|builder| builder.constraint(&id, "literal-value", value))
    })?;
    Ok(id)
}

/// Parse native SuperCollider `Pdef` and `Pbind` event streams.
///
/// # Errors
///
/// Returns a parse error when source is outside the supported executable
/// subset rather than silently producing an empty program.
pub fn parse(source: &str) -> Result<ProgramView, LanguageError> {
    if source.trim().is_empty() {
        return Ok(ProgramView::default());
    }
    let schema =
        Registry::global().parse(Language::SuperCollider, source.as_bytes(), "view.scd")?;
    let bpm = extract_tempo(&schema);
    let mut pdefs = calls_named(&schema, "Pdef");
    pdefs.sort_by_key(|call| start_byte(&schema, call.id.as_ref()).unwrap_or(i64::MAX));
    let mut voices = Vec::new();
    for pdef in pdefs {
        let args = call_arguments(&schema, pdef);
        if args.len() < 2 {
            continue;
        }
        let Some(name) = symbol_value(&schema, args[0]) else {
            continue;
        };
        let Some(pbind) = descendant_call_named(&schema, args[1], "Pbind") else {
            continue;
        };
        let entries = pbind_entries(&schema, pbind);
        let bus = entries
            .get("neumeBus")
            .and_then(|value| symbol_value(&schema, value))
            .unwrap_or_else(|| "synth".to_owned());
        let durations = entries
            .get("dur")
            .and_then(|value| pseq_values(&schema, value))
            .ok_or_else(|| LanguageError::Parse(format!("Pdef `{name}` has no Pseq duration")))?;
        let pitches = entries
            .get("midinote")
            .and_then(|value| pseq_values(&schema, value))
            .ok_or_else(|| LanguageError::Parse(format!("Pdef `{name}` has no Pseq midinote")))?;
        let mut events = Vec::new();
        let mut cursor = 0;
        for (index, duration) in durations.iter().enumerate() {
            let (beats, rest) = numeric_or_rest(&schema, duration).ok_or_else(|| {
                LanguageError::Parse(format!("Pdef `{name}` has a nonnumeric duration"))
            })?;
            let ticks = beats_to_ticks(beats).max(1);
            if !rest {
                let pitch = pitches
                    .get(index)
                    .and_then(|value| numeric_value(&schema, value))
                    .ok_or_else(|| {
                        LanguageError::Parse(format!(
                            "Pdef `{name}` has no pitch for event {index}"
                        ))
                    })?;
                events.push(
                    MidiEvent::new(
                        cursor,
                        ticks,
                        pitch.round().clamp(0.0, 127.0) as u8,
                        100,
                        if is_percussive(&bus) { 9 } else { 0 },
                    )
                    .map_err(|error| LanguageError::Parse(error.to_string()))?,
                );
            }
            cursor += ticks;
        }
        voices.push(VoiceView {
            name,
            bus: bus.clone(),
            body: events_to_body(events, &bus),
        });
    }
    if voices.is_empty() {
        return Err(LanguageError::UnencodableComplement {
            language: Language::SuperCollider,
            detail: "source contains no supported Pdef(Pbind(...)) event stream".to_owned(),
        });
    }
    super::foreign_common::reject_error_nodes(
        &schema,
        Language::SuperCollider,
        !voices.is_empty(),
    )?;
    let native = ProgramView {
        bpm,
        voices,
        complement: Vec::new(),
    };
    let metadata = metadata_from_schema(&schema, source.as_bytes(), &METADATA_SPEC)?;
    merge_metadata(Language::SuperCollider, native, metadata, true, true)
}

fn extract_tempo(schema: &Schema) -> Option<u32> {
    schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "binary_expression")
        .find_map(|binary| {
            let left = edge_target(schema, binary, "left")?;
            let names = descendants(schema, left.id.as_ref())
                .into_iter()
                .filter_map(|vertex| literal(schema, vertex.id.as_ref()))
                .collect::<Vec<_>>();
            (names.iter().any(|name| name.trim() == "TempoClock")
                && names.iter().any(|name| name.trim() == "tempo"))
            .then(|| {
                let right = edge_target(schema, binary, "right")?;
                numeric_value(schema, right).map(|tempo| (tempo * 60.0).round() as u32)
            })
            .flatten()
        })
}

fn pbind_entries<'a>(
    schema: &'a Schema,
    pbind: &'a Vertex,
) -> std::collections::BTreeMap<String, &'a Vertex> {
    let args = call_arguments(schema, pbind);
    let mut entries = std::collections::BTreeMap::new();
    for pair in args.chunks_exact(2) {
        if let Some(key) = symbol_value(schema, pair[0]) {
            entries.insert(key, pair[1]);
        }
    }
    entries
}

fn pseq_values<'a>(schema: &'a Schema, root: &'a Vertex) -> Option<Vec<&'a Vertex>> {
    let call = descendant_call_named(schema, root, "Pseq")?;
    let args = call_arguments(schema, call);
    let collection = args
        .first()
        .and_then(|arg| descendant_of_kind(schema, arg, "collection"))?;
    Some(ordered_children(schema, collection.id.as_ref()))
}

fn numeric_or_rest(schema: &Schema, vertex: &Vertex) -> Option<(f64, bool)> {
    if let Some(call) = descendant_call_named(schema, vertex, "Rest") {
        let value = call_arguments(schema, call)
            .first()
            .and_then(|arg| numeric_value(schema, arg))?;
        return Some((value, true));
    }
    numeric_value(schema, vertex).map(|value| (value, false))
}

fn numeric_value(schema: &Schema, root: &Vertex) -> Option<f64> {
    std::iter::once(root)
        .chain(descendants(schema, root.id.as_ref()))
        .find_map(|vertex| {
            matches!(vertex.kind.as_ref(), "integer" | "float")
                .then(|| literal(schema, vertex.id.as_ref())?.trim().parse().ok())
                .flatten()
        })
}

fn symbol_value(schema: &Schema, root: &Vertex) -> Option<String> {
    std::iter::once(root)
        .chain(descendants(schema, root.id.as_ref()))
        .find(|vertex| vertex.kind.as_ref() == "symbol")
        .and_then(|vertex| literal(schema, vertex.id.as_ref()))
        .map(|value| value.trim().trim_start_matches('\\').to_owned())
}

fn calls_named<'a>(schema: &'a Schema, name: &str) -> Vec<&'a Vertex> {
    schema
        .vertices
        .values()
        .filter(|vertex| call_name(schema, vertex).as_deref() == Some(name))
        .collect()
}

fn descendant_call_named<'a>(
    schema: &'a Schema,
    root: &'a Vertex,
    name: &str,
) -> Option<&'a Vertex> {
    std::iter::once(root)
        .chain(descendants(schema, root.id.as_ref()))
        .find(|vertex| call_name(schema, vertex).as_deref() == Some(name))
}

fn call_name(schema: &Schema, vertex: &Vertex) -> Option<String> {
    if vertex.kind.as_ref() != "function_call" {
        return None;
    }
    edge_target(schema, vertex, "receiver")
        .filter(|receiver| receiver.kind.as_ref() == "class")
        .and_then(|receiver| literal(schema, receiver.id.as_ref()))
        .map(|value| value.trim().to_owned())
}

fn call_arguments<'a>(schema: &'a Schema, call: &'a Vertex) -> Vec<&'a Vertex> {
    edge_target(schema, call, "arguments")
        .map(|list| {
            ordered_children(schema, list.id.as_ref())
                .into_iter()
                .filter_map(|wrapper| {
                    ordered_children(schema, wrapper.id.as_ref())
                        .first()
                        .copied()
                })
                .collect()
        })
        .unwrap_or_default()
}

fn descendant_of_kind<'a>(schema: &'a Schema, root: &'a Vertex, kind: &str) -> Option<&'a Vertex> {
    std::iter::once(root)
        .chain(descendants(schema, root.id.as_ref()))
        .find(|vertex| vertex.kind.as_ref() == kind)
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

fn ordered_children<'a>(schema: &'a Schema, parent: &str) -> Vec<&'a Vertex> {
    let mut output = schema
        .outgoing
        .get(&panproto_gat::Name::from(parent))
        .into_iter()
        .flatten()
        .filter(|edge| edge.kind.as_ref() == "child_of")
        .filter_map(|edge| schema.vertices.get(&edge.tgt))
        .collect::<Vec<_>>();
    output.sort_by_key(|vertex| start_byte(schema, vertex.id.as_ref()).unwrap_or(i64::MAX));
    output
}

fn edge_target<'a>(schema: &'a Schema, source: &'a Vertex, kind: &str) -> Option<&'a Vertex> {
    schema
        .outgoing
        .get(&source.id)?
        .iter()
        .find(|edge| edge.kind.as_ref() == kind)
        .and_then(|edge| schema.vertices.get(&edge.tgt))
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

fn require_symbol(value: &str) -> Result<(), LanguageError> {
    let mut chars = value.chars();
    let valid = chars
        .next()
        .is_some_and(|ch| ch == '_' || ch.is_ascii_alphabetic())
        && chars.all(|ch| ch == '_' || ch.is_ascii_alphanumeric());
    if valid {
        Ok(())
    } else {
        Err(LanguageError::UnencodableComplement {
            language: Language::SuperCollider,
            detail: format!("`{value}` is not a valid unquoted SuperCollider symbol"),
        })
    }
}

fn is_percussive(bus: &str) -> bool {
    let bus = bus.to_ascii_lowercase();
    bus.contains("drum") || bus.contains("perc") || bus.contains("beat") || bus.contains("kit")
}

fn take<T>(
    builder: &mut SchemaBuilder,
    apply: impl FnOnce(SchemaBuilder) -> Result<SchemaBuilder, T>,
) -> Result<(), T> {
    let placeholder = SchemaBuilder::new(&protocol());
    let current = std::mem::replace(builder, placeholder);
    *builder = apply(current)?;
    Ok(())
}

fn next_id(counter: &mut usize, prefix: &str) -> String {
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
            bpm: Some(120),
            voices: vec![VoiceView {
                name: "bass".into(),
                bus: "synth".into(),
                body: "\"c2 ~ e2 g2\"".into(),
            }],
            complement: vec![],
        }
    }

    #[test]
    fn emits_native_pbind_and_round_trips_native_edits() {
        let source = emit(&sample()).expect("emit SuperCollider");
        assert!(source.contains("Pdef"));
        assert!(source.contains("Pbind"));
        assert!(source.contains("midinote"));
        assert!(source.contains("// @neume voice bass on synth"));
        assert_eq!(parse(&source).expect("parse SuperCollider"), sample());
        let edited = source.replacen("36", "38", 1);
        let parsed = parse(&edited).expect("parse edited SuperCollider");
        assert_eq!(parsed.voices[0].body, "\"d2 ~ e2 g2\"");
    }

    #[test]
    fn arbitrary_synthdef_is_not_misreported_as_a_program_translation() {
        let source = "SynthDef(\\glass, { SinOsc.ar(440) }).add;";
        assert!(matches!(
            parse(source),
            Err(LanguageError::UnencodableComplement {
                language: Language::SuperCollider,
                ..
            })
        ));
    }
}
