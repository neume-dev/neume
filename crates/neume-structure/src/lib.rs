//! Theory-indexed structural music carriers.
//!
//! This foundational slice defines stable typed identities. Later structural
//! slices add contexts, diagrams, regions, analyses, correspondences, and
//! derivation carriers without changing the identity contract established
//! here.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod ids;

pub use ids::{
    AnalysisId, ContextId, CorrespondenceId, DerivationNodeId, DiagramId, EntityId, ModelId,
    RealizationId, RegionId, RelationId, TheoryId, TransformStepId, TypedIdParseError,
};
