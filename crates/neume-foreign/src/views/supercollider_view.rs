//! SuperCollider view over executable `Pdef` and `Pbind` structures.
//!
//! The bridge emits tempo and event streams as native SuperCollider code and
//! reconstructs the music from those structures. Grammar-parsed comments
//! retain lens identity and complement only. They never supply event bodies.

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
    GridStep, beats_to_ticks, events_to_body, pattern_to_grid, require_native_voices,
    ticks_to_beats,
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
        neume_core::ticks::BAR,
        &program.complement,
        false,
    )
}

#[derive(Clone, Debug)]
struct NativeVoice {
    name: String,
    bus: String,
    events: Vec<MidiEvent>,
}

/// Emit the annotated score focus as a finite executable SuperCollider score.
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
        require_symbol(&voice.name).map_err(|error| ScoreRouteError::UnsupportedFocus {
            language: Language::SuperCollider,
            field: "voice.identity".into(),
            detail: error.to_string(),
        })?;
        require_symbol(&voice.bus).map_err(|error| ScoreRouteError::UnsupportedFocus {
            language: Language::SuperCollider,
            field: "routing.bus".into(),
            detail: error.to_string(),
        })?;
    }
    emit_native_score(Some(focus.bpm), &voices, section.duration_ticks, &[], true)
        .map_err(|error| route_syntax(error.to_string()))
}

