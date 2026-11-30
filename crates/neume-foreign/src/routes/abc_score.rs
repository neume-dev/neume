//! ABC notation codec for the annotated score route.

use neume_core::articulation::Articulation;
use neume_core::ticks::{Meter, Ticks, WHOLE};
use neume_core::{AnnotatedMidiEvent, Composition, Event, Pattern, Section, Voice};
use panproto_parse::LayoutPolicy;
use panproto_schema::{Schema, SchemaBuilder, Vertex};

use crate::bridges::abc::abc_tune_to_annotated_pattern;
use crate::registry::{Language, Registry};
use crate::views::abc_view::{emit_header, midi_to_abc, next_id, protocol};

use super::schema::{descendants, literal, start_byte};
use super::score::{
    Projection, ScoreComplement, ScoreDocument, ScoreRouteError, ScoreSemanticLens, ScoreTarget,
    TranslationPolicy, canonicalized_event, coalesce_tied_events, common_field_reports,
};

/// Partial semantic lens and canonical target constructor for ABC scores.
#[derive(Clone, Copy, Debug, Default)]
pub struct AbcScoreCodec;

impl ScoreSemanticLens for AbcScoreCodec {
    fn project(
        &self,
        document: &ScoreDocument,
    ) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
        ensure_language(document, Language::Abc)?;
        let source = document.text_source()?;
        let schema = Registry::global()
            .parse(Language::Abc, source.as_bytes(), "score-route.abc")
            .map_err(|error| syntax(error.to_string()))?;
        let mut focus = decode_score(&schema)?;
        let mut complement = document.complement.clone();
        complement
            .layouts
            .insert(Language::Abc, document.source.clone());
        let native_title = focus.title.clone();
        complement.apply_to_focus(&mut focus);
        focus.title = native_title;
        complement.capture_focus(&focus);
        Ok(Projection { focus, complement })
    }

    fn put(
        &self,
        original: &ScoreDocument,
        replacement: &Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        let current = self.project(original)?;
        if current.focus == replacement.focus {
            let mut complement = replacement.complement.clone();
            complement
                .layouts
                .insert(Language::Abc, original.source.clone());
            return Ok(ScoreDocument {
                language: Language::Abc,
                source: original.source.clone(),
                complement,
            });
        }
        self.create(&replacement.focus, replacement.complement.clone(), policy)
    }
}

impl ScoreTarget for AbcScoreCodec {
    fn language(&self) -> Language {
        Language::Abc
    }

    fn create(
        &self,
        focus: &Composition<AnnotatedMidiEvent>,
        mut complement: ScoreComplement,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        let _ = common_field_reports(Language::Abc, Language::Abc, focus, policy)?;
        complement.capture_focus(focus);
        if let Some(source) = complement.layouts.get(&Language::Abc).cloned() {
            let retained = ScoreDocument {
                language: Language::Abc,
                source,
                complement: complement.clone(),
            };
            if self
                .project(&retained)
                .is_ok_and(|projection| &projection.focus == focus)
            {
                return Ok(retained);
            }
        }
        let source = encode_score(focus, policy)?;
        complement
            .layouts
            .insert(Language::Abc, super::ScoreSource::text(source.clone()));
        Ok(ScoreDocument::new(Language::Abc, source, complement))
    }
}

fn ensure_language(document: &ScoreDocument, expected: Language) -> Result<(), ScoreRouteError> {
    if document.language == expected {
        Ok(())
    } else {
        Err(ScoreRouteError::WrongLanguage {
            expected,
            actual: document.language,
        })
    }
}

fn syntax(detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::Syntax {
        language: Language::Abc,
        detail: detail.into(),
    }
}

