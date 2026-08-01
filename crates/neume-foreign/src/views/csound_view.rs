//! Csound view over executable instruments and score events.
//!
//! Each voice receives a human-named native oscillator instrument and each
//! note becomes an `i` score statement. Grammar-parsed comments retain lens
//! bus identity and complement while score events remain the musical source.

use neume_core::ticks::{Meter, Ticks};
use neume_core::{AnnotatedMidiEvent, Composition, Event, MidiEvent, Pattern, Section, Voice};
use panproto_parse::LayoutPolicy;
use panproto_schema::{Protocol, Schema, SchemaBuilder, Vertex};

use crate::registry::{Language, LanguageError, Registry};
use crate::routes::{Projection, ScoreComplement, ScoreDocument, ScoreRouteError};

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
    let voices = program
        .voices
        .iter()
        .zip(patterns)
        .map(|(voice, pattern)| NativeVoice {
            name: voice.name.clone(),
            bus: voice.bus.clone(),
            events: pattern.events().to_vec(),
        })
        .collect::<Vec<_>>();
    emit_native_score(
        program.bpm.map(f64::from),
        &voices,
        (!voices.is_empty()).then_some(neume_core::ticks::BAR),
        &program.complement,
    )
}

#[derive(Clone, Debug)]
struct NativeVoice {
    name: String,
    bus: String,
    events: Vec<MidiEvent>,
}

/// Emit the annotated score focus as executable Csound source.
pub(crate) fn emit_score(
    focus: &Composition<AnnotatedMidiEvent>,
    complement: &ScoreComplement,
) -> Result<String, ScoreRouteError> {
    let section = &focus.sections[0];
    let voices = section
        .voices
        .iter()
        .map(|voice| NativeVoice {
            name: voice.name.clone(),
            bus: complement
                .voice_buses
                .get(&voice.name)
                .cloned()
                .unwrap_or_else(|| "synth".into()),
            events: voice
                .pattern
                .events()
                .iter()
                .map(|event| event.event)
                .collect(),
        })
        .collect::<Vec<_>>();
    for voice in &voices {
        if !is_identifier(&voice.name) || !is_identifier(&voice.bus) {
            return Err(ScoreRouteError::UnsupportedFocus {
                language: Language::Csound,
                field: "voice.identity_or_bus".into(),
                detail: format!(
                    "voice name {:?} and bus {:?} must be Csound identifiers",
                    voice.name, voice.bus
                ),
            });
        }
    }
    emit_native_score(Some(focus.bpm), &voices, Some(section.duration_ticks), &[])
        .map_err(|error| route_syntax(error.to_string()))
}

