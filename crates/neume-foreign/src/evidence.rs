//! Typed evidence for foreign-language bridge capabilities.
//!
//! A bridge registration has six distinct questions:
//!
//! - Does Panproto's canonical parse/pretty section preserve the
//!   parsed grammar shape?
//! - Does the operational registry preserve exact source bytes?
//! - Which [`crate::routes::RouteCapability`] values have checked semantic
//!   route laws?
//! - What typed complement and losses belong to each route?
//! - Has an independent downstream tool parsed the emitted artifact?
//! - Has an independent downstream tool executed the emitted artifact?
//!
//! Those are deliberately separate claims. In particular, an exact
//! source reconstruction does not imply that Panproto's canonical
//! pretty-printer preserves every grammar node, and neither claim
//! implies that a semantic route is lawful. A locally lawful route does not
//! establish downstream parse or execution support.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::registry::Language;
use crate::routes::RouteCapability;

/// Panproto release against which the built-in witnesses were checked.
pub const PANPROTO_EVIDENCE_VERSION: &str = "0.78.0";

/// Revision of the evidence schema and built-in corpus.
pub const EVIDENCE_REVISION: u32 = 8;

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
    /// The capability-specific projection, unchanged put, and target
    /// constructor laws agree on the named corpus.
    SemanticRouteLaws,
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

/// Law, complement, and loss evidence for one semantic route capability.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticRouteEvidence {
    /// Authoritative semantic capability selected by the route.
    pub capability: RouteCapability,
    /// Scoped result for the capability-specific route laws.
    pub route_laws: CapabilityEvidence,
    /// Typed state retained outside the selected semantic focus.
    pub retained_complement: Vec<String>,
    /// Route-scoped notation and implementation losses.
    pub losses: StructuralLossEvidence,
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

/// Exact identity of the independent program used for a downstream check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownstreamRunner {
    /// Stable runner name, such as `lilypond` or `csound`.
    pub identity: String,
    /// Exact runner version reported by the executable or test image.
    pub version: String,
}

/// Corpus and artifact provenance for one downstream check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownstreamProvenance {
    /// Stable corpus identifier.
    pub corpus: String,
    /// Stable artifact identifier within that corpus.
    pub artifact: String,
    /// Lowercase hexadecimal SHA-256 digest of the exact checked artifact.
    pub artifact_sha256: String,
}

/// Reproducible context required by a downstream result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownstreamInvocation {
    /// Exact downstream target or target profile.
    pub target: String,
    /// Independent runner and exact version.
    pub runner: DownstreamRunner,
    /// Stable invocation profile containing the command policy and flags.
    pub invocation_profile: String,
    /// Exact corpus and artifact provenance.
    pub provenance: DownstreamProvenance,
}

/// Evidence for one independent downstream parse or execution claim.
///
/// Only [`Self::Verified`] establishes support. Both verified and rejected
/// results require a complete [`DownstreamInvocation`], so a missing runner
/// cannot be represented as successful or attempted downstream evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DownstreamEvidence {
    /// The bridge deliberately has no downstream capability of this kind.
    Unsupported {
        /// Why the capability is outside this bridge's contract.
        reason: String,
    },
    /// No reproducible downstream run has been performed.
    NotRun {
        /// Why no downstream result is currently claimed.
        reason: String,
    },
    /// A pinned downstream runner rejected the named artifact.
    Rejected {
        /// Complete reproducibility context for the rejected run.
        invocation: DownstreamInvocation,
        /// Concise runner diagnostic or rejection classification.
        detail: String,
    },
    /// A pinned downstream runner accepted every named corpus case.
    Verified {
        /// Complete reproducibility context for the verified run.
        invocation: DownstreamInvocation,
        /// Number of accepted cases in the named corpus.
        cases: usize,
    },
}

