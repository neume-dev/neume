//! Csound view over executable instruments and score events.
//!
//! Each voice receives a human-named native oscillator instrument and each
//! note becomes an `i` score statement. Grammar-parsed comments retain lens
//! bus identity and complement while score events remain the musical source.

use neume_core::MidiEvent;
use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, Schema, SchemaBuilder, Vertex};

use crate::registry::{Language, LanguageError, Registry};

use super::foreign_common::{
    ForeignViewSpec, complement_marker, merge_metadata, metadata_from_schema, voice_marker,
};
use super::native_pattern::{
    beats_to_ticks, events_to_body, require_native_voices, ticks_to_beats,
};
use super::{ProgramView, VoiceView};

const METADATA_SPEC: ForeignViewSpec = ForeignViewSpec {
    carrier_vertex_kinds: &["comment"],
    carrier_prefixes: &[";"],
};

fn protocol() -> Protocol {
    Protocol {
        name: "csound".into(),
        schema_theory: "ThCsound".into(),
        instance_theory: "ThCsoundInstance".into(),
        ..Protocol::default()
    }
}

/// Emit a complete executable Csound document.
///
/// # Errors
///
/// Returns an explicit loss error for opaque expressions or invalid carrier
/// identifiers, and a parse error for schema or pretty-print failures.
pub fn emit(program: &ProgramView) -> Result<String, LanguageError> {
    let patterns = require_native_voices(Language::Csound, program)?;
    let mut builder = SchemaBuilder::new(&protocol())
        .vertex("root", "source_file", None)
        .map_err(schema_error)?
        .vertex("csd", "csd_file", None)
        .map_err(schema_error)?
        .edge("root", "csd", "child_of", None)
        .map_err(schema_error)?;
    let mut counter = 0usize;
    builder = leaf_under(
        builder,
        "csd",
        "tag_synthesizer_start",
        "<CsoundSynthesizer>",
        &mut counter,
    )?;

    let instruments_element = next_id(&mut counter, "element");
    let instruments_block = next_id(&mut counter, "instruments");
    let orchestra = next_id(&mut counter, "orchestra");
    builder = builder
        .vertex(&instruments_element, "csd_element", None)
        .map_err(schema_error)?
        .edge("csd", &instruments_element, "child_of", None)
        .map_err(schema_error)?
        .vertex(&instruments_block, "instruments_block", None)
        .map_err(schema_error)?
        .edge(&instruments_element, &instruments_block, "child_of", None)
        .map_err(schema_error)?;
    builder = leaf_under(
        builder,
        &instruments_block,
        "tag_instruments_start",
        "<CsInstruments>",
        &mut counter,
    )?;
    builder = builder
        .vertex(&orchestra, "orchestra_file", None)
        .map_err(schema_error)?
        .edge(&instruments_block, &orchestra, "child_of", None)
        .map_err(schema_error)?;
    for voice in &program.voices {
        builder = emit_instrument(builder, &orchestra, &instrument_name(voice)?, &mut counter)?;
    }
    builder = leaf_under(
        builder,
        &instruments_block,
        "tag_instruments_end",
        "</CsInstruments>",
        &mut counter,
    )?;

    let score_element = next_id(&mut counter, "element");
    let score = next_id(&mut counter, "score");
    builder = builder
        .vertex(&score_element, "csd_element", None)
        .map_err(schema_error)?
        .edge("csd", &score_element, "child_of", None)
        .map_err(schema_error)?
        .vertex(&score, "score_block", None)
        .map_err(schema_error)?
        .edge(&score_element, &score, "child_of", None)
        .map_err(schema_error)?;
    for voice in &program.voices {
        builder = emit_comment(
            builder,
            &score,
            &voice_marker(Language::Csound, voice)?,
            &mut counter,
        )?;
    }
    for line in &program.complement {
        builder = emit_comment(
            builder,
            &score,
            &complement_marker(Language::Csound, line)?,
            &mut counter,
        )?;
    }
    builder = leaf_under(
        builder,
        &score,
        "tag_score_start",
        "<CsScore>",
        &mut counter,
    )?;
    if let Some(bpm) = program.bpm {
        builder = emit_tempo(builder, &score, bpm, &mut counter)?;
    }
    for (voice, pattern) in program.voices.iter().zip(&patterns) {
        let instrument = instrument_name(voice)?;
        for event in pattern.events() {
            builder = emit_score_event(builder, &score, &instrument, event, &mut counter)?;
        }
    }
    builder = leaf_under(
        builder,
        &score,
        "tag_score_end",
        "\n</CsScore>",
        &mut counter,
    )?;
    builder = leaf_under(
        builder,
        "csd",
        "tag_synthesizer_end",
        "</CsoundSynthesizer>",
        &mut counter,
    )?;
    let schema = builder.build_abstract().map_err(schema_error)?;
    let policy = LayoutPolicy {
        line_break_after: vec![
            "<CsoundSynthesizer>".into(),
            "<CsInstruments>".into(),
            "endin".into(),
            "</CsInstruments>".into(),
            "<CsScore>".into(),
            "</CsScore>".into(),
            "</CsoundSynthesizer>".into(),
        ],
        ..LayoutPolicy::default()
    };
    let bytes = Registry::global()
        .inner()
        .pretty_with_protocol("csound", &schema, &policy)
        .map_err(|error| LanguageError::Parse(format!("pretty: {error}")))?;
    String::from_utf8(bytes).map_err(|error| LanguageError::Parse(error.to_string()))
}

