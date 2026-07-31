//! Immutable cross-package realization audition and inspection evidence.
//!
//! This carrier joins requests, exact search evidence, finalized selections,
//! materialization plan identities, manual anchors, and the live freeze
//! boundary without interpreting any tradition-specific payload.

use std::collections::BTreeSet;

use neume_core::Event;
use neume_structure::RealizationId;
use serde::{Deserialize, Serialize};

use crate::{
    MaterializationPlan, RankedCandidateEvidence, RealizationAnchor, RealizationError,
    RealizationRequest, RealizationResult, RealizationSearchResult, RejectedCandidate,
    StructuralProvenance,
};

/// One provenance-bearing manual anchor shown by inspection clients.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualAnchorEvidence {
    position: usize,
    constraint: RealizationAnchor,
    provenance: StructuralProvenance,
}

impl ManualAnchorEvidence {
    /// Record one authored anchor at a realization position.
    #[must_use]
    pub const fn new(
        position: usize,
        constraint: RealizationAnchor,
        provenance: StructuralProvenance,
    ) -> Self {
        Self {
            position,
            constraint,
            provenance,
        }
    }

    /// Return the zero-based realization position.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// Return the exact abstract-to-concrete constraint.
    #[must_use]
    pub const fn constraint(&self) -> &RealizationAnchor {
        &self.constraint
    }

    /// Return authorship and source evidence.
    #[must_use]
    pub const fn provenance(&self) -> &StructuralProvenance {
        &self.provenance
    }
}

/// Stable link from one finalized selection to its immutable plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct InspectionPlanBinding {
    position: usize,
    result_id: RealizationId,
    plan_id: RealizationId,
}

/// Identity-only view of the immutable prefix committed by one inspection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrozenRealizationRevision {
    frozen_prefix: usize,
    plans: Vec<InspectionPlanBinding>,
}

impl FrozenRealizationRevision {
    /// Number of committed progression positions.
    #[must_use]
    pub const fn frozen_prefix(&self) -> usize {
        self.frozen_prefix
    }

    /// Committed result and plan identities in progression order.
    #[must_use]
    pub fn plans(&self) -> &[InspectionPlanBinding] {
        &self.plans
    }
}

impl InspectionPlanBinding {
    /// Link a selected position to one validated event-bearing plan.
    #[must_use]
    pub fn from_plan<E: Event>(position: usize, plan: &MaterializationPlan<E>) -> Self {
        Self {
            position,
            result_id: plan.realization_result_id(),
            plan_id: plan.id(),
        }
    }

    /// Return the zero-based selected position.
    #[must_use]
    pub const fn position(self) -> usize {
        self.position
    }

    /// Return the selected realization identity.
    #[must_use]
    pub const fn result_id(self) -> RealizationId {
        self.result_id
    }

    /// Return the materialization plan identity.
    #[must_use]
    pub const fn plan_id(self) -> RealizationId {
        self.plan_id
    }
}

