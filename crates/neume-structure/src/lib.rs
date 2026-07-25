//! Theory-indexed structural music carriers.
//!
//! This foundational slice defines stable typed identities. Later structural
//! slices add contexts, diagrams, regions, analyses, correspondences, and
//! derivation carriers without changing the identity contract established
//! here.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod context;
mod diagram;
mod ids;
mod reference;
mod region;
mod tuning;

pub use context::{
    CapabilityName, ContextError, ContextField, CycleContext, DeterministicSeedPath,
    EnsembleCapabilities, FieldRequirement, LiveHorizon, MeterContext, ModelContextRequirements,
    ModelRef, MusicalContext, MusicalContextBuilder, SeedPathSegment, TemporalContext,
    TemporalMode,
};
pub use diagram::{
    DiagramCarrier, DiagramError, DiagramScope, Entity, EntityKey, EntityKind, ExtensionField,
    ExtensionKey, ExtensionPayload, ExtensionText, ExtensionValue, MusicalDiagram,
    MusicalDiagramBuilder, Relation, RelationEndpoint, RelationKey, RelationKind, ScopeField,
    ScopeIdentity,
};
pub use ids::{
    AnalysisId, ContextId, CorrespondenceId, DerivationNodeId, DiagramId, EntityId, ModelId,
    RealizationId, RegionId, RelationId, TheoryId, TransformStepId, TypedIdParseError,
};
pub use reference::{AnalysisFrameRef, PackageRef, ReferenceError, TheoryRef};
pub use region::{
    CyclicSupport, DisjointSupport, FiniteInterval, HierarchyNode, MusicalRegion, RegionError,
    RegionSupport, SupportKind,
};
pub use tuning::{
    EqualDivisionTuning, Frequency, FrequencyReference, FrequencyTuning, NamedTuningRef,
    RatioTuning, TuningError, TuningRatio, TuningReference,
};
