//! Tidal mini-notation as a checked state-based view.
//!
//! The grammar carries only the mini-notation event stream. [`TidalMiniProjection`]
//! therefore pairs canonical source with a typed [`TidalMiniComplement`].
//! Its updates are checked through [`neume_recipe::RecipeBridge`], preserving
//! tempo, primary voice identity, extra voices, package declarations, and all
//! other program-level complement entries.
//!
//! Standalone source cannot encode that complement. [`emit`] succeeds only
//! when parsing the emitted mini-notation can recover the full
//! [`ProgramView`] without hidden state. Call [`project`] when stateful
//! round trips are required.

use std::sync::Arc;

use neume_recipe::{BridgeLawEvidence, DynGis, RecipeBridge};
use panproto_gat::ModelValue;

use crate::registry::{Language, LanguageError, Registry};

use super::{ProgramView, VoiceView};

const DEFAULT_VOICE_NAME: &str = "unnamed";
const DEFAULT_BUS: &str = "drums";

/// One program-level line classified by the typed TidalMini complement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TidalMiniExternalState {
    /// An exact package import or package metadata declaration.
    PackageMetadata(String),
    /// Any other program-level state outside TidalMini's grammar.
    Other(String),
}

impl TidalMiniExternalState {
    fn into_line(self) -> String {
        match self {
            Self::PackageMetadata(line) | Self::Other(line) => line,
        }
    }
}

/// Identity and source-envelope state for TidalMini's visible voice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TidalMiniPrimaryVoice {
    /// Voice name hidden by bare mini-notation.
    pub name: String,
    /// Bus assignment hidden by bare mini-notation.
    pub bus: String,
    /// Whether the source body used neume's quoted mini-string envelope.
    pub quoted_body: bool,
}

/// State omitted from standalone Tidal mini-notation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TidalMiniComplement {
    /// Global tempo.
    pub bpm: Option<u32>,
    /// Identity of the voice represented by the mini-notation.
    pub primary_voice: Option<TidalMiniPrimaryVoice>,
    /// Voices after the visible first voice, in source order.
    pub extra_voices: Vec<VoiceView>,
    /// Package declarations and all other program-level state, in source order.
    pub external_state: Vec<TidalMiniExternalState>,
}

impl TidalMiniComplement {
    fn capture(program: &ProgramView) -> Self {
        Self {
            bpm: program.bpm,
            primary_voice: program.voices.first().map(|voice| TidalMiniPrimaryVoice {
                name: voice.name.clone(),
                bus: voice.bus.clone(),
                quoted_body: is_quoted(&voice.body),
            }),
            extra_voices: program.voices.iter().skip(1).cloned().collect(),
            external_state: program
                .complement
                .iter()
                .cloned()
                .map(|line| {
                    if is_package_metadata(&line) {
                        TidalMiniExternalState::PackageMetadata(line)
                    } else {
                        TidalMiniExternalState::Other(line)
                    }
                })
                .collect(),
        }
    }

    fn restore(&self, mut visible: ProgramView) -> ProgramView {
        visible.bpm = self.bpm;
        if let Some(identity) = &self.primary_voice {
            if visible.voices.is_empty() {
                visible.voices.push(VoiceView {
                    name: identity.name.clone(),
                    bus: identity.bus.clone(),
                    body: if identity.quoted_body {
                        "\"\"".to_owned()
                    } else {
                        String::new()
                    },
                });
            } else {
                let voice = &mut visible.voices[0];
                voice.name.clone_from(&identity.name);
                voice.bus.clone_from(&identity.bus);
                if !identity.quoted_body {
                    voice.body = strip_outer_quotes(&voice.body);
                }
            }
        }
        visible.voices.extend(self.extra_voices.clone());
        visible.complement = self
            .external_state
            .clone()
            .into_iter()
            .map(TidalMiniExternalState::into_line)
            .collect();
        visible
    }

    fn warnings(&self) -> Vec<TidalMiniWarning> {
        let mut warnings = Vec::new();
        if self.bpm.is_some() {
            warnings.push(TidalMiniWarning::Tempo);
        }
        if self.primary_voice.as_ref().is_some_and(|voice| {
            voice.name != DEFAULT_VOICE_NAME || voice.bus != DEFAULT_BUS || !voice.quoted_body
        }) {
            warnings.push(TidalMiniWarning::PrimaryVoiceIdentity);
        }
        if !self.extra_voices.is_empty() {
            warnings.push(TidalMiniWarning::ExtraVoices(self.extra_voices.len()));
        }
        let package_count = self
            .external_state
            .iter()
            .filter(|state| matches!(state, TidalMiniExternalState::PackageMetadata(_)))
            .count();
        if package_count > 0 {
            warnings.push(TidalMiniWarning::PackageMetadata(package_count));
        }
        let other_count = self.external_state.len() - package_count;
        if other_count > 0 {
            warnings.push(TidalMiniWarning::OtherProgramState(other_count));
        }
        warnings
    }
}