fn emit_native_score(
    bpm: Option<f64>,
    voices: &[NativeVoice],
    extent: Ticks,
    complement: &[String],
    finite: bool,
) -> Result<String, LanguageError> {
    for voice in voices {
        require_symbol(&voice.name)?;
        require_symbol(&voice.bus)?;
    }
    let mut builder = SchemaBuilder::new(&protocol())
        .vertex("root", "source_file", None)
        .map_err(schema_error)?;
    let mut counter = 0usize;
    if let Some(bpm) = bpm {
        let tempo = emit_tempo(&mut builder, bpm, &mut counter)?;
        builder = builder
            .edge("root", &tempo, "child_of", None)
            .map_err(schema_error)?;
    }
    for voice in voices {
        let marker = VoiceView {
            name: voice.name.clone(),
            bus: voice.bus.clone(),
            body: String::new(),
        };
        builder = emit_comment(
            builder,
            &voice_marker(Language::SuperCollider, &marker)?,
            &mut counter,
        )?;
        let call = emit_voice(&mut builder, voice, extent, finite, &mut counter)?;
        builder = builder
            .edge("root", &call, "child_of", None)
            .map_err(schema_error)?;
    }
    for line in complement {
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
    bpm: f64,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let class = class_vertex(builder, "TempoClock", counter)?;
    let default = method_call(builder, &class, "default", counter)?;
    let tempo = method_call(builder, &default, "tempo", counter)?;
    let numerator = number_literal(builder, bpm, counter)?;
    let denominator = number_literal(builder, 60.0, counter)?;
    let division = next_id(counter, "division");
    take(builder, |builder| {
        builder
            .vertex(&division, "binary_expression", None)
            .map_err(schema_error)?
            .edge(&division, &numerator, "left", None)
            .map_err(schema_error)?
            .edge(&division, &denominator, "right", None)
            .map_err(schema_error)
            .map(|builder| builder.constraint(&division, "field:operator", "/"))
    })?;
    let binary = next_id(counter, "binary");
    take(builder, |builder| {
        builder
            .vertex(&binary, "binary_expression", None)
            .map_err(schema_error)?
            .edge(&binary, &tempo, "left", None)
            .map_err(schema_error)?
            .edge(&binary, &division, "right", None)
            .map_err(schema_error)
            .map(|builder| builder.constraint(&binary, "field:operator", "="))
    })?;
    Ok(binary)
}

fn emit_voice(
    builder: &mut SchemaBuilder,
    voice: &NativeVoice,
    extent: Ticks,
    finite: bool,
    counter: &mut usize,
) -> Result<String, LanguageError> {
    let grid = if finite {
        linear_grid(&voice.events, extent)
    } else {
        pattern_to_grid(&Pattern::from_events(
            voice.events.clone(),
            voice.name.clone(),
        ))
    };
    let mut durations = Vec::with_capacity(grid.len());
    let mut pitches = Vec::with_capacity(grid.len());
    let mut amplitudes = Vec::with_capacity(grid.len());
    for step in grid {
        let beats = ticks_to_beats(step.duration_ticks);
        if let Some(event) = step.event {
            durations.push(number_literal(builder, beats, counter)?);
            pitches.push(number_literal(builder, f64::from(event.pitch()), counter)?);
            amplitudes.push(number_literal(
                builder,
                f64::from(event.velocity()) / 127.0,
                counter,
            )?);
        } else {
            let duration = number_literal(builder, beats, counter)?;
            durations.push(class_call(builder, "Rest", &[duration], counter)?);
            pitches.push(number_literal(builder, 60.0, counter)?);
            amplitudes.push(number_literal(builder, 0.0, counter)?);
        }
    }
    let duration_sequence = pseq(builder, &durations, finite, counter)?;
    let pitch_sequence = pseq(builder, &pitches, finite, counter)?;
    let amplitude_sequence = pseq(builder, &amplitudes, finite, counter)?;
    let args = vec![
        symbol_literal(builder, "dur", counter)?,
        duration_sequence,
        symbol_literal(builder, "midinote", counter)?,
        pitch_sequence,
        symbol_literal(builder, "amp", counter)?,
        amplitude_sequence,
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
    finite: bool,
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
    let repeats = if finite {
        number_literal(builder, 1.0, counter)?
    } else {
        builtin_variable(builder, "inf", counter)?
    };
    class_call(builder, "Pseq", &[collection, repeats], counter)
}

fn linear_grid(events: &[MidiEvent], extent: Ticks) -> Vec<GridStep> {
    let mut output = Vec::new();
    let mut cursor = 0;
    for event in events {
        if event.start_tick() > cursor {
            output.push(GridStep {
                duration_ticks: event.start_tick() - cursor,
                event: None,
            });
        }
        output.push(GridStep {
            duration_ticks: event.duration_ticks(),
            event: Some(*event),
        });
        cursor = event.end_tick();
    }
    if cursor < extent {
        output.push(GridStep {
            duration_ticks: extent - cursor,
            event: None,
        });
    }
    output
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
    let value = value.to_string();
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

/// Project the canonical finite SuperCollider score subset into the shared
/// score focus.
pub(crate) fn project_score(
    document: &ScoreDocument,
) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
    let source = document.text_source()?;
    let schema = Registry::global()
        .parse(
            Language::SuperCollider,
            source.as_bytes(),
            "score-route.scd",
        )
        .map_err(|error| route_syntax(error.to_string()))?;
    super::foreign_common::reject_error_nodes(&schema, Language::SuperCollider, true)
        .map_err(|error| route_syntax(error.to_string()))?;
    validate_finite_score_calls(&schema)?;
    let bpm = extract_tempo_exact(&schema)?;
    let metadata = metadata_from_schema(&schema, source.as_bytes(), &METADATA_SPEC)
        .map_err(|error| route_syntax(error.to_string()))?;
    let mut pdefs = calls_named(&schema, "Pdef");
    pdefs.sort_by_key(|call| start_byte(&schema, call.id.as_ref()).unwrap_or(i64::MAX));
    if pdefs.is_empty() {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::SuperCollider,
            detail: "finite score subset requires at least one Pdef(Pbind(...)) stream".into(),
        });
    }

    let mut voices = Vec::new();
    let mut extent = None;
    let mut voice_names = std::collections::BTreeSet::new();
    let mut complement = document.complement.clone();
    complement
        .layouts
        .insert(Language::SuperCollider, document.source.clone());
    for voice_marker in metadata.voices {
        complement
            .voice_buses
            .insert(voice_marker.name, voice_marker.bus);
    }
    for pdef in pdefs {
        let args = call_arguments(&schema, pdef);
        if args.len() != 2 {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: "finite score Pdef requires exactly a symbol name and one Pbind".into(),
            });
        }
        let name =
            symbol_value(&schema, args[0]).ok_or_else(|| ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: "finite score Pdef name must be a native symbol".into(),
            })?;
        if !voice_names.insert(name.clone()) {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: format!("duplicate finite score Pdef name `{name}`"),
            });
        }
        let has_play = schema.vertices.values().any(|call| {
            call.kind.as_ref() == "function_call"
                && edge_target(&schema, call, "receiver")
                    .is_some_and(|receiver| receiver.id == pdef.id)
                && edge_target(&schema, call, "name")
                    .and_then(|method| literal(&schema, method.id.as_ref()))
                    .is_some_and(|method| method.trim() == "play")
        });
        if !has_play {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: format!("Pdef `{name}` is not followed by executable `.play`"),
            });
        }
        let pbind = descendant_call_named(&schema, args[1], "Pbind").ok_or_else(|| {
            ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: format!("Pdef `{name}` does not contain a Pbind"),
            }
        })?;
        let pbind_arguments = call_arguments(&schema, pbind);
        if pbind_arguments.len() != 8 {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: format!("Pdef `{name}` Pbind must contain exactly four key-value pairs"),
            });
        }
        let entries = pbind_entries(&schema, pbind);
        let expected = ["amp", "dur", "midinote", "neumeBus"];
        if entries.len() != expected.len() || !expected.iter().all(|key| entries.contains_key(*key))
        {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: format!(
                    "Pdef `{name}` uses controls outside dur, midinote, amp, and neumeBus"
                ),
            });
        }
        let bus = entries
            .get("neumeBus")
            .and_then(|value| symbol_value(&schema, value))
            .ok_or_else(|| ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: format!("Pdef `{name}` neumeBus must be a symbol"),
            })?;
        require_route_symbol(&bus, "routing.bus")?;
        complement.voice_buses.insert(name.clone(), bus);
        let durations = finite_pseq_values(&schema, entries["dur"], &name, "dur")?;
        let pitches = finite_pseq_values(&schema, entries["midinote"], &name, "midinote")?;
        let amplitudes = finite_pseq_values(&schema, entries["amp"], &name, "amp")?;
        if durations.len() != pitches.len() || durations.len() != amplitudes.len() {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: format!("Pdef `{name}` Pseq controls have different lengths"),
            });
        }
        let mut cursor = 0;
        let mut events = Vec::new();
        for (index, duration) in durations.iter().enumerate() {
            let (beats, rest) = numeric_or_rest(&schema, duration).ok_or_else(|| {
                ScoreRouteError::UnsupportedSource {
                    language: Language::SuperCollider,
                    detail: format!("Pdef `{name}` duration {index} is not numeric or Rest"),
                }
            })?;
            let ticks = exact_beats_to_ticks(beats, &format!("Pdef `{name}` duration {index}"))?;
            if ticks <= 0 {
                return Err(ScoreRouteError::UnsupportedSource {
                    language: Language::SuperCollider,
                    detail: format!("Pdef `{name}` duration {index} is not positive"),
                });
            }
            let amplitude = plain_numeric_value(&schema, amplitudes[index]).ok_or_else(|| {
                ScoreRouteError::UnsupportedSource {
                    language: Language::SuperCollider,
                    detail: format!("Pdef `{name}` amp {index} is not numeric"),
                }
            })?;
            let pitch_value = plain_numeric_value(&schema, pitches[index]).ok_or_else(|| {
                ScoreRouteError::UnsupportedSource {
                    language: Language::SuperCollider,
                    detail: format!("Pdef `{name}` pitch {index} is not numeric"),
                }
            })?;
            let pitch = exact_midi_number(pitch_value, &format!("Pdef `{name}` pitch {index}"))?;
            if rest {
                if amplitude.abs() > f64::EPSILON || pitch != 60 {
                    return Err(ScoreRouteError::UnsupportedSource {
                        language: Language::SuperCollider,
                        detail: format!(
                            "Pdef `{name}` Rest {index} must use dummy pitch 60 and zero amplitude"
                        ),
                    });
                }
            } else {
                let velocity = amplitude_to_velocity(amplitude, &name, index)?;
                let channel = complement.voice_channels.get(&name).copied().unwrap_or(0);
                events.push(
                    MidiEvent::new(cursor, ticks, pitch, velocity, channel)
                        .map(AnnotatedMidiEvent::from_midi)
                        .map_err(|error| ScoreRouteError::InvalidEvent(error.to_string()))?,
                );
            }
            cursor += ticks;
        }
        if events.is_empty() {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: format!("Pdef `{name}` has no note events"),
            });
        }
        if extent.replace(cursor).is_some_and(|prior| prior != cursor) {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: "finite score Pdefs must declare the same silent extent".into(),
            });
        }
        voices.push(Voice::new(
            name.clone(),
            Pattern::from_events(events, name.clone()),
            complement.voice_channels.get(&name).copied().unwrap_or(0),
            complement
                .voice_roles
                .get(&name)
                .cloned()
                .unwrap_or_default(),
        ));
    }
    let meter = complement
        .retained_meters
        .get(&Language::SuperCollider)
        .copied()
        .unwrap_or_else(Meter::standard);
    let mut focus = Composition::new(
        complement.composition_title.clone().unwrap_or_default(),
        bpm,
        meter,
        vec![Section::new("score", 0, extent.unwrap_or_default(), voices)],
    );
    complement.apply_to_focus(&mut focus);
    focus.meter = meter;
    complement.capture_focus(&focus);
    Ok(Projection { focus, complement })
}

