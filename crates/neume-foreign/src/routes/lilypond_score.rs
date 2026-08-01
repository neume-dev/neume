//! LilyPond codec for the annotated score route.

use neume_core::articulation::Articulation;
use neume_core::ticks::{Meter, Ticks, WHOLE};
use neume_core::{AnnotatedMidiEvent, Composition, Event, Pattern, Section, Voice};
use panproto_parse::LayoutPolicy;
use panproto_schema::{Schema, SchemaBuilder};

use crate::bridges::lilypond::{lilypond_block_to_annotated_pattern, parse_lilypond_pitch};
use crate::bridges::lilypond_emit::midi_pitch_to_lilypond;
use crate::registry::{Language, Registry};
use crate::views::lilypond_view::{
    emit_escaped_word, emit_punctuation, emit_quoted_string, emit_symbol, emit_unsigned_integer,
    lilypond_protocol, next_id,
};

use super::schema::{children, descendants_of_kind, literal};
use super::score::{
    Projection, ScoreComplement, ScoreDocument, ScoreRouteError, ScoreSemanticLens, ScoreTarget,
    TranslationPolicy, canonicalized_event, coalesce_tied_events, common_field_reports,
};

/// Partial semantic lens and canonical target constructor for LilyPond scores.
#[derive(Clone, Copy, Debug, Default)]
pub struct LilypondScoreCodec;

impl ScoreSemanticLens for LilypondScoreCodec {
    fn project(
        &self,
        document: &ScoreDocument,
    ) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
        ensure_language(document, Language::Lilypond)?;
        let source = document.text_source()?;
        let schema = Registry::global()
            .parse(Language::Lilypond, source.as_bytes(), "score-route.ly")
            .map_err(|error| syntax(error.to_string()))?;
        let mut focus = decode_score(&schema)?;
        let mut complement = document.complement.clone();
        complement
            .layouts
            .insert(Language::Lilypond, document.source.clone());
        complement.apply_to_focus(&mut focus);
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
                .insert(Language::Lilypond, original.source.clone());
            return Ok(ScoreDocument {
                language: Language::Lilypond,
                source: original.source.clone(),
                complement,
            });
        }
        self.create(&replacement.focus, replacement.complement.clone(), policy)
    }
}

impl ScoreTarget for LilypondScoreCodec {
    fn language(&self) -> Language {
        Language::Lilypond
    }

