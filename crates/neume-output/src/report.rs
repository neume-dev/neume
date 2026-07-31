//! Target-independent reporting for file export.
//!
//! An [`ExportReport`] records whether a target accepted an export, which
//! voices were requested and written, and references to diagnostics owned by
//! the target implementation. It deliberately does not define a universal
//! loss taxonomy. MIDI, MPE, MusicXML, RPP, and the CLI Lilypond adapter keep
//! authority over the limitations they report.
//!
//! `neume_foreign::StructuralLossEvidence` and the typed
//! `MusicXmlRoundTripAudit` remain authoritative for foreign structural bridge
//! operations. A CLI score-writer invocation is a different operation, so this
//! module does not copy either vocabulary into writer diagnostics. Future
//! callers can reference additional target-owned evidence through the same
//! descriptor boundary.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Version of the serialized export-report envelope.
pub const EXPORT_REPORT_SCHEMA_VERSION: u32 = 1;

/// File target selected for an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportTarget {
    /// Standard MIDI File.
    Midi,
    /// MPE Standard MIDI File.
    Mpe,
    /// MusicXML 4.0 partwise document.
    MusicXml,
    /// Lilypond source emitted by the CLI pattern adapter.
    Lilypond,
    /// Reaper project file.
    ReaperRpp,
}

impl ExportTarget {
    /// Every target in stable report order.
    pub const ALL: [Self; 5] = [
        Self::Midi,
        Self::Mpe,
        Self::MusicXml,
        Self::Lilypond,
        Self::ReaperRpp,
    ];
}

/// Whether the requested voice set was exported.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportSupportStatus {
    /// Every requested voice was written.
    Supported,
    /// The target rejected the request before writing a partial artifact.
    Unsupported,
}

/// A stable target-owned diagnostic declaration.
///
/// Target modules publish constants of this type. The report converts each
/// declaration to an owned [`TargetDiagnostic`] without taking ownership of
/// the target's diagnostic vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetDiagnosticDescriptor {
    /// Module or adapter that owns the diagnostic.
    pub owner: &'static str,
    /// Stable machine-readable code defined by that owner.
    pub code: &'static str,
    /// Concise user-facing explanation.
    pub summary: &'static str,
}

impl TargetDiagnosticDescriptor {
    /// Declare one target-owned diagnostic.
    #[must_use]
    pub const fn new(owner: &'static str, code: &'static str, summary: &'static str) -> Self {
        Self {
            owner,
            code,
            summary,
        }
    }

    fn to_owned(self) -> TargetDiagnostic {
        TargetDiagnostic {
            owner: self.owner.to_owned(),
            code: self.code.to_owned(),
            summary: self.summary.to_owned(),
        }
    }
}

/// Owned reference to a diagnostic defined by a target implementation.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TargetDiagnostic {
    /// Module or adapter that owns the diagnostic.
    pub owner: String,
    /// Stable machine-readable code defined by that owner.
    pub code: String,
    /// Concise user-facing explanation.
    pub summary: String,
}

/// A hard voice-count limit and the target-owned reason for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceLimit {
    /// Maximum number of voices one invocation can accept.
    pub maximum_voices: usize,
    /// Stable diagnostic explaining the limit.
    pub reason: TargetDiagnostic,
}

impl VoiceLimit {
    /// Construct a voice limit from the diagnostic owned by its target.
    #[must_use]
    pub fn new(maximum_voices: usize, reason: TargetDiagnosticDescriptor) -> Self {
        Self {
            maximum_voices,
            reason: reason.to_owned(),
        }
    }
}

/// Requested and exported voice identities for one invocation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportVoiceFacts {
    /// Canonically ordered voice identities requested by the caller.
    pub requested: Vec<String>,
    /// Canonically ordered voice identities whose event content was written.
    pub exported: Vec<String>,
    /// Target voice limit, when one exists.
    pub limit: Option<VoiceLimit>,
}