/// Complete tradition-neutral state for audition and inspection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    try_from = "RealizationInspectionWire",
    into = "RealizationInspectionWire"
)]
pub struct RealizationInspection {
    requests: Vec<RealizationRequest>,
    search: RealizationSearchResult,
    frozen_prefix: usize,
    manual_anchors: Vec<ManualAnchorEvidence>,
    finalized: Vec<RealizationResult>,
    plans: Vec<InspectionPlanBinding>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RealizationInspectionWire {
    requests: Vec<RealizationRequest>,
    search: RealizationSearchResult,
    frozen_prefix: usize,
    manual_anchors: Vec<ManualAnchorEvidence>,
    finalized: Vec<RealizationResult>,
    plans: Vec<InspectionPlanBinding>,
}

/// Invalid cross-package realization inspection evidence.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RealizationInspectionError {
    /// A selected result has no corresponding request.
    #[error("inspection has {requests} requests but {selected} selected results")]
    RequestCountMismatch {
        /// Request count.
        requests: usize,
        /// Selected count.
        selected: usize,
    },
    /// The live freeze boundary is beyond the request progression.
    #[error("frozen prefix {frozen_prefix} exceeds request count {requests}")]
    FrozenPrefixOutOfRange {
        /// Invalid boundary.
        frozen_prefix: usize,
        /// Request count.
        requests: usize,
    },
    /// A finalized result differs from retained search evidence.
    #[error("finalized result at position {position} does not match retained search evidence")]
    FinalizedResultMismatch {
        /// Invalid position.
        position: usize,
    },
    /// A manual anchor is absent from its immutable request.
    #[error("manual anchor at position {position} is absent from the retained request")]
    ManualAnchorMismatch {
        /// Invalid position.
        position: usize,
    },
    /// Two manual anchor records are identical.
    #[error("duplicate manual anchor at position {position}")]
    DuplicateManualAnchor {
        /// Duplicate position.
        position: usize,
    },
    /// The carrier does not contain exactly one plan for every selection.
    #[error("inspection has {plans} plan bindings but {selected} selected results")]
    PlanCountMismatch {
        /// Plan binding count.
        plans: usize,
        /// Selected count.
        selected: usize,
    },
    /// A plan binding points to the wrong selected result.
    #[error("plan binding at position {position} does not match its selected result")]
    PlanBindingMismatch {
        /// Invalid position.
        position: usize,
    },
    /// Search evidence could not be finalized.
    #[error(transparent)]
    InvalidSearch(#[from] RealizationError),
}

impl RealizationInspection {
    /// Build and validate one complete inspection carrier.
    ///
    /// Finalized results are derived from the search result so selected
    /// provenance cannot diverge. Plan bindings must cover every position.
    ///
    /// # Errors
    ///
    /// Rejects mismatched request counts, freeze boundaries, manual anchors,
    /// plan bindings, and invalid retained search evidence.
    pub fn new(
        requests: Vec<RealizationRequest>,
        search: RealizationSearchResult,
        frozen_prefix: usize,
        manual_anchors: Vec<ManualAnchorEvidence>,
        plans: Vec<InspectionPlanBinding>,
    ) -> Result<Self, RealizationInspectionError> {
        if requests.len() != search.selected().len() {
            return Err(RealizationInspectionError::RequestCountMismatch {
                requests: requests.len(),
                selected: search.selected().len(),
            });
        }
        let finalized = requests
            .iter()
            .enumerate()
            .map(|(position, request)| search.finalize(position, request))
            .collect::<Result<Vec<_>, _>>()?;
        Self::validate(
            &requests,
            &search,
            frozen_prefix,
            &manual_anchors,
            &finalized,
            &plans,
        )?;
        Ok(Self {
            requests,
            search,
            frozen_prefix,
            manual_anchors,
            finalized,
            plans,
        })
    }

    /// Return immutable requests in progression order.
    #[must_use]
    pub fn requests(&self) -> &[RealizationRequest] {
        &self.requests
    }

    /// Return exact search, rank, rejection, and tie-break evidence.
    #[must_use]
    pub const fn search(&self) -> &RealizationSearchResult {
        &self.search
    }

    /// Return feasible candidates in position and local-cost order.
    #[must_use]
    pub fn ranked_candidates(&self) -> &[RankedCandidateEvidence] {
        self.search.ranked_candidates()
    }

    /// Return hard rejection reasons from the same search.
    #[must_use]
    pub fn rejected_candidates(&self) -> &[RejectedCandidate] {
        self.search.rejected_candidates()
    }

    /// Return the monotone committed-prefix length.
    #[must_use]
    pub const fn frozen_prefix(&self) -> usize {
        self.frozen_prefix
    }

    /// Return provenance-bearing manual edits.
    #[must_use]
    pub fn manual_anchors(&self) -> &[ManualAnchorEvidence] {
        &self.manual_anchors
    }

    /// Return selected finalized results in progression order.
    #[must_use]
    pub fn finalized(&self) -> &[RealizationResult] {
        &self.finalized
    }

    /// Return selected provenance at one position.
    #[must_use]
    pub fn selected_provenance(&self, position: usize) -> Option<&StructuralProvenance> {
        self.finalized
            .get(position)
            .map(RealizationResult::provenance)
    }

    /// Return plan identities in progression order.
    #[must_use]
    pub fn plans(&self) -> &[InspectionPlanBinding] {
        &self.plans
    }