/// State that standalone TidalMini source cannot encode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TidalMiniWarning {
    /// Global tempo requires the complement.
    Tempo,
    /// The visible voice has a non-default identity or body envelope.
    PrimaryVoiceIdentity,
    /// Additional voices require the complement.
    ExtraVoices(usize),
    /// Exact package declarations require the complement.
    PackageMetadata(usize),
    /// Other program-level entries require the complement.
    OtherProgramState(usize),
}

impl std::fmt::Display for TidalMiniWarning {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tempo => formatter.write_str("tempo"),
            Self::PrimaryVoiceIdentity => formatter.write_str("primary voice identity"),
            Self::ExtraVoices(count) => write!(formatter, "{count} extra voice(s)"),
            Self::PackageMetadata(count) => {
                write!(formatter, "{count} package metadata entries")
            }
            Self::OtherProgramState(count) => {
                write!(formatter, "{count} other program-state entries")
            }
        }
    }
}

/// A canonical TidalMini view paired with the state needed to invert it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TidalMiniProjection {
    /// Canonical bare mini-notation.
    pub source: String,
    /// Typed state outside the mini-notation grammar.
    pub complement: TidalMiniComplement,
    /// Explicit standalone-loss diagnostics.
    pub warnings: Vec<TidalMiniWarning>,
    /// Finite GetPut, PutGet, and PutPut evidence for this captured view.
    pub law_evidence: BridgeLawEvidence,
}

impl TidalMiniProjection {
    /// Recover the exact program represented by this stateful view.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError::Parse`] if the stored source is invalid.
    pub fn recover(&self) -> Result<ProgramView, LanguageError> {
        parse_visible(&self.source).map(|visible| self.complement.restore(visible))
    }

    /// Update mini-notation while preserving the captured complement.
    ///
    /// The finite state domain contains the current and requested canonical
    /// views. [`RecipeBridge`] checks GetPut, PutGet, and PutPut exhaustively
    /// over that domain before the updated projection is returned.
    ///
    /// # Errors
    ///
    /// Returns a parse error for invalid mini-notation or a state bridge error
    /// if an update cannot retain the complement.
    pub fn put(&self, edited_source: &str) -> Result<Self, LanguageError> {
        let current = self.recover()?;
        let edited = canonicalize_source(edited_source)?;
        let bridge = checked_recipe_bridge(&current, &[self.source.clone(), edited.clone()])?;
        let state = bridge
            .capture(&encode_program(&current))
            .map_err(|error| LanguageError::StateBridge(error.to_string()))?;
        let updated = bridge
            .put(&state, &ModelValue::Str(edited.clone()))
            .map_err(|error| LanguageError::StateBridge(error.to_string()))?;
        let program = decode_program(updated.value()).map_err(LanguageError::StateBridge)?;
        let complement = TidalMiniComplement::capture(&program);
        Ok(Self {
            source: edited,
            warnings: complement.warnings(),
            complement,
            law_evidence: bridge.evidence().clone(),
        })
    }
}

/// Capture a checked stateful TidalMini projection.
///
/// # Errors
///
/// Returns a grammar error when the first voice is not valid mini-notation,
/// or a state bridge error if the finite lens laws fail.
pub fn project(program: &ProgramView) -> Result<TidalMiniProjection, LanguageError> {
    let source = emit_source_unchecked(program)?;
    let complement = TidalMiniComplement::capture(program);
    let bridge = checked_recipe_bridge(program, std::slice::from_ref(&source))?;
    Ok(TidalMiniProjection {
        source,
        warnings: complement.warnings(),
        complement,
        law_evidence: bridge.evidence().clone(),
    })
}

/// Emit standalone Tidal mini-notation.
///
/// This refuses to discard typed complement state. Use [`project`] when the
/// result must retain tempo, voice identity, extra voices, package metadata,
/// or other program-level state.
///
/// # Errors
///
/// Returns [`LanguageError::UnencodableComplement`] when standalone source
/// cannot recover the full program, or a grammar error for invalid notation.
pub fn emit(program: &ProgramView) -> Result<String, LanguageError> {
    let projection = project(program)?;
    if projection.warnings.is_empty() {
        Ok(projection.source)
    } else {
        Err(LanguageError::UnencodableComplement {
            language: Language::TidalMini,
            detail: projection
                .warnings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", "),
        })
    }
}