fn validate_finite_score_calls(schema: &Schema) -> Result<(), ScoreRouteError> {
    let binary_count = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "binary_expression")
        .count();
    if binary_count != 2 {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::SuperCollider,
            detail: "finite score subset permits only the tempo assignment and its BPM division"
                .into(),
        });
    }
    let roots = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "source_file")
        .collect::<Vec<_>>();
    let root_children = roots
        .first()
        .map(|root| ordered_children(schema, root.id.as_ref()))
        .unwrap_or_default();
    if roots.len() != 1
        || root_children.iter().any(|child| match child.kind.as_ref() {
            "line_comment" | "binary_expression" => false,
            "function_call" => method_name(schema, child).as_deref() != Some("play"),
            _ => true,
        })
    {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::SuperCollider,
            detail: "top-level source contains statements outside finite score playback".into(),
        });
    }
    let pdef_count = calls_named(schema, "Pdef").len();
    let mut default_count = 0;
    let mut tempo_count = 0;
    let mut play_count = 0;
    for call in schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "function_call")
    {
        if let Some(name) = call_name(schema, call)
            && !matches!(
                name.as_str(),
                "TempoClock" | "Pdef" | "Pbind" | "Pseq" | "Rest"
            )
        {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::SuperCollider,
                detail: format!("class call `{name}` is outside the finite score subset"),
            });
        }
        if let Some(name) = method_name(schema, call) {
            match name.as_str() {
                "default" => default_count += 1,
                "tempo" => tempo_count += 1,
                "play" => play_count += 1,
                _ => {
                    return Err(ScoreRouteError::UnsupportedSource {
                        language: Language::SuperCollider,
                        detail: format!("method call `{name}` is outside the finite score subset"),
                    });
                }
            }
        }
    }
    if default_count != 1
        || tempo_count != 1
        || play_count != pdef_count
        || calls_named(schema, "Pbind").len() != pdef_count
        || calls_named(schema, "Pseq").len() != 3 * pdef_count
    {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::SuperCollider,
            detail: "finite score source must contain one tempo chain and one exact Pdef playback tree per voice".into(),
        });
    }
    Ok(())
}

