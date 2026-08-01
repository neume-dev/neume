//! Executable score codecs for Csound and SuperCollider.
//!
//! These codecs share the established annotated score focus. They do not
//! claim arbitrary orchestra code, synth graphs, patterns, or transforms as
//! score semantics. Csound accepts its canonical oscillator score subset.
//! SuperCollider accepts the genuinely finite, sequential `Pdef(Pbind(...))`
//! subset emitted by this route.

use neume_core::{AnnotatedMidiEvent, Composition, Event};

use crate::Language;
use crate::views::{csound_view, supercollider_view};

use super::performance_score::{ScoreCarrier, ScoreTargetProfile};
use super::score::{
    FieldDisposition, FieldReport, Projection, ScoreComplement, ScoreDocument, ScoreRouteError,
    ScoreSemanticLens, ScoreSource, ScoreTarget, TranslationPlan, TranslationPolicy,
    TranslationResult,
};

/// Partial semantic lens and canonical target constructor for Csound scores.
#[derive(Clone, Copy, Debug, Default)]
pub struct CsoundScoreCodec;

/// Partial semantic lens and canonical target constructor for finite
/// SuperCollider scores.
#[derive(Clone, Copy, Debug, Default)]
pub struct SuperColliderScoreCodec;

/// Csound score target profile.
#[must_use]
pub fn csound_score_profile() -> ScoreTargetProfile {
    ScoreTargetProfile {
        language: Language::Csound,
        carrier: ScoreCarrier::Text,
        native: vec![
            "tempo",
            "voice.identity",
            "polyphony",
            "pitch.height",
            "timing",
            "chords",
            "rests",
            "silent_extent",
            "velocity",
        ],
        normalized: vec!["amplitude", "score.framing"],
        retained: vec![
            "title",
            "meter",
            "channel",
            "voice.role",
            "pattern.identity",
            "metadata.other",
            "routing.bus",
            "layout",
        ],
        rejected: vec![
            "timeline",
            "pitch.spelling",
            "articulation",
            "pitch_bends",
            "decoration",
            "sample",
            "source_span",
            "orchestra.custom",
        ],
    }
}

/// Finite SuperCollider score target profile.
#[must_use]
pub fn supercollider_score_profile() -> ScoreTargetProfile {
    ScoreTargetProfile {
        language: Language::SuperCollider,
        carrier: ScoreCarrier::Text,
        native: vec![
            "tempo",
            "voice.identity",
            "polyphony",
            "pitch.height",
            "timing",
            "rests",
            "silent_extent",
            "velocity",
        ],
        normalized: vec!["amplitude", "event_stream.framing"],
        retained: vec![
            "title",
            "meter",
            "channel",
            "voice.role",
            "pattern.identity",
            "metadata.other",
            "routing.bus",
            "layout",
        ],
        rejected: vec![
            "timeline",
            "chords",
            "overlap",
            "pitch.spelling",
            "articulation",
            "pitch_bends",
            "decoration",
            "sample",
            "source_span",
            "pattern.transforms",
            "controls.other",
            "synth_graph",
        ],
    }
}

impl ScoreSemanticLens for CsoundScoreCodec {
    fn project(
        &self,
        document: &ScoreDocument,
    ) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
        ensure_language(document, Language::Csound)?;
        csound_view::project_score(document)
    }

    fn put(
        &self,
        original: &ScoreDocument,
        replacement: &Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        put_with(self, original, replacement, policy)
    }
}

impl ScoreTarget for CsoundScoreCodec {
    fn language(&self) -> Language {
        Language::Csound
    }

    fn create(
        &self,
        focus: &Composition<AnnotatedMidiEvent>,
        mut complement: ScoreComplement,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        let _ = engine_field_reports(Language::Csound, Language::Csound, focus, policy)?;
        complement.capture_focus(focus);
        complement
            .retained_meters
            .insert(Language::Csound, focus.meter);
        if let Some(source) = complement.layouts.get(&Language::Csound).cloned() {
            let retained = ScoreDocument {
                language: Language::Csound,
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
        let source = csound_view::emit_score(focus, &complement)?;
        complement
            .layouts
            .insert(Language::Csound, ScoreSource::text(source.clone()));
        Ok(ScoreDocument::new(Language::Csound, source, complement))
    }
}

impl ScoreSemanticLens for SuperColliderScoreCodec {
    fn project(
        &self,
        document: &ScoreDocument,
    ) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
        ensure_language(document, Language::SuperCollider)?;
        supercollider_view::project_score(document)
    }

    fn put(
        &self,
        original: &ScoreDocument,
        replacement: &Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        put_with(self, original, replacement, policy)
    }
}

impl ScoreTarget for SuperColliderScoreCodec {
    fn language(&self) -> Language {
        Language::SuperCollider
    }