/// Parse standalone Tidal mini-notation.
///
/// Standalone parsing necessarily supplies the default anonymous drums voice.
/// Stateful recovery goes through [`TidalMiniProjection::recover`].
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when the grammar rejects `src`.
pub fn parse(src: &str) -> Result<ProgramView, LanguageError> {
    parse_visible(src)
}

fn parse_visible(src: &str) -> Result<ProgramView, LanguageError> {
    let reg = Registry::global();
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return Ok(ProgramView::default());
    }
    let schema = reg.parse(Language::TidalMini, trimmed.as_bytes(), "view.mini")?;
    super::foreign_common::reject_error_nodes(&schema, Language::TidalMini, false)?;
    Ok(ProgramView {
        bpm: None,
        voices: vec![VoiceView {
            name: DEFAULT_VOICE_NAME.to_owned(),
            bus: DEFAULT_BUS.to_owned(),
            body: quote_body(trimmed),
        }],
        complement: vec![],
    })
}

fn emit_source_unchecked(program: &ProgramView) -> Result<String, LanguageError> {
    let Some(voice) = program.voices.first() else {
        return Ok(String::new());
    };
    canonicalize_source(&strip_outer_quotes(&voice.body))
}

fn canonicalize_source(source: &str) -> Result<String, LanguageError> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let reg = Registry::global();
    let schema = reg.parse(Language::TidalMini, trimmed.as_bytes(), "tidal-mini-state")?;
    let bytes = reg
        .inner()
        .emit_with_protocol("tidal_mini", &schema)
        .map_err(|error| LanguageError::Parse(error.to_string()))?;
    String::from_utf8(bytes).map_err(|error| LanguageError::Parse(error.to_string()))
}

fn checked_recipe_bridge(
    original: &ProgramView,
    source_views: &[String],
) -> Result<RecipeBridge, LanguageError> {
    let complement = TidalMiniComplement::capture(original);
    let mut views = Vec::new();
    for source in source_views {
        let canonical = canonicalize_source(source)?;
        let value = ModelValue::Str(canonical);
        if !views.contains(&value) {
            views.push(value);
        }
    }

    let mut programs = vec![encode_program(original)];
    for view in &views {
        let ModelValue::Str(source) = view else {
            continue;
        };
        let program = complement.restore(parse_visible(source)?);
        let encoded = encode_program(&program);
        if !programs.contains(&encoded) {
            programs.push(encoded);
        }
    }

    let source_domain: Arc<dyn DynGis> = Arc::new(FiniteModelDomain::new("program_view", programs));
    let target_domain: Arc<dyn DynGis> =
        Arc::new(FiniteModelDomain::new("tidal_mini", views.clone()));
    RecipeBridge::new(
        "program_view_to_tidal_mini",
        source_domain,
        target_domain,
        views,
        Arc::new(|value| {
            let program = decode_program(value)?;
            emit_source_unchecked(&program)
                .map(ModelValue::Str)
                .map_err(|error| error.to_string())
        }),
        Arc::new(|source, view| {
            let program = decode_program(source)?;
            let ModelValue::Str(view) = view else {
                return Err(format!("expected TidalMini string view, got {view:?}"));
            };
            let complement = TidalMiniComplement::capture(&program);
            let visible = parse_visible(view).map_err(|error| error.to_string())?;
            Ok(encode_program(&complement.restore(visible)))
        }),
        Arc::new(|value| {
            decode_program(value)
                .map(|program| encode_complement(&TidalMiniComplement::capture(&program)))
        }),
    )
    .map_err(|error| LanguageError::StateBridge(error.to_string()))
}

#[derive(Clone)]
struct FiniteModelDomain {
    name: String,
    carrier: Vec<ModelValue>,
}

impl FiniteModelDomain {
    fn new(name: impl Into<String>, carrier: Vec<ModelValue>) -> Self {
        Self {
            name: name.into(),
            carrier,
        }
    }

    fn index(&self, value: &ModelValue) -> Result<usize, String> {
        self.carrier
            .iter()
            .position(|candidate| candidate == value)
            .ok_or_else(|| format!("value {value:?} is outside `{}`", self.name))
    }
}

impl DynGis for FiniteModelDomain {
    fn name(&self) -> &str {
        &self.name
    }

    fn interval(&self, a: &ModelValue, b: &ModelValue) -> Result<ModelValue, String> {
        let a = self.index(a)?;
        let b = self.index(b)?;
        let len = self.carrier.len();
        Ok(ModelValue::Int(((b + len - a) % len) as i64))
    }