fn emit_comment(
    builder: SchemaBuilder,
    parent: &str,
    payload: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let comment = next_id(counter, "metadata");
    builder
        .vertex(&comment, "comment", None)
        .map_err(schema_error)?
        .edge(parent, &comment, "child_of", None)
        .map_err(schema_error)
        .map(|builder| builder.constraint(&comment, "literal-value", &format!("; {payload}\n")))
}

fn emit_instrument(
    mut builder: SchemaBuilder,
    orchestra: &str,
    instrument: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let statement = next_id(counter, "orchestra_statement");
    let definition = next_id(counter, "instrument");
    let name = leaf(&mut builder, "identifier", instrument, counter)?;
    builder = builder
        .vertex(&statement, "orchestra_statement", None)
        .map_err(schema_error)?
        .edge(orchestra, &statement, "child_of", None)
        .map_err(schema_error)?
        .vertex(&definition, "instrument_definition", None)
        .map_err(schema_error)?
        .edge(&statement, &definition, "child_of", None)
        .map_err(schema_error)?
        .edge(&definition, &name, "name", None)
        .map_err(schema_error)?;

    let amplitude = leaf(&mut builder, "pfield", "p5", counter)?;
    let pitch = leaf(&mut builder, "pfield", "p4", counter)?;
    let cps = function_call(&mut builder, "cpsmidinn", &[pitch], counter)?;
    let oscillator = function_call(&mut builder, "oscili", &[amplitude, cps], counter)?;
    let output = opcode_statement(&mut builder, None, "out", &[oscillator], counter)?;
    builder = builder
        .edge(&definition, &output, "child_of", None)
        .map_err(schema_error)?;
    Ok(builder)
}

fn emit_tempo(
    mut builder: SchemaBuilder,
    score: &str,
    bpm: u32,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let statement = next_id(counter, "tempo");
    let group = leaf(&mut builder, "score_statement_group", "t ", counter)?;
    let zero = leaf(&mut builder, "number", "0", counter)?;
    let bpm = leaf(&mut builder, "number", &bpm.to_string(), counter)?;
    builder = builder
        .vertex(&statement, "score_statement", None)
        .map_err(schema_error)?
        .edge(score, &statement, "content", None)
        .map_err(schema_error)?
        .edge(&statement, &group, "statement", None)
        .map_err(schema_error)?
        .edge(&statement, &zero, "pfield", None)
        .map_err(schema_error)?
        .edge(&statement, &bpm, "pfield", None)
        .map_err(schema_error)?;
    Ok(builder)
}

