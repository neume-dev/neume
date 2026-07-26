//! Realization audition and manual-anchor editor protocol.
//!
//! Candidate rows contain canonical realization/diagram identities rather
//! than ad-hoc MIDI.  Manual pins wrap the engine's
//! [`RealizationAnchor`](neume_realize::RealizationAnchor) with explicit
//! structural provenance, and future edits delegate to the live realizer's
//! monotone freeze boundary.

use neume_realize::{
    ExactCost, LiveRealizationError, LiveRealizationHandle, RealizationAnchor, RealizationError,
    RealizationInspection, RealizationRequest, RealizationResult, RejectedCandidate,
    StructuralProvenance,
};
use neume_structure::{DiagramId, RealizationId};

/// One candidate in exact cost order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankedCandidate {
    /// Canonical result identity.
    pub result_id: RealizationId,
    /// Canonical concrete diagram identity.
    pub diagram_id: DiagramId,
    /// Exact finite policy cost.
    pub cost: ExactCost,
    /// Responsible package and version.
    pub package: String,
    /// Registered realization operation.
    pub operation: String,
}

impl RankedCandidate {
    /// Project a fully traced result into an editor row.
    #[must_use]
    pub fn from_result(result: &RealizationResult) -> Self {
        Self {
            result_id: result.id(),
            diagram_id: result.concrete().id(),
            cost: *result.cost(),
            package: format!(
                "{}@{}",
                result.provenance().package().key(),
                result.provenance().package().version()
            ),
            operation: result.provenance().operation().as_str().to_owned(),
        }
    }
}

/// Typed request emitted for a host/materializer to audition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditionRequest {
    /// Zero-based progression position.
    pub position: usize,
    /// One-based rank shown to the composer.
    pub rank: usize,
    /// Canonical result to materialize.
    pub result_id: RealizationId,
    /// Concrete structural material to audition.
    pub diagram_id: DiagramId,
}

/// A manually authored structural constraint with complete provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManualAnchor {
    /// Absolute realization position constrained by the pin.
    pub position: usize,
    /// Stable abstract-to-concrete identity constraint used by the engine.
    pub constraint: RealizationAnchor,
    /// Authorship/package/source evidence for the manual edit.
    pub provenance: StructuralProvenance,
}

impl ManualAnchor {
    /// Construct a provenance-bearing manual structural pin.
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
}

/// Narrow control surface implemented by the existing live realizer.
pub trait FutureRealizationControl {
    /// Immediate monotone committed-prefix boundary.
    fn frozen_prefix(&self) -> usize;

    /// Replace and reoptimize only an unfrozen suffix.
    fn replace_future(
        &self,
        from_position: usize,
        replacement: Vec<RealizationRequest>,
    ) -> Result<(), LiveRealizationError>;
}

impl FutureRealizationControl for LiveRealizationHandle {
    fn frozen_prefix(&self) -> usize {
        Self::frozen_prefix(self)
    }

    fn replace_future(
        &self,
        from_position: usize,
        replacement: Vec<RealizationRequest>,
    ) -> Result<(), LiveRealizationError> {
        Self::replace_future(self, from_position, replacement)
    }
}

