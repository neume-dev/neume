//! Shared score-route optic, complement, fidelity, and planning types.

use std::collections::BTreeMap;

use neume_core::articulation::Articulation;
use neume_core::ticks::Meter;
use neume_core::{AnnotatedMidiEvent, Composition, Event, Pattern, SectionMetadata};
use thiserror::Error;

use crate::Language;

use super::{AbcScoreCodec, LilypondScoreCodec};

/// One projected focus paired with the state outside that focus.
#[derive(Clone, Debug, PartialEq)]
pub struct Projection<F, C> {
    /// Semantic value shared by the route.
    pub focus: F,
    /// Source-specific state retained outside the shared value.
    pub complement: C,
}

/// Whether one semantic field is native, normalized, retained, rejected, or
/// deliberately discarded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldDisposition {
    /// Authoritative target-language syntax represents the field.
    Native,
    /// Authoritative syntax represents a declared canonical equivalent.
    Normalized,
    /// Typed external state retains the field, but target execution ignores it.
    Retained,
    /// The route refuses the field.
    Rejected,
    /// The field is discarded only under an explicit lossy policy.
    Lossy,
}

/// Classification of one field in a translation plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldReport {
    /// Stable field path or capability name.
    pub field: String,
    /// Treatment selected for the field.
    pub disposition: FieldDisposition,
    /// Human-readable explanation of the treatment.
    pub detail: String,
}

impl FieldReport {
    pub(crate) fn new(
        field: impl Into<String>,
        disposition: FieldDisposition,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            field: field.into(),
            disposition,
            detail: detail.into(),
        }
    }
}

/// Overall fidelity of a completed translation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fidelity {
    /// Every selected semantic field is natively represented.
    ExactSemantic,
    /// Native semantics are preserved with declared canonical normalization.
    NormalizedSemantic,
    /// Selected music is native while explicitly named adjunct state is retained.
    SemanticWithRetainedComplement,
    /// Canonical normalization and typed retained state are both present.
    NormalizedSemanticWithRetainedComplement,
    /// At least one field was discarded with caller authorization.
    Lossy,
}

/// A complete, inspectable score-route translation plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranslationPlan {
    /// Source language.
    pub source: Language,
    /// Target language.
    pub target: Language,
    /// Overall fidelity derived from `fields`.
    pub fidelity: Fidelity,
    /// Exhaustive classifications made by this route.
    pub fields: Vec<FieldReport>,
}

impl TranslationPlan {
    pub(crate) fn from_fields(
        source: Language,
        target: Language,
        fields: Vec<FieldReport>,
    ) -> Self {
        let lossy = fields
            .iter()
            .any(|field| field.disposition == FieldDisposition::Lossy);
        let normalized = fields
            .iter()
            .any(|field| field.disposition == FieldDisposition::Normalized);
        let retained = fields
            .iter()
            .any(|field| field.disposition == FieldDisposition::Retained);
        let fidelity = if lossy {
            Fidelity::Lossy
        } else if normalized && retained {
            Fidelity::NormalizedSemanticWithRetainedComplement
        } else if normalized {
            Fidelity::NormalizedSemantic
        } else if retained {
            Fidelity::SemanticWithRetainedComplement
        } else {
            Fidelity::ExactSemantic
        };
        Self {
            source,
            target,
            fidelity,
            fields,
        }
    }
}

/// Native score source with an explicit text or binary carrier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScoreSource {
    /// UTF-8 source for notation and XML formats.
    Text(String),
    /// Opaque binary source for formats such as Standard MIDI File.
    Binary(Vec<u8>),
}

impl ScoreSource {
    /// Construct a text carrier.
    #[must_use]
    pub fn text(source: impl Into<String>) -> Self {
        Self::Text(source.into())
    }

    /// Construct a binary carrier.
    #[must_use]
    pub fn binary(source: impl Into<Vec<u8>>) -> Self {
        Self::Binary(source.into())
    }

    /// Borrow text when this is a text carrier.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(source) => Some(source),
            Self::Binary(_) => None,
        }
    }

    /// Borrow bytes without erasing whether the carrier is text or binary.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Text(source) => source.as_bytes(),
            Self::Binary(source) => source,
        }
    }
}

