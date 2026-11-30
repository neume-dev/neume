//! Bounded source reads and UTF-8 edits for application clients.

use std::sync::Arc;

use neume_app::document::{
    CompiledRevision, DocumentEdit, DocumentError, DocumentRevision, DocumentSession,
    MAX_SOURCE_EDITS,
};
use neume_dsl::diagnostic::Diagnostic;
use serde::{Deserialize, Serialize};

use crate::application::{ApplicationError, sha256};

/// Maximum source text returned by one document query.
pub const MAX_DOCUMENT_READ_BYTES: usize = 64 * 1024;
/// Maximum UTF-8 byte length of a source label.
pub const MAX_SOURCE_LABEL_BYTES: usize = 4096;

/// One replacement relative to an unmodified UTF-8 source revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationSourceEdit {
    /// Start byte, inclusive.
    pub start: usize,
    /// End byte, exclusive. Identical offsets insert at this position.
    pub end: usize,
    /// Text inserted in place of the range.
    pub replacement: String,
}

/// Which retained source text a client wants to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationSourceKind {
    /// Current editor source, including edits that failed to compile.
    Draft,
    /// Latest successfully compiled source.
    Compiled,
    /// Last source accepted at a runtime callback boundary.
    Sounding,
}

/// Metadata for one exact source text held by the application.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationSourceVersion {
    /// Monotonic document revision independent of application commands.
    pub document_revision: u64,
    /// Source path or editor label.
    pub label: String,
    /// SHA-256 of the exact UTF-8 bytes.
    pub source_sha256: String,
    /// Length of the source in UTF-8 bytes.
    pub byte_len: usize,
}

/// Source-local compile diagnostic coordinates for the current draft.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationDraftDiagnostic {
    /// Stable diagnostic code from the compiler.
    pub code: String,
    /// Source byte position when known.
    pub byte: Option<usize>,
    /// One-based line when known.
    pub row: Option<usize>,
    /// One-based byte column when known.
    pub col: Option<usize>,
}

/// Bounded view of the source identities the application currently retains.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationDocumentSnapshot {
    /// Application revision for subsequent command envelopes.
    pub revision: u64,
    /// Current editable source.
    pub draft: Option<ApplicationSourceVersion>,
    /// Last source that passed compilation, including an admitted candidate.
    pub compiled: Option<ApplicationSourceVersion>,
    /// Last source the runtime committed.
    pub sounding: Option<ApplicationSourceVersion>,
    /// Callback-reported runtime revision for the sounding source.
    pub sounding_runtime_revision: Option<u64>,
    /// Whether the current draft changed after the last explicit load.
    pub modified: bool,
    /// Current source diagnostic location, when the compiler supplied one.
    pub diagnostic: Option<ApplicationDraftDiagnostic>,
}

/// Read an exact slice of one retained source version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationDocumentRead {
    /// Retained source to read.
    pub source: ApplicationSourceKind,
    /// Exact document revision from the document snapshot.
    pub document_revision: u64,
    /// Requested starting byte, which must be a UTF-8 boundary.
    pub offset: usize,
    /// Maximum bytes to return, from 4 through [`MAX_DOCUMENT_READ_BYTES`].
    pub limit_bytes: usize,
}

/// Bounded UTF-8 response for one pinned source read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationDocumentChunk {
    /// Retained source that was read.
    pub source: ApplicationSourceKind,
    /// Exact revision used by this read.
    pub document_revision: u64,
    /// Starting byte of `text`.
    pub offset: usize,
    /// Continuation byte, absent at end of source.
    pub next_offset: Option<usize>,
    /// Exact UTF-8 source text in this chunk.
    pub text: String,
}

#[derive(Debug, Default)]
pub(crate) struct ApplicationDocument {
    session: DocumentSession,
    draft: Option<RetainedSource>,
    compiled: Option<RetainedSource>,
    sounding: Option<(RetainedSource, u64)>,
}

#[derive(Clone, Debug)]
pub(crate) struct RetainedSource {
    pub(crate) label: Arc<str>,
    pub(crate) text: Arc<str>,
    pub(crate) digest: Arc<str>,
    revision: DocumentRevision,
}

impl RetainedSource {
    fn project(&self) -> ApplicationSourceVersion {
        ApplicationSourceVersion {
            document_revision: self.revision.get(),
            label: self.label.to_string(),
            source_sha256: self.digest.to_string(),
            byte_len: self.text.len(),
        }
    }
}

pub(crate) enum SourceMutation {
    Load {
        label: String,
        source: String,
    },
    Replace {
        document_revision: u64,
        source: String,
    },
    Apply {
        document_revision: u64,
        edits: Vec<ApplicationSourceEdit>,
    },
}