fn finite_pseq_values<'a>(
    schema: &'a Schema,
    root: &'a Vertex,
    voice: &str,
    field: &str,
) -> Result<Vec<&'a Vertex>, ScoreRouteError> {
    let call = descendant_call_named(schema, root, "Pseq").ok_or_else(|| {
        ScoreRouteError::UnsupportedSource {
            language: Language::SuperCollider,
            detail: format!("Pdef `{voice}` {field} must be a Pseq"),
        }
    })?;
    let args = call_arguments(schema, call);
    if args.len() != 2 || plain_numeric_value(schema, args[1]) != Some(1.0) {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::SuperCollider,
            detail: format!("Pdef `{voice}` {field} Pseq must repeat exactly once"),
        });
    }
    let collection = descendant_of_kind(schema, args[0], "collection").ok_or_else(|| {
        ScoreRouteError::UnsupportedSource {
            language: Language::SuperCollider,
            detail: format!("Pdef `{voice}` {field} Pseq has no collection"),
        }
    })?;
    Ok(ordered_children(schema, collection.id.as_ref()))
}

fn extract_tempo_exact(schema: &Schema) -> Result<f64, ScoreRouteError> {
    let tempos = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "binary_expression")
        .filter_map(|binary| {
            (constraint_value(schema, binary.id.as_ref(), "field:operator").as_deref() == Some("=")
                && edge_target(schema, binary, "left")
                    .is_some_and(|left| is_tempo_lvalue(schema, left)))
            .then(|| tempo_expression_bpm(schema, edge_target(schema, binary, "right")?))
            .flatten()
        })
        .collect::<Vec<_>>();
    if tempos.len() == 1 && tempos[0].is_finite() && tempos[0] > 0.0 {
        Ok(tempos[0])
    } else {
        Err(ScoreRouteError::UnsupportedSource {
            language: Language::SuperCollider,
            detail: "finite score subset requires exactly one positive TempoClock BPM division"
                .into(),
        })
    }
}