fn emit_score_event(
    mut builder: SchemaBuilder,
    score: &str,
    instrument: &str,
    event: &MidiEvent,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let statement = next_id(counter, "event");
    let keyword = leaf(&mut builder, "score_statement_i", "\ni ", counter)?;
    let instrument = leaf(
        &mut builder,
        "string",
        &format!("\"{instrument}\""),
        counter,
    )?;
    let start = leaf(
        &mut builder,
        "number",
        &format_number(ticks_to_beats(event.start_tick())),
        counter,
    )?;
    let duration = leaf(
        &mut builder,
        "number",
        &format_number(ticks_to_beats(event.duration_ticks())),
        counter,
    )?;
    let pitch = leaf(&mut builder, "number", &event.pitch().to_string(), counter)?;
    let amplitude = leaf(
        &mut builder,
        "number",
        &format_number(f64::from(event.velocity()) / 635.0),
        counter,
    )?;
    builder = builder
        .vertex(&statement, "score_statement_instr", None)
        .map_err(schema_error)?
        .edge(score, &statement, "content", None)
        .map_err(schema_error)?
        .edge(&statement, &keyword, "statement", None)
        .map_err(schema_error)?
        .edge(&statement, &instrument, "instr", None)
        .map_err(schema_error)?
        .edge(&statement, &start, "start_time", None)
        .map_err(schema_error)?
        .edge(&statement, &duration, "duration", None)
        .map_err(schema_error)?
        .edge(&statement, &pitch, "pfield", None)
        .map_err(schema_error)?
        .edge(&statement, &amplitude, "pfield", None)
        .map_err(schema_error)?;
    Ok(builder)
}

fn opcode_statement(
    builder: &mut SchemaBuilder,
    output: Option<(&str, &str)>,
    opcode: &str,
    inputs: &[String],
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let statement = next_id(counter, "opcode_statement");
    let opcode = leaf(builder, "opcode_name", opcode, counter)?;
    let arguments = argument_list(builder, inputs, counter)?;
    take(builder, |builder| {
        let mut builder = builder
            .vertex(&statement, "opcode_statement", None)
            .map_err(schema_error)?
            .edge(&statement, &opcode, "op", None)
            .map_err(schema_error)?
            .edge(&statement, &arguments, "inputs", None)
            .map_err(schema_error)?;
        if let Some((kind, value)) = output {
            let output = next_id(counter, "output");
            builder = builder
                .vertex(&output, kind, None)
                .map_err(schema_error)?
                .constraint(&output, "literal-value", value)
                .edge(&statement, &output, "outputs", None)
                .map_err(schema_error)?;
        }
        Ok::<SchemaBuilder, LanguageError>(builder)
    })?;
    Ok(statement)
}

fn function_call(
    builder: &mut SchemaBuilder,
    name: &str,
    inputs: &[String],
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let call = next_id(counter, "function");
    let opcode = leaf(builder, "opcode_name", name, counter)?;
    let arguments = argument_list(builder, inputs, counter)?;
    take(builder, |builder| {
        builder
            .vertex(&call, "function_call", None)
            .map_err(schema_error)?
            .edge(&call, &opcode, "function", None)
            .map_err(schema_error)?
            .edge(&call, &arguments, "inputs", None)
            .map_err(schema_error)
    })?;
    Ok(call)
}

fn argument_list(
    builder: &mut SchemaBuilder,
    inputs: &[String],
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let list = next_id(counter, "arguments");
    take(builder, |builder| {
        let mut builder = builder
            .vertex(&list, "argument_list", None)
            .map_err(schema_error)?;
        for input in inputs {
            builder = builder
                .edge(&list, input, "child_of", None)
                .map_err(schema_error)?;
        }
        Ok::<SchemaBuilder, LanguageError>(builder)
    })?;
    Ok(list)
}