fn decode_score(schema: &Schema) -> Result<Composition<AnnotatedMidiEvent>, ScoreRouteError> {
    let mut tunes = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "tune")
        .collect::<Vec<_>>();
    tunes.sort_by_key(|vertex| start_byte(schema, vertex.id.as_ref()));
    if tunes.len() != 1 {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Abc,
            detail: format!(
                "phase one requires exactly one ABC tune, found {}; repeated X: records are separate works, not voices",
                tunes.len()
            ),
        });
    }
    let tune = tunes[0];
    let fields = tune_fields(schema, tune);
    let meter = fields
        .iter()
        .find(|(kind, _)| kind == "meter")
        .map(|(_, value)| parse_meter(value))
        .transpose()?
        .unwrap_or_else(Meter::standard);
    let bpm = fields
        .iter()
        .find(|(kind, _)| kind == "tempo")
        .and_then(|(_, value)| value.rsplit('=').next())
        .and_then(|value| value.trim().parse::<f64>().ok())
        .unwrap_or(120.0);
    let key = fields
        .iter()
        .find(|(kind, _)| kind == "key")
        .map_or("C", |(_, value)| value.trim());
    if key != "C" {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Abc,
            detail: format!("phase one supports only explicit pitches in K:C, found K:{key}"),
        });
    }
    let voice_names = fields
        .iter()
        .filter(|(kind, _)| kind == "voice")
        .map(|(_, value)| {
            value
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_owned()
        })
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>();
    if voice_names.len() != 1 {
        return Err(ScoreRouteError::UnsupportedSource {
            language: Language::Abc,
            detail: format!(
                "phase one requires exactly one native V: voice declaration, found {}",
                voice_names.len()
            ),
        });
    }
    let name = voice_names[0].clone();
    let title = fields
        .iter()
        .find(|(kind, _)| kind == "tune_title")
        .map(|(_, value)| value.trim().to_owned())
        .filter(|title| !title.is_empty())
        .ok_or_else(|| ScoreRouteError::UnsupportedSource {
            language: Language::Abc,
            detail: "phase one requires a nonempty native T: title".into(),
        })?;
    let projection = abc_tune_to_annotated_pattern(schema, tune.id.as_ref()).map_err(|error| {
        ScoreRouteError::UnsupportedSource {
            language: Language::Abc,
            detail: error.to_string(),
        }
    })?;
    let duration_ticks = projection.duration_ticks;
    let pattern = coalesce_tied_events(&projection.pattern)?;
    let voices = vec![Voice::new(
        name.clone(),
        Pattern::from_events(pattern.events().to_vec(), name),
        0,
        "",
    )];
    Ok(Composition::new(
        title,
        bpm,
        meter,
        vec![Section::new("score", 0, duration_ticks, voices)],
    ))
}

fn tune_fields(schema: &Schema, tune: &Vertex) -> Vec<(String, String)> {
    descendants(schema, tune.id.as_ref())
        .into_iter()
        .filter(|vertex| vertex.kind.as_ref() == "tune_header_info_line")
        .filter_map(|line| {
            let edges = schema.outgoing.get(&line.id)?;
            let kind = edges
                .iter()
                .find(|edge| edge.kind.as_ref() == "type")
                .and_then(|edge| schema.vertices.get(&edge.tgt))?
                .kind
                .to_string();
            let value = edges
                .iter()
                .filter(|edge| edge.kind.as_ref() == "child_of")
                .filter_map(|edge| schema.vertices.get(&edge.tgt))
                .find(|child| child.kind.as_ref() == "noCommentText")
                .and_then(|child| literal(schema, child.id.as_ref()))?;
            Some((kind, value))
        })
        .collect()
}

fn parse_meter(value: &str) -> Result<Meter, ScoreRouteError> {
    let (beats, unit) = value
        .trim()
        .split_once('/')
        .ok_or_else(|| syntax(format!("invalid meter `{value}`")))?;
    let beats = beats
        .parse::<u32>()
        .map_err(|_| syntax(format!("invalid meter `{value}`")))?;
    let unit = unit
        .parse::<u32>()
        .map_err(|_| syntax(format!("invalid meter `{value}`")))?;
    if beats == 0 || unit == 0 {
        return Err(syntax(format!("invalid meter `{value}`")));
    }
    Ok(Meter::new(beats, unit))
}

