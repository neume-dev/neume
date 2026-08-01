//! Native Neume codec for the bounded annotated score subset.
//!
//! Projection uses the existing Neume parser and scheduler. Construction uses
//! the existing typed AST and unparser with visible multi-bar `pattern`
//! blocks. Runtime controls, transforms, tuning, automation, and other program
//! statements remain outside this score route.

use std::collections::{BTreeMap, BTreeSet};

use neume_core::ticks::Ticks;
use neume_core::{AnnotatedMidiEvent, Composition, Event, MidiEvent, Pattern, Section, Voice};
use neume_dsl::ast::{Expr, Program, Span, Stmt};

use crate::Language;
use crate::bridges::tidal_mini::name_event_for_bus;

use super::performance_score::{ScoreCarrier, ScoreTargetProfile};
use super::score::{
    FieldDisposition, FieldReport, Projection, ScoreComplement, ScoreDocument, ScoreRouteError,
    ScoreSemanticLens, ScoreSource, ScoreTarget, TranslationPolicy,
};

/// Partial semantic lens and canonical target constructor for bounded Neume
/// scores.
#[derive(Clone, Copy, Debug, Default)]
pub struct NeumeScoreCodec;

/// Bounded Neume score target profile.
#[must_use]
pub fn neume_score_profile() -> ScoreTargetProfile {
    ScoreTargetProfile {
        language: Language::Neume,
        carrier: ScoreCarrier::Text,
        native: vec![
            "title",
            "tempo",
            "meter",
            "voice.identity",
            "polyphony",
            "pitch.height",
            "timing.grid",
            "rests",
            "silent_extent",
            "routing.bus",
        ],
        normalized: vec!["pitch.spelling", "velocity"],
        retained: vec![
            "channel",
            "voice.role",
            "pattern.identity",
            "metadata.other",
            "layout",
        ],
        rejected: vec![
            "timeline",
            "chords",
            "overlap",
            "articulation",
            "pitch_bends",
            "decoration",
            "sample",
            "source_span",
            "transforms",
            "controls",
            "automation",
            "tuning",
            "program.other",
        ],
    }
}

impl ScoreSemanticLens for NeumeScoreCodec {
    fn project(
        &self,
        document: &ScoreDocument,
    ) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
        ensure_language(document)?;
        let source = document.text_source()?;
        let program = neume_dsl::parse(source).map_err(|error| syntax(error.to_string()))?;
        let declared = validate_program(&program)?;
        let schedule =
            neume_dsl::schedule(&program).map_err(|error| ScoreRouteError::UnsupportedSource {
                language: Language::Neume,
                detail: error.to_string(),
            })?;
        if schedule.ppq != 480 {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::Neume,
                detail: format!(
                    "bounded score route requires 480 PPQ, found {}",
                    schedule.ppq
                ),
            });
        }
        if schedule
            .pitch_bends
            .values()
            .any(|pattern| !pattern.events().is_empty())
        {
            return Err(ScoreRouteError::UnsupportedSource {
                language: Language::Neume,
                detail: "pitch bends belong to a richer Neume performance route".into(),
            });
        }
        let meter = neume_dsl::schedule::schedule_meter(schedule.meter);
        let bar_ticks = meter.ticks_per_bar();
        let extent = declared
            .iter()
            .map(|voice| Ticks::try_from(voice.bars).unwrap_or(Ticks::MAX) * bar_ticks)
            .max()
            .unwrap_or(0);
        let mut complement = document.complement.clone();
        complement
            .layouts
            .insert(Language::Neume, document.source.clone());
        let mut voices = Vec::with_capacity(declared.len());
        for declaration in declared {
            let pattern = schedule.voices.get(&declaration.name).ok_or_else(|| {
                ScoreRouteError::UnsupportedSource {
                    language: Language::Neume,
                    detail: format!("scheduler did not materialize voice `{}`", declaration.name),
                }
            })?;
            complement
                .voice_buses
                .insert(declaration.name.clone(), declaration.bus.clone());
            let native_channel = pattern.events().first().map_or_else(
                || {
                    if is_percussive(&declaration.bus) {
                        9
                    } else {
                        0
                    }
                },
                MidiEvent::channel,
            );
            if pattern
                .events()
                .iter()
                .any(|event| event.channel() != native_channel)
            {
                return Err(unsupported(format!(
                    "voice `{}` mixes native MIDI channels",
                    declaration.name
                )));
            }
            let channel = complement
                .voice_channels
                .get(&declaration.name)
                .copied()
                .unwrap_or(native_channel);
            let events = pattern
                .events()
                .iter()
                .map(|event| AnnotatedMidiEvent::from_midi(event.with_channel(channel)))
                .collect::<Vec<_>>();
            voices.push(Voice::new(
                declaration.name.clone(),
                Pattern::from_events(events, declaration.name.clone()),
                channel,
                complement
                    .voice_roles
                    .get(&declaration.name)
                    .cloned()
                    .unwrap_or_default(),
            ));
        }
        let mut focus = Composition::new(
            schedule.title,
            schedule.bpm,
            meter,
            vec![Section::new("score", 0, extent, voices)],
        );
        let native_title = focus.title.clone();
        complement.apply_to_focus(&mut focus);
        focus.title = native_title;
        focus.meter = meter;
        complement.capture_focus(&focus);
        neume_field_reports(
            Language::Neume,
            Language::Neume,
            &focus,
            TranslationPolicy::default(),
        )
        .and_then(|_| encode_program(&focus, &complement).map(|_| ()))
        .map_err(|error| {
            unsupported(format!(
                "source is outside the constructible score subset: {error}"
            ))
        })?;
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
                .insert(Language::Neume, original.source.clone());
            return Ok(ScoreDocument {
                language: Language::Neume,
                source: original.source.clone(),
                complement,
            });
        }
        self.create(&replacement.focus, replacement.complement.clone(), policy)
    }
}