fn emit_native_score(
    bpm: Option<f64>,
    voices: &[NativeVoice],
    extent: Option<Ticks>,
    complement: &[String],
) -> Result<String, LanguageError> {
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
    for voice in voices {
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
    for voice in voices {
        let marker = VoiceView {
            name: voice.name.clone(),
            bus: voice.bus.clone(),
            body: String::new(),
        };
        builder = emit_comment(
            builder,
            &score,
            &voice_marker(Language::Csound, &marker)?,
            &mut counter,
        )?;
    }
    for line in complement {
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
    if let Some(bpm) = bpm {
        builder = emit_tempo(builder, &score, bpm, &mut counter)?;
    }
    for voice in voices {
        let instrument = instrument_name(voice)?;
        for event in &voice.events {
            builder = emit_score_event(builder, &score, &instrument, event, &mut counter)?;
        }
    }
    if let Some(extent) = extent {
        builder = emit_extent(builder, &score, extent, &mut counter)?;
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
    bpm: f64,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let statement = next_id(counter, "tempo");
    let group = leaf(&mut builder, "score_statement_group", "t ", counter)?;
    let zero = leaf(&mut builder, "number", "0", counter)?;
    let bpm = leaf(&mut builder, "number", &format_number(bpm), counter)?;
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

fn emit_extent(
    mut builder: SchemaBuilder,
    score: &str,
    extent: Ticks,
    counter: &mut usize,
) -> Result<SchemaBuilder, LanguageError> {
    let statement = next_id(counter, "extent");
    let group = leaf(&mut builder, "score_statement_group", "\nf ", counter)?;
    let zero = leaf(&mut builder, "number", "0", counter)?;
    let extent = leaf(
        &mut builder,
        "number",
        &format_number(ticks_to_beats(extent)),
        counter,
    )?;
    builder = builder
        .vertex(&statement, "score_statement", None)
        .map_err(schema_error)?
        .edge(score, &statement, "content", None)
        .map_err(schema_error)?
        .edge(&statement, &group, "statement", None)
        .map_err(schema_error)?
        .edge(&statement, &zero, "pfield", None)
        .map_err(schema_error)?
        .edge(&statement, &extent, "pfield", None)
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

/// Project the canonical executable Csound score subset into the shared score
/// focus.
pub(crate) fn project_score(
    document: &ScoreDocument,
) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
    let source = document.text_source()?;
    let schema = Registry::global()
        .parse(Language::Csound, source.as_bytes(), "score-route.csd")
        .map_err(|error| route_syntax(error.to_string()))?;
    super::foreign_common::reject_error_nodes(&schema, Language::Csound, true)
        .map_err(|error| route_syntax(error.to_string()))?;
    let defined_instruments = validate_canonical_orchestra(&schema)?;
    let bpm = score_tempo_exact(&schema)?;
    let extent = score_extent(&schema)?;
    let metadata = metadata_from_schema(&schema, source.as_bytes(), &METADATA_SPEC)
        .map_err(|error| route_syntax(error.to_string()))?;

    let mut grouped: Vec<(String, Vec<AnnotatedMidiEvent>)> = Vec::new();
    let mut statements = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "score_statement_instr")
        .collect::<Vec<_>>();
    statements
        .sort_by_key(|statement| start_byte(&schema, statement.id.as_ref()).unwrap_or(i64::MAX));
    for (index, statement) in statements.into_iter().enumerate() {
        let instrument = named_literal(&schema, statement, "instr")
            .map_err(|error| route_syntax(error.to_string()))?
            .trim()
            .trim_matches('"')
            .to_owned();
        let start = exact_beats_to_ticks(
            named_number(&schema, statement, "start_time")
                .map_err(|error| route_syntax(error.to_string()))?,
            "start_time",
        )?;
        let duration = exact_beats_to_ticks(
            named_number(&schema, statement, "duration")
                .map_err(|error| route_syntax(error.to_string()))?,
            "duration",
        )?;
        if duration <= 0 {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::Csound,
                detail: format!("i-statement {index} has nonpositive duration"),
            });
        }
        let pfields = named_numbers(&schema, statement, "pfield");
        if pfields.len() != 2 {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::Csound,
                detail: format!(
                    "i-statement {index} must have exactly pitch and amplitude p-fields"
                ),
            });
        }
        let pitch = exact_midi_number(pfields[0], "pitch")?;
        let velocity = amplitude_to_velocity(pfields[1])?;
        let channel = document
            .complement
            .voice_channels
            .get(&instrument)
            .copied()
            .unwrap_or(0);
        let event = MidiEvent::new(start, duration, pitch, velocity, channel)
            .map(AnnotatedMidiEvent::from_midi)
            .map_err(|error| ScoreRouteError::InvalidEvent(error.to_string()))?;
        if let Some((_, events)) = grouped.iter_mut().find(|(name, _)| name == &instrument) {
            events.push(event);
        } else {
            grouped.push((instrument, vec![event]));
        }
    }
    if grouped.is_empty() {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: "canonical score subset requires at least one i-statement".into(),
        });
    }
    let used_instruments = grouped
        .iter()
        .map(|(name, _)| name.clone())
        .collect::<std::collections::BTreeSet<_>>();
    if used_instruments != defined_instruments {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: "canonical score instruments and i-statement identities must match exactly"
                .into(),
        });
    }
    let latest_end = grouped
        .iter()
        .flat_map(|(_, events)| events)
        .map(Event::end_tick)
        .max()
        .unwrap_or(0);
    if extent < latest_end {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: format!(
                "f 0 extent {extent} ticks ends before the latest note at {latest_end} ticks"
            ),
        });
    }

    let voices = grouped
        .into_iter()
        .map(|(name, events)| {
            Voice::new(
                name.clone(),
                Pattern::from_events(events, name.clone()),
                document
                    .complement
                    .voice_channels
                    .get(&name)
                    .copied()
                    .unwrap_or(0),
                document
                    .complement
                    .voice_roles
                    .get(&name)
                    .cloned()
                    .unwrap_or_default(),
            )
        })
        .collect::<Vec<_>>();
    let meter = document
        .complement
        .retained_meters
        .get(&Language::Csound)
        .copied()
        .unwrap_or_else(Meter::standard);
    let mut focus = Composition::new(
        document
            .complement
            .composition_title
            .clone()
            .unwrap_or_default(),
        bpm,
        meter,
        vec![Section::new("score", 0, extent, voices)],
    );
    let mut complement = document.complement.clone();
    complement
        .layouts
        .insert(Language::Csound, document.source.clone());
    for voice in metadata.voices {
        complement.voice_buses.insert(voice.name, voice.bus);
    }
    complement.apply_to_focus(&mut focus);
    focus.meter = meter;
    complement.capture_focus(&focus);
    Ok(Projection { focus, complement })
}