    fn translate(&self, a: &ModelValue, g: &ModelValue) -> Result<ModelValue, String> {
        let index = self.index(a)?;
        let ModelValue::Int(offset) = g else {
            return Err(format!("expected integral offset, got {g:?}"));
        };
        let offset = usize::try_from(*offset)
            .map_err(|_| format!("negative finite-domain offset {offset}"))?;
        Ok(self.carrier[(index + offset) % self.carrier.len()].clone())
    }

    fn carrier(&self) -> Vec<ModelValue> {
        self.carrier.clone()
    }

    fn group_carrier(&self) -> Vec<ModelValue> {
        (0..self.carrier.len())
            .map(|value| ModelValue::Int(value as i64))
            .collect()
    }
}

fn encode_program(program: &ProgramView) -> ModelValue {
    model_map([
        (
            "bpm",
            program
                .bpm
                .map_or(ModelValue::Null, |bpm| ModelValue::Int(i64::from(bpm))),
        ),
        (
            "voices",
            ModelValue::List(program.voices.iter().map(encode_voice).collect()),
        ),
        (
            "complement",
            ModelValue::List(
                program
                    .complement
                    .iter()
                    .cloned()
                    .map(ModelValue::Str)
                    .collect(),
            ),
        ),
    ])
}

fn encode_voice(voice: &VoiceView) -> ModelValue {
    model_map([
        ("name", ModelValue::Str(voice.name.clone())),
        ("bus", ModelValue::Str(voice.bus.clone())),
        ("body", ModelValue::Str(voice.body.clone())),
    ])
}

fn encode_complement(complement: &TidalMiniComplement) -> ModelValue {
    model_map([
        (
            "bpm",
            complement
                .bpm
                .map_or(ModelValue::Null, |bpm| ModelValue::Int(i64::from(bpm))),
        ),
        (
            "primary_voice",
            complement
                .primary_voice
                .as_ref()
                .map_or(ModelValue::Null, |voice| {
                    model_map([
                        ("name", ModelValue::Str(voice.name.clone())),
                        ("bus", ModelValue::Str(voice.bus.clone())),
                        ("quoted_body", ModelValue::Bool(voice.quoted_body)),
                    ])
                }),
        ),
        (
            "extra_voices",
            ModelValue::List(complement.extra_voices.iter().map(encode_voice).collect()),
        ),
        (
            "external_state",
            ModelValue::List(
                complement
                    .external_state
                    .iter()
                    .map(|state| match state {
                        TidalMiniExternalState::PackageMetadata(line) => ModelValue::Constructor {
                            tag: "package_metadata".to_owned(),
                            args: vec![ModelValue::Str(line.clone())],
                        },
                        TidalMiniExternalState::Other(line) => ModelValue::Constructor {
                            tag: "other".to_owned(),
                            args: vec![ModelValue::Str(line.clone())],
                        },
                    })
                    .collect(),
            ),
        ),
    ])
}

fn decode_program(value: &ModelValue) -> Result<ProgramView, String> {
    let ModelValue::Map(map) = value else {
        return Err(format!("expected program model map, got {value:?}"));
    };
    let bpm_value = map.get("bpm").ok_or_else(|| "missing `bpm`".to_owned())?;
    let bpm = match bpm_value {
        ModelValue::Null => None,
        ModelValue::Int(value) => {
            Some(u32::try_from(*value).map_err(|_| format!("invalid program bpm {value}"))?)
        }
        value => return Err(format!("expected integer or null bpm, got {value:?}")),
    };
    let voices = model_list(
        map.get("voices")
            .ok_or_else(|| "missing `voices`".to_owned())?,
    )?
    .iter()
    .map(decode_voice)
    .collect::<Result<_, _>>()?;
    let complement = model_list(
        map.get("complement")
            .ok_or_else(|| "missing `complement`".to_owned())?,
    )?
    .iter()
    .map(model_string)
    .collect::<Result<_, _>>()?;
    Ok(ProgramView {
        bpm,
        voices,
        complement,
    })
}

fn decode_voice(value: &ModelValue) -> Result<VoiceView, String> {
    let ModelValue::Map(map) = value else {
        return Err(format!("expected voice model map, got {value:?}"));
    };
    Ok(VoiceView {
        name: model_string(
            map.get("name")
                .ok_or_else(|| "missing voice `name`".to_owned())?,
        )?,
        bus: model_string(
            map.get("bus")
                .ok_or_else(|| "missing voice `bus`".to_owned())?,
        )?,
        body: model_string(
            map.get("body")
                .ok_or_else(|| "missing voice `body`".to_owned())?,
        )?,
    })
}