/// Stable, machine-readable result of one export attempt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportReport {
    /// Serialized envelope version.
    pub schema_version: u32,
    /// Selected file target.
    pub target: ExportTarget,
    /// Whether the complete requested voice set was accepted.
    pub support_status: ExportSupportStatus,
    /// Requested, exported, and limited voice facts.
    pub voices: ExportVoiceFacts,
    /// Canonically ordered references to target-owned diagnostics.
    pub diagnostics: Vec<TargetDiagnostic>,
}

/// Invalid export-report construction.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ExportReportError {
    /// The serialized envelope version is not understood.
    #[error("unsupported export report schema version {version}")]
    UnsupportedSchemaVersion {
        /// Version found in the report.
        version: u32,
    },
    /// Serialized lists must already use canonical ordering.
    #[error("export report field `{field}` is not in canonical order")]
    NonCanonicalOrder {
        /// Name of the unordered field.
        field: &'static str,
    },
    /// Diagnostic declarations require nonempty stable identity and text.
    #[error("export diagnostic has an empty `{field}` field")]
    EmptyDiagnosticField {
        /// Empty diagnostic field.
        field: &'static str,
    },
    /// Stable diagnostic codes must be unique within one report.
    #[error("export report contains duplicate diagnostic code `{code}`")]
    DuplicateDiagnosticCode {
        /// Repeated stable code.
        code: String,
    },
    /// Voice identities must be nonempty.
    #[error("export report contains an empty voice identity in {field}")]
    EmptyVoice {
        /// Name of the invalid list.
        field: &'static str,
    },
    /// Voice identities must be unique.
    #[error("export report contains duplicate voice `{voice}` in {field}")]
    DuplicateVoice {
        /// Name of the invalid list.
        field: &'static str,
        /// Repeated voice identity.
        voice: String,
    },
    /// An exported voice was not requested.
    #[error("export report marks unrequested voice `{voice}` as exported")]
    UnrequestedVoice {
        /// Unexpected exported identity.
        voice: String,
    },
    /// A successful report must account for every requested voice.
    #[error("supported export did not account for requested voices: {missing:?}")]
    MissingExportedVoices {
        /// Requested identities absent from the exported set.
        missing: Vec<String>,
    },
    /// An unsupported report must explain the rejection.
    #[error("unsupported export report has no diagnostic")]
    UnsupportedWithoutDiagnostic,
    /// Unsupported export must not leave a partial artifact.
    #[error("unsupported export reports partially exported voices: {exported:?}")]
    UnsupportedPartialExport {
        /// Voices incorrectly marked as exported.
        exported: Vec<String>,
    },
    /// A voice-limit reason must also appear in the diagnostic list.
    #[error("voice-limit reason `{code}` is absent from export diagnostics")]
    MissingLimitDiagnostic {
        /// Missing stable diagnostic code.
        code: String,
    },
    /// An unsupported voice-limit report must actually exceed the limit.
    #[error("unsupported export requested {requested} voices within the limit of {maximum}")]
    LimitNotExceeded {
        /// Number of requested voices.
        requested: usize,
        /// Declared maximum.
        maximum: usize,
    },
    /// A successful report cannot exceed its target's voice limit.
    #[error("supported export requested {requested} voices above the limit of {maximum}")]
    SupportedLimitExceeded {
        /// Number of requested voices.
        requested: usize,
        /// Declared maximum.
        maximum: usize,
    },
}

impl ExportReport {
    /// Build a successful report, rejecting any unaccounted voice.
    ///
    /// # Errors
    ///
    /// Returns [`ExportReportError`] when voice identities are empty,
    /// duplicated, unrequested, or not all exported.
    pub fn supported(
        target: ExportTarget,
        requested: impl IntoIterator<Item = String>,
        exported: impl IntoIterator<Item = String>,
        limit: Option<VoiceLimit>,
        diagnostics: impl IntoIterator<Item = TargetDiagnosticDescriptor>,
    ) -> Result<Self, ExportReportError> {
        Self::build(
            target,
            ExportSupportStatus::Supported,
            requested,
            exported,
            limit,
            diagnostics,
        )
    }