fn validate_canonical_orchestra(
    schema: &Schema,
) -> Result<std::collections::BTreeSet<String>, ScoreRouteError> {
    let csd_elements = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "csd_element")
        .count();
    let instrument_blocks = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "instruments_block")
        .count();
    let score_blocks = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "score_block")
        .count();
    if csd_elements != 2 || instrument_blocks != 1 || score_blocks != 1 {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: "canonical score subset contains exactly one orchestra and one score block"
                .into(),
        });
    }
    let definitions = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "instrument_definition")
        .collect::<Vec<_>>();
    if definitions.is_empty() {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: "canonical score subset requires generated oscillator instruments".into(),
        });
    }
    let mut names = std::collections::BTreeSet::new();
    for definition in definitions {
        let name = named_literal(schema, definition, "name")
            .map_err(|error| route_syntax(error.to_string()))?;
        let name = name.trim();
        if !is_identifier(name) {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::Csound,
                detail: format!("instrument `{name}` is not a canonical score identifier"),
            });
        }
        if !names.insert(name.to_owned()) {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::Csound,
                detail: "canonical instrument names must be unique".into(),
            });
        }
        validate_canonical_instrument(schema, definition, name)?;
    }
    for statement in schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "orchestra_statement")
    {
        let definition_count = descendants(schema, statement.id.as_ref())
            .into_iter()
            .filter(|vertex| vertex.kind.as_ref() == "instrument_definition")
            .count();
        if definition_count != 1 {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::Csound,
                detail: "custom global orchestra statements are outside the score route".into(),
            });
        }
    }
    let allowed_score_kinds = [
        "score_statement",
        "score_statement_group",
        "score_statement_instr",
        "score_statement_i",
        "score_statement_func",
        "score_statement_f",
    ];
    if let Some(vertex) = schema.vertices.values().find(|vertex| {
        vertex.kind.as_ref().starts_with("score_statement")
            && !allowed_score_kinds.contains(&vertex.kind.as_ref())
    }) {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: format!(
                "score statement kind `{}` is outside the canonical subset",
                vertex.kind
            ),
        });
    }
    Ok(names)
}

fn validate_canonical_instrument(
    schema: &Schema,
    definition: &Vertex,
    name: &str,
) -> Result<(), ScoreRouteError> {
    let statements = edge_targets(schema, definition, "child_of");
    if statements.len() != 1 || statements[0].kind.as_ref() != "opcode_statement" {
        return Err(custom_instrument(name));
    }
    let statement = statements[0];
    let opcode = edge_targets(schema, statement, "op");
    let inputs = edge_targets(schema, statement, "inputs");
    if schema
        .outgoing
        .get(&statement.id)
        .is_none_or(|edges| edges.len() != 2)
        || opcode.len() != 1
        || literal(schema, opcode[0].id.as_ref())
            .as_deref()
            .map(str::trim)
            != Some("out")
        || inputs.len() != 1
        || expression_list_signature(schema, inputs[0])
            != Some(vec!["oscili(p5,cpsmidinn(p4))".to_owned()])
    {
        return Err(custom_instrument(name));
    }
    Ok(())
}

fn expression_list_signature(schema: &Schema, list: &Vertex) -> Option<Vec<String>> {
    (list.kind.as_ref() == "argument_list")
        .then(|| {
            let mut values = edge_targets(schema, list, "child_of");
            values.sort_by_key(|vertex| start_byte(schema, vertex.id.as_ref()).unwrap_or(i64::MAX));
            values
                .into_iter()
                .map(|value| expression_signature(schema, value))
                .collect::<Option<Vec<_>>>()
        })
        .flatten()
}

fn expression_signature(schema: &Schema, expression: &Vertex) -> Option<String> {
    match expression.kind.as_ref() {
        "pfield" => literal(schema, expression.id.as_ref()).map(|value| value.trim().to_owned()),
        "function_call" => {
            let functions = edge_targets(schema, expression, "function");
            let inputs = edge_targets(schema, expression, "inputs");
            if schema
                .outgoing
                .get(&expression.id)
                .is_none_or(|edges| edges.len() != 2)
                || functions.len() != 1
                || inputs.len() != 1
            {
                return None;
            }
            let function = literal(schema, functions[0].id.as_ref())?;
            let arguments = expression_list_signature(schema, inputs[0])?;
            Some(format!("{}({})", function.trim(), arguments.join(",")))
        }
        _ => None,
    }
}

