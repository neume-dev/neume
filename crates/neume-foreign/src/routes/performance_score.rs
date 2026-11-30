//! MusicXML and Standard MIDI File codecs for the shared score route.

use neume_core::{AnnotatedMidiEvent, Composition, Event, MidiEvent, Pattern, Section, Voice};
use neume_output::{
    MidiMetadata, MusicXmlOptions, TempoChange, encode_multi_voice_midi,
    encode_multi_voice_musicxml_with_extent,
};

use crate::bridges::{ImportedScore, musicxml_to_pattern, smf_to_patterns};
use crate::{Language, Registry};

use super::score::{
    FieldDisposition, FieldReport, Projection, ScoreComplement, ScoreDocument, ScoreRouteError,
    ScoreSemanticLens, ScoreSource, ScoreTarget, TranslationPlan, TranslationPolicy,
    TranslationResult, transfer_complement,
};

/// Concrete source carrier required by a score target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoreCarrier {
    /// UTF-8 text.
    Text,
    /// Binary bytes.
    Binary,
}

/// Stable declaration of one target's implemented score capabilities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreTargetProfile {
    /// Target language.
    pub language: Language,
    /// Required concrete carrier.
    pub carrier: ScoreCarrier,
    /// Fields represented directly by the existing target codec.
    pub native: Vec<&'static str>,
    /// Fields represented through a declared canonical form.
    pub normalized: Vec<&'static str>,
    /// Fields retained only in the typed complement.
    pub retained: Vec<&'static str>,
    /// Fields refused unless a caller explicitly authorizes loss.
    pub rejected: Vec<&'static str>,
}

/// MusicXML score target profile.
#[must_use]
pub fn musicxml_score_profile() -> ScoreTargetProfile {
    ScoreTargetProfile {
        language: Language::MusicXml,
        carrier: ScoreCarrier::Text,
        native: vec![
            "title",
            "meter",
            "voice.identity",
            "polyphony",
            "pitch.height",
            "timing",
            "chords",
            "rests",
            "silent_extent",
        ],
        normalized: vec!["pitch.spelling", "velocity", "channel", "tempo"],
        retained: vec![
            "pattern.identity",
            "metadata.other",
            "routing.bus",
            "layout",
        ],
        rejected: vec![
            "timeline",
            "pitch_bends",
            "decoration",
            "sample",
            "source_span",
        ],
    }
}

/// Standard MIDI File score target profile.
#[must_use]
pub fn smf_score_profile() -> ScoreTargetProfile {
    ScoreTargetProfile {
        language: Language::Smf,
        carrier: ScoreCarrier::Binary,
        native: vec![
            "title",
            "tempo",
            "tempo.timeline",
            "meter",
            "track.identity",
            "polyphony",
            "pitch.height",
            "timing",
            "chords",
            "rests",
            "silent_extent",
            "velocity",
            "channel",
        ],
        normalized: vec!["ppq", "tempo.quantization", "track.framing"],
        retained: vec![
            "pattern.identity",
            "metadata.other",
            "routing.bus",
            "layout",
        ],
        rejected: vec![
            "meter.timeline",
            "pitch_bends",
            "decoration",
            "sample",
            "source_span",
        ],
    }
}

/// Partial semantic lens and canonical target constructor for MusicXML.
#[derive(Clone, Copy, Debug, Default)]
pub struct MusicXmlScoreCodec;

/// Partial semantic lens and canonical target constructor for SMF.
#[derive(Clone, Copy, Debug, Default)]
pub struct SmfScoreCodec;

impl ScoreSemanticLens for MusicXmlScoreCodec {
    fn project(
        &self,
        document: &ScoreDocument,
    ) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
        ensure_language(document, Language::MusicXml)?;
        let source = document.text_source()?;
        let schema = Registry::global()
            .parse(
                Language::MusicXml,
                source.as_bytes(),
                "score-route.musicxml",
            )
            .map_err(|error| syntax(Language::MusicXml, error.to_string()))?;
        let imported = musicxml_to_pattern(&schema)
            .map_err(|error| syntax(Language::MusicXml, error.to_string()))?;
        project_imported(document, imported)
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

impl ScoreTarget for MusicXmlScoreCodec {
    fn language(&self) -> Language {
        Language::MusicXml
    }

