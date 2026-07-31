//! Shared structural metadata carriers for grammar-backed language views.

use neume_core::SourceSpan;
use panproto_schema::Schema;

use crate::registry::{Language, LanguageError};

use super::{ProgramView, VoiceView, neume_view};

/// Grammar nodes that carry Neume lens metadata in one foreign language.
pub(super) struct ForeignViewSpec {
    /// Node kinds whose source ranges contain metadata text.
    pub(super) carrier_vertex_kinds: &'static [&'static str],
    /// Foreign comment prefixes removed before decoding metadata.
    pub(super) carrier_prefixes: &'static [&'static str],
}

/// Metadata recovered independently from a foreign program's native music.
#[derive(Debug, Default)]
pub(super) struct ForeignMetadata {
    /// Voice identities recovered from content-free sentinel declarations.
    pub(super) voices: Vec<VoiceView>,
    /// Program state with no native representation in this foreign language.
    pub(super) complement: Vec<String>,
}

const VOICE_MARKER_PREFIX: &str = "@neume voice ";
const COMPLEMENT_MARKER_PREFIX: &str = "@neume-complement ";

/// Encode one voice identity as a Neume-grammar-readable carrier payload.
pub(super) fn voice_marker(language: Language, voice: &VoiceView) -> Result<String, LanguageError> {
    if !is_neume_identifier(&voice.name) || !is_neume_identifier(&voice.bus) {
        return Err(LanguageError::UnencodableComplement {
            language,
            detail: format!(
                "voice name {:?} and bus {:?} must be Neume identifiers",
                voice.name, voice.bus
            ),
        });
    }
    Ok(format!(
        "@neume voice {} on {} = \"\"",
        voice.name, voice.bus
    ))
}

/// Encode one program complement entry as a carrier payload.
pub(super) fn complement_marker(language: Language, line: &str) -> Result<String, LanguageError> {
    if line.contains(['\r', '\n']) {
        return Err(LanguageError::UnencodableComplement {
            language,
            detail: "program complement carrier must fit on one source line".to_owned(),
        });
    }
    Ok(format!("{COMPLEMENT_MARKER_PREFIX}{line}"))
}