/// Parse Csound score events into the shared program view.
///
/// # Errors
///
/// Returns an explicit unsupported error when the source has no translatable
/// score events rather than treating arbitrary orchestra code as an empty song.
pub fn parse(source: &str) -> Result<ProgramView, LanguageError> {
    if source.trim().is_empty() {
        return Ok(ProgramView::default());
    }
    let schema = Registry::global().parse(Language::Csound, source.as_bytes(), "view.csd")?;
    let metadata = metadata_from_schema(&schema, source.as_bytes(), &METADATA_SPEC)?;
    let bpm = score_tempo(&schema);
    let mut grouped: Vec<(String, Vec<MidiEvent>)> = Vec::new();
    let mut statements = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "score_statement_instr")
        .collect::<Vec<_>>();
    statements
        .sort_by_key(|statement| start_byte(&schema, statement.id.as_ref()).unwrap_or(i64::MAX));
    for statement in statements {
        let instrument = named_literal(&schema, statement, "instr")?
            .trim()
            .trim_matches('"')
            .to_owned();
        let start = named_number(&schema, statement, "start_time")?;
        let duration = named_number(&schema, statement, "duration")?;
        let pfields = named_numbers(&schema, statement, "pfield");
        let Some(pitch) = pfields.first().copied() else {
            continue;
        };
        let bus = metadata
            .voices
            .iter()
            .find(|voice| voice.name == instrument)
            .map_or_else(|| "synth".to_owned(), |voice| voice.bus.clone());
        let event = MidiEvent::new(
            beats_to_ticks(start),
            beats_to_ticks(duration).max(1),
            pitch.round().clamp(0.0, 127.0) as u8,
            100,
            if is_percussive(&bus) { 9 } else { 0 },
        )
        .map_err(|error| LanguageError::Parse(error.to_string()))?;
        if let Some((_, events)) = grouped.iter_mut().find(|(name, _)| name == &instrument) {
            events.push(event);
        } else {
            grouped.push((instrument, vec![event]));
        }
    }
    super::foreign_common::reject_error_nodes(
        &schema,
        Language::Csound,
        !grouped.is_empty() || bpm.is_some(),
    )?;
    if grouped.is_empty() {
        let has_instrument = schema
            .vertices
            .values()
            .any(|vertex| vertex.kind.as_ref() == "instrument_definition");
        if !has_instrument {
            return Ok(ProgramView {
                bpm,
                voices: Vec::new(),
                complement: Vec::new(),
            });
        }
        return Err(LanguageError::UnencodableComplement {
            language: Language::Csound,
            detail: "source contains no supported Csound i-statements with a MIDI pitch p-field"
                .to_owned(),
        });
    }
    let voices = grouped
        .into_iter()
        .map(|(instrument, events)| {
            let bus = metadata
                .voices
                .iter()
                .find(|voice| voice.name == instrument)
                .map_or_else(|| "synth".to_owned(), |voice| voice.bus.clone());
            VoiceView {
                name: instrument,
                body: events_to_body(events, &bus),
                bus,
            }
        })
        .collect();
    let native = ProgramView {
        bpm,
        voices,
        complement: Vec::new(),
    };
    merge_metadata(Language::Csound, native, metadata, true, true)
}

fn score_tempo(schema: &Schema) -> Option<u32> {
    schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "score_statement")
        .find_map(|statement| {
            let marker = edge_target(schema, statement, "statement")
                .and_then(|vertex| literal(schema, vertex.id.as_ref()))?;
            marker.trim().starts_with('t').then(|| {
                named_numbers(schema, statement, "pfield")
                    .get(1)
                    .map(|bpm| bpm.round() as u32)
            })?
        })
}

fn named_number(schema: &Schema, source: &Vertex, edge_kind: &str) -> Result<f64, LanguageError> {
    named_numbers(schema, source, edge_kind)
        .first()
        .copied()
        .ok_or_else(|| {
            LanguageError::Parse(format!("{} has no numeric {edge_kind} field", source.kind))
        })
}

