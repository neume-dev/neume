//! Route selection for the shared annotated score capability.

use neume_core::{AnnotatedMidiEvent, Composition};

use crate::Language;

use super::engine_score::{CsoundScoreCodec, SuperColliderScoreCodec, engine_field_reports};
use super::neume_score::{NeumeScoreCodec, neume_field_reports};
use super::performance_score::{MusicXmlScoreCodec, SmfScoreCodec, performance_field_reports};
use super::score::{
    FieldReport, Projection, ScoreComplement, ScoreDocument, ScoreRouteError, ScoreSemanticLens,
    ScoreTarget, TranslationPlan, TranslationPolicy, TranslationResult, common_field_reports,
};
use super::{AbcScoreCodec, LilypondScoreCodec};

/// One registered codec for the annotated score capability.
///
/// This enum is route selection, not a universal syntax or semantic model.
/// Every variant delegates to the existing language codec and shares only the
/// established `Composition<AnnotatedMidiEvent>` focus.
#[derive(Clone, Copy, Debug)]
pub enum ScoreCodec {
    /// Native bounded Neume score codec.
    Neume(NeumeScoreCodec),
    /// LilyPond notation score codec.
    Lilypond(LilypondScoreCodec),
    /// ABC notation score codec.
    Abc(AbcScoreCodec),
    /// MusicXML structural score codec.
    MusicXml(MusicXmlScoreCodec),
    /// Standard MIDI File structural score codec.
    Smf(SmfScoreCodec),
    /// Csound executable score codec.
    Csound(CsoundScoreCodec),
    /// Finite SuperCollider executable score codec.
    SuperCollider(SuperColliderScoreCodec),
}

/// Select the annotated score codec for a language.
///
/// Pattern-only Tidal Mini, full pattern languages, and tuning-only SCL do not
/// appear here. Their absence is an explicit capability boundary.
#[must_use]
pub fn score_codec(language: Language) -> Option<ScoreCodec> {
    match language {
        Language::Neume => Some(ScoreCodec::Neume(NeumeScoreCodec)),
        Language::Lilypond => Some(ScoreCodec::Lilypond(LilypondScoreCodec)),
        Language::Abc => Some(ScoreCodec::Abc(AbcScoreCodec)),
        Language::MusicXml => Some(ScoreCodec::MusicXml(MusicXmlScoreCodec)),
        Language::Smf => Some(ScoreCodec::Smf(SmfScoreCodec)),
        Language::Csound => Some(ScoreCodec::Csound(CsoundScoreCodec)),
        Language::SuperCollider => Some(ScoreCodec::SuperCollider(SuperColliderScoreCodec)),
        Language::TidalMini | Language::Tidal | Language::Scl => None,
    }
}

impl ScoreSemanticLens for ScoreCodec {
    fn project(
        &self,
        document: &ScoreDocument,
    ) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.project(document),
            Self::Lilypond(codec) => codec.project(document),
            Self::Abc(codec) => codec.project(document),
            Self::MusicXml(codec) => codec.project(document),
            Self::Smf(codec) => codec.project(document),
            Self::Csound(codec) => codec.project(document),
            Self::SuperCollider(codec) => codec.project(document),
        }
    }

    fn put(
        &self,
        original: &ScoreDocument,
        replacement: &Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.put(original, replacement, policy),
            Self::Lilypond(codec) => codec.put(original, replacement, policy),
            Self::Abc(codec) => codec.put(original, replacement, policy),
            Self::MusicXml(codec) => codec.put(original, replacement, policy),
            Self::Smf(codec) => codec.put(original, replacement, policy),
            Self::Csound(codec) => codec.put(original, replacement, policy),
            Self::SuperCollider(codec) => codec.put(original, replacement, policy),
        }
    }
}

impl ScoreTarget for ScoreCodec {
    fn language(&self) -> Language {
        match self {
            Self::Neume(codec) => codec.language(),
            Self::Lilypond(codec) => codec.language(),
            Self::Abc(codec) => codec.language(),
            Self::MusicXml(codec) => codec.language(),
            Self::Smf(codec) => codec.language(),
            Self::Csound(codec) => codec.language(),
            Self::SuperCollider(codec) => codec.language(),
        }
    }

    fn create(
        &self,
        focus: &Composition<AnnotatedMidiEvent>,
        complement: ScoreComplement,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        match self {
            Self::Neume(codec) => codec.create(focus, complement, policy),
            Self::Lilypond(codec) => codec.create(focus, complement, policy),
            Self::Abc(codec) => codec.create(focus, complement, policy),
            Self::MusicXml(codec) => codec.create(focus, complement, policy),
            Self::Smf(codec) => codec.create(focus, complement, policy),
            Self::Csound(codec) => codec.create(focus, complement, policy),
            Self::SuperCollider(codec) => codec.create(focus, complement, policy),
        }
    }
}

/// Translate between any two languages that currently share the annotated
/// score capability.
pub fn translate_score(
    source: &ScoreDocument,
    target: Language,
    policy: TranslationPolicy,
) -> Result<TranslationResult, ScoreRouteError> {
    let source_codec = score_codec(source.language).ok_or(ScoreRouteError::UnsupportedRoute {
        language: source.language,
        capability: "annotated score",
    })?;
    let target_codec = score_codec(target).ok_or(ScoreRouteError::UnsupportedRoute {
        language: target,
        capability: "annotated score",
    })?;
    let projection = source_codec.project(source)?;
    let fields = field_reports(source.language, target, &projection.focus, policy)?;
    let document = target_codec.create(&projection.focus, projection.complement, policy)?;
    Ok(TranslationResult {
        document,
        plan: TranslationPlan::from_fields(source.language, target, fields),
    })
}

fn field_reports(
    source: Language,
    target: Language,
    focus: &Composition<AnnotatedMidiEvent>,
    policy: TranslationPolicy,
) -> Result<Vec<FieldReport>, ScoreRouteError> {
    match target {
        Language::Neume => neume_field_reports(source, target, focus, policy),
        Language::Lilypond | Language::Abc => common_field_reports(source, target, focus, policy),
        Language::MusicXml | Language::Smf => {
            performance_field_reports(source, target, focus, policy)
        }
        Language::Csound | Language::SuperCollider => {
            engine_field_reports(source, target, focus, policy)
        }
        Language::TidalMini | Language::Tidal | Language::Scl => {
            Err(ScoreRouteError::UnsupportedRoute {
                language: target,
                capability: "annotated score",
            })
        }
    }
}