fn is_neume_identifier(value: &str) -> bool {
    let mut characters = value.chars();
    matches!(characters.next(), Some(first) if first.is_ascii_alphabetic() || first == '_')
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

/// Recover structural metadata by walking carrier nodes in a parsed schema.
///
/// Voice payloads are decoded through the registered Neume grammar. Foreign
/// parsers use the result only for identity and complement state. Notes,
/// rests, durations, and edits always come from the native foreign AST.
pub(super) fn metadata_from_schema(
    schema: &Schema,
    source: &[u8],
    spec: &ForeignViewSpec,
) -> Result<ForeignMetadata, LanguageError> {
    let carriers = collect_carriers(schema, source, spec);
    let mut neume_lines = Vec::new();
    let mut complement = Vec::new();
    for carrier in carriers {
        if let Some(line) = carrier.body.strip_prefix(COMPLEMENT_MARKER_PREFIX) {
            complement.push(line.to_owned());
        } else if let Some(voice) = carrier.body.strip_prefix(VOICE_MARKER_PREFIX) {
            neume_lines.push(format!("voice {voice}"));
        }
    }
    let voices = if neume_lines.is_empty() {
        Vec::new()
    } else {
        neume_view::parse(&neume_lines.join("\n"))?.voices
    };
    Ok(ForeignMetadata { voices, complement })
}

/// Merge carrier identity with a native musical projection.
///
/// The two projections must agree on voice count and native name. Callers can
/// additionally require the native bus representation to agree. The native
/// body always wins so an edit in foreign notation changes the music.
pub(super) fn merge_metadata(
    language: Language,
    mut native: ProgramView,
    metadata: ForeignMetadata,
    validate_native_name: bool,
    validate_native_bus: bool,
) -> Result<ProgramView, LanguageError> {
    if !metadata.voices.is_empty() {
        if metadata.voices.len() != native.voices.len() {
            return Err(LanguageError::Parse(format!(
                "{language:?} native voices and identity carriers disagree in count"
            )));
        }
        for (voice, identity) in native.voices.iter_mut().zip(metadata.voices) {
            if validate_native_name && voice.name != identity.name {
                return Err(LanguageError::Parse(format!(
                    "{language:?} native voice `{}` disagrees with identity carrier `{}`",
                    voice.name, identity.name
                )));
            }
            voice.name = identity.name;
            if validate_native_bus && voice.bus != identity.bus {
                return Err(LanguageError::Parse(format!(
                    "{language:?} native bus `{}` disagrees with identity carrier `{}`",
                    voice.bus, identity.bus
                )));
            }
            voice.bus = identity.bus;
        }
    }
    native.complement = metadata.complement;
    Ok(native)
}

/// Return source spans for voice metadata carriers.
pub(super) fn voice_marker_spans(
    schema: &Schema,
    source: &[u8],
    spec: &ForeignViewSpec,
) -> Vec<(String, SourceSpan)> {
    collect_carriers(schema, source, spec)
        .into_iter()
        .filter_map(|carrier| {
            let voice = carrier.body.strip_prefix(VOICE_MARKER_PREFIX)?;
            let parsed = neume_view::parse(&format!("voice {voice}\n")).ok()?;
            let name = parsed.voices.into_iter().next()?.name;
            let start = u32::try_from(carrier.start).ok()?;
            let end = u32::try_from(carrier.end).ok()?;
            SourceSpan::new(start, end).map(|span| (name, span))
        })
        .collect()
}

struct Carrier {
    start: i64,
    end: i64,
    body: String,
}

fn collect_carriers(schema: &Schema, source: &[u8], spec: &ForeignViewSpec) -> Vec<Carrier> {
    let mut carriers = Vec::new();
    for (id, vertex) in &schema.vertices {
        if !spec.carrier_vertex_kinds.contains(&vertex.kind.as_ref()) {
            continue;
        }
        let Some(start) = i64_constraint(schema, id, "start-byte") else {
            continue;
        };
        let Some(end) = i64_constraint(schema, id, "end-byte") else {
            continue;
        };
        let Ok(start_index) = usize::try_from(start) else {
            continue;
        };
        let Ok(end_index) = usize::try_from(end) else {
            continue;
        };
        let Some(raw) = source.get(start_index..end_index) else {
            continue;
        };
        let Ok(raw) = std::str::from_utf8(raw) else {
            continue;
        };
        let mut line_start = start;
        for line in raw.split('\n') {
            if !line.is_empty() {
                let body = strip_carrier_prefix(line, spec.carrier_prefixes);
                if body.starts_with(VOICE_MARKER_PREFIX)
                    || body.starts_with(COMPLEMENT_MARKER_PREFIX)
                {
                    carriers.push(Carrier {
                        start: line_start,
                        end: line_start + i64::try_from(line.len()).unwrap_or(0),
                        body,
                    });
                }
            }
            line_start += i64::try_from(line.len()).unwrap_or(0) + 1;
        }
    }
    carriers.sort_by_key(|carrier| carrier.start);
    carriers
}

fn strip_carrier_prefix(raw: &str, prefixes: &[&str]) -> String {
    let trimmed = raw.trim_start();
    for prefix in prefixes {
        if let Some(body) = trimmed.strip_prefix(prefix) {
            return body.trim().to_owned();
        }
    }
    trimmed.trim().to_owned()
}

fn i64_constraint(schema: &Schema, vertex: &panproto_gat::Name, sort: &str) -> Option<i64> {
    schema
        .constraints
        .get(vertex)?
        .iter()
        .find_map(|constraint| {
            (constraint.sort.as_ref() == sort)
                .then(|| constraint.value.parse().ok())
                .flatten()
        })
}

/// Decide whether a recovered parse should surface as a syntax error.
///
/// Panproto's tree-sitter walker performs error recovery: rather than
/// returning an error from `parse`, it inserts an `ERROR`-kinded
/// vertex where the grammar could not match the source. A recovered
/// parse is therefore a successful `parse` whose Schema carries
/// `ERROR` vertices.
///
/// `recovered_content` records whether the view extracted a supported native
/// structure despite a surrounding recovery node. Malformed source that
/// yields no supported structure remains an error.
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when `schema` contains an
/// `ERROR`-kinded vertex and `recovered_content` is `false`; `Ok(())`
/// otherwise.
pub(super) fn reject_error_nodes(
    schema: &Schema,
    language: Language,
    recovered_content: bool,
) -> Result<(), LanguageError> {
    if recovered_content {
        return Ok(());
    }
    let has_error = schema.vertices.values().any(|v| {
        let k: &str = v.kind.as_ref();
        k == "ERROR"
    });
    if has_error {
        Err(LanguageError::Parse(format!(
            "{language:?} source has a syntax error the grammar could not parse"
        )))
    } else {
        Ok(())
    }
}