impl ScoreTarget for NeumeScoreCodec {
    fn language(&self) -> Language {
        Language::Neume
    }

    fn create(
        &self,
        focus: &Composition<AnnotatedMidiEvent>,
        mut complement: ScoreComplement,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        let _ = neume_field_reports(Language::Neume, Language::Neume, focus, policy)?;
        complement.capture_focus(focus);
        if let Some(source) = complement.layouts.get(&Language::Neume).cloned() {
            let retained = ScoreDocument {
                language: Language::Neume,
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
        let source = encode_program(focus, &complement)?;
        complement
            .layouts
            .insert(Language::Neume, ScoreSource::text(source.clone()));
        Ok(ScoreDocument::new(Language::Neume, source, complement))
    }
}

#[derive(Clone, Debug)]
struct DeclaredVoice {
    name: String,
    bus: String,
    bars: usize,
}

fn validate_program(program: &Program) -> Result<Vec<DeclaredVoice>, ScoreRouteError> {
    let mut directives = BTreeSet::new();
    let mut voices = Vec::new();
    let mut voice_names = BTreeSet::new();
    for statement in &program.statements {
        match statement {
            Stmt::Directive { name, .. }
                if matches!(name.as_str(), "@bpm" | "@meter" | "@title" | "@ppq") =>
            {
                if !directives.insert(name.as_str()) {
                    return Err(unsupported(format!("duplicate score directive `{name}`")));
                }
            }
            Stmt::VoiceDecl {
                name, bus, body, ..
            } => {
                if !is_identifier(name) || !is_identifier(bus) {
                    return Err(unsupported(format!(
                        "voice name `{name}` and bus `{bus}` must be identifiers"
                    )));
                }
                if !voice_names.insert(name.as_str()) {
                    return Err(unsupported(format!("duplicate voice `{name}`")));
                }
                voices.push(DeclaredVoice {
                    name: name.clone(),
                    bus: bus.clone(),
                    bars: body_bars(body)?,
                });
            }
            _ => {
                return Err(unsupported(
                    "bounded Neume score source may contain only score directives and literal voice patterns",
                ));
            }
        }
    }
    if voices.is_empty() {
        return Err(unsupported(
            "bounded Neume score requires at least one voice",
        ));
    }
    Ok(voices)
}

fn body_bars(body: &Expr) -> Result<usize, ScoreRouteError> {
    match body {
        Expr::MiniString { .. } => Ok(1),
        Expr::Call {
            func, args, kwargs, ..
        } if func == "pattern"
            && kwargs.is_empty()
            && !args.is_empty()
            && args
                .iter()
                .all(|argument| matches!(argument, Expr::MiniString { .. })) =>
        {
            Ok(args.len())
        }
        _ => Err(unsupported(
            "score voice bodies must be one mini string or a visible pattern block",
        )),
    }
}

fn encode_program(
    focus: &Composition<AnnotatedMidiEvent>,
    complement: &ScoreComplement,
) -> Result<String, ScoreRouteError> {
    let section = &focus.sections[0];
    let bar_ticks = focus.meter.ticks_per_bar();
    let bars = usize::try_from(section.duration_ticks / bar_ticks).map_err(|_| {
        ScoreRouteError::UnsupportedFocus {
            language: Language::Neume,
            field: "silent_extent".into(),
            detail: "section bar count is not representable".into(),
        }
    })?;
    let mut statements = vec![
        Stmt::Directive {
            span: Span::default(),
            name: "@bpm".into(),
            value: Expr::Number {
                value: focus.bpm,
                is_float: focus.bpm.fract() != 0.0,
                unit: String::new(),
            },
        },
        Stmt::Directive {
            span: Span::default(),
            name: "@meter".into(),
            value: Expr::Fraction {
                numerator: i64::from(focus.meter.beats_per_bar),
                denominator: i64::from(focus.meter.beat_unit),
            },
        },
    ];
    if !focus.title.is_empty() {
        statements.push(Stmt::Directive {
            span: Span::default(),
            name: "@title".into(),
            value: Expr::StringLit {
                value: focus.title.clone(),
            },
        });
    }
    for voice in &section.voices {
        let bus = complement
            .voice_buses
            .get(&voice.name)
            .cloned()
            .unwrap_or_else(|| "synth".into());
        if !is_identifier(&voice.name) || !is_identifier(&bus) {
            return Err(ScoreRouteError::UnsupportedFocus {
                language: Language::Neume,
                field: "voice.identity_or_bus".into(),
                detail: format!(
                    "voice name {:?} and bus {:?} must be Neume identifiers",
                    voice.name, bus
                ),
            });
        }
        let args = (0..bars)
            .map(|bar| {
                encode_bar(
                    voice,
                    Ticks::try_from(bar).unwrap_or(Ticks::MAX) * bar_ticks,
                    bar_ticks,
                    &bus,
                )
                .map(|source| Expr::MiniString { source })
            })
            .collect::<Result<Vec<_>, _>>()?;
        statements.push(Stmt::VoiceDecl {
            span: Span::default(),
            name: voice.name.clone(),
            bus,
            body: Expr::Call {
                span: Span::default(),
                func: "pattern".into(),
                args,
                kwargs: Vec::new(),
            },
        });
    }
    Ok(neume_dsl::unparse(&Program { statements }))
}

fn encode_bar(
    voice: &Voice<AnnotatedMidiEvent>,
    start: Ticks,
    bar_ticks: Ticks,
    bus: &str,
) -> Result<String, ScoreRouteError> {
    let end = start + bar_ticks;
    let events = voice
        .pattern
        .events()
        .iter()
        .filter(|event| start <= event.start_tick() && event.start_tick() < end)
        .collect::<Vec<_>>();
    if events.is_empty() {
        return Ok("~".into());
    }
    let grid = events
        .iter()
        .map(|event| event.duration_ticks())
        .min()
        .unwrap_or(bar_ticks);
    if grid <= 0 || bar_ticks % grid != 0 || bar_ticks / grid > 4096 {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: Language::Neume,
            field: format!("voice.{}.timing.grid", voice.name),
            detail: "bar requires a positive bounded uniform grid".into(),
        });
    }
    let mut by_slot = BTreeMap::new();
    for (index, event) in events.iter().enumerate() {
        let local = event.start_tick() - start;
        if event.end_tick() > end
            || event.duration_ticks() != grid
            || local % grid != 0
            || by_slot.insert(local / grid, *event).is_some()
        {
            return Err(ScoreRouteError::UnsupportedFocus {
                language: Language::Neume,
                field: format!("voice.{}.event[{index}].timing", voice.name),
                detail: "visible Neume pattern blocks require one nonoverlapping note per uniform grid slot and no bar crossing".into(),
            });
        }
    }
    let percussive = is_percussive(bus);
    Ok((0..bar_ticks / grid)
        .map(|slot| {
            by_slot.get(&slot).map_or_else(
                || "~".into(),
                |event| name_event_for_bus(event.event.pitch(), event.event.channel(), percussive),
            )
        })
        .collect::<Vec<_>>()
        .join(" "))
}

