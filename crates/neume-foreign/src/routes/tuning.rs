//! Capability-indexed tuning routes.
//!
//! Scala owns tuning intervals only. It is deliberately absent from score and
//! pattern registries.

use std::collections::BTreeMap;

use neume_synth::TuningTable;

use crate::Language;
use crate::importers::{ScalaScaleView, scl_to_tuning};

use super::score::{Projection, ScoreRouteError, ScoreSource, TranslationPolicy};

/// State retained outside a target tuning document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TuningComplement {
    /// Exact source for every visited tuning language.
    pub layouts: BTreeMap<Language, ScoreSource>,
    /// Original Scala interval tokens and description.
    pub scala: Option<ScalaScaleView>,
    /// Reference key absent from the SCL file format.
    pub base_key: u8,
    /// Reference frequency absent from the SCL file format.
    pub base_hz: f32,
}

/// Concrete tuning document plus its typed complement.
#[derive(Clone, Debug, PartialEq)]
pub struct TuningDocument {
    /// Concrete tuning language.
    pub language: Language,
    /// Native carrier.
    pub source: ScoreSource,
    /// State outside the native tuning syntax.
    pub complement: TuningComplement,
}

impl TuningDocument {
    /// Construct a textual tuning document.
    #[must_use]
    pub fn text(
        language: Language,
        source: impl Into<String>,
        complement: TuningComplement,
    ) -> Self {
        Self {
            language,
            source: ScoreSource::text(source),
            complement,
        }
    }
}

/// Partial lens over one concrete tuning language.
pub trait TuningSemanticLens {
    /// Project the native document into the established tuning owner.
    fn project(
        &self,
        document: &TuningDocument,
    ) -> Result<Projection<TuningTable, TuningComplement>, ScoreRouteError>;

    /// Replace the tuning focus.
    fn put(
        &self,
        original: &TuningDocument,
        replacement: &Projection<TuningTable, TuningComplement>,
        policy: TranslationPolicy,
    ) -> Result<TuningDocument, ScoreRouteError>;
}

/// Constructor for one concrete tuning target.
pub trait TuningTarget {
    /// Target language.
    fn language(&self) -> Language;

    /// Construct native source from a tuning table.
    fn create(
        &self,
        focus: &TuningTable,
        complement: TuningComplement,
        policy: TranslationPolicy,
    ) -> Result<TuningDocument, ScoreRouteError>;
}

/// Scala SCL tuning codec.
#[derive(Clone, Copy, Debug, Default)]
pub struct SclTuningCodec;

impl TuningSemanticLens for SclTuningCodec {
    fn project(
        &self,
        document: &TuningDocument,
    ) -> Result<Projection<TuningTable, TuningComplement>, ScoreRouteError> {
        if document.language != Language::Scl {
            return Err(ScoreRouteError::WrongLanguage {
                expected: Language::Scl,
                actual: document.language,
            });
        }
        let source = document
            .source
            .as_text()
            .ok_or(ScoreRouteError::WrongCarrier {
                language: Language::Scl,
                expected: "text",
                actual: "binary",
            })?;
        let schema = crate::importers::parse_scl(source.as_bytes()).map_err(|error| {
            ScoreRouteError::Syntax {
                language: Language::Scl,
                detail: error.to_string(),
            }
        })?;
        let scala =
            crate::importers::scl_view(&schema).map_err(|error| ScoreRouteError::Syntax {
                language: Language::Scl,
                detail: error.to_string(),
            })?;
        let mut focus =
            scl_to_tuning(source.as_bytes()).map_err(|error| ScoreRouteError::Syntax {
                language: Language::Scl,
                detail: error.to_string(),
            })?;
        let mut complement = document.complement.clone();
        if complement.base_hz > 0.0 {
            focus.base_hz = complement.base_hz;
            focus.base_key = complement.base_key;
        }
        complement.base_key = focus.base_key;
        complement.base_hz = focus.base_hz;
        complement.scala = Some(scala);
        complement
            .layouts
            .insert(Language::Scl, document.source.clone());
        Ok(Projection { focus, complement })
    }

    fn put(
        &self,
        original: &TuningDocument,
        replacement: &Projection<TuningTable, TuningComplement>,
        policy: TranslationPolicy,
    ) -> Result<TuningDocument, ScoreRouteError> {
        let current = self.project(original)?;
        if current.focus == replacement.focus {
            let mut document = original.clone();
            document.complement = replacement.complement.clone();
            document
                .complement
                .layouts
                .insert(Language::Scl, original.source.clone());
            return Ok(document);
        }
        self.create(&replacement.focus, replacement.complement.clone(), policy)
    }
}

impl TuningTarget for SclTuningCodec {
    fn language(&self) -> Language {
        Language::Scl
    }

    fn create(
        &self,
        focus: &TuningTable,
        mut complement: TuningComplement,
        _policy: TranslationPolicy,
    ) -> Result<TuningDocument, ScoreRouteError> {
        validate_tuning(focus)?;
        complement.base_key = focus.base_key;
        complement.base_hz = focus.base_hz;
        if let Some(source) = complement.layouts.get(&Language::Scl).cloned() {
            let retained = TuningDocument {
                language: Language::Scl,
                source,
                complement: complement.clone(),
            };
            if self
                .project(&retained)
                .is_ok_and(|projection| projection.focus == *focus)
            {
                return Ok(retained);
            }
        }
        let source = encode_scl(focus);
        complement
            .layouts
            .insert(Language::Scl, ScoreSource::text(source.clone()));
        Ok(TuningDocument::text(Language::Scl, source, complement))
    }
}

/// Select a tuning codec. Only SCL belongs to this capability.
#[must_use]
pub fn tuning_codec(language: Language) -> Option<SclTuningCodec> {
    (language == Language::Scl).then_some(SclTuningCodec)
}

fn validate_tuning(focus: &TuningTable) -> Result<(), ScoreRouteError> {
    if focus.cents.is_empty()
        || focus.cents[0].abs() > f64::EPSILON
        || !focus.period_cents.is_finite()
        || focus.period_cents <= 0.0
        || focus.cents.windows(2).any(|pair| pair[0] >= pair[1])
        || focus
            .cents
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0 || *value >= focus.period_cents)
        || !focus.base_hz.is_finite()
        || focus.base_hz <= 0.0
    {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: Language::Scl,
            field: "tuning".into(),
            detail: "SCL requires a strictly increasing finite tuning table and period".into(),
        });
    }
    Ok(())
}

fn encode_scl(focus: &TuningTable) -> String {
    let mut output = format!(
        "! generated by neume\n{}\n{}\n",
        focus.name,
        focus.cents.len()
    );
    for cents in focus.cents.iter().skip(1) {
        output.push_str(&format_cents(*cents));
        output.push('\n');
    }
    output.push_str(&format_cents(focus.period_cents));
    output.push('\n');
    output
}

fn format_cents(value: f64) -> String {
    if value.fract().abs() < f64::EPSILON {
        format!("{value:.1}")
    } else {
        value.to_string()
    }
}