/// Typed state deliberately kept outside native score syntax.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScoreComplement {
    /// Exact source bytes retained independently for every visited language.
    pub layouts: BTreeMap<Language, ScoreSource>,
    /// Per-voice Neume routing identity, inert in notation targets.
    pub voice_buses: BTreeMap<String, String>,
    /// Per-voice MIDI channels, inert in notation targets.
    pub voice_channels: BTreeMap<String, u8>,
    /// Per-voice role tags.
    pub voice_roles: BTreeMap<String, String>,
    /// Per-voice pattern names retained when target syntax names only voices.
    pub voice_pattern_names: BTreeMap<String, String>,
    /// Ambient meters retained for targets with no native meter construct.
    ///
    /// This is keyed by target language so a retained meter never masks a
    /// native meter edit made in another score language.
    pub retained_meters: BTreeMap<Language, Meter>,
    /// Composition title when the phase-one canonical syntax has no title slot.
    pub composition_title: Option<String>,
    /// Piece-level metadata retained outside the notation source.
    pub composition_metadata: Option<SectionMetadata>,
    /// Section identity retained outside the single-score target form.
    pub section_name: Option<String>,
    /// Section-level metadata retained outside the notation source.
    pub section_metadata: Option<SectionMetadata>,
}

impl ScoreComplement {
    pub(crate) fn capture_focus(&mut self, focus: &Composition<AnnotatedMidiEvent>) {
        self.composition_title = (!focus.title.is_empty()).then(|| focus.title.clone());
        self.composition_metadata = (!focus.metadata.is_empty()).then(|| focus.metadata.clone());
        self.voice_channels.clear();
        self.voice_roles.clear();
        self.voice_pattern_names.clear();
        if let Some(section) = focus.sections.first() {
            self.voice_buses.retain(|name, _| {
                section
                    .voices
                    .iter()
                    .any(|voice| voice.name.as_str() == name.as_str())
            });
            self.section_name =
                (!section.name.is_empty() && section.name != "score").then(|| section.name.clone());
            self.section_metadata =
                (!section.metadata.is_empty()).then(|| section.metadata.clone());
            for voice in &section.voices {
                self.voice_channels
                    .insert(voice.name.clone(), voice.channel);
                if !voice.role.is_empty() {
                    self.voice_roles
                        .insert(voice.name.clone(), voice.role.clone());
                }
                if !voice.pattern.name.is_empty() {
                    self.voice_pattern_names
                        .insert(voice.name.clone(), voice.pattern.name.clone());
                }
            }
        } else {
            self.voice_buses.clear();
            self.section_name = None;
            self.section_metadata = None;
        }
    }

    pub(crate) fn apply_to_focus(&self, focus: &mut Composition<AnnotatedMidiEvent>) {
        if let Some(title) = &self.composition_title {
            focus.title.clone_from(title);
        }
        if let Some(metadata) = &self.composition_metadata {
            focus.metadata.clone_from(metadata);
        }
        if let Some(section) = focus.sections.first_mut() {
            if let Some(name) = &self.section_name {
                section.name.clone_from(name);
            }
            if let Some(metadata) = &self.section_metadata {
                section.metadata.clone_from(metadata);
            }
            for voice in &mut section.voices {
                if let Some(channel) = self.voice_channels.get(&voice.name) {
                    voice.channel = (*channel).min(15);
                }
                if let Some(role) = self.voice_roles.get(&voice.name) {
                    voice.role.clone_from(role);
                }
                if let Some(pattern_name) = self.voice_pattern_names.get(&voice.name) {
                    voice.pattern.name.clone_from(pattern_name);
                }
            }
        }
    }
}

/// Concrete source plus its external typed complement.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoreDocument {
    /// Concrete language of `source`.
    pub language: Language,
    /// Native source with its text or binary carrier preserved in the type.
    pub source: ScoreSource,
    /// State not owned by native notation syntax.
    pub complement: ScoreComplement,
}

impl ScoreDocument {
    /// Construct a text source document with an explicit complement.
    #[must_use]
    pub fn new(language: Language, source: impl Into<String>, complement: ScoreComplement) -> Self {
        Self {
            language,
            source: ScoreSource::text(source),
            complement,
        }
    }

    /// Construct a binary source document with an explicit complement.
    #[must_use]
    pub fn binary(
        language: Language,
        source: impl Into<Vec<u8>>,
        complement: ScoreComplement,
    ) -> Self {
        Self {
            language,
            source: ScoreSource::binary(source),
            complement,
        }
    }