pub(crate) fn neume_field_reports(
    _source: Language,
    target: Language,
    focus: &Composition<AnnotatedMidiEvent>,
    policy: TranslationPolicy,
) -> Result<Vec<FieldReport>, ScoreRouteError> {
    if focus.sections.len() != 1 {
        return Err(focus_error(
            "sections",
            "Neume score route requires exactly one section",
        ));
    }
    if !focus.timeline.is_empty() {
        return Err(focus_error(
            "timeline",
            "bounded Neume score route currently encodes one ambient tempo and meter",
        ));
    }
    let section = &focus.sections[0];
    let bar_ticks = focus.meter.ticks_per_bar();
    if section.start_tick != 0
        || section.duration_ticks <= 0
        || section.duration_ticks % bar_ticks != 0
        || section.voices.is_empty()
    {
        return Err(focus_error(
            "section",
            "section must start at zero, contain voices, and span complete bars",
        ));
    }
    if !focus.bpm.is_finite() || focus.bpm <= 0.0 {
        return Err(focus_error("tempo", "tempo must be finite and positive"));
    }
    if focus.title.contains(['\n', '\r', '\'']) {
        return Err(focus_error(
            "title",
            "native single-quoted title cannot contain quotes or line breaks",
        ));
    }
    let mut fields = vec![
        FieldReport::new("title", FieldDisposition::Native, "native @title directive"),
        FieldReport::new("tempo", FieldDisposition::Native, "native @bpm directive"),
        FieldReport::new("meter", FieldDisposition::Native, "native @meter directive"),
        FieldReport::new(
            "voice.identity",
            FieldDisposition::Native,
            "native voice declarations",
        ),
        FieldReport::new(
            "polyphony",
            FieldDisposition::Native,
            "concurrent native voice declarations",
        ),
        FieldReport::new(
            "pitch.height",
            FieldDisposition::Native,
            "native pitched mini tokens",
        ),
        FieldReport::new(
            "pitch.spelling",
            FieldDisposition::Normalized,
            "MIDI pitch uses canonical sharp mini spelling",
        ),
        FieldReport::new(
            "timing",
            FieldDisposition::Native,
            "visible multi-bar uniform-grid pattern blocks",
        ),
        FieldReport::new(
            "silent_extent",
            FieldDisposition::Native,
            "explicit rest slots pad every visible pattern block",
        ),
        FieldReport::new(
            "velocity",
            FieldDisposition::Normalized,
            "literal mini patterns use canonical velocity 100",
        ),
        FieldReport::new(
            "routing.bus",
            FieldDisposition::Native,
            "native voice on bus clause",
        ),
        FieldReport::new(
            "channel",
            FieldDisposition::Retained,
            "typed complement retains one MIDI channel per voice",
        ),
        FieldReport::new(
            "voice.role",
            FieldDisposition::Retained,
            "typed complement retains voice roles",
        ),
        FieldReport::new(
            "pattern.identity",
            FieldDisposition::Retained,
            "typed complement retains pattern names",
        ),
        FieldReport::new(
            "metadata.other",
            FieldDisposition::Retained,
            "typed complement retains metadata outside native @title",
        ),
        FieldReport::new(
            "layout",
            FieldDisposition::Retained,
            "typed complement retains every visited native source",
        ),
    ];
    let mut names = BTreeSet::new();
    for voice in &section.voices {
        if !names.insert(voice.name.as_str()) {
            return Err(focus_error("voice.identity", "voice names must be unique"));
        }
        for (index, event) in voice.pattern.events().iter().enumerate() {
            if event.event.velocity() != 100 {
                reject_or_lossy(
                    format!("voice.{}.event[{index}].velocity", voice.name),
                    "literal Neume mini patterns use velocity 100",
                    policy,
                    &mut fields,
                )?;
            }
            if event.event.channel() != voice.channel {
                reject_or_lossy(
                    format!("voice.{}.event[{index}].channel", voice.name),
                    "bounded score complement retains one channel per voice",
                    policy,
                    &mut fields,
                )?;
            }
            for (field, present, detail) in [
                (
                    "decoration",
                    !event.decoration.is_empty(),
                    "literal mini patterns do not encode event decoration",
                ),
                (
                    "sample",
                    event.sample.is_some(),
                    "score route does not treat sample names as performed pitch",
                ),
                (
                    "pitch_bends",
                    !event.bends.is_empty(),
                    "bounded score route does not encode pitch bends",
                ),
                (
                    "source_span",
                    event.source_span.is_some(),
                    "generated Neume source has new provenance",
                ),
            ] {
                if present {
                    reject_or_lossy(field, detail, policy, &mut fields)?;
                }
            }
        }
    }
    let _ = target;
    Ok(fields)
}