    /// Build a report for a request rejected by a target limitation.
    ///
    /// # Errors
    ///
    /// Returns [`ExportReportError`] when the rejection is unexplained, voice
    /// identities are invalid, an exported voice was not requested, or a
    /// declared voice limit was not exceeded.
    pub fn unsupported(
        target: ExportTarget,
        requested: impl IntoIterator<Item = String>,
        exported: impl IntoIterator<Item = String>,
        limit: Option<VoiceLimit>,
        diagnostics: impl IntoIterator<Item = TargetDiagnosticDescriptor>,
    ) -> Result<Self, ExportReportError> {
        Self::build(
            target,
            ExportSupportStatus::Unsupported,
            requested,
            exported,
            limit,
            diagnostics,
        )
    }

    fn build(
        target: ExportTarget,
        support_status: ExportSupportStatus,
        requested: impl IntoIterator<Item = String>,
        exported: impl IntoIterator<Item = String>,
        limit: Option<VoiceLimit>,
        diagnostics: impl IntoIterator<Item = TargetDiagnosticDescriptor>,
    ) -> Result<Self, ExportReportError> {
        let requested = canonical_voices("requested", requested)?;
        let exported = canonical_voices("exported", exported)?;
        let requested_set = requested.iter().collect::<BTreeSet<_>>();
        for voice in &exported {
            if !requested_set.contains(voice) {
                return Err(ExportReportError::UnrequestedVoice {
                    voice: voice.clone(),
                });
            }
        }
        if support_status == ExportSupportStatus::Supported && requested != exported {
            let exported_set = exported.iter().collect::<BTreeSet<_>>();
            let missing = requested
                .iter()
                .filter(|voice| !exported_set.contains(voice))
                .cloned()
                .collect();
            return Err(ExportReportError::MissingExportedVoices { missing });
        }
        if support_status == ExportSupportStatus::Unsupported && !exported.is_empty() {
            return Err(ExportReportError::UnsupportedPartialExport { exported });
        }

        let mut diagnostics = diagnostics
            .into_iter()
            .map(TargetDiagnosticDescriptor::to_owned)
            .collect::<Vec<_>>();
        validate_diagnostics(&diagnostics)?;
        diagnostics.sort();
        if support_status == ExportSupportStatus::Unsupported && diagnostics.is_empty() {
            return Err(ExportReportError::UnsupportedWithoutDiagnostic);
        }
        if let Some(voice_limit) = &limit {
            if !diagnostics.contains(&voice_limit.reason) {
                return Err(ExportReportError::MissingLimitDiagnostic {
                    code: voice_limit.reason.code.clone(),
                });
            }
            if support_status == ExportSupportStatus::Unsupported
                && requested.len() <= voice_limit.maximum_voices
            {
                return Err(ExportReportError::LimitNotExceeded {
                    requested: requested.len(),
                    maximum: voice_limit.maximum_voices,
                });
            }
            if support_status == ExportSupportStatus::Supported
                && requested.len() > voice_limit.maximum_voices
            {
                return Err(ExportReportError::SupportedLimitExceeded {
                    requested: requested.len(),
                    maximum: voice_limit.maximum_voices,
                });
            }
        }

        Ok(Self {
            schema_version: EXPORT_REPORT_SCHEMA_VERSION,
            target,
            support_status,
            voices: ExportVoiceFacts {
                requested,
                exported,
                limit,
            },
            diagnostics,
        })
    }