fn tempo_expression_bpm(schema: &Schema, expression: &Vertex) -> Option<f64> {
    if expression.kind.as_ref() == "binary_expression"
        && constraint_value(schema, expression.id.as_ref(), "field:operator").as_deref()
            == Some("/")
    {
        let numerator = edge_target(schema, expression, "left")
            .and_then(|value| plain_numeric_value(schema, value))?;
        let denominator = edge_target(schema, expression, "right")
            .and_then(|value| plain_numeric_value(schema, value))?;
        if (denominator - 60.0).abs() < f64::EPSILON {
            return Some(numerator);
        }
        return (denominator != 0.0).then_some(numerator / denominator * 60.0);
    }
    None
}

fn is_tempo_lvalue(schema: &Schema, expression: &Vertex) -> bool {
    method_name(schema, expression).as_deref() == Some("tempo")
        && edge_target(schema, expression, "receiver").is_some_and(|default| {
            method_name(schema, default).as_deref() == Some("default")
                && edge_target(schema, default, "receiver").is_some_and(|clock| {
                    clock.kind.as_ref() == "class"
                        && literal(schema, clock.id.as_ref()).as_deref().map(str::trim)
                            == Some("TempoClock")
                })
        })
}

fn plain_numeric_value(schema: &Schema, root: &Vertex) -> Option<f64> {
    (!std::iter::once(root)
        .chain(descendants(schema, root.id.as_ref()))
        .any(|vertex| matches!(vertex.kind.as_ref(), "function_call" | "binary_expression")))
    .then(|| numeric_value(schema, root))
    .flatten()
}

fn method_name(schema: &Schema, call: &Vertex) -> Option<String> {
    edge_target(schema, call, "name")
        .and_then(|name| literal(schema, name.id.as_ref()))
        .map(|name| name.trim().to_owned())
}

fn exact_beats_to_ticks(beats: f64, field: &str) -> Result<Ticks, ScoreRouteError> {
    let ticks = beats * neume_core::ticks::PPQ as f64;
    let rounded = ticks.round();
    if beats.is_finite() && beats >= 0.0 && (ticks - rounded).abs() <= 0.001 {
        Ok(rounded as Ticks)
    } else {
        Err(ScoreRouteError::UnsupportedSource {
            language: Language::SuperCollider,
            detail: format!("{field} is not an exact nonnegative 480 PPQ duration"),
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
            language: Language::SuperCollider,
            detail: format!("{field} must be an integer MIDI value from 0 through 127"),
        })
    }
}

fn amplitude_to_velocity(amplitude: f64, voice: &str, index: usize) -> Result<u8, ScoreRouteError> {
    let velocity = amplitude * 127.0;
    let rounded = velocity.round();
    if amplitude.is_finite()
        && (velocity - rounded).abs() <= 0.001
        && (1.0..=127.0).contains(&rounded)
    {
        Ok(rounded as u8)
    } else {
        Err(ScoreRouteError::UnsupportedSource {
            language: Language::SuperCollider,
            detail: format!(
                "Pdef `{voice}` amp {index} is outside the canonical MIDI velocity mapping"
            ),
        })
    }
}

fn require_route_symbol(value: &str, field: &str) -> Result<(), ScoreRouteError> {
    require_symbol(value).map_err(|error| ScoreRouteError::UnsupportedSource {
        language: Language::SuperCollider,
        detail: format!("{field}: {error}"),
    })
}

fn route_syntax(detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::Syntax {
        language: Language::SuperCollider,
        detail: detail.into(),
    }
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
                tempo_expression_bpm(schema, right).map(|tempo| tempo.round() as u32)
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

fn constraint_value(schema: &Schema, vertex: &str, sort: &str) -> Option<String> {
    schema
        .constraints
        .get(&panproto_gat::Name::from(vertex))?
        .iter()
        .find(|constraint| constraint.sort.as_ref() == sort)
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