fn reject_or_lossy(
    field: impl Into<String>,
    detail: impl Into<String>,
    policy: TranslationPolicy,
    fields: &mut Vec<FieldReport>,
) -> Result<(), ScoreRouteError> {
    let field = field.into();
    let detail = detail.into();
    if policy.allow_lossy {
        fields.push(FieldReport::new(field, FieldDisposition::Lossy, detail));
        Ok(())
    } else {
        Err(focus_error(field, detail))
    }
}

fn ensure_language(document: &ScoreDocument) -> Result<(), ScoreRouteError> {
    if document.language == Language::Neume {
        Ok(())
    } else {
        Err(ScoreRouteError::WrongLanguage {
            expected: Language::Neume,
            actual: document.language,
        })
    }
}

fn is_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|character| character == '_' || character.is_ascii_alphabetic())
        && chars.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

fn is_percussive(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    value.contains("drum")
        || value.contains("perc")
        || value.contains("beat")
        || value.contains("kit")
}

fn syntax(detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::Syntax {
        language: Language::Neume,
        detail: detail.into(),
    }
}

fn unsupported(detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::UnsupportedSource {
        language: Language::Neume,
        detail: detail.into(),
    }
}

fn focus_error(field: impl Into<String>, detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::UnsupportedFocus {
        language: Language::Neume,
        field: field.into(),
        detail: detail.into(),
    }
}