fn named_literal(
    schema: &Schema,
    source: &Vertex,
    edge_kind: &str,
) -> Result<String, LanguageError> {
    edge_target(schema, source, edge_kind)
        .and_then(|vertex| literal(schema, vertex.id.as_ref()))
        .ok_or_else(|| LanguageError::Parse(format!("{} has no {edge_kind} field", source.kind)))
}

fn instrument_name(voice: &VoiceView) -> Result<String, LanguageError> {
    if !is_identifier(&voice.name) || !is_identifier(&voice.bus) {
        return Err(LanguageError::UnencodableComplement {
            language: Language::Csound,
            detail: format!(
                "voice name {:?} and bus {:?} must be Csound identifiers",
                voice.name, voice.bus
            ),
        });
    }
    Ok(voice.name.clone())
}

fn is_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_alphabetic() || first == '_')
        && chars.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn named_numbers(schema: &Schema, source: &Vertex, edge_kind: &str) -> Vec<f64> {
    let mut values = schema
        .outgoing
        .get(&source.id)
        .into_iter()
        .flatten()
        .filter(|edge| edge.kind.as_ref() == edge_kind)
        .filter_map(|edge| schema.vertices.get(&edge.tgt))
        .filter_map(|vertex| {
            Some((
                start_byte(schema, vertex.id.as_ref()).unwrap_or(i64::MAX),
                literal(schema, vertex.id.as_ref())?
                    .trim()
                    .parse::<f64>()
                    .ok()?,
            ))
        })
        .collect::<Vec<_>>();
    values.sort_by_key(|(start, _)| *start);
    values.into_iter().map(|(_, value)| value).collect()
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

fn leaf_under(
    mut builder: SchemaBuilder,
    parent: &str,
    kind: &str,
    value: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let id = next_id(counter, kind);
    builder = builder
        .vertex(&id, kind, None)
        .map_err(schema_error)?
        .edge(parent, &id, "child_of", None)
        .map_err(schema_error)?
        .constraint(&id, "literal-value", value);
    Ok(builder)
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

fn format_number(value: f64) -> String {
    if value.fract().abs() < f64::EPSILON {
        format!("{value:.0}")
    } else {
        let mut value = format!("{value:.6}");
        while value.ends_with('0') {
            value.pop();
        }
        value
    }
}

fn is_percussive(bus: &str) -> bool {
    let bus = bus.to_ascii_lowercase();
    bus.contains("drum") || bus.contains("perc") || bus.contains("beat") || bus.contains("kit")
}

fn schema_error(error: impl std::fmt::Display) -> LanguageError {
    LanguageError::Parse(format!("schema: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ProgramView {
        ProgramView {
            bpm: Some(110),
            voices: vec![VoiceView {
                name: "bass".into(),
                bus: "synth".into(),
                body: "\"c2 ~ e2 g2\"".into(),
            }],
            complement: vec![],
        }
    }

    #[test]
    fn emits_native_csd_and_round_trips_score_edits() {
        let source = emit(&sample()).expect("emit Csound");
        assert!(source.contains("<CsoundSynthesizer>"));
        assert!(source.contains("instr bass"));
        assert!(source.contains("oscili"));
        assert!(source.contains("i "));
        assert!(source.contains("; @neume voice bass on synth = \"\""));
        assert_eq!(parse(&source).expect("parse Csound"), sample());
        let edited = source.replacen(" 36 ", " 38 ", 1);
        let parsed = parse(&edited).expect("parse edited Csound");
        assert_eq!(parsed.voices[0].body, "\"d2 ~ e2 g2\"");
    }

    #[test]
    fn orchestra_without_score_is_not_claimed_as_translation() {
        let source = "<CsoundSynthesizer>\n<CsInstruments>\ninstr 1\na1 oscili 0.1, 440\nout a1\nendin\n</CsInstruments>\n<CsScore>\n</CsScore>\n</CsoundSynthesizer>\n";
        assert!(matches!(
            parse(source),
            Err(LanguageError::UnencodableComplement {
                language: Language::Csound,
                ..
            })
        ));
    }
}
