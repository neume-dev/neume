//! Typed parse/emit evidence for dedicated score and tuning codecs.

use crate::bridges::{ImportedScore, musicxml_to_pattern, smf_to_patterns};
use crate::evidence::{BridgeEvidence, StructuralLossEvidence};
use crate::importers::{ScalaScaleView, scl_view};
use crate::{Language, LanguageError, Registry};

/// Typed semantic view selected by one dedicated file-format lens.
#[derive(Clone, Debug, PartialEq)]
pub enum StructuralFormatView {
    /// MusicXML notes, bends, part names, and canonical timeline.
    MusicXml(ImportedScore),
    /// SMF notes, bends, track names, and canonical timeline.
    Smf(ImportedScore),
    /// Scala description and ordered interval tokens with cents values.
    Scala(ScalaScaleView),
}

/// Checked parse/emit result for one source document.
#[derive(Clone, Debug, PartialEq)]
pub struct StructuralRoundTrip {
    /// Typed view before emission.
    pub view: StructuralFormatView,
    /// Canonical or source-preserving emitted bytes.
    pub emitted: Vec<u8>,
    /// Whether emission retained the input bytes exactly.
    pub exact_source_bytes: bool,
    /// Notation limits and implementation losses, kept in separate lists.
    pub losses: StructuralLossEvidence,
}

/// Dedicated structural lens bound to its accepted evidence.
pub struct StructuralBridge<'registry> {
    registry: &'registry Registry,
    language: Language,
    evidence: &'registry BridgeEvidence,
}

impl<'registry> StructuralBridge<'registry> {
    pub(crate) const fn new(
        registry: &'registry Registry,
        language: Language,
        evidence: &'registry BridgeEvidence,
    ) -> Self {
        Self {
            registry,
            language,
            evidence,
        }
    }

    /// Dedicated file format.
    #[must_use]
    pub const fn language(&self) -> Language {
        self.language
    }

    /// Accepted optic and capability evidence.
    #[must_use]
    pub const fn evidence(&self) -> &BridgeEvidence {
        self.evidence
    }

    /// Parse one schema into the format's typed semantic view.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError`] when the schema is not a valid document for
    /// this structural bridge.
    pub fn view(
        &self,
        schema: &panproto_schema::Schema,
    ) -> Result<StructuralFormatView, LanguageError> {
        match self.language {
            Language::MusicXml => musicxml_to_pattern(schema)
                .map(StructuralFormatView::MusicXml)
                .map_err(|error| import_error(&error)),
            Language::Smf => smf_to_patterns(schema)
                .map(StructuralFormatView::Smf)
                .map_err(|error| import_error(&error)),
            Language::Scl => scl_view(schema)
                .map(StructuralFormatView::Scala)
                .map_err(|error| import_error(&error)),
            language => Err(LanguageError::LanguageNotRegistered(language)),
        }
    }

    /// Check parse, emit, and reparse against the exact typed view.
    ///
    /// MusicXML and SMF additionally retain source bytes as a codec
    /// complement. Scala emission is canonical and checks semantic intervals
    /// rather than comment or layout equality.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageError`] when parsing or emission fails, or when the
    /// typed structural view changes.
    pub fn check_source(
        &self,
        source: &[u8],
        path: &str,
    ) -> Result<StructuralRoundTrip, LanguageError> {
        let schema = self.registry.parse(self.language, source, path)?;
        let view = self.view(&schema)?;
        let emitted = self.registry.emit(self.language, &schema)?;
        let reparsed = self
            .registry
            .parse(self.language, &emitted, "structural-round-trip")?;
        let recovered = self.view(&reparsed)?;
        if recovered != view {
            return Err(LanguageError::StateBridge(format!(
                "{:?} structural parse/emit changed its typed view",
                self.language
            )));
        }
        Ok(StructuralRoundTrip {
            view,
            exact_source_bytes: emitted == source,
            emitted,
            losses: self
                .evidence
                .structural_losses
                .clone()
                .expect("dedicated structural bridge carries loss evidence"),
        })
    }
}

fn import_error(error: &crate::ImportError) -> LanguageError {
    LanguageError::Parse(error.to_string())
}