    /// Check envelope laws after deserializing a report.
    ///
    /// # Errors
    ///
    /// Returns [`ExportReportError`] when voice coverage, ordering, target
    /// diagnostics, or a voice limit violates the construction laws.
    pub fn validate(&self) -> Result<(), ExportReportError> {
        if self.schema_version != EXPORT_REPORT_SCHEMA_VERSION {
            return Err(ExportReportError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        let requested = canonical_voices("requested", self.voices.requested.clone())?;
        if requested != self.voices.requested {
            return Err(ExportReportError::NonCanonicalOrder { field: "requested" });
        }
        let exported = canonical_voices("exported", self.voices.exported.clone())?;
        if exported != self.voices.exported {
            return Err(ExportReportError::NonCanonicalOrder { field: "exported" });
        }
        let requested_set = requested.iter().collect::<BTreeSet<_>>();
        for voice in &exported {
            if !requested_set.contains(voice) {
                return Err(ExportReportError::UnrequestedVoice {
                    voice: voice.clone(),
                });
            }
        }
        if self.support_status == ExportSupportStatus::Supported && requested != exported {
            let exported_set = exported.iter().collect::<BTreeSet<_>>();
            let missing = requested
                .iter()
                .filter(|voice| !exported_set.contains(voice))
                .cloned()
                .collect();
            return Err(ExportReportError::MissingExportedVoices { missing });
        }
        if self.support_status == ExportSupportStatus::Unsupported && !exported.is_empty() {
            return Err(ExportReportError::UnsupportedPartialExport { exported });
        }
        validate_diagnostics(&self.diagnostics)?;
        let mut diagnostics = self.diagnostics.clone();
        diagnostics.sort();
        if diagnostics != self.diagnostics {
            return Err(ExportReportError::NonCanonicalOrder {
                field: "diagnostics",
            });
        }
        if self.support_status == ExportSupportStatus::Unsupported && diagnostics.is_empty() {
            return Err(ExportReportError::UnsupportedWithoutDiagnostic);
        }
        if let Some(voice_limit) = &self.voices.limit {
            if !diagnostics.contains(&voice_limit.reason) {
                return Err(ExportReportError::MissingLimitDiagnostic {
                    code: voice_limit.reason.code.clone(),
                });
            }
            if self.support_status == ExportSupportStatus::Unsupported
                && requested.len() <= voice_limit.maximum_voices
            {
                return Err(ExportReportError::LimitNotExceeded {
                    requested: requested.len(),
                    maximum: voice_limit.maximum_voices,
                });
            }
            if self.support_status == ExportSupportStatus::Supported
                && requested.len() > voice_limit.maximum_voices
            {
                return Err(ExportReportError::SupportedLimitExceeded {
                    requested: requested.len(),
                    maximum: voice_limit.maximum_voices,
                });
            }
        }
        Ok(())
    }
}

fn validate_diagnostics(diagnostics: &[TargetDiagnostic]) -> Result<(), ExportReportError> {
    for diagnostic in diagnostics {
        for (field, value) in [
            ("owner", diagnostic.owner.as_str()),
            ("code", diagnostic.code.as_str()),
            ("summary", diagnostic.summary.as_str()),
        ] {
            if value.trim().is_empty() {
                return Err(ExportReportError::EmptyDiagnosticField { field });
            }
        }
    }
    let mut codes = BTreeSet::new();
    for diagnostic in diagnostics {
        if !codes.insert(diagnostic.code.as_str()) {
            return Err(ExportReportError::DuplicateDiagnosticCode {
                code: diagnostic.code.clone(),
            });
        }
    }
    Ok(())
}

fn canonical_voices(
    field: &'static str,
    voices: impl IntoIterator<Item = String>,
) -> Result<Vec<String>, ExportReportError> {
    let mut voices = voices.into_iter().collect::<Vec<_>>();
    if voices.iter().any(String::is_empty) {
        return Err(ExportReportError::EmptyVoice { field });
    }
    voices.sort();
    if let Some(pair) = voices.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(ExportReportError::DuplicateVoice {
            field,
            voice: pair[0].clone(),
        });
    }
    Ok(voices)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: TargetDiagnosticDescriptor = TargetDiagnosticDescriptor::new(
        "test-target",
        "test.single_voice",
        "this test target accepts one voice",
    );

    fn assert_common_laws(target: ExportTarget) {
        let report = ExportReport::supported(
            target,
            ["zeta".to_owned(), "alpha".to_owned()],
            ["alpha".to_owned(), "zeta".to_owned()],
            None,
            [TargetDiagnosticDescriptor::new(
                "test-target",
                "test.capability_boundary",
                "target-specific capability boundary",
            )],
        )
        .unwrap();
        assert_eq!(report.voices.requested, ["alpha", "zeta"]);
        assert_eq!(report.voices.exported, ["alpha", "zeta"]);
        report.validate().unwrap();
    }

    #[test]
    fn common_envelope_laws_hold_for_every_target() {
        for target in ExportTarget::ALL {
            assert_common_laws(target);
        }
    }

    #[test]
    fn supported_report_rejects_silent_voice_drop() {
        let error = ExportReport::supported(
            ExportTarget::Midi,
            ["a".to_owned(), "b".to_owned()],
            ["a".to_owned()],
            None,
            [],
        )
        .unwrap_err();
        assert_eq!(
            error,
            ExportReportError::MissingExportedVoices {
                missing: vec!["b".to_owned()]
            }
        );
    }

    #[test]
    fn unsupported_voice_limit_is_explicit() {
        let report = ExportReport::unsupported(
            ExportTarget::Lilypond,
            ["a".to_owned(), "b".to_owned()],
            [],
            Some(VoiceLimit::new(1, LIMIT)),
            [LIMIT],
        )
        .unwrap();
        assert_eq!(report.support_status, ExportSupportStatus::Unsupported);
        assert_eq!(report.voices.limit.unwrap().maximum_voices, 1);
    }

    #[test]
    fn supported_report_cannot_exceed_voice_limit() {
        let error = ExportReport::supported(
            ExportTarget::Lilypond,
            ["a".to_owned(), "b".to_owned()],
            ["a".to_owned(), "b".to_owned()],
            Some(VoiceLimit::new(1, LIMIT)),
            [LIMIT],
        )
        .unwrap_err();
        assert!(matches!(
            error,
            ExportReportError::SupportedLimitExceeded {
                requested: 2,
                maximum: 1
            }
        ));
    }

    #[test]
    fn unsupported_report_cannot_claim_partial_output() {
        let error = ExportReport::unsupported(
            ExportTarget::Lilypond,
            ["a".to_owned(), "b".to_owned()],
            ["a".to_owned()],
            Some(VoiceLimit::new(1, LIMIT)),
            [LIMIT],
        )
        .unwrap_err();
        assert!(matches!(
            error,
            ExportReportError::UnsupportedPartialExport { .. }
        ));
    }

    #[test]
    fn diagnostic_codes_are_unique_even_when_summaries_differ() {
        let error = ExportReport::supported(
            ExportTarget::Midi,
            ["a".to_owned()],
            ["a".to_owned()],
            None,
            [
                TargetDiagnosticDescriptor::new("one", "same.code", "first"),
                TargetDiagnosticDescriptor::new("two", "same.code", "second"),
            ],
        )
        .unwrap_err();
        assert_eq!(
            error,
            ExportReportError::DuplicateDiagnosticCode {
                code: "same.code".to_owned()
            }
        );
    }

    #[test]
    fn diagnostic_identity_and_summary_must_be_nonempty() {
        let error = ExportReport::supported(
            ExportTarget::ReaperRpp,
            ["a".to_owned()],
            ["a".to_owned()],
            None,
            [TargetDiagnosticDescriptor::new(
                "neume_output::rpp",
                "rpp.invalid_test",
                " ",
            )],
        )
        .unwrap_err();
        assert_eq!(
            error,
            ExportReportError::EmptyDiagnosticField { field: "summary" }
        );
    }
}