fn edge_targets<'a>(schema: &'a Schema, source: &Vertex, kind: &str) -> Vec<&'a Vertex> {
    schema
        .outgoing
        .get(&source.id)
        .into_iter()
        .flatten()
        .filter(|edge| edge.kind.as_ref() == kind)
        .filter_map(|edge| schema.vertices.get(&edge.tgt))
        .collect()
}

fn custom_instrument(name: &str) -> ScoreRouteError {
    ScoreRouteError::UnsupportedSource {
        language: Language::Csound,
        detail: format!("instrument `{name}` must contain exactly `out oscili(p5, cpsmidinn(p4))`"),
    }
}

fn score_tempo_exact(schema: &Schema) -> Result<f64, ScoreRouteError> {
    let values = score_group_values(schema, 't');
    if values.len() != 1 || values[0].len() != 2 || values[0][0].abs() > f64::EPSILON {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: "canonical score subset requires exactly one `t 0 bpm` statement".into(),
        });
    }
    let bpm = values[0][1];
    if bpm.is_finite() && bpm > 0.0 {
        Ok(bpm)
    } else {
        Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: "tempo must be finite and positive".into(),
        })
    }
}

fn score_extent(schema: &Schema) -> Result<Ticks, ScoreRouteError> {
    let statements = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "score_statement_func")
        .filter(|statement| {
            edge_target(schema, statement, "statement")
                .and_then(|vertex| literal(schema, vertex.id.as_ref()))
                .is_some_and(|value| value.trim().starts_with('f'))
        })
        .collect::<Vec<_>>();
    if statements.len() != 1 {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: "canonical score subset requires exactly one `f 0 end` statement".into(),
        });
    }
    let table = named_number(schema, statements[0], "table_number")
        .map_err(|error| route_syntax(error.to_string()))?;
    if table.abs() > f64::EPSILON {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: "canonical score extent must use f-table zero".into(),
        });
    }
    let action_time = named_number(schema, statements[0], "action_time")
        .map_err(|error| route_syntax(error.to_string()))?;
    let extent = exact_beats_to_ticks(action_time, "f 0 extent")?;
    if extent > 0 {
        Ok(extent)
    } else {
        Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: "f 0 extent must be positive".into(),
        })
    }
}

fn score_group_values(schema: &Schema, marker: char) -> Vec<Vec<f64>> {
    schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "score_statement")
        .filter(|statement| {
            edge_target(schema, statement, "statement")
                .and_then(|vertex| literal(schema, vertex.id.as_ref()))
                .is_some_and(|value| value.trim().starts_with(marker))
        })
        .map(|statement| named_numbers(schema, statement, "pfield"))
        .collect()
}

fn exact_beats_to_ticks(beats: f64, field: &str) -> Result<Ticks, ScoreRouteError> {
    let ticks = beats * neume_core::ticks::PPQ as f64;
    let rounded = ticks.round();
    if beats.is_finite() && beats >= 0.0 && (ticks - rounded).abs() <= 0.001 {
        Ok(rounded as Ticks)
    } else {
        Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: format!("{field} is not an exact nonnegative 480 PPQ position"),
        })
    }
}

fn exact_midi_number(value: f64, field: &str) -> Result<u8, ScoreRouteError> {
    let rounded = value.round();
    if value.is_finite()
        && (value - rounded).abs() <= f64::EPSILON
        && (0.0..=127.0).contains(&rounded)
    {
        Ok(rounded as u8)
    } else {
        Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: format!("{field} must be an integer MIDI value from 0 through 127"),
        })
    }
}

fn amplitude_to_velocity(amplitude: f64) -> Result<u8, ScoreRouteError> {
    let velocity = amplitude * 635.0;
    let rounded = velocity.round();
    if amplitude.is_finite()
        && (velocity - rounded).abs() <= 0.001
        && (1.0..=127.0).contains(&rounded)
    {
        Ok(rounded as u8)
    } else {
        Err(ScoreRouteError::UnsupportedSource {
            language: Language::Csound,
            detail: "p5 amplitude is outside the canonical MIDI velocity mapping".into(),
        })
    }
}

fn descendants<'a>(schema: &'a Schema, parent: &str) -> Vec<&'a Vertex> {
    let mut output = Vec::new();
    let mut stack = vec![panproto_gat::Name::from(parent)];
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

fn route_syntax(detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::Syntax {
        language: Language::Csound,
        detail: detail.into(),
    }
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

fn instrument_name(voice: &NativeVoice) -> Result<String, LanguageError> {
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
    value.to_string()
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
