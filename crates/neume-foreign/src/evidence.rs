//! Typed evidence for foreign-language bridge capabilities.
//!
//! A grammar registration has three distinct questions:
//!
//! - Does Panproto's canonical parse/pretty section preserve the
//!   parsed grammar shape?
//! - Does the operational registry preserve source syntax?
//! - Does the higher-level [`crate::views::ProgramView`] projection
//!   preserve its semantic view?
//!
//! Those are deliberately separate claims. In particular, an exact
//! source reconstruction does not imply that Panproto's canonical
//! pretty-printer preserves every grammar node, and neither claim
//! implies that a lossy semantic projection is a lens.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::registry::Language;

/// Panproto release against which the built-in witnesses were checked.
pub const PANPROTO_EVIDENCE_VERSION: &str = "0.69.0";

/// Revision of the evidence schema and built-in corpus.
pub const EVIDENCE_REVISION: u32 = 6;

/// The exact optic associated with an operational bridge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OpticBinding {
    /// A grammar-backed bridge with Panproto's exact schema-level
    /// `Protolens` descriptor.
    PanprotoProtolens {
        /// Panproto release that produced the descriptor.
        panproto_version: String,
        /// ParserRegistry protocol used by both the optic and runtime.
        protocol: String,
        /// Human-readable `Protolens::name`.
        name: String,
        /// Full serialized descriptor, including both endofunctors,
        /// enrichment driver, layout policy, and complement.
        descriptor_json: String,
    },
    /// A dedicated structural parse/emit lens over a typed semantic view.
    StructuralLens {
        /// Stable lens identifier.
        name: String,
        /// Typed semantic view selected from the parsed schema.
        view: String,
        /// Complement retained outside that typed view.
        complement: String,
    },
    /// A dedicated decoder/encoder with no Panproto grammar optic.
    Unavailable {
        /// Why no schema-level Protolens exists for this bridge.
        reason: String,
    },
}

/// Equivalence relation established by one corpus check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceEquivalence {
    /// Panproto's vertex-kind and edge-shape multisets agree.
    PanprotoKindsAndEdges,
    /// Input and reconstructed bytes are exactly equal.
    ExactSourceBytes,
    /// Parsing canonical output recovers the same schema content.
    SchemaSection,
    /// `parse_view(emit_view(value))` recovers the same `ProgramView`.
    SemanticProgramView,
    /// Full-language views agree on the executable linear-pattern subset.
    ExecutableProgramView,
    /// Parsing emitted source recovers the same dedicated typed view.
    TypedStructuralView,
}

/// Scoped loss report for one dedicated structural lens.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuralLossEvidence {
    /// Expressive limitations of the file format itself.
    pub notation_limits: Vec<String>,
    /// File-format features not yet represented by this implementation.
    pub implementation_losses: Vec<String>,
}

/// Result of checking one narrowly stated bridge capability.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum CapabilityEvidence {
    /// The claim passed on every named corpus case.
    Verified {
        /// Equivalence relation that was checked.
        equivalence: EvidenceEquivalence,
        /// Stable identifier of the checked corpus.
        corpus: String,
        /// Number of positive cases in that corpus.
        cases: usize,
    },
    /// A deliberate input witnesses that the broad claim is false.
    Counterexample {
        /// Equivalence relation that the witness refutes.
        equivalence: EvidenceEquivalence,
        /// Stable identifier of the negative witness.
        witness: String,
        /// Concise description of the observed divergence.
        detail: String,
    },
    /// The capability does not exist on this bridge.
    Unsupported {
        /// Why the capability is outside this bridge's surface.
        reason: String,
    },
}

/// Evidence for the three independent capability layers of one bridge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeCapabilities {
    /// Result from Panproto v0.69.0's `check_parse_emit`.
    pub grammar_round_trip: CapabilityEvidence,
    /// Result for operational parse followed by operational emit.
    pub syntax_preservation: CapabilityEvidence,
    /// Result for the language's `ProgramView` projection.
    pub semantic_view_equivalence: CapabilityEvidence,
}

/// Complete capability record for one language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeEvidence {
    /// Language whose runtime path this record governs.
    pub language: Language,
    /// Exact optic descriptor, or a typed reason it is unavailable.
    pub optic: OpticBinding,
    /// Independently checked capability claims.
    pub capabilities: BridgeCapabilities,
    /// Loss classification for a dedicated structural lens.
    pub structural_losses: Option<StructuralLossEvidence>,
}

/// Versioned evidence accepted by [`crate::Registry`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceManifest {
    /// Evidence format/corpus revision.
    pub revision: u32,
    /// One record for every [`Language`].
    pub bridges: Vec<BridgeEvidence>,
}

impl EvidenceManifest {
    /// Find the evidence record for `language`.
    #[must_use]
    pub fn get(&self, language: Language) -> Option<&BridgeEvidence> {
        self.bridges
            .iter()
            .find(|evidence| evidence.language == language)
    }

    pub(crate) fn validate_against(&self, current: &Self) -> Result<(), EvidenceError> {
        if self.revision != EVIDENCE_REVISION {
            return Err(EvidenceError::StaleRevision {
                expected: EVIDENCE_REVISION,
                actual: self.revision,
            });
        }

        let mut seen = HashSet::new();
        for evidence in &self.bridges {
            if !seen.insert(evidence.language) {
                return Err(EvidenceError::DuplicateLanguage(evidence.language));
            }
        }

        for language in Language::all() {
            let claimed = self
                .get(language)
                .ok_or(EvidenceError::MissingLanguage(language))?;
            let expected = current
                .get(language)
                .expect("current evidence covers Language::all");
            if claimed.optic != expected.optic {
                return Err(EvidenceError::StaleOptic(language));
            }
            if claimed.capabilities != expected.capabilities {
                return Err(EvidenceError::StaleCapability(language));
            }
        }

        if self.bridges.len() != current.bridges.len() {
            return Err(EvidenceError::UnexpectedLanguageCount {
                expected: current.bridges.len(),
                actual: self.bridges.len(),
            });
        }
        Ok(())
    }
}

/// Why a claimed evidence manifest was rejected.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum EvidenceError {
    /// Evidence was produced for an older registry/corpus revision.
    #[error("stale bridge evidence revision: expected {expected}, got {actual}")]
    StaleRevision {
        /// Revision required by this build.
        expected: u32,
        /// Revision carried by the rejected manifest.
        actual: u32,
    },
    /// No record was supplied for a registered runtime bridge.
    #[error("bridge evidence is absent for {0:?}")]
    MissingLanguage(Language),
    /// More than one record claimed authority for a language.
    #[error("duplicate bridge evidence for {0:?}")]
    DuplicateLanguage(Language),
    /// The claimed optic no longer matches Panproto's descriptor.
    #[error("optic evidence is stale for {0:?}")]
    StaleOptic(Language),
    /// A capability claim no longer matches the checked corpus result.
    #[error("capability evidence is stale for {0:?}")]
    StaleCapability(Language),
    /// The manifest contains records outside the canonical language set.
    #[error("unexpected evidence count: expected {expected}, got {actual}")]
    UnexpectedLanguageCount {
        /// Number of registered languages.
        expected: usize,
        /// Number of supplied evidence records.
        actual: usize,
    },
}