fn encode_score(
    focus: &Composition<AnnotatedMidiEvent>,
    policy: TranslationPolicy,
) -> Result<String, ScoreRouteError> {
    let protocol = protocol();
    let mut builder = SchemaBuilder::new(&protocol)
        .vertex("root", "source_file", None)
        .map_err(|error| syntax(error.to_string()))?
        .vertex("file", "file_structure", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge("root", "file", "child_of", None)
        .map_err(|error| syntax(error.to_string()))?;
    let mut counter = 0;
    let section = &focus.sections[0];
    let voice = &section.voices[0];
    let file_header = next_id(&mut counter, "file_header");
    let version = next_id(&mut counter, "version");
    let creator_line = next_id(&mut counter, "creator_line");
    let instruction = next_id(&mut counter, "instruction");
    let creator_text = next_id(&mut counter, "creator_text");
    builder = builder
        .vertex(&file_header, "file_header", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge("file", &file_header, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?
        .vertex(&version, "COMMENT", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(&file_header, &version, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?
        .constraint(&version, "literal-value", "%abc-2.1")
        .vertex(&creator_line, "file_header_info_line", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(&file_header, &creator_line, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?
        .vertex(&instruction, "instruction", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(&creator_line, &instruction, "type", None)
        .map_err(|error| syntax(error.to_string()))?
        .constraint(&instruction, "literal-value", "I:abc-creator ")
        .vertex(&creator_text, "noCommentText", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(&creator_line, &creator_text, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?
        .constraint(&creator_text, "literal-value", "Neume 0.1.0");

    let tune = next_id(&mut counter, "tune");
    let header = next_id(&mut counter, "header");
    let reference = next_id(&mut counter, "reference");
    builder = builder
        .vertex(&tune, "tune", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge("file", &tune, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?
        .vertex(&header, "tune_header", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(&tune, &header, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?
        .vertex(&reference, "reference_number_line", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(&header, &reference, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?
        .constraint(&reference, "literal-value", "X:1\n");
    builder = emit_header(
        builder,
        &header,
        "tune_title",
        "T:",
        &focus.title,
        &mut counter,
    )
    .map_err(|error| syntax(error.to_string()))?;
    builder = emit_header(
        builder,
        &header,
        "meter",
        "M:",
        &format!("{}/{}", focus.meter.beats_per_bar, focus.meter.beat_unit),
        &mut counter,
    )
    .map_err(|error| syntax(error.to_string()))?;
    builder = emit_header(
        builder,
        &header,
        "unit_note_length",
        "L:",
        "1/64",
        &mut counter,
    )
    .map_err(|error| syntax(error.to_string()))?;
    builder = emit_header(
        builder,
        &header,
        "tempo",
        "Q:",
        &format!("1/4={}", focus.bpm as u32),
        &mut counter,
    )
    .map_err(|error| syntax(error.to_string()))?;
    builder = emit_header(builder, &header, "voice", "V:", &voice.name, &mut counter)
        .map_err(|error| syntax(error.to_string()))?;
    builder = emit_header(builder, &header, "key", "K:", "C", &mut counter)
        .map_err(|error| syntax(error.to_string()))?;

    let body = next_id(&mut counter, "body");
    builder = builder
        .vertex(&body, "tune_body", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(&tune, &body, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?;
    builder = emit_voice(
        builder,
        &body,
        voice.pattern.events(),
        section.duration_ticks,
        focus.meter.ticks_per_bar(),
        policy,
        &mut counter,
    )?;
    let schema = builder
        .build_abstract()
        .map_err(|error| syntax(error.to_string()))?;
    let policy = LayoutPolicy {
        separator: String::new(),
        line_break_after: Vec::new(),
        ..LayoutPolicy::default()
    };
    let bytes = Registry::global()
        .inner()
        .pretty_with_protocol("abc", &schema, &policy)
        .map_err(|error| syntax(error.to_string()))?;
    String::from_utf8(bytes).map_err(|error| syntax(error.to_string()))
}

fn emit_voice(
    mut builder: SchemaBuilder,
    body: &str,
    source_events: &[AnnotatedMidiEvent],
    extent: Ticks,
    bar_ticks: Ticks,
    policy: TranslationPolicy,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    let events = source_events
        .iter()
        .map(|event| {
            if policy.allow_lossy {
                canonicalized_event(event)
            } else {
                event.clone()
            }
        })
        .collect::<Vec<_>>();
    let groups = event_groups(&events)?;
    let mut cursor = 0;
    for group in groups {
        let start = group[0].start_tick();
        if start < cursor {
            return Err(unsupported(
                "timing",
                "staggered overlapping events are not chordal",
            ));
        }
        if start > cursor {
            builder = emit_rests_until(builder, body, &mut cursor, start, bar_ticks, counter)?;
        }
        let duration = group[0].duration_ticks();
        if group.len() == 1 {
            builder = emit_single_event(builder, body, &group[0], bar_ticks, &mut cursor, counter)?;
        } else {
            if group[0]
                .decoration
                .articulations()
                .contains(&Articulation::Tie)
            {
                return Err(unsupported(
                    "chord.tie",
                    "phase-one ABC does not encode a whole-chord tie",
                ));
            }
            if crosses_bar(start, duration, bar_ticks) {
                return Err(unsupported(
                    "chord.timing",
                    "phase one rejects chords crossing a bar because native chord ties are not encoded",
                ));
            }
            builder = emit_pending_accent(builder, body, &group[0], counter)?;
            let chord = next_id(counter, "chord_construct");
            let pitches = group
                .iter()
                .map(|event| abc_pitch_literal(event.event.pitch()))
                .collect::<String>();
            let literal = format!("[{pitches}]{} ", abc_rhythm_suffix(duration)?);
            builder = builder
                .vertex(&chord, "symbol", None)
                .map_err(|error| syntax(error.to_string()))?
                .edge(body, &chord, "child_of", None)
                .map_err(|error| syntax(error.to_string()))?
                .constraint(&chord, "literal-value", &literal);
            cursor = start + duration;
            if cursor % bar_ticks == 0 {
                builder = emit_bar(builder, body, counter)?;
            }
        }
    }
    if cursor > extent {
        return Err(unsupported(
            "section.duration_ticks",
            "section ends before its final event",
        ));
    }
    if cursor < extent {
        builder = emit_rests_until(builder, body, &mut cursor, extent, bar_ticks, counter)?;
    }
    if cursor % bar_ticks != 0 {
        builder = emit_bar(builder, body, counter)?;
    }
    Ok(builder)
}

fn emit_single_event(
    mut builder: SchemaBuilder,
    body: &str,
    event: &AnnotatedMidiEvent,
    bar_ticks: Ticks,
    cursor: &mut Ticks,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    builder = emit_pending_accent(builder, body, event, counter)?;
    let semantically_tied = event
        .decoration
        .articulations()
        .contains(&Articulation::Tie);
    let start = *cursor;
    let duration = event.duration_ticks();
    if crosses_bar(start, duration, bar_ticks) {
        return Err(unsupported(
            "event.timing",
            "phase one rejects events crossing a bar because Panproto does not reparse the required ABC tie across a bar line",
        ));
    }
    let mut segments = vec![duration];
    if semantically_tied {
        let unit = WHOLE / 64;
        if duration <= unit {
            return Err(unsupported(
                "tie",
                "a tied event must span at least two 1/64 units",
            ));
        }
        segments = vec![unit, duration - unit];
    }
    let segment_count = segments.len();
    for (index, segment) in segments.into_iter().enumerate() {
        builder = emit_note_construct(
            builder,
            body,
            event.event.pitch(),
            segment,
            index + 1 < segment_count,
            counter,
        )?;
        *cursor += segment;
        if *cursor % bar_ticks == 0 {
            builder = emit_bar(builder, body, counter)?;
        }
    }
    Ok(builder)
}

fn crosses_bar(start: Ticks, duration: Ticks, bar_ticks: Ticks) -> bool {
    start / bar_ticks != (start + duration - 1) / bar_ticks
}

fn emit_rests_until(
    mut builder: SchemaBuilder,
    body: &str,
    cursor: &mut Ticks,
    end: Ticks,
    bar_ticks: Ticks,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    while *cursor < end {
        let boundary = (*cursor / bar_ticks + 1) * bar_ticks;
        let segment_end = end.min(boundary);
        builder = emit_rest(builder, body, segment_end - *cursor, counter)?;
        *cursor = segment_end;
        if *cursor % bar_ticks == 0 {
            builder = emit_bar(builder, body, counter)?;
        }
    }
    Ok(builder)
}

fn emit_bar(
    builder: SchemaBuilder,
    body: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    let generic_bar = next_id(counter, "generic_bar");
    let bar = next_id(counter, "bar");
    builder
        .vertex(&generic_bar, "generic_bar_line", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(body, &generic_bar, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?
        .vertex(&bar, "bar_line", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(&generic_bar, &bar, "child_of", None)
        .map_err(|error| syntax(error.to_string()))
        .map(|builder| builder.constraint(&bar, "literal-value", "|"))
}

fn emit_pending_accent(
    mut builder: SchemaBuilder,
    body: &str,
    event: &AnnotatedMidiEvent,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    if event
        .decoration
        .articulations()
        .contains(&Articulation::Accent)
    {
        let symbol = next_id(counter, "decoration");
        builder = builder
            .vertex(&symbol, "symbol", None)
            .map_err(|error| syntax(error.to_string()))?
            .edge(body, &symbol, "child_of", None)
            .map_err(|error| syntax(error.to_string()))?
            .constraint(&symbol, "literal-value", "!accent! ");
    }
    Ok(builder)
}

fn emit_note_construct(
    builder: SchemaBuilder,
    body: &str,
    pitch: u8,
    duration: Ticks,
    tied: bool,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    let construct = next_id(counter, "construct");
    let tie = if tied { "-" } else { "" };
    let literal = format!(
        "{}{}{tie} ",
        abc_pitch_literal(pitch),
        abc_rhythm_suffix(duration)?
    );
    let builder = builder
        .vertex(&construct, "note_construct", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(body, &construct, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?;
    Ok(builder.constraint(&construct, "literal-value", &literal))
}

fn emit_rest(
    mut builder: SchemaBuilder,
    body: &str,
    duration: Ticks,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    let construct = next_id(counter, "construct");
    let literal = format!("z{} ", abc_rhythm_suffix(duration)?);
    builder = builder
        .vertex(&construct, "note_construct", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(body, &construct, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?
        .constraint(&construct, "literal-value", &literal);
    Ok(builder)
}

fn abc_rhythm_suffix(duration: Ticks) -> Result<String, ScoreRouteError> {
    let unit = WHOLE / 64;
    if duration <= 0 || duration % unit != 0 {
        return Err(unsupported(
            "duration",
            format!("{duration} ticks is outside the shared 1/64 grid"),
        ));
    }
    let multiplier = duration / unit;
    if multiplier == 1 {
        Ok(String::new())
    } else {
        Ok(multiplier.to_string())
    }
}

fn abc_pitch_literal(pitch: u8) -> String {
    let (alteration, letter, octave) = midi_to_abc(pitch);
    format!("{}{letter}{octave}", alteration.unwrap_or_default())
}

fn event_groups(
    events: &[AnnotatedMidiEvent],
) -> Result<Vec<Vec<AnnotatedMidiEvent>>, ScoreRouteError> {
    let mut groups: Vec<Vec<AnnotatedMidiEvent>> = Vec::new();
    for event in events {
        if event.start_tick() % (WHOLE / 64) != 0 || event.duration_ticks() % (WHOLE / 64) != 0 {
            return Err(unsupported(
                "timing",
                "event onset and duration must lie on the shared 1/64 grid",
            ));
        }
        if let Some(group) = groups.last_mut()
            && group[0].start_tick() == event.start_tick()
        {
            if group[0].duration_ticks() != event.duration_ticks()
                || group[0].decoration != event.decoration
            {
                return Err(unsupported(
                    "chord",
                    "coincident chord tones require equal durations and decorations",
                ));
            }
            group.push(event.clone());
        } else {
            groups.push(vec![event.clone()]);
        }
    }
    Ok(groups)
}

fn unsupported(field: impl Into<String>, detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::UnsupportedFocus {
        language: Language::Abc,
        field: field.into(),
        detail: detail.into(),
    }
}