    /// Borrow the native text source or report a carrier mismatch.
    pub fn text_source(&self) -> Result<&str, ScoreRouteError> {
        self.source.as_text().ok_or(ScoreRouteError::WrongCarrier {
            language: self.language,
            expected: "text",
            actual: "binary",
        })
    }

    /// Borrow the native binary source or report a carrier mismatch.
    pub fn binary_source(&self) -> Result<&[u8], ScoreRouteError> {
        match &self.source {
            ScoreSource::Binary(source) => Ok(source),
            ScoreSource::Text(_) => Err(ScoreRouteError::WrongCarrier {
                language: self.language,
                expected: "binary",
                actual: "text",
            }),
        }
    }
}

/// Policy controlling explicit semantic loss.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TranslationPolicy {
    /// Permit fields classified as [`FieldDisposition::Lossy`].
    pub allow_lossy: bool,
}

/// Failure from a score-route projection, put, or target constructor.
#[derive(Debug, Error)]
pub enum ScoreRouteError {
    /// More than one semantic capability can translate the current document.
    #[error(
        "{source_language:?} to {target:?} is ambiguous across semantic routes: {capabilities:?}; select one capability explicitly"
    )]
    AmbiguousRoute {
        /// Concrete source language.
        source_language: Language,
        /// Requested target language.
        target: Language,
        /// Valid capability names.
        capabilities: Vec<&'static str>,
    },
    /// The requested language has no codec for this semantic capability.
    #[error("{language:?} has no {capability} route")]
    UnsupportedRoute {
        /// Requested language.
        language: Language,
        /// Semantic capability that was requested.
        capability: &'static str,
    },
    /// The document was passed to the wrong language codec.
    #[error("expected {expected:?} document, got {actual:?}")]
    WrongLanguage {
        /// Codec language.
        expected: Language,
        /// Document language.
        actual: Language,
    },
    /// The language codec received text where binary was required, or the reverse.
    #[error("{language:?} requires a {expected} source carrier, got {actual}")]
    WrongCarrier {
        /// Language whose codec rejected the carrier.
        language: Language,
        /// Required carrier kind.
        expected: &'static str,
        /// Supplied carrier kind.
        actual: &'static str,
    },
    /// Panproto parsing or pretty emission failed.
    #[error("{language:?} syntax codec: {detail}")]
    Syntax {
        /// Language whose codec failed.
        language: Language,
        /// Parser, schema, or emitter diagnostic.
        detail: String,
    },
    /// Native source uses a construct outside this route.
    #[error("{language:?} source is outside the score route: {detail}")]
    UnsupportedSource {
        /// Source language.
        language: Language,
        /// Unsupported construct.
        detail: String,
    },
    /// The focus cannot be encoded without unauthorized loss.
    #[error("{language:?} cannot encode `{field}`: {detail}")]
    UnsupportedFocus {
        /// Target language.
        language: Language,
        /// Rejected field path.
        field: String,
        /// Encoding boundary.
        detail: String,
    },
    /// A core event invariant was violated while decoding native syntax.
    #[error("invalid score event: {0}")]
    InvalidEvent(String),
}

/// A partial state-based semantic lens into a score composition.
pub trait ScoreSemanticLens {
    /// Project native source into the shared score focus.
    fn project(
        &self,
        document: &ScoreDocument,
    ) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError>;

    /// Replace the focus while retaining the source complement.
    fn put(
        &self,
        original: &ScoreDocument,
        replacement: &Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError>;
}

/// Constructor for a native document from the route focus.
pub trait ScoreTarget: ScoreSemanticLens {
    /// Language constructed by this target.
    fn language(&self) -> Language;