    fn create(
        &self,
        focus: &Composition<AnnotatedMidiEvent>,
        mut complement: ScoreComplement,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        let _ = engine_field_reports(
            Language::SuperCollider,
            Language::SuperCollider,
            focus,
            policy,
        )?;
        complement.capture_focus(focus);
        complement
            .retained_meters
            .insert(Language::SuperCollider, focus.meter);
        if let Some(source) = complement.layouts.get(&Language::SuperCollider).cloned() {
            let retained = ScoreDocument {
                language: Language::SuperCollider,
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
        let source = supercollider_view::emit_score(focus, &complement)?;
        complement
            .layouts
            .insert(Language::SuperCollider, ScoreSource::text(source.clone()));
        Ok(ScoreDocument::new(
            Language::SuperCollider,
            source,
            complement,
        ))
    }
}

/// Translate a Csound score document into finite SuperCollider score source.
pub fn translate_csound_to_supercollider(
    source: &ScoreDocument,
    policy: TranslationPolicy,
) -> Result<TranslationResult, ScoreRouteError> {
    let projection = CsoundScoreCodec.project(source)?;
    translate_projection(
        Language::Csound,
        &SuperColliderScoreCodec,
        &projection,
        policy,
    )
}

/// Translate a finite SuperCollider score document into Csound score source.
pub fn translate_supercollider_to_csound(
    source: &ScoreDocument,
    policy: TranslationPolicy,
) -> Result<TranslationResult, ScoreRouteError> {
    let projection = SuperColliderScoreCodec.project(source)?;
    translate_projection(
        Language::SuperCollider,
        &CsoundScoreCodec,
        &projection,
        policy,
    )
}

fn translate_projection<T: ScoreTarget>(
    source: Language,
    target: &T,
    projection: &Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>,
    policy: TranslationPolicy,
) -> Result<TranslationResult, ScoreRouteError> {
    let fields = engine_field_reports(source, target.language(), &projection.focus, policy)?;
    let document = target.create(&projection.focus, projection.complement.clone(), policy)?;
    Ok(TranslationResult {
        document,
        plan: TranslationPlan::from_fields(source, target.language(), fields),
    })
}

fn put_with<C: ScoreTarget>(
    codec: &C,
    original: &ScoreDocument,
    replacement: &Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>,
    policy: TranslationPolicy,
) -> Result<ScoreDocument, ScoreRouteError> {
    let current = codec.project(original)?;
    if current.focus == replacement.focus {
        let mut complement = replacement.complement.clone();
        complement
            .layouts
            .insert(codec.language(), original.source.clone());
        return Ok(ScoreDocument {
            language: codec.language(),
            source: original.source.clone(),
            complement,
        });
    }
    codec.create(&replacement.focus, replacement.complement.clone(), policy)
}

pub(crate) fn engine_field_reports(
    _source: Language,
    target: Language,
    focus: &Composition<AnnotatedMidiEvent>,
    policy: TranslationPolicy,
) -> Result<Vec<FieldReport>, ScoreRouteError> {
    validate_shape(target, focus)?;
    let section = &focus.sections[0];
    let mut fields = vec![
        FieldReport::new("tempo", FieldDisposition::Native, "native tempo assignment"),
        FieldReport::new(
            "meter",
            FieldDisposition::Retained,
            "typed complement retains the ambient meter",
        ),
        FieldReport::new(
            "voice.identity",
            FieldDisposition::Native,
            "native instrument or Pdef identity",
        ),
        FieldReport::new(
            "polyphony",
            FieldDisposition::Native,
            "native concurrent instruments or Pdefs",
        ),
        FieldReport::new(
            "pitch.height",
            FieldDisposition::Native,
            "native MIDI pitch",
        ),
        FieldReport::new(
            "pitch.spelling",
            FieldDisposition::Normalized,
            "the score focus carries performed pitch height, not enharmonic spelling",
        ),
        FieldReport::new(
            "timing",
            FieldDisposition::Native,
            "native event durations and rests",
        ),
        FieldReport::new(
            "silent_extent",
            FieldDisposition::Native,
            if target == Language::Csound {
                "native f 0 score-end statement"
            } else {
                "finite Pseq streams include trailing Rest extent"
            },
        ),
        FieldReport::new(
            "velocity",
            FieldDisposition::Normalized,
            "MIDI velocity maps deterministically to target amplitude and back",
        ),
        FieldReport::new(
            "channel",
            FieldDisposition::Retained,
            "typed complement retains per-voice MIDI channels",
        ),
        FieldReport::new(
            "voice.role",
            FieldDisposition::Retained,
            "typed complement retains per-voice role labels",
        ),
        FieldReport::new(
            "pattern.identity",
            FieldDisposition::Retained,
            "typed complement retains pattern names independently from voice identities",
        ),
        FieldReport::new(
            "title",
            FieldDisposition::Retained,
            "typed complement retains the composition title",
        ),
        FieldReport::new(
            "metadata.other",
            FieldDisposition::Retained,
            "typed complement retains composition and section metadata",
        ),
        FieldReport::new(
            "routing.bus",
            FieldDisposition::Retained,
            "typed complement retains Neume bus identity",
        ),
        FieldReport::new(
            "layout",
            FieldDisposition::Retained,
            "typed complement retains every visited native source",
        ),
    ];
    if target == Language::Csound {
        fields.push(FieldReport::new(
            "chords",
            FieldDisposition::Native,
            "simultaneous i-statements preserve chord onsets",
        ));
    } else {
        fields.push(FieldReport::new(
            "event_stream.framing",
            FieldDisposition::Normalized,
            "score construction uses one finite Pseq per Pbind field",
        ));
    }

    for voice in &section.voices {
        validate_identifier(target, &voice.name, "voice.identity")?;
        let mut cursor = 0;
        for (index, event) in voice.pattern.events().iter().enumerate() {
            if event.start_tick() < 0
                || event.duration_ticks() <= 0
                || event.end_tick() > section.duration_ticks
            {
                return Err(ScoreRouteError::UnsupportedFocus {
                    language: target,
                    field: format!("voice.{}.event[{index}].timing", voice.name),
                    detail: "events must have nonnegative starts, positive durations, and fit the section extent".into(),
                });
            }
            if target == Language::SuperCollider && event.start_tick() < cursor {
                return Err(ScoreRouteError::UnsupportedFocus {
                    language: target,
                    field: format!("voice.{}.event[{index}].overlap", voice.name),
                    detail: "the finite Pbind score subset is sequential and cannot encode chords or overlaps".into(),
                });
            }
            if event.event.channel() != voice.channel {
                reject_or_lossy(
                    target,
                    format!("voice.{}.event[{index}].channel", voice.name),
                    "engine score targets retain one channel per voice, not per-event channel changes",
                    policy,
                    &mut fields,
                )?;
            }
            cursor = event.end_tick();
            for (field, present, detail) in [
                (
                    "decoration",
                    !event.decoration.is_empty(),
                    "engine score targets do not encode notation decoration",
                ),
                (
                    "sample",
                    event.sample.is_some(),
                    "engine score targets do not encode sample-bank references",
                ),
                (
                    "pitch_bends",
                    !event.bends.is_empty(),
                    "engine score targets do not encode per-note pitch bends",
                ),
                (
                    "source_span",
                    event.source_span.is_some(),
                    "generated target source has new provenance",
                ),
            ] {
                if present {
                    reject_or_lossy(target, field, detail, policy, &mut fields)?;
                }
            }
        }
    }
    Ok(fields)
}

fn validate_shape(
    target: Language,
    focus: &Composition<AnnotatedMidiEvent>,
) -> Result<(), ScoreRouteError> {
    if focus.sections.len() != 1 {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "sections".into(),
            detail: "engine score routes require exactly one section".into(),
        });
    }
    if !focus.timeline.is_empty() {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "timeline".into(),
            detail: "engine score routes currently encode one ambient tempo".into(),
        });
    }
    let section = &focus.sections[0];
    if section.start_tick != 0 || section.duration_ticks <= 0 || section.voices.is_empty() {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "section".into(),
            detail: "the section must start at zero, have positive extent, and contain voices"
                .into(),
        });
    }
    if !focus.bpm.is_finite() || focus.bpm <= 0.0 {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "tempo".into(),
            detail: "tempo must be finite and positive".into(),
        });
    }
    let mut names = std::collections::BTreeSet::new();
    for voice in &section.voices {
        if voice.pattern.events().is_empty() {
            return Err(ScoreRouteError::UnsupportedFocus {
                language: target,
                field: format!("voice.{}", voice.name),
                detail: "every engine score voice must contain at least one note".into(),
            });
        }
        if !names.insert(voice.name.as_str()) {
            return Err(ScoreRouteError::UnsupportedFocus {
                language: target,
                field: "voice.identity".into(),
                detail: "voice names must be unique".into(),
            });
        }
    }
    Ok(())
}

fn validate_identifier(
    language: Language,
    value: &str,
    field: &str,
) -> Result<(), ScoreRouteError> {
    let mut chars = value.chars();
    let valid = chars
        .next()
        .is_some_and(|character| character == '_' || character.is_ascii_alphabetic())
        && chars.all(|character| character == '_' || character.is_ascii_alphanumeric());
    if valid {
        Ok(())
    } else {
        Err(ScoreRouteError::UnsupportedFocus {
            language,
            field: field.into(),
            detail: format!("`{value}` is not a native identifier"),
        })
    }
}

fn reject_or_lossy(
    target: Language,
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
        Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field,
            detail,
        })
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