    fn create(
        &self,
        focus: &Composition<AnnotatedMidiEvent>,
        mut complement: ScoreComplement,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        let _ = common_field_reports(Language::Lilypond, Language::Lilypond, focus, policy)?;
        complement.capture_focus(focus);
        if let Some(source) = complement.layouts.get(&Language::Lilypond).cloned() {
            let retained = ScoreDocument {
                language: Language::Lilypond,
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
            .insert(Language::Lilypond, super::ScoreSource::text(source.clone()));
        Ok(ScoreDocument::new(Language::Lilypond, source, complement))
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
        language: Language::Lilypond,
        detail: detail.into(),
    }
}

fn decode_score(schema: &Schema) -> Result<Composition<AnnotatedMidiEvent>, ScoreRouteError> {
    let root = schema
        .vertices
        .values()
        .find(|vertex| vertex.kind.as_ref() == "lilypond_program")
        .ok_or_else(|| syntax("missing lilypond_program root"))?;
    let root_children = children(schema, root.id.as_ref());
    let mut bpm = 120.0;
    let mut meter = Meter::standard();
    let mut voices = Vec::new();
    let mut maximum_extent = 0;
    let mut saw_parallel_music = false;
    let mut index = 0;

    while index < root_children.len() {
        let vertex = root_children[index];
        match vertex.kind.as_ref() {
            "escaped_word" => {
                let command = literal(schema, vertex.id.as_ref()).unwrap_or_default();
                match command.as_str() {
                    "\\version" => {
                        index += 2;
                        continue;
                    }
                    "\\tempo" => {
                        let value = root_children[index + 1..]
                            .iter()
                            .skip_while(|candidate| {
                                candidate.kind.as_ref() != "punctuation"
                                    || literal(schema, candidate.id.as_ref()).as_deref()
                                        != Some("=")
                            })
                            .skip(1)
                            .find(|candidate| candidate.kind.as_ref() == "unsigned_integer")
                            .and_then(|candidate| literal(schema, candidate.id.as_ref()))
                            .and_then(|value| value.parse::<f64>().ok())
                            .ok_or_else(|| syntax("invalid \\tempo directive"))?;
                        bpm = value;
                    }
                    "\\time" => {
                        let fraction = root_children
                            .get(index + 1)
                            .filter(|candidate| candidate.kind.as_ref() == "fraction")
                            .and_then(|candidate| literal(schema, candidate.id.as_ref()))
                            .ok_or_else(|| syntax("invalid \\time directive"))?;
                        meter = parse_meter(&fraction)?;
                        index += 2;
                        continue;
                    }
                    other => {
                        return Err(ScoreRouteError::UnsupportedSource {
                            language: Language::Lilypond,
                            detail: format!("top-level command `{other}` is outside phase one"),
                        });
                    }
                }
            }
            "parallel_music" => {
                if saw_parallel_music {
                    return Err(unsupported_source(
                        "phase one accepts exactly one simultaneous score container",
                    ));
                }
                saw_parallel_music = true;
                decode_parallel_music(
                    schema,
                    vertex.id.as_ref(),
                    &mut voices,
                    &mut maximum_extent,
                )?;
            }
            "unsigned_integer" | "punctuation" | "fraction" | "string" | "comment" => {}
            kind => {
                return Err(ScoreRouteError::UnsupportedSource {
                    language: Language::Lilypond,
                    detail: format!("top-level vertex `{kind}` is outside phase one"),
                });
            }
        }
        index += 1;
    }

    let section = Section::new("score", 0, maximum_extent, voices);
    Ok(Composition::new("", bpm, meter, vec![section]))
}

fn decode_parallel_music(
    schema: &Schema,
    parallel: &str,
    voices: &mut Vec<Voice<AnnotatedMidiEvent>>,
    maximum_extent: &mut Ticks,
) -> Result<(), ScoreRouteError> {
    let items = children(schema, parallel);
    let mut pending_name = None;
    for item in items {
        match item.kind.as_ref() {
            "named_context" => {
                if pending_name.is_some() {
                    return Err(unsupported_source(
                        "named LilyPond voice has no following expression block",
                    ));
                }
                pending_name = Some(
                    descendants_of_kind(schema, item.id.as_ref(), "string_fragment")
                        .first()
                        .and_then(|fragment| literal(schema, fragment.id.as_ref()))
                        .filter(|name| !name.is_empty())
                        .unwrap_or_else(|| format!("voice_{}", voices.len() + 1)),
                );
            }
            "expression_block" => {
                let name = pending_name.take().ok_or_else(|| {
                    unsupported_source("expression block has no named Voice context")
                })?;
                let projection = lilypond_block_to_annotated_pattern(schema, item.id.as_ref())
                    .map_err(|error| unsupported_source(error.to_string()))?;
                *maximum_extent = (*maximum_extent).max(projection.duration_ticks);
                let pattern = coalesce_tied_events(&projection.pattern)?;
                voices.push(Voice::new(
                    name.clone(),
                    Pattern::from_events(pattern.events().to_vec(), name),
                    0,
                    "",
                ));
            }
            "parallel_music_separator" => {
                if pending_name.is_some() {
                    return Err(unsupported_source(
                        "parallel separator occurs inside a named voice",
                    ));
                }
            }
            kind => {
                return Err(unsupported_source(format!(
                    "parallel music vertex `{kind}` is outside phase one"
                )));
            }
        }
    }
    if pending_name.is_some() || voices.is_empty() {
        return Err(unsupported_source(
            "parallel score must contain complete named voices",
        ));
    }
    Ok(())
}

fn unsupported_source(detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::UnsupportedSource {
        language: Language::Lilypond,
        detail: detail.into(),
    }
}

fn parse_meter(value: &str) -> Result<Meter, ScoreRouteError> {
    let (beats, unit) = value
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
    let protocol = lilypond_protocol();
    let mut builder = SchemaBuilder::new(&protocol)
        .vertex("root", "lilypond_program", None)
        .map_err(|error| syntax(error.to_string()))?;
    let mut counter = 0;
    builder = emit_escaped_word(builder, "root", "\\version", &mut counter).map_err(syntax)?;
    builder = emit_quoted_string(builder, "root", "2.24.0", &mut counter).map_err(syntax)?;
    builder = emit_escaped_word(builder, "root", "\\tempo", &mut counter).map_err(syntax)?;
    builder = emit_unsigned_integer(builder, "root", "4", &mut counter).map_err(syntax)?;
    builder = emit_punctuation(builder, "root", "=", &mut counter).map_err(syntax)?;
    builder = emit_unsigned_integer(
        builder,
        "root",
        &(focus.bpm as u32).to_string(),
        &mut counter,
    )
    .map_err(syntax)?;
    builder = emit_escaped_word(builder, "root", "\\time", &mut counter).map_err(syntax)?;
    builder = emit_fraction(
        builder,
        "root",
        &format!("{}/{}", focus.meter.beats_per_bar, focus.meter.beat_unit),
        &mut counter,
    )?;

    let section = &focus.sections[0];
    let parallel = next_id(&mut counter);
    builder = builder
        .vertex(&parallel, "parallel_music", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge("root", &parallel, "child_of", None)
        .map_err(|error| syntax(error.to_string()))?;
    for (voice_index, voice) in section.voices.iter().enumerate() {
        if voice_index > 0 {
            let separator = next_id(&mut counter);
            builder = builder
                .vertex(&separator, "parallel_music_separator", None)
                .map_err(|error| syntax(error.to_string()))?
                .edge(&parallel, &separator, "child_of", None)
                .map_err(|error| syntax(error.to_string()))?
                .constraint(&separator, "literal-value", "\\\\");
        }
        let context = next_id(&mut counter);
        builder = builder
            .vertex(&context, "named_context", None)
            .map_err(|error| syntax(error.to_string()))?
            .edge(&parallel, &context, "child_of", None)
            .map_err(|error| syntax(error.to_string()))?;
        builder = emit_escaped_word(builder, &context, "\\new", &mut counter).map_err(syntax)?;
        builder = emit_symbol(builder, &context, "Voice", &mut counter).map_err(syntax)?;
        builder = emit_punctuation(builder, &context, "=", &mut counter).map_err(syntax)?;
        builder =
            emit_quoted_string(builder, &context, &voice.name, &mut counter).map_err(syntax)?;

        let block = next_id(&mut counter);
        builder = builder
            .vertex(&block, "expression_block", None)
            .map_err(|error| syntax(error.to_string()))?
            .edge(&parallel, &block, "child_of", None)
            .map_err(|error| syntax(error.to_string()))?;
        builder = emit_voice(
            builder,
            &block,
            voice.pattern.events(),
            section.duration_ticks,
            policy,
            &mut counter,
        )?;
    }

    let schema = builder
        .build_abstract()
        .map_err(|error| syntax(error.to_string()))?;
    let bytes = Registry::global()
        .inner()
        .pretty_with_protocol("lilypond", &schema, &LayoutPolicy::default())
        .map_err(|error| syntax(error.to_string()))?;
    String::from_utf8(bytes).map_err(|error| syntax(error.to_string()))
}

fn emit_fraction(
    builder: SchemaBuilder,
    parent: &str,
    value: &str,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    let id = next_id(counter);
    builder
        .vertex(&id, "fraction", None)
        .map_err(|error| syntax(error.to_string()))?
        .edge(parent, &id, "child_of", None)
        .map_err(|error| syntax(error.to_string()))
        .map(|builder| builder.constraint(&id, "literal-value", value))
}

fn emit_voice(
    mut builder: SchemaBuilder,
    block: &str,
    source_events: &[AnnotatedMidiEvent],
    extent: Ticks,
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
            builder = emit_rests(builder, block, start - cursor, counter)?;
        }
        let duration = group[0].duration_ticks();
        let tied = group[0]
            .decoration
            .articulations()
            .contains(&Articulation::Tie);
        let components = if tied {
            tied_duration_components(duration)?
        } else {
            duration_components(duration)?
        };
        let component_count = components.len();
        for (component_index, component) in components.into_iter().enumerate() {
            builder = emit_group_component(builder, block, &group, component, counter)?;
            builder = emit_component_articulations(
                builder,
                block,
                &group[0],
                component_index == 0,
                component_index + 1 < component_count,
                counter,
            )?;
        }
        cursor = start + duration;
    }
    if cursor > extent {
        return Err(unsupported(
            "section.duration_ticks",
            "section ends before its final event",
        ));
    }
    if cursor < extent {
        builder = emit_rests(builder, block, extent - cursor, counter)?;
    }
    Ok(builder)
}

fn event_groups(
    events: &[AnnotatedMidiEvent],
) -> Result<Vec<Vec<AnnotatedMidiEvent>>, ScoreRouteError> {
    let mut groups: Vec<Vec<AnnotatedMidiEvent>> = Vec::new();
    for event in events {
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

#[derive(Clone, Copy)]
struct LilyDuration {
    denominator: u32,
    dotted: bool,
}

fn duration_components(duration: Ticks) -> Result<Vec<LilyDuration>, ScoreRouteError> {
    let grid = WHOLE / 64;
    if duration <= 0 || duration % grid != 0 {
        return Err(unsupported(
            "duration",
            format!("{duration} ticks is outside the shared 1/64 grid"),
        ));
    }
    for denominator in [1_u32, 2, 4, 8, 16, 32, 64] {
        let base = WHOLE / i64::from(denominator);
        if duration == base {
            return Ok(vec![LilyDuration {
                denominator,
                dotted: false,
            }]);
        }
        if duration == base + base / 2 {
            return Ok(vec![LilyDuration {
                denominator,
                dotted: true,
            }]);
        }
    }
    let mut remaining = duration;
    let mut components = Vec::new();
    for denominator in [1_u32, 2, 4, 8, 16, 32, 64] {
        let base = WHOLE / i64::from(denominator);
        while remaining >= base {
            components.push(LilyDuration {
                denominator,
                dotted: false,
            });
            remaining -= base;
        }
    }
    if remaining != 0 || components.is_empty() {
        return Err(unsupported(
            "duration",
            format!("{duration} ticks cannot be decomposed exactly"),
        ));
    }
    Ok(components)
}

fn tied_duration_components(duration: Ticks) -> Result<Vec<LilyDuration>, ScoreRouteError> {
    let grid = WHOLE / 64;
    if duration <= grid {
        return Err(unsupported(
            "tie",
            "a tied event must span at least two 1/64 units",
        ));
    }
    let mut components = vec![LilyDuration {
        denominator: 64,
        dotted: false,
    }];
    components.extend(duration_components(duration - grid)?);
    Ok(components)
}

fn emit_group_component(
    mut builder: SchemaBuilder,
    block: &str,
    group: &[AnnotatedMidiEvent],
    component: LilyDuration,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    if group.len() == 1 {
        builder = emit_pitch(builder, block, group[0].event.pitch(), counter)?;
    } else {
        let chord = next_id(counter);
        builder = builder
            .vertex(&chord, "chord", None)
            .map_err(|error| syntax(error.to_string()))?
            .edge(block, &chord, "child_of", None)
            .map_err(|error| syntax(error.to_string()))?;
        for event in group {
            builder = emit_pitch(builder, &chord, event.event.pitch(), counter)?;
        }
    }
    builder = emit_unsigned_integer(builder, block, &component.denominator.to_string(), counter)
        .map_err(syntax)?;
    if component.dotted {
        builder = emit_punctuation(builder, block, ".", counter).map_err(syntax)?;
    }
    Ok(builder)
}

fn emit_rests(
    mut builder: SchemaBuilder,
    parent: &str,
    mut ticks: Ticks,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    for denominator in [1_u32, 2, 4, 8, 16, 32, 64] {
        let duration = WHOLE / i64::from(denominator);
        while ticks >= duration {
            builder = emit_symbol(builder, parent, "r", counter).map_err(syntax)?;
            builder = emit_unsigned_integer(builder, parent, &denominator.to_string(), counter)
                .map_err(syntax)?;
            ticks -= duration;
        }
    }
    if ticks != 0 {
        return Err(unsupported(
            "rest",
            format!("{ticks} residual ticks cannot be represented exactly"),
        ));
    }
    Ok(builder)
}

fn emit_pitch(
    mut builder: SchemaBuilder,
    parent: &str,
    pitch: u8,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    let (letter, accidental, octave) = midi_pitch_to_lilypond(pitch);
    let symbol = format!("{letter}{accidental}");
    if parse_lilypond_pitch(&symbol).is_none() {
        return Err(unsupported(
            "pitch",
            format!("cannot encode MIDI pitch {pitch}"),
        ));
    }
    builder = emit_symbol(builder, parent, &symbol, counter).map_err(syntax)?;
    for punctuation in octave.chars() {
        builder =
            emit_punctuation(builder, parent, &punctuation.to_string(), counter).map_err(syntax)?;
    }
    Ok(builder)
}

fn emit_component_articulations(
    mut builder: SchemaBuilder,
    parent: &str,
    event: &AnnotatedMidiEvent,
    first_component: bool,
    synthetic_tie: bool,
    counter: &mut usize,
) -> Result<SchemaBuilder, ScoreRouteError> {
    for articulation in event.decoration.articulations() {
        match articulation {
            Articulation::Accent if first_component => {
                builder = emit_punctuation(builder, parent, "-", counter).map_err(syntax)?;
                builder = emit_punctuation(builder, parent, ">", counter).map_err(syntax)?;
            }
            Articulation::Accent | Articulation::Tie => {}
            other => {
                return Err(unsupported(
                    "decoration",
                    format!("articulation {other:?} is outside phase one"),
                ));
            }
        }
    }
    if synthetic_tie {
        builder = emit_punctuation(builder, parent, "~", counter).map_err(syntax)?;
    }
    Ok(builder)
}

fn unsupported(field: impl Into<String>, detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::UnsupportedFocus {
        language: Language::Lilypond,
        field: field.into(),
        detail: detail.into(),
    }
}