    /// Construct canonical native syntax and return its retained complement.
    fn create(
        &self,
        focus: &Composition<AnnotatedMidiEvent>,
        complement: ScoreComplement,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError>;
}

/// Result of one completed cross-language translation.
#[derive(Clone, Debug, PartialEq)]
pub struct TranslationResult {
    /// Constructed target document.
    pub document: ScoreDocument,
    /// Explicit field-by-field fidelity report.
    pub plan: TranslationPlan,
}

pub(crate) fn common_field_reports(
    _source: Language,
    target: Language,
    focus: &Composition<AnnotatedMidiEvent>,
    policy: TranslationPolicy,
) -> Result<Vec<FieldReport>, ScoreRouteError> {
    let mut reports = vec![
        FieldReport::new("tempo", FieldDisposition::Native, "native tempo directive"),
        FieldReport::new("meter", FieldDisposition::Native, "native meter directive"),
        FieldReport::new(
            "voice.identity",
            FieldDisposition::Native,
            "native LilyPond Voice or ABC V: identity",
        ),
        FieldReport::new(
            "polyphony",
            FieldDisposition::Native,
            if target == Language::Lilypond {
                "native simultaneous parallel_music container"
            } else {
                "the accepted ABC route cardinality is exactly one native V: voice"
            },
        ),
        FieldReport::new(
            "pitch.height",
            FieldDisposition::Native,
            "native notation preserves performed MIDI pitch height",
        ),
        FieldReport::new(
            "pitch.spelling",
            FieldDisposition::Normalized,
            "the score focus has no enharmonic spelling, so targets choose a canonical spelling",
        ),
        FieldReport::new(
            "timing",
            FieldDisposition::Native,
            "native notes, chords, and rests",
        ),
        FieldReport::new(
            "silent_extent",
            FieldDisposition::Native,
            "native leading, interior, and trailing rests retain section extent",
        ),
        FieldReport::new(
            "velocity",
            FieldDisposition::Normalized,
            "notation events use canonical velocity 100 unless explicit loss is authorized",
        ),
        FieldReport::new(
            "channel",
            FieldDisposition::Retained,
            "MIDI channel remains in the typed complement",
        ),
        FieldReport::new(
            "articulation.accent",
            FieldDisposition::Native,
            "native LilyPond and ABC accent syntax",
        ),
        FieldReport::new(
            "articulation.tie",
            FieldDisposition::Native,
            "native LilyPond and ABC tie syntax",
        ),
        FieldReport::new(
            "composition.title",
            if target == Language::Abc {
                FieldDisposition::Native
            } else {
                FieldDisposition::Retained
            },
            if target == Language::Abc {
                "native ABC T: title"
            } else {
                "LilyPond phase one retains the composition title in typed state"
            },
        ),
        FieldReport::new(
            "metadata.other",
            FieldDisposition::Retained,
            "phase-one metadata remains in the typed complement",
        ),
        FieldReport::new(
            "routing.bus",
            FieldDisposition::Retained,
            "notation formats have no Neume execution bus",
        ),
        FieldReport::new(
            "pattern.identity",
            FieldDisposition::Retained,
            "source complement retains pattern names independently from notation voices",
        ),
        FieldReport::new(
            "layout",
            FieldDisposition::Retained,
            "source layout remains in the source-specific complement",
        ),
    ];

    if focus.sections.len() != 1 {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "sections".into(),
            detail: "phase one requires exactly one section".into(),
        });
    }
    if !focus.timeline.is_empty() {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "timeline".into(),
            detail: "mid-score tempo and meter changes are not yet encoded".into(),
        });
    }
    let section = &focus.sections[0];
    if section.voices.is_empty() {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "voices".into(),
            detail: "score route requires at least one voice".into(),
        });
    }
    if target == Language::Abc && section.voices.len() != 1 {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "polyphony".into(),
            detail: format!(
                "phase one ABC accepts exactly one voice, found {}",
                section.voices.len()
            ),
        });
    }
    if target == Language::Abc && focus.title.is_empty() {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "composition.title".into(),
            detail: "ABC route requires a nonempty native T: title".into(),
        });
    }
    if section.start_tick != 0 {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "section.start_tick".into(),
            detail: "notation constructors require a zero-based score".into(),
        });
    }
    if !focus.bpm.is_finite() || focus.bpm <= 0.0 || focus.bpm.fract() != 0.0 {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "bpm".into(),
            detail: "phase one requires a positive integer BPM".into(),
        });
    }
    if focus.meter.beats_per_bar == 0 || focus.meter.beat_unit == 0 {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "meter".into(),
            detail: "meter components must be positive".into(),
        });
    }

    for voice in &section.voices {
        if voice.channel != 0 || !voice.role.is_empty() {
            reports.push(FieldReport::new(
                format!("voice.{}.routing", voice.name),
                FieldDisposition::Retained,
                "channel and role remain in the typed complement",
            ));
        }
        validate_pattern(target, &voice.pattern, policy, &mut reports)?;
    }
    if !focus.title.is_empty() || !focus.metadata.is_empty() {
        reports.push(FieldReport::new(
            "composition.metadata",
            FieldDisposition::Retained,
            "phase-one canonical notation retains metadata externally",
        ));
    }
    if section.name != "score" || !section.metadata.is_empty() {
        reports.push(FieldReport::new(
            "section.metadata",
            FieldDisposition::Retained,
            "single-score section identity remains in the complement",
        ));
    }
    Ok(reports)
}

