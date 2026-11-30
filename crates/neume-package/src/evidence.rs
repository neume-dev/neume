//! Stable references to sealed categorical certificates.

use std::fmt::Write as _;

use neume_cat::registration::{
    CarrierStrategy, CheckTarget, CheckerOutcome, DeclaredAvailability, ModelDeclaration,
    RegistryReadyModel,
};

use crate::StableKey;

/// Versioned deterministic fingerprint of categorical readiness evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelEvidenceFingerprint(pub u64);

impl std::fmt::Display for ModelEvidenceFingerprint {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "model-evidence-v1:{:016x}", self.0)
    }
}

/// Exact certificate required by a package contract.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModelEvidenceRequirement {
    /// Declared theory.
    pub theory: StableKey,
    /// Declared model.
    pub model: StableKey,
    /// Fingerprint of the complete successful certificate.
    pub fingerprint: ModelEvidenceFingerprint,
}

/// Explicit failed certification submission.
///
/// Failed evidence is retained as structured registration input so a host can
/// report the original control-side diagnostics. It can never satisfy a
/// [`ModelEvidenceRequirement`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedModelEvidence {
    /// Intended theory key.
    pub theory: StableKey,
    /// Intended model key.
    pub model: StableKey,
    /// Stable diagnostic summaries from certification.
    pub diagnostics: Vec<String>,
}

/// Derive the exact contract requirement for sealed ready evidence.
#[must_use]
pub fn ready_model_requirement(model: &dyn RegistryReadyModel) -> ModelEvidenceRequirement {
    let declaration = model.certified_declaration();
    ModelEvidenceRequirement {
        theory: declaration.theory_key.clone(),
        model: declaration.model_key.clone(),
        fingerprint: ready_model_fingerprint(model),
    }
}

/// Fingerprint the complete certificate using a versioned canonical encoding.
///
/// The encoding covers declaration shape, capabilities, claims, validation
/// scopes, outcomes, codec evidence, and readiness. Any materially different
/// certificate is stale relative to a previously recorded requirement.
#[must_use]
pub fn ready_model_fingerprint(model: &dyn RegistryReadyModel) -> ModelEvidenceFingerprint {
    let mut canonical = String::from("neume-model-evidence-v1\n");
    write_declaration(&mut canonical, model.certified_declaration());
    for result in model.certified_results() {
        let _ = writeln!(
            canonical,
            "result|{}|{}|{}|{}",
            target_text(&result.target),
            result.scope.key,
            carrier_text(&result.scope.carrier),
            result.scope.checked_assignments
        );
        match &result.outcome {
            CheckerOutcome::Passed => canonical.push_str("passed\n"),
            CheckerOutcome::Failed(failures) => {
                for failure in failures {
                    let _ = writeln!(
                        canonical,
                        "failed|{}|{:?}|{}",
                        failure.law, failure.assignment, failure.detail
                    );
                }
            }
        }
    }
    let codec = model.certified_codec();
    let _ = writeln!(
        canonical,
        "codec-certified|{}|{}|{}|{}|{}",
        codec.key,
        codec.scope.key,
        codec.round_trip_values,
        codec.rejected_wires,
        codec.scope.checked_assignments
    );
    let _ = writeln!(canonical, "readiness|{:?}", model.certification_readiness());
    ModelEvidenceFingerprint(fnv1a64(canonical.as_bytes()))
}

fn write_declaration(output: &mut String, declaration: &ModelDeclaration) {
    let _ = writeln!(
        output,
        "model|{}|{}|{}",
        declaration.theory_key,
        declaration.model_key,
        carrier_text(&declaration.carrier)
    );
    let _ = writeln!(
        output,
        "codec|{}|{}|{}|{}",
        declaration.codec.key,
        declaration.codec.scope.key,
        carrier_text(&declaration.codec.scope.carrier),
        declaration.codec.scope.checked_assignments
    );
    for operation in &declaration.operations {
        let _ = writeln!(output, "operation|{}|{:?}", operation.key, operation.arity);
    }
    for capability in &declaration.capabilities {
        match &capability.availability {
            DeclaredAvailability::Supported => {
                let _ = writeln!(output, "capability|{}|supported", capability.key);
            }
            DeclaredAvailability::Unsupported { reason } => {
                let _ = writeln!(output, "capability|{}|unsupported|{reason}", capability.key);
            }
        }
    }
    for claim in &declaration.claims.algebraic {
        let _ = writeln!(output, "algebraic|{claim}");
    }
    let _ = writeln!(
        output,
        "claims|{:?}|{:?}",
        declaration.claims.projection, declaration.claims.lift
    );
    for claim in &declaration.claims.preservation {
        let _ = writeln!(output, "preservation|{claim}");
    }
    for requirement in &declaration.required_checks {
        let _ = writeln!(
            output,
            "requirement|{}|{}|{}|{}",
            target_text(&requirement.target),
            requirement.scope.key,
            carrier_text(&requirement.scope.carrier),
            requirement.scope.checked_assignments
        );
    }
}

fn carrier_text(carrier: &CarrierStrategy) -> String {
    match carrier {
        CarrierStrategy::CompleteFinite { values } => format!("complete:{values}"),
        CarrierStrategy::Bounded {
            description,
            values,
        } => format!("bounded:{values}:{description}"),
        CarrierStrategy::Sampled {
            description,
            samples,
        } => format!("sampled:{samples}:{description}"),
        CarrierStrategy::Infinite { description } => format!("infinite:{description}"),
    }
}

fn target_text(target: &CheckTarget) -> String {
    match target {
        CheckTarget::Algebraic(key) => format!("algebraic:{key}"),
        CheckTarget::ProjectionFunctor => "projection".to_owned(),
        CheckTarget::Lift(level) => format!("lift:{level:?}"),
        CheckTarget::Preservation(key) => format!("preservation:{key}"),
    }
}

const fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut index = 0;
    while index < bytes.len() {
        hash ^= bytes[index] as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        index += 1;
    }
    hash
}