fn model_map<const N: usize>(entries: [(&str, ModelValue); N]) -> ModelValue {
    ModelValue::Map(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn model_list(value: &ModelValue) -> Result<&[ModelValue], String> {
    let ModelValue::List(values) = value else {
        return Err(format!("expected model list, got {value:?}"));
    };
    Ok(values)
}

fn model_string(value: &ModelValue) -> Result<String, String> {
    let ModelValue::Str(value) = value else {
        return Err(format!("expected model string, got {value:?}"));
    };
    Ok(value.clone())
}

fn is_package_metadata(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("use ") || line.starts_with("package ") || line.starts_with("@package ")
}

fn is_quoted(body: &str) -> bool {
    let body = body.trim();
    body.len() >= 2 && body.starts_with('"') && body.ends_with('"')
}

fn strip_outer_quotes(body: &str) -> String {
    let body = body.trim();
    if is_quoted(body) {
        body[1..body.len() - 1].to_owned()
    } else {
        body.to_owned()
    }
}

fn quote_body(body: &str) -> String {
    let mut quoted = String::with_capacity(body.len() + 2);
    quoted.push('"');
    quoted.push_str(body);
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_program() -> ProgramView {
        ProgramView {
            bpm: Some(127),
            voices: vec![
                VoiceView {
                    name: "kick".to_owned(),
                    bus: "drum_bus".to_owned(),
                    body: r#""bd ~ bd ~""#.to_owned(),
                },
                VoiceView {
                    name: "bass".to_owned(),
                    bus: "bass_bus".to_owned(),
                    body: r#""c2 ~ eb2 ~""#.to_owned(),
                },
            ],
            complement: vec![
                "use org.example.rhythm@2.1.0 as rhythm".to_owned(),
                "@key 'Eb'".to_owned(),
                "package org.example.mix@1.0.0".to_owned(),
            ],
        }
    }

    #[test]
    fn stateful_projection_recovers_every_external_field_exactly() {
        let program = full_program();
        let projection = project(&program).expect("capture TidalMini state");
        assert_eq!(projection.recover().expect("recover program"), program);
        assert!(projection.law_evidence.is_total());
        assert_eq!(projection.law_evidence.get_put_cases, 1);
        assert_eq!(
            projection.complement.external_state,
            vec![
                TidalMiniExternalState::PackageMetadata(
                    "use org.example.rhythm@2.1.0 as rhythm".to_owned()
                ),
                TidalMiniExternalState::Other("@key 'Eb'".to_owned()),
                TidalMiniExternalState::PackageMetadata("package org.example.mix@1.0.0".to_owned()),
            ]
        );
    }

    #[test]
    fn stateful_put_changes_visible_pattern_and_retains_complement() {
        let program = full_program();
        let projection = project(&program).expect("capture TidalMini state");
        let updated = projection
            .put("bd sn bd sn")
            .expect("checked stateful edit");
        let recovered = updated.recover().expect("recover edited program");
        assert_eq!(recovered.bpm, program.bpm);
        assert_eq!(recovered.voices[0].name, "kick");
        assert_eq!(recovered.voices[0].bus, "drum_bus");
        assert_eq!(recovered.voices[0].body, r#""bd sn bd sn""#);
        assert_eq!(recovered.voices[1..], program.voices[1..]);
        assert_eq!(recovered.complement, program.complement);
        assert!(updated.law_evidence.is_total());
        assert_eq!(updated.law_evidence.source_states, 2);
        assert_eq!(updated.law_evidence.view_values, 2);
    }

    #[test]
    fn standalone_emit_refuses_to_hide_unencodable_state() {
        let error = emit(&full_program()).expect_err("standalone TidalMini must warn");
        let LanguageError::UnencodableComplement { language, detail } = error else {
            panic!("expected typed standalone warning");
        };
        assert_eq!(language, Language::TidalMini);
        assert!(detail.contains("tempo"));
        assert!(detail.contains("primary voice identity"));
        assert!(detail.contains("1 extra voice"));
        assert!(detail.contains("2 package metadata"));
        assert!(detail.contains("1 other program-state"));
    }

    #[test]
    fn standalone_default_voice_remains_lossless() {
        let program = ProgramView {
            bpm: None,
            voices: vec![VoiceView {
                name: DEFAULT_VOICE_NAME.to_owned(),
                bus: DEFAULT_BUS.to_owned(),
                body: r#""bd ~ bd ~""#.to_owned(),
            }],
            complement: vec![],
        };
        let source = emit(&program).expect("standalone source is lossless");
        assert_eq!(parse(&source).expect("parse standalone source"), program);
    }
}