fn validate_pattern(
    target: Language,
    pattern: &Pattern<AnnotatedMidiEvent>,
    policy: TranslationPolicy,
    reports: &mut Vec<FieldReport>,
) -> Result<(), ScoreRouteError> {
    for (index, event) in pattern.events().iter().enumerate() {
        let path = format!("event[{index}]");
        if event.event.velocity() != 100 {
            reject_or_mark_lossy(
                target,
                format!("{path}.velocity"),
                "LilyPond and ABC phase one do not encode performed velocity",
                policy,
                reports,
            )?;
        }
        if event.sample.is_some() {
            reject_or_mark_lossy(
                target,
                format!("{path}.sample"),
                "notation targets do not encode Neume sample-bank references",
                policy,
                reports,
            )?;
        }
        if !event.bends.is_empty() {
            reject_or_mark_lossy(
                target,
                format!("{path}.bends"),
                "phase one does not encode continuous pitch bends",
                policy,
                reports,
            )?;
        }
        if event.source_span.is_some() {
            reject_or_mark_lossy(
                target,
                format!("{path}.source_span"),
                "generated notation does not retain per-event source provenance",
                policy,
                reports,
            )?;
        }
        if event.decoration.notation().is_some() {
            reject_or_mark_lossy(
                target,
                format!("{path}.decoration.notation"),
                "opaque source-specific notation hints cannot be reconstructed in another language",
                policy,
                reports,
            )?;
        }
        for articulation in event.decoration.articulations() {
            if !matches!(articulation, Articulation::Accent | Articulation::Tie) {
                reject_or_mark_lossy(
                    target,
                    format!("{path}.decoration"),
                    format!("articulation {articulation:?} is outside the shared phase-one set"),
                    policy,
                    reports,
                )?;
            }
        }
    }
    Ok(())
}

fn reject_or_mark_lossy(
    target: Language,
    field: String,
    detail: impl Into<String>,
    policy: TranslationPolicy,
    reports: &mut Vec<FieldReport>,
) -> Result<(), ScoreRouteError> {
    let detail = detail.into();
    if policy.allow_lossy {
        reports.push(FieldReport::new(field, FieldDisposition::Lossy, detail));
        Ok(())
    } else {
        Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field,
            detail,
        })
    }
}

pub(crate) fn transfer_complement(
    source: &ScoreComplement,
    target: &mut ScoreComplement,
    focus: &Composition<AnnotatedMidiEvent>,
) {
    for (language, layout) in &source.layouts {
        target
            .layouts
            .entry(*language)
            .or_insert_with(|| layout.clone());
    }
    target.voice_buses.clone_from(&source.voice_buses);
    target.voice_channels.clone_from(&source.voice_channels);
    target.voice_roles.clone_from(&source.voice_roles);
    target
        .voice_pattern_names
        .clone_from(&source.voice_pattern_names);
    target.retained_meters.clone_from(&source.retained_meters);
    target
        .composition_title
        .clone_from(&source.composition_title);
    target
        .composition_metadata
        .clone_from(&source.composition_metadata);
    target.section_name.clone_from(&source.section_name);
    target.section_metadata.clone_from(&source.section_metadata);
    target.capture_focus(focus);
}

/// Translate a LilyPond score to native ABC notation.
pub fn translate_lilypond_to_abc(
    source: &ScoreDocument,
    target_complement: ScoreComplement,
    policy: TranslationPolicy,
) -> Result<TranslationResult, ScoreRouteError> {
    let source_projection = LilypondScoreCodec.project(source)?;
    translate_projection_to_abc(
        Language::Lilypond,
        &source_projection,
        target_complement,
        policy,
    )
}