/// Editor-side validation or worker-control failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RealizationEditorError {
    /// A suffix replacement must contain the request at the anchor position.
    #[error("manual anchoring requires a nonempty future request suffix")]
    EmptyFuture,
    /// Rebuilding the immutable request rejected the anchor.
    #[error(transparent)]
    InvalidAnchor(#[from] RealizationError),
    /// The existing live realizer rejected the future edit.
    #[error(transparent)]
    Live(#[from] LiveRealizationError),
}

/// UI-thread candidate cursor, audition outbox, and manual edit history.
#[derive(Clone, Debug, Default)]
pub struct RealizationEditorState {
    candidates: Vec<RankedCandidate>,
    selected: usize,
    auditioning: Option<RealizationId>,
    pending_audition: Option<AuditionRequest>,
    manual_anchors: Vec<ManualAnchor>,
    inspection: Option<RealizationInspection>,
    inspection_position: usize,
    rejected_candidates: Vec<RejectedCandidate>,
}

impl RealizationEditorState {
    /// Install feasible candidates in deterministic exact-cost order.
    pub fn set_candidates(&mut self, candidates: impl IntoIterator<Item = RankedCandidate>) {
        self.inspection = None;
        self.inspection_position = 0;
        self.rejected_candidates.clear();
        self.candidates = candidates.into_iter().collect();
        self.sort_candidates();
    }

    /// Install one complete cross-package inspection at an active position.
    ///
    /// # Errors
    ///
    /// Returns an error if retained ranked evidence cannot be finalized.
    pub fn install_inspection(
        &mut self,
        inspection: RealizationInspection,
        position: usize,
    ) -> Result<(), RealizationError> {
        let request_id = inspection
            .requests()
            .get(position)
            .ok_or(RealizationError::MissingSelectedPosition { position })?
            .id();
        self.candidates = inspection
            .ranked_candidates()
            .iter()
            .filter(|candidate| candidate.position() == position)
            .map(|candidate| {
                inspection
                    .audition(position, candidate.rank())
                    .map(|result| RankedCandidate::from_result(&result))
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.rejected_candidates = inspection
            .rejected_candidates()
            .iter()
            .filter(|candidate| candidate.request_id() == request_id)
            .cloned()
            .collect();
        self.manual_anchors = inspection
            .manual_anchors()
            .iter()
            .map(|anchor| {
                ManualAnchor::new(
                    anchor.position(),
                    anchor.constraint().clone(),
                    anchor.provenance().clone(),
                )
            })
            .collect();
        self.inspection_position = position;
        self.inspection = Some(inspection);
        self.sort_candidates();
        Ok(())
    }

    fn sort_candidates(&mut self) {
        self.candidates
            .sort_by_key(|candidate| (candidate.cost, candidate.result_id));
        self.candidates
            .dedup_by_key(|candidate| candidate.result_id);
        self.selected = self.selected.min(self.candidates.len().saturating_sub(1));
        if self.auditioning.is_some_and(|id| {
            !self
                .candidates
                .iter()
                .any(|candidate| candidate.result_id == id)
        }) {
            self.auditioning = None;
        }
    }

    /// Exact ranked candidate rows.
    #[must_use]
    pub fn candidates(&self) -> &[RankedCandidate] {
        &self.candidates
    }

    /// Zero-based selected row.
    #[must_use]
    pub const fn selected(&self) -> usize {
        self.selected
    }

    /// Move selection toward a lower exact cost.
    pub const fn select_previous(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    /// Move selection toward a higher exact cost.
    pub fn select_next(&mut self) {
        if !self.candidates.is_empty() {
            self.selected = (self.selected + 1).min(self.candidates.len() - 1);
        }
    }

    /// Queue the selected canonical candidate for host-side materialization.
    ///
    /// This intentionally emits identities rather than editing the current
    /// schedule or transport.  A host drains the request and auditions the
    /// corresponding fully traced result through its registered materializer.
    pub fn request_audition(&mut self) -> Option<AuditionRequest> {
        let candidate = self.candidates.get(self.selected)?;
        let request = AuditionRequest {
            position: self.inspection_position,
            rank: self.selected + 1,
            result_id: candidate.result_id,
            diagram_id: candidate.diagram_id,
        };
        self.auditioning = Some(candidate.result_id);
        self.pending_audition = Some(request);
        Some(request)
    }

    /// Drain one pending host/materializer audition request.
    pub const fn take_pending_audition(&mut self) -> Option<AuditionRequest> {
        self.pending_audition.take()
    }

    /// Candidate currently marked as auditioning.
    #[must_use]
    pub const fn auditioning(&self) -> Option<RealizationId> {
        self.auditioning
    }

    /// Provenance-bearing pins accepted by the live worker.
    #[must_use]
    pub fn manual_anchors(&self) -> &[ManualAnchor] {
        &self.manual_anchors
    }

    /// Hard-rejected candidates for the active inspected position.
    #[must_use]
    pub fn rejected_candidates(&self) -> &[RejectedCandidate] {
        &self.rejected_candidates
    }

    /// Monotone committed-prefix boundary from the active inspection.
    #[must_use]
    pub fn frozen_prefix(&self) -> Option<usize> {
        self.inspection
            .as_ref()
            .map(RealizationInspection::frozen_prefix)
    }

    /// Resolve an emitted identity request to its complete audition result.
    ///
    /// # Errors
    ///
    /// Returns an error if no inspection is installed or the request is stale.
    pub fn audition_result(
        &self,
        request: AuditionRequest,
    ) -> Result<RealizationResult, RealizationError> {
        let inspection =
            self.inspection
                .as_ref()
                .ok_or(RealizationError::MissingRankedCandidate {
                    position: request.position,
                    rank: request.rank,
                })?;
        let result = inspection.audition(request.position, request.rank)?;
        if result.id() != request.result_id || result.concrete().id() != request.diagram_id {
            return Err(RealizationError::MissingRankedCandidate {
                position: request.position,
                rank: request.rank,
            });
        }
        Ok(result)
    }

    /// Add one structural pin and reoptimize only its unfrozen suffix.
    ///
    /// The first replacement request is rebuilt with the exact structural
    /// constraint.  The existing live worker performs the search and rejects
    /// edits behind its monotone freeze boundary.  Editor history is updated
    /// only after the worker accepts the replacement.
    pub fn pin_and_reoptimize(
        &mut self,
        control: &impl FutureRealizationControl,
        anchor: ManualAnchor,
        mut replacement: Vec<RealizationRequest>,
    ) -> Result<(), RealizationEditorError> {
        let frozen_prefix = control.frozen_prefix();
        if anchor.position < frozen_prefix {
            return Err(LiveRealizationError::EditBehindFreeze {
                requested: anchor.position,
                frozen_prefix,
            }
            .into());
        }
        let request = replacement
            .first_mut()
            .ok_or(RealizationEditorError::EmptyFuture)?;
        *request = request.with_additional_anchor(anchor.constraint.clone())?;
        control.replace_future(anchor.position, replacement)?;
        self.manual_anchors.push(anchor);
        self.manual_anchors.sort_by_key(|manual| {
            (
                manual.position,
                manual.constraint.abstract_entity(),
                manual.constraint.concrete_entity(),
            )
        });
        Ok(())
    }
}