/// Evidence for the independent local capability layers of one bridge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeCapabilities {
    /// Result from Panproto v0.78.0's `check_parse_emit`.
    pub grammar_round_trip: CapabilityEvidence,
    /// Result for operational parse followed by operational emit, measured
    /// against exact source bytes.
    pub exact_source_round_trip: CapabilityEvidence,
    /// One explicit record for every authoritative semantic capability.
    pub semantic_routes: Vec<SemanticRouteEvidence>,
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
    /// Independent evidence that a downstream tool parses emitted artifacts.
    pub downstream_parse: DownstreamEvidence,
    /// Independent evidence that a downstream tool executes emitted artifacts.
    pub downstream_execute: DownstreamEvidence,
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
            let mut routes = HashSet::new();
            for route in &evidence.capabilities.semantic_routes {
                if !routes.insert(route.capability) {
                    return Err(EvidenceError::DuplicateRouteCapability {
                        language: evidence.language,
                        capability: route.capability,
                    });
                }
            }
            for capability in RouteCapability::all() {
                if !routes.contains(&capability) {
                    return Err(EvidenceError::MissingRouteCapability {
                        language: evidence.language,
                        capability,
                    });
                }
            }
            validate_downstream_claim(evidence.language, "parse", &evidence.downstream_parse)?;
            validate_downstream_claim(evidence.language, "execute", &evidence.downstream_execute)?;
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
            if claimed.structural_losses != expected.structural_losses {
                return Err(EvidenceError::StaleStructuralLosses(language));
            }
            if claimed.downstream_parse != expected.downstream_parse {
                return Err(EvidenceError::StaleDownstreamParse(language));
            }
            if claimed.downstream_execute != expected.downstream_execute {
                return Err(EvidenceError::StaleDownstreamExecute(language));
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
    /// A language supplied more than one record for one semantic capability.
    #[error("duplicate {capability:?} route evidence for {language:?}")]
    DuplicateRouteCapability {
        /// Language carrying the duplicate route record.
        language: Language,
        /// Duplicated semantic capability.
        capability: RouteCapability,
    },
    /// A language omitted one authoritative semantic capability.
    #[error("missing {capability:?} route evidence for {language:?}")]
    MissingRouteCapability {
        /// Language with incomplete route evidence.
        language: Language,
        /// Missing semantic capability.
        capability: RouteCapability,
    },
    /// The claimed optic no longer matches Panproto's descriptor.
    #[error("optic evidence is stale for {0:?}")]
    StaleOptic(Language),
    /// A capability claim no longer matches the checked corpus result.
    #[error("capability evidence is stale for {0:?}")]
    StaleCapability(Language),
    /// Dedicated structural codec losses no longer match the built-in record.
    #[error("structural loss evidence is stale for {0:?}")]
    StaleStructuralLosses(Language),
    /// A downstream result omits exact runner or artifact evidence.
    #[error("invalid downstream {stage} evidence for {language:?}: {detail}")]
    InvalidDownstream {
        /// Language carrying the invalid claim.
        language: Language,
        /// Claim stage, either `parse` or `execute`.
        stage: &'static str,
        /// Failed evidence invariant.
        detail: &'static str,
    },
    /// A downstream parse claim no longer matches the built-in evidence.
    #[error("downstream parse evidence is stale for {0:?}")]
    StaleDownstreamParse(Language),
    /// A downstream execution claim no longer matches the built-in evidence.
    #[error("downstream execute evidence is stale for {0:?}")]
    StaleDownstreamExecute(Language),
    /// The manifest contains records outside the canonical language set.
    #[error("unexpected evidence count: expected {expected}, got {actual}")]
    UnexpectedLanguageCount {
        /// Number of registered languages.
        expected: usize,
        /// Number of supplied evidence records.
        actual: usize,
    },
}

fn validate_downstream_claim(
    language: Language,
    stage: &'static str,
    evidence: &DownstreamEvidence,
) -> Result<(), EvidenceError> {
    let invalid = |detail| EvidenceError::InvalidDownstream {
        language,
        stage,
        detail,
    };
    let invocation = match evidence {
        DownstreamEvidence::Unsupported { reason } | DownstreamEvidence::NotRun { reason } => {
            if reason.trim().is_empty() {
                return Err(invalid("reason is empty"));
            }
            return Ok(());
        }
        DownstreamEvidence::Rejected { invocation, detail } => {
            if detail.trim().is_empty() {
                return Err(invalid("rejection detail is empty"));
            }
            invocation
        }
        DownstreamEvidence::Verified { invocation, cases } => {
            if *cases == 0 {
                return Err(invalid("verified case count is zero"));
            }
            invocation
        }
    };

    for (value, detail) in [
        (invocation.target.as_str(), "target is empty"),
        (
            invocation.runner.identity.as_str(),
            "runner identity is empty",
        ),
        (
            invocation.runner.version.as_str(),
            "runner version is empty",
        ),
        (
            invocation.invocation_profile.as_str(),
            "invocation profile is empty",
        ),
        (invocation.provenance.corpus.as_str(), "corpus is empty"),
        (
            invocation.provenance.artifact.as_str(),
            "artifact identifier is empty",
        ),
    ] {
        if value.trim().is_empty() {
            return Err(invalid(detail));
        }
    }
    let digest = invocation.provenance.artifact_sha256.as_bytes();
    if digest.len() != 64
        || !digest
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
    {
        return Err(invalid(
            "artifact SHA-256 is not 64 lowercase hexadecimal digits",
        ));
    }
    Ok(())
}
