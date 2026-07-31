//! Pure inspection projections for immutable realization evidence.
//!
//! Projection constructors only read finalized owner values. They do not run
//! search, finalize candidates, realize material, or retain mutable state.

use neume_structure::{DiagramId, RealizationId, TransformStepId};
use serde::{Deserialize, Serialize};

use crate::{DerivationStep, RealizationResult};

/// Compact owner-backed view of one immutable derivation step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerivationInspectionProjection {
    /// Canonical transform step identity.
    pub step_id: TransformStepId,
    /// Realization request being derived.
    pub request_id: RealizationId,
    /// Package that executed the structural transform.
    pub package: String,
    /// Source sort rendered from the typed transform signature.
    pub source_sort: String,
    /// Target sort rendered from the typed transform signature.
    pub target_sort: String,
    /// Number of stable input identities.
    pub input_count: usize,
    /// Number of stable output identities.
    pub output_count: usize,
}

impl From<&DerivationStep> for DerivationInspectionProjection {
    fn from(step: &DerivationStep) -> Self {
        let trace = step.trace();
        let signature = trace.term().signature();
        Self {
            step_id: trace.id(),
            request_id: trace.request_id(),
            package: format!("{}@{}", trace.package().key(), trace.package().version()),
            source_sort: format!("{:?}", signature.source()),
            target_sort: format!("{:?}", signature.target()),
            input_count: trace.input_entities().len(),
            output_count: trace.output_entities().len(),
        }
    }
}

/// Preserve the validated derivation-path order from one finalized result.
#[must_use]
pub fn project_derivation(result: &RealizationResult) -> Vec<DerivationInspectionProjection> {
    result
        .derivation()
        .iter()
        .map(DerivationInspectionProjection::from)
        .collect()
}

/// Compact owner-backed view of one finalized realization result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealizationResultInspectionProjection {
    /// Canonical result identity.
    pub id: RealizationId,
    /// Request satisfied by this result.
    pub request_id: RealizationId,
    /// Canonical concrete diagram.
    pub diagram_id: DiagramId,
    /// Number of concrete stable entities.
    pub entity_count: usize,
    /// Number of typed assignments.
    pub assignment_count: usize,
    /// Exact reduced soft cost.
    pub cost: (u64, u64),
    /// Responsible package and version.
    pub package: String,
    /// Registered realization operation.
    pub operation: String,
}

impl From<&RealizationResult> for RealizationResultInspectionProjection {
    fn from(result: &RealizationResult) -> Self {
        let quantity = result.cost().quantity();
        Self {
            id: result.id(),
            request_id: result.request_id(),
            diagram_id: result.concrete().id(),
            entity_count: result.concrete().entities().len(),
            assignment_count: result.assignments().len(),
            cost: (quantity.numerator(), quantity.denominator()),
            package: format!(
                "{}@{}",
                result.provenance().package().key(),
                result.provenance().package().version()
            ),
            operation: result.provenance().operation().as_str().to_owned(),
        }
    }
}