/// Construct native ABC from an already projected score and return an
/// explicit field-by-field fidelity plan.
///
/// This preserves loss accounting when callers edit the semantic focus before
/// construction. Once a lossy source constructor has run, discarded fields
/// can no longer be discovered from its generated notation.
pub fn translate_projection_to_abc(
    source_language: Language,
    source_projection: &Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>,
    mut target_complement: ScoreComplement,
    policy: TranslationPolicy,
) -> Result<TranslationResult, ScoreRouteError> {
    let fields = common_field_reports(
        source_language,
        Language::Abc,
        &source_projection.focus,
        policy,
    )?;
    transfer_complement(
        &source_projection.complement,
        &mut target_complement,
        &source_projection.focus,
    );
    let document = AbcScoreCodec.create(&source_projection.focus, target_complement, policy)?;
    Ok(TranslationResult {
        document,
        plan: TranslationPlan::from_fields(source_language, Language::Abc, fields),
    })
}

/// Translate an ABC score to native LilyPond notation.
pub fn translate_abc_to_lilypond(
    source: &ScoreDocument,
    mut target_complement: ScoreComplement,
    policy: TranslationPolicy,
) -> Result<TranslationResult, ScoreRouteError> {
    let source_projection = AbcScoreCodec.project(source)?;
    let fields = common_field_reports(
        Language::Abc,
        Language::Lilypond,
        &source_projection.focus,
        policy,
    )?;
    transfer_complement(
        &source_projection.complement,
        &mut target_complement,
        &source_projection.focus,
    );
    let document =
        LilypondScoreCodec.create(&source_projection.focus, target_complement, policy)?;
    Ok(TranslationResult {
        document,
        plan: TranslationPlan::from_fields(Language::Abc, Language::Lilypond, fields),
    })
}

pub(crate) fn canonicalized_event(event: &AnnotatedMidiEvent) -> AnnotatedMidiEvent {
    let mut canonical = event.clone();
    canonical.event = neume_core::MidiEvent::new(
        event.start_tick(),
        event.duration_ticks(),
        event.event.pitch(),
        100,
        event.event.channel(),
    )
    .expect("an existing event remains valid after velocity normalization");
    canonical.sample = None;
    canonical.bends.clear();
    canonical.source_span = None;
    let articulations = canonical
        .decoration
        .articulations()
        .iter()
        .filter(|articulation| matches!(articulation, Articulation::Accent | Articulation::Tie))
        .cloned()
        .collect::<Vec<_>>();
    canonical.decoration = neume_core::EventDecoration::from_articulations(articulations);
    canonical
}

pub(crate) fn coalesce_tied_events(
    pattern: &Pattern<AnnotatedMidiEvent>,
) -> Result<Pattern<AnnotatedMidiEvent>, ScoreRouteError> {
    let mut groups: Vec<Vec<AnnotatedMidiEvent>> = Vec::new();
    for event in pattern.events() {
        if let Some(group) = groups.last_mut()
            && group[0].start_tick() == event.start_tick()
        {
            group.push(event.clone());
        } else {
            groups.push(vec![event.clone()]);
        }
    }
    let mut output = Vec::new();
    let mut index = 0;
    while index < groups.len() {
        let mut group = groups[index].clone();
        while group.iter().all(|event| {
            event
                .decoration
                .articulations()
                .contains(&Articulation::Tie)
        }) && index + 1 < groups.len()
        {
            let next = &groups[index + 1];
            let end = group[0].end_tick();
            let same_pitches = group.len() == next.len()
                && group
                    .iter()
                    .zip(next)
                    .all(|(left, right)| left.event.pitch() == right.event.pitch());
            if next[0].start_tick() != end || !same_pitches {
                break;
            }
            for (event, continuation) in group.iter_mut().zip(next) {
                event.event = neume_core::MidiEvent::new(
                    event.start_tick(),
                    event.duration_ticks() + continuation.duration_ticks(),
                    event.event.pitch(),
                    event.event.velocity(),
                    event.event.channel(),
                )
                .map_err(|error| ScoreRouteError::InvalidEvent(error.to_string()))?;
            }
            index += 1;
        }
        output.extend(group);
        index += 1;
    }
    Ok(Pattern::from_events(output, pattern.name.clone()))
}
