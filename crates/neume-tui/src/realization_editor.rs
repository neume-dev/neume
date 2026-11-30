//! Realization audition and manual-anchor editor protocol.
//!
//! Candidate rows contain canonical realization/diagram identities rather
//! than ad-hoc MIDI.  Manual pins wrap the engine's
//! [`RealizationAnchor`](neume_realize::RealizationAnchor) with explicit
//! structural provenance, and future edits delegate to the live realizer's
//! monotone freeze boundary.

use neume_realize::{
    FrozenRealizationRevision, LiveRealizationError, LiveRealizationHandle, ManualAnchorEvidence,
    RankedCandidateEvidence, RealizationError, RealizationInspection, RealizationRequest,
    RealizationResult, RejectedCandidate,
};
use neume_structure::{DiagramId, RealizationId};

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
    candidates: Vec<RankedCandidateEvidence>,
    selected: usize,
    auditioning_rank: Option<usize>,
    pending_audition: Option<AuditionRequest>,
    manual_anchors: Vec<ManualAnchorEvidence>,
    inspection: Option<RealizationInspection>,
    frozen_revision: Option<FrozenRealizationRevision>,
    inspection_position: usize,
    rejected_candidates: Vec<RejectedCandidate>,
}

impl RealizationEditorState {
    /// Install one complete cross-package inspection at an active position.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested inspection position is absent.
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
            .cloned()
            .collect();
        self.rejected_candidates = inspection
            .rejected_candidates()
            .iter()
            .filter(|candidate| candidate.request_id() == request_id)
            .cloned()
            .collect();
        self.manual_anchors = inspection.manual_anchors().to_vec();
        self.inspection_position = position;
        self.frozen_revision = Some(inspection.frozen_revision());
        self.inspection = Some(inspection);
        self.selected = self.selected.min(self.candidates.len().saturating_sub(1));
        self.auditioning_rank = None;
        Ok(())
    }

    /// Exact ranked candidate rows.
    #[must_use]
    pub fn candidates(&self) -> &[RankedCandidateEvidence] {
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
        let result = self
            .inspection
            .as_ref()?
            .audition(self.inspection_position, candidate.rank())
            .ok()?;
        let request = AuditionRequest {
            position: self.inspection_position,
            rank: candidate.rank(),
            result_id: result.id(),
            diagram_id: result.concrete().id(),
        };
        self.auditioning_rank = Some(candidate.rank());
        self.pending_audition = Some(request);
        Some(request)
    }

    /// Drain one pending host/materializer audition request.
    pub const fn take_pending_audition(&mut self) -> Option<AuditionRequest> {
        self.pending_audition.take()
    }

    /// Candidate currently marked as auditioning.
    #[must_use]
    pub const fn auditioning_rank(&self) -> Option<usize> {
        self.auditioning_rank
    }

    /// Provenance-bearing pins accepted by the live worker.
    #[must_use]
    pub fn manual_anchors(&self) -> &[ManualAnchorEvidence] {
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
        self.frozen_revision
            .as_ref()
            .map(FrozenRealizationRevision::frozen_prefix)
    }

    /// Identity-only committed revision retained from the active inspection.
    #[must_use]
    pub const fn frozen_revision(&self) -> Option<&FrozenRealizationRevision> {
        self.frozen_revision.as_ref()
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
        anchor: ManualAnchorEvidence,
        mut replacement: Vec<RealizationRequest>,
    ) -> Result<(), RealizationEditorError> {
        let frozen_prefix = control.frozen_prefix();
        if anchor.position() < frozen_prefix {
            return Err(LiveRealizationError::EditBehindFreeze {
                requested: anchor.position(),
                frozen_prefix,
            }
            .into());
        }
        let request = replacement
            .first_mut()
            .ok_or(RealizationEditorError::EmptyFuture)?;
        *request = request.with_additional_anchor(anchor.constraint().clone())?;
        control.replace_future(anchor.position(), replacement)?;
        self.manual_anchors.push(anchor);
        self.manual_anchors.sort_by_key(|manual| {
            (
                manual.position(),
                manual.constraint().abstract_entity(),
                manual.constraint().concrete_entity(),
            )
        });
        Ok(())
    }
}