impl ApplicationDocument {
    pub(crate) fn start_compile(
        &mut self,
        change: SourceMutation,
    ) -> Result<Option<RetainedSource>, ApplicationError> {
        let label = match change {
            SourceMutation::Load { label, source } => {
                if label.len() > MAX_SOURCE_LABEL_BYTES
                    || label.trim().is_empty()
                    || label.chars().any(char::is_control)
                {
                    return Err(ApplicationError::InvalidSourceLabel);
                }
                self.session.load(source, None)?;
                Arc::from(label)
            }
            SourceMutation::Replace {
                document_revision,
                source,
            } => {
                let label = self.draft_label()?;
                let base = self.session.revision();
                check_document_revision(document_revision, base)?;
                self.session.replace(base, source)?;
                label
            }
            SourceMutation::Apply {
                document_revision,
                edits,
            } => {
                let label = self.draft_label()?;
                let base = self.session.revision();
                check_document_revision(document_revision, base)?;
                if edits.len() > MAX_SOURCE_EDITS {
                    return Err(DocumentError::TooManyEdits.into());
                }
                let edits = edits
                    .iter()
                    .map(|edit| DocumentEdit {
                        range: edit.start..edit.end,
                        replacement: &edit.replacement,
                    })
                    .collect::<Vec<_>>();
                if self.session.apply_edits(base, &edits)? == base {
                    return Ok(None);
                }
                label
            }
        };
        let revision = self.session.request_compile();
        let text = self.session.source_handle();
        let draft = RetainedSource {
            label,
            digest: Arc::from(sha256(text.as_bytes())),
            text,
            revision,
        };
        self.draft = Some(draft.clone());
        Ok(Some(draft))
    }

    fn draft_label(&self) -> Result<Arc<str>, ApplicationError> {
        self.draft
            .as_ref()
            .map(|draft| Arc::clone(&draft.label))
            .ok_or(ApplicationError::NoLoadedComposition)
    }

    pub(crate) fn reject_compile(
        &mut self,
        source: &RetainedSource,
        diagnostic: Option<Diagnostic>,
    ) {
        self.session.finish_compile(source.revision, false);
        self.session.set_diagnostic(source.revision, diagnostic);
    }

    pub(crate) fn retain_compiled(
        &mut self,
        source: RetainedSource,
    ) -> Result<CompiledRevision, ApplicationError> {
        let compiled = self
            .session
            .finish_compile(source.revision, true)
            .ok_or(ApplicationError::StateUnavailable)?;
        self.compiled = Some(source);
        Ok(compiled)
    }

    pub(crate) fn mark_sounding(
        &mut self,
        compiled: CompiledRevision,
        runtime_revision: u64,
    ) -> Result<(), ApplicationError> {
        let source = self
            .compiled
            .as_ref()
            .filter(|source| source.revision == compiled.document())
            .ok_or(ApplicationError::StateUnavailable)?;
        if !self.session.mark_sounding(compiled) {
            return Err(ApplicationError::StateUnavailable);
        }
        self.sounding = Some((source.clone(), runtime_revision));
        Ok(())
    }

    pub(crate) fn snapshot(&self, revision: u64) -> ApplicationDocumentSnapshot {
        ApplicationDocumentSnapshot {
            revision,
            draft: self.draft.as_ref().map(RetainedSource::project),
            compiled: self.compiled.as_ref().map(RetainedSource::project),
            sounding: self.sounding.as_ref().map(|(source, _)| source.project()),
            sounding_runtime_revision: self.sounding.as_ref().map(|(_, runtime)| *runtime),
            modified: self.session.modified(),
            diagnostic: self
                .session
                .diagnostic()
                .map(|diagnostic| ApplicationDraftDiagnostic {
                    code: diagnostic.code.0.to_owned(),
                    byte: diagnostic.byte,
                    row: diagnostic.row,
                    col: diagnostic.col,
                }),
        }
    }

    pub(crate) fn sounding_revision(&self) -> Option<u64> {
        self.session.sounding_revision().map(DocumentRevision::get)
    }

    pub(crate) fn read(
        &self,
        request: ApplicationDocumentRead,
    ) -> Result<ApplicationDocumentChunk, ApplicationError> {
        if !(4..=MAX_DOCUMENT_READ_BYTES).contains(&request.limit_bytes) {
            return Err(ApplicationError::InvalidDocumentReadSize);
        }
        let source = match request.source {
            ApplicationSourceKind::Draft => self.draft.as_ref(),
            ApplicationSourceKind::Compiled => self.compiled.as_ref(),
            ApplicationSourceKind::Sounding => self.sounding.as_ref().map(|(source, _)| source),
        }
        .ok_or(ApplicationError::SourceVersionUnavailable(request.source))?;
        check_document_revision(request.document_revision, source.revision)?;
        if !source.text.is_char_boundary(request.offset) {
            return Err(DocumentError::InvalidRange {
                start: request.offset,
                end: request.offset,
            }
            .into());
        }
        let mut end = (request.offset + request.limit_bytes).min(source.text.len());
        while !source.text.is_char_boundary(end) {
            end -= 1;
        }
        Ok(ApplicationDocumentChunk {
            source: request.source,
            document_revision: request.document_revision,
            offset: request.offset,
            next_offset: (end < source.text.len()).then_some(end),
            text: source.text[request.offset..end].to_owned(),
        })
    }
}

fn check_document_revision(
    expected: u64,
    current: DocumentRevision,
) -> Result<(), ApplicationError> {
    if current.get() != expected {
        return Err(ApplicationError::StaleDocumentRevision {
            expected,
            current: current.get(),
        });
    }
    Ok(())
}