    fn create(
        &self,
        focus: &Composition<AnnotatedMidiEvent>,
        mut complement: ScoreComplement,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        let _ = performance_field_reports(Language::MusicXml, Language::MusicXml, focus, policy)?;
        complement.capture_focus(focus);
        if let Some(source) = complement.layouts.get(&Language::MusicXml).cloned() {
            let retained = ScoreDocument {
                language: Language::MusicXml,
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
        let section = &focus.sections[0];
        let patterns = midi_patterns(section);
        let voices = patterns
            .iter()
            .map(|(name, pattern)| (name.as_str(), pattern))
            .collect::<Vec<_>>();
        let options = MusicXmlOptions {
            divisions: 480,
            ppq: 480,
            bar_ticks: focus.meter.ticks_per_bar(),
            meter: focus.meter,
            work_title: &focus.title,
            ..MusicXmlOptions::default()
        };
        let bytes = encode_multi_voice_musicxml_with_extent(
            &voices,
            &options,
            Some(section.duration_ticks),
        )
        .map_err(|error| syntax(Language::MusicXml, error.to_string()))?;
        let source = String::from_utf8(bytes)
            .map_err(|error| syntax(Language::MusicXml, error.to_string()))?;
        complement
            .layouts
            .insert(Language::MusicXml, ScoreSource::text(source.clone()));
        Ok(ScoreDocument::new(Language::MusicXml, source, complement))
    }
}

impl ScoreSemanticLens for SmfScoreCodec {
    fn project(
        &self,
        document: &ScoreDocument,
    ) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
        ensure_language(document, Language::Smf)?;
        let source = document.binary_source()?;
        let schema = Registry::global()
            .parse(Language::Smf, source, "score-route.mid")
            .map_err(|error| syntax(Language::Smf, error.to_string()))?;
        let imported =
            smf_to_patterns(&schema).map_err(|error| syntax(Language::Smf, error.to_string()))?;
        project_imported(document, imported)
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

impl ScoreTarget for SmfScoreCodec {
    fn language(&self) -> Language {
        Language::Smf
    }

    fn create(
        &self,
        focus: &Composition<AnnotatedMidiEvent>,
        mut complement: ScoreComplement,
        policy: TranslationPolicy,
    ) -> Result<ScoreDocument, ScoreRouteError> {
        let _ = performance_field_reports(Language::Smf, Language::Smf, focus, policy)?;
        complement.capture_focus(focus);
        if let Some(source) = complement.layouts.get(&Language::Smf).cloned() {
            let retained = ScoreDocument {
                language: Language::Smf,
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
        let section = &focus.sections[0];
        let patterns = midi_patterns(section);
        let voices = patterns
            .iter()
            .map(|(name, pattern)| (name.as_str(), pattern))
            .collect::<Vec<_>>();
        let tempo = focus
            .timeline
            .segments()
            .iter()
            .map(|segment| TempoChange {
                tick: segment.range.start,
                bpm: segment.bpm,
            })
            .collect::<Vec<_>>();
        let metadata = MidiMetadata {
            title: &focus.title,
            meter: focus.meter,
            tempo: &tempo,
            ..MidiMetadata::default()
        };
        let bytes = encode_multi_voice_midi(
            &voices,
            focus.bpm,
            480,
            &[],
            &metadata,
            Some(section.duration_ticks),
        )
        .map_err(|error| syntax(Language::Smf, error.to_string()))?;
        complement
            .layouts
            .insert(Language::Smf, ScoreSource::binary(bytes.clone()));
        Ok(ScoreDocument::binary(Language::Smf, bytes, complement))
    }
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

fn project_imported(
    document: &ScoreDocument,
    imported: ImportedScore,
) -> Result<Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>, ScoreRouteError> {
    if imported.ppq != 480 {
        return Err(ScoreRouteError::UnsupportedSource {
            language: document.language,
            detail: format!("score import uses unsupported PPQ {}", imported.ppq),
        });
    }
    if imported
        .voices
        .iter()
        .any(|voice| !voice.pitch_bends.events().is_empty())
    {
        return Err(ScoreRouteError::UnsupportedSource {
            language: document.language,
            detail: "channel-wide pitch bends have no lossless assignment to annotated note owners"
                .into(),
        });
    }
    let voices = imported
        .voices
        .into_iter()
        .map(|voice| {
            let channel = voice.notes.events().first().map_or(0, MidiEvent::channel);
            let events = voice
                .notes
                .events()
                .iter()
                .copied()
                .map(AnnotatedMidiEvent::from_midi)
                .collect::<Vec<_>>();
            Voice::new(
                voice.name.clone(),
                Pattern::from_events(events, voice.name.clone()),
                channel,
                "",
            )
        })
        .collect::<Vec<_>>();
    let mut focus = Composition::new(
        imported.title,
        imported.bpm,
        imported.meter,
        vec![Section::new("score", 0, imported.extent, voices)],
    )
    .with_timeline(imported.timeline);
    let mut complement = document.complement.clone();
    complement
        .layouts
        .insert(document.language, document.source.clone());
    complement.apply_to_focus(&mut focus);
    complement.capture_focus(&focus);
    Ok(Projection { focus, complement })
}

fn midi_patterns(section: &Section<AnnotatedMidiEvent>) -> Vec<(String, Pattern<MidiEvent>)> {
    section
        .voices
        .iter()
        .map(|voice| {
            let events = voice
                .pattern
                .events()
                .iter()
                .map(|event| event.event)
                .collect::<Vec<_>>();
            (
                voice.name.clone(),
                Pattern::from_events(events, voice.name.clone()),
            )
        })
        .collect()
}

pub(crate) fn performance_field_reports(
    source: Language,
    target: Language,
    focus: &Composition<AnnotatedMidiEvent>,
    policy: TranslationPolicy,
) -> Result<Vec<FieldReport>, ScoreRouteError> {
    validate_shape(target, focus)?;
    let section = &focus.sections[0];
    let mut fields = vec![
        FieldReport::new(
            "title",
            FieldDisposition::Native,
            "native work or conductor title",
        ),
        FieldReport::new(
            "meter",
            FieldDisposition::Native,
            "native initial time signature",
        ),
        FieldReport::new(
            "voice.identity",
            FieldDisposition::Native,
            "native part or track names",
        ),
        FieldReport::new(
            "polyphony",
            FieldDisposition::Native,
            "native parts or parallel tracks",
        ),
        FieldReport::new(
            "pitch.height",
            FieldDisposition::Native,
            "native note pitch",
        ),
        FieldReport::new(
            "timing",
            FieldDisposition::Native,
            "native note onsets and durations",
        ),
        FieldReport::new(
            "chords",
            FieldDisposition::Native,
            "simultaneous note onsets",
        ),
        FieldReport::new(
            "silent_extent",
            FieldDisposition::Native,
            "rests or End-of-Track padding",
        ),
        FieldReport::new(
            "metadata.other",
            FieldDisposition::Retained,
            "typed complement retains metadata outside this route",
        ),
        FieldReport::new(
            "routing.bus",
            FieldDisposition::Retained,
            "typed complement retains Neume bus identity",
        ),
        FieldReport::new(
            "pattern.identity",
            FieldDisposition::Retained,
            "typed complement retains pattern names independently from part or track names",
        ),
        FieldReport::new(
            "layout",
            FieldDisposition::Retained,
            "typed complement retains every visited native source",
        ),
    ];
    if target == Language::MusicXml {
        fields.extend([
            FieldReport::new(
                "tempo",
                FieldDisposition::Normalized,
                "120 BPM is the route's implicit MusicXML playback default",
            ),
            FieldReport::new(
                "pitch.spelling",
                FieldDisposition::Normalized,
                "MIDI pitch is emitted with canonical sharp spelling",
            ),
            FieldReport::new(
                "velocity",
                FieldDisposition::Normalized,
                "MusicXML route uses canonical velocity 100",
            ),
            FieldReport::new(
                "channel",
                FieldDisposition::Normalized,
                "MusicXML route uses canonical channel 0",
            ),
        ]);
        if (focus.bpm - 120.0).abs() > f64::EPSILON {
            reject_or_lossy(
                target,
                "tempo",
                "the existing MusicXML writer has no tempo emitter",
                policy,
                &mut fields,
            )?;
        }
        if !focus.timeline.is_empty() {
            reject_or_lossy(
                target,
                "timeline",
                "the existing MusicXML writer emits only the initial meter",
                policy,
                &mut fields,
            )?;
        }
        if section.duration_ticks % focus.meter.ticks_per_bar() != 0 {
            return Err(ScoreRouteError::UnsupportedFocus {
                language: target,
                field: "silent_extent".into(),
                detail: "the MusicXML owner emits complete measures, so extent must end on a bar boundary".into(),
            });
        }
    } else {
        fields.extend([
            FieldReport::new(
                "tempo",
                FieldDisposition::Normalized,
                "native Tempo metas quantize BPM through integer microseconds per quarter",
            ),
            FieldReport::new(
                "tempo.timeline",
                FieldDisposition::Normalized,
                "native conductor-track Tempo metas use the same declared quantization",
            ),
            FieldReport::new(
                "velocity",
                FieldDisposition::Native,
                "native NoteOn velocity",
            ),
            FieldReport::new("channel", FieldDisposition::Native, "native MIDI channel"),
            FieldReport::new(
                "ppq",
                FieldDisposition::Normalized,
                "the route canonicalizes metric time to 480 PPQ",
            ),
        ]);
        for segment in focus.timeline.segments() {
            if !segment.bpm.is_finite()
                || segment.bpm <= 0.0
                || segment.range.start < 0
                || segment.range.end > section.duration_ticks
            {
                return Err(ScoreRouteError::UnsupportedFocus {
                    language: target,
                    field: "tempo.timeline".into(),
                    detail: "timeline segments must be positive, finite, and inside score extent"
                        .into(),
                });
            }
            if segment.meter != focus.meter {
                reject_or_lossy(
                    target,
                    "meter.timeline",
                    "the existing SMF writer emits only the initial time signature",
                    policy,
                    &mut fields,
                )?;
            }
        }
        let segments = focus.timeline.segments();
        if let Some(first) = segments.first()
            && (first.range.start <= 0
                || segments
                    .windows(2)
                    .any(|pair| pair[0].range.end != pair[1].range.start)
                || segments
                    .last()
                    .is_some_and(|last| last.range.end != section.duration_ticks))
        {
            return Err(ScoreRouteError::UnsupportedFocus {
                language: target,
                field: "tempo.timeline".into(),
                detail: "SMF target timelines must start after tick zero and remain contiguous through score extent".into(),
            });
        }
        if focus.title.is_empty() {
            return Err(ScoreRouteError::UnsupportedFocus {
                language: target,
                field: "title".into(),
                detail: "the existing SMF writer always emits a nonempty conductor name".into(),
            });
        }
    }

    for voice in &section.voices {
        validate_voice(target, focus, voice, policy, &mut fields)?;
    }
    let _ = source;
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
            detail: "score routes require exactly one zero-based section".into(),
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
    if !focus.bpm.is_finite()
        || focus.bpm <= 0.0
        || focus.meter.beats_per_bar == 0
        || focus.meter.beat_unit == 0
    {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "tempo_meter".into(),
            detail: "tempo and meter components must be positive".into(),
        });
    }
    let mut names = std::collections::BTreeSet::new();
    if section
        .voices
        .iter()
        .any(|voice| !names.insert(voice.name.as_str()))
    {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "voice.identity".into(),
            detail: "voice names must be unique within the score section".into(),
        });
    }
    Ok(())
}

fn validate_voice(
    target: Language,
    focus: &Composition<AnnotatedMidiEvent>,
    voice: &Voice<AnnotatedMidiEvent>,
    policy: TranslationPolicy,
    fields: &mut Vec<FieldReport>,
) -> Result<(), ScoreRouteError> {
    if voice.name.is_empty() || voice.pattern.events().is_empty() {
        return Err(ScoreRouteError::UnsupportedFocus {
            language: target,
            field: "voice".into(),
            detail: "part and track names must be nonempty and every voice must contain notes"
                .into(),
        });
    }
    for (index, event) in voice.pattern.events().iter().enumerate() {
        if event.end_tick() > focus.sections[0].duration_ticks {
            return Err(ScoreRouteError::UnsupportedFocus {
                language: target,
                field: format!("voice.{}.event[{index}].extent", voice.name),
                detail: "note exceeds the section extent".into(),
            });
        }
        if target == Language::MusicXml {
            if event.duration_ticks() <= 0 {
                return Err(ScoreRouteError::UnsupportedFocus {
                    language: target,
                    field: format!("voice.{}.event[{index}].duration", voice.name),
                    detail: "the MusicXML owner requires positive note durations".into(),
                });
            }
            if event.event.velocity() != 100 {
                reject_or_lossy(
                    target,
                    "velocity",
                    "MusicXML owner does not emit performance velocity",
                    policy,
                    fields,
                )?;
            }
            if event.event.channel() != 0 {
                reject_or_lossy(
                    target,
                    "channel",
                    "MusicXML owner does not emit MIDI channel",
                    policy,
                    fields,
                )?;
            }
            let bar_ticks = focus.meter.ticks_per_bar();
            if event.start_tick().div_euclid(bar_ticks)
                != (event.end_tick() - 1).div_euclid(bar_ticks)
            {
                return Err(ScoreRouteError::UnsupportedFocus {
                    language: target,
                    field: format!("voice.{}.event[{index}].bar", voice.name),
                    detail: "the MusicXML owner does not split notes across measures".into(),
                });
            }
        }
        for (field, present, detail) in [
            (
                "decoration",
                !event.decoration.is_empty(),
                "target owner does not emit event decoration",
            ),
            (
                "sample",
                event.sample.is_some(),
                "score targets do not emit sample references",
            ),
            (
                "pitch_bends",
                !event.bends.is_empty(),
                "multi-voice target owner does not emit pitch bends",
            ),
            (
                "source_span",
                event.source_span.is_some(),
                "generated target source has new provenance",
            ),
        ] {
            if present {
                reject_or_lossy(target, field, detail, policy, fields)?;
            }
        }
    }
    if target == Language::MusicXml {
        let mut cursor = 0;
        let mut index = 0;
        while index < voice.pattern.events().len() {
            let event = &voice.pattern.events()[index];
            if event.start_tick() < cursor {
                return Err(ScoreRouteError::UnsupportedFocus {
                    language: target,
                    field: format!("voice.{}.event[{index}].overlap", voice.name),
                    detail: "overlap must use a shared chord onset in one MusicXML part".into(),
                });
            }
            let onset = event.start_tick();
            cursor = onset + event.duration_ticks();
            index += 1;
            while index < voice.pattern.events().len()
                && voice.pattern.events()[index].start_tick() == onset
            {
                index += 1;
            }
        }
    }
    Ok(())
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

fn syntax(language: Language, detail: impl Into<String>) -> ScoreRouteError {
    ScoreRouteError::Syntax {
        language,
        detail: detail.into(),
    }
}

/// Translate a MusicXML score to a bona fide Standard MIDI File.
pub fn translate_musicxml_to_smf(
    source: &ScoreDocument,
    target_complement: ScoreComplement,
    policy: TranslationPolicy,
) -> Result<TranslationResult, ScoreRouteError> {
    let projection = MusicXmlScoreCodec.project(source)?;
    translate_projection(
        Language::MusicXml,
        &projection,
        target_complement,
        policy,
        &SmfScoreCodec,
    )
}

/// Translate a Standard MIDI File to bona fide MusicXML.
pub fn translate_smf_to_musicxml(
    source: &ScoreDocument,
    target_complement: ScoreComplement,
    policy: TranslationPolicy,
) -> Result<TranslationResult, ScoreRouteError> {
    let projection = SmfScoreCodec.project(source)?;
    translate_projection(
        Language::Smf,
        &projection,
        target_complement,
        policy,
        &MusicXmlScoreCodec,
    )
}

fn translate_projection<C: ScoreTarget>(
    source_language: Language,
    projection: &Projection<Composition<AnnotatedMidiEvent>, ScoreComplement>,
    mut target_complement: ScoreComplement,
    policy: TranslationPolicy,
    target: &C,
) -> Result<TranslationResult, ScoreRouteError> {
    let fields = performance_field_reports(
        source_language,
        target.language(),
        &projection.focus,
        policy,
    )?;
    transfer_complement(
        &projection.complement,
        &mut target_complement,
        &projection.focus,
    );
    let document = target.create(&projection.focus, target_complement, policy)?;
    Ok(TranslationResult {
        document,
        plan: TranslationPlan::from_fields(source_language, target.language(), fields),
    })
}