    /// Project the committed prefix as ordered owner identities only.
    #[must_use]
    pub fn frozen_revision(&self) -> FrozenRealizationRevision {
        let mut plans = self
            .plans
            .iter()
            .copied()
            .filter(|binding| binding.position < self.frozen_prefix)
            .collect::<Vec<_>>();
        plans.sort_by_key(|binding| binding.position);
        FrozenRealizationRevision {
            frozen_prefix: self.frozen_prefix,
            plans,
        }
    }

    /// Finalize a ranked candidate for temporary audition.
    ///
    /// # Errors
    ///
    /// Returns an error if the position or rank is absent or its retained
    /// evidence is invalid.
    pub fn audition(
        &self,
        position: usize,
        rank: usize,
    ) -> Result<RealizationResult, RealizationError> {
        let request = self
            .requests
            .get(position)
            .ok_or(RealizationError::MissingSelectedPosition { position })?;
        self.search.finalize_ranked(position, rank, request)
    }

    fn validate(
        requests: &[RealizationRequest],
        search: &RealizationSearchResult,
        frozen_prefix: usize,
        manual_anchors: &[ManualAnchorEvidence],
        finalized: &[RealizationResult],
        plans: &[InspectionPlanBinding],
    ) -> Result<(), RealizationInspectionError> {
        if requests.len() != search.selected().len() {
            return Err(RealizationInspectionError::RequestCountMismatch {
                requests: requests.len(),
                selected: search.selected().len(),
            });
        }
        if frozen_prefix > requests.len() {
            return Err(RealizationInspectionError::FrozenPrefixOutOfRange {
                frozen_prefix,
                requests: requests.len(),
            });
        }
        if finalized.len() != requests.len() {
            return Err(RealizationInspectionError::FinalizedResultMismatch {
                position: finalized.len().min(requests.len()),
            });
        }
        for (position, (request, result)) in requests.iter().zip(finalized).enumerate() {
            if search.finalize(position, request)? != *result {
                return Err(RealizationInspectionError::FinalizedResultMismatch { position });
            }
        }

        let mut anchors = BTreeSet::new();
        for manual in manual_anchors {
            let Some(request) = requests.get(manual.position) else {
                return Err(RealizationInspectionError::ManualAnchorMismatch {
                    position: manual.position,
                });
            };
            if !request.anchors().contains(&manual.constraint) {
                return Err(RealizationInspectionError::ManualAnchorMismatch {
                    position: manual.position,
                });
            }
            if !anchors.insert((manual.position, manual.constraint.clone())) {
                return Err(RealizationInspectionError::DuplicateManualAnchor {
                    position: manual.position,
                });
            }
        }

        if plans.len() != finalized.len() {
            return Err(RealizationInspectionError::PlanCountMismatch {
                plans: plans.len(),
                selected: finalized.len(),
            });
        }
        let mut plan_positions = BTreeSet::new();
        for binding in plans {
            let valid = finalized
                .get(binding.position)
                .is_some_and(|result| result.id() == binding.result_id)
                && plan_positions.insert(binding.position);
            if !valid {
                return Err(RealizationInspectionError::PlanBindingMismatch {
                    position: binding.position,
                });
            }
        }
        Ok(())
    }
}

impl TryFrom<RealizationInspectionWire> for RealizationInspection {
    type Error = RealizationInspectionError;

    fn try_from(wire: RealizationInspectionWire) -> Result<Self, Self::Error> {
        Self::validate(
            &wire.requests,
            &wire.search,
            wire.frozen_prefix,
            &wire.manual_anchors,
            &wire.finalized,
            &wire.plans,
        )?;
        Ok(Self {
            requests: wire.requests,
            search: wire.search,
            frozen_prefix: wire.frozen_prefix,
            manual_anchors: wire.manual_anchors,
            finalized: wire.finalized,
            plans: wire.plans,
        })
    }
}

impl From<RealizationInspection> for RealizationInspectionWire {
    fn from(value: RealizationInspection) -> Self {
        Self {
            requests: value.requests,
            search: value.search,
            frozen_prefix: value.frozen_prefix,
            manual_anchors: value.manual_anchors,
            finalized: value.finalized,
            plans: value.plans,
        }
    }
}
