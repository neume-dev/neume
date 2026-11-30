//! Validated temporal and hierarchical regions over musical diagrams.
//!
//! Regions select entities and relations from one [`MusicalDiagram`] and
//! attach a support without asserting that every selected event has the same
//! onset. This makes a region suitable for gestures, textures, processes, and
//! analytical spans as well as simultaneous collections.

use std::collections::BTreeSet;

use neume_core::{CanonicalBytes, CycleForm, StrokeClass, TickRange, Ticks};
use serde::{Deserialize, Serialize};

use crate::reference::{ReferenceError, validate_reference};
use crate::{
    ContextId, DiagramId, DiagramScope, EntityId, LiveHorizon, ModelId, MusicalDiagram, RegionId,
    RelationId, TheoryId,
};

/// A validated nonempty half-open tick interval.
///
/// This wrapper retains [`TickRange`] as the shared range abstraction while
/// refusing its endpoint-normalizing convenience behavior at the region
/// boundary. A region interval with reversed endpoints is an error rather than
/// a silently changed musical claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "TickRange", into = "TickRange")]
pub struct FiniteInterval(TickRange);

impl FiniteInterval {
    /// Construct the half-open interval `[start, end)`.
    ///
    /// # Errors
    ///
    /// Returns [`RegionError::InvalidInterval`] unless `start < end`.
    pub fn new(start: Ticks, end: Ticks) -> Result<Self, RegionError> {
        if start >= end {
            return Err(RegionError::InvalidInterval { start, end });
        }
        Ok(Self(TickRange::new(start, end)))
    }

    /// Return the shared core tick range.
    #[must_use]
    pub const fn range(self) -> TickRange {
        self.0
    }

    /// Return the inclusive start tick.
    #[must_use]
    pub const fn start(self) -> Ticks {
        self.0.start
    }

    /// Return the exclusive end tick.
    #[must_use]
    pub const fn end(self) -> Ticks {
        self.0.end
    }

    /// Return the positive interval length.
    #[must_use]
    pub const fn length(self) -> Ticks {
        self.0.length()
    }

    /// Return whether the interval contains `tick`.
    #[must_use]
    pub const fn contains(self, tick: Ticks) -> bool {
        self.0.contains(tick)
    }

    /// Return whether this interval overlaps another interval.
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.0.overlaps(other.0)
    }
}

impl TryFrom<TickRange> for FiniteInterval {
    type Error = RegionError;

    fn try_from(value: TickRange) -> Result<Self, Self::Error> {
        Self::new(value.start, value.end)
    }
}

impl From<FiniteInterval> for TickRange {
    fn from(value: FiniteInterval) -> Self {
        value.0
    }
}

/// A validated set of recurring pulse phases in a core [`CycleForm`].
///
/// Phases identify pulse onsets. They do not imply pitches, MIDI events, or a
/// particular performance realization.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "CyclicSupportWire", into = "CyclicSupportWire")]
pub struct CyclicSupport {
    cycle: CycleForm,
    phases: BTreeSet<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CyclicSupportWire {
    cycle: CycleForm,
    phases: Vec<u32>,
}

impl CyclicSupport {
    /// Construct a nonempty set of valid phases in `cycle`.
    ///
    /// Input ordering has no semantic effect.
    ///
    /// # Errors
    ///
    /// Returns a typed diagnostic for an empty set, duplicate phase, or phase
    /// outside the cycle.
    pub fn new(
        cycle: CycleForm,
        phases: impl IntoIterator<Item = u32>,
    ) -> Result<Self, RegionError> {
        let pulse_count = cycle.pulse_count();
        let mut canonical = BTreeSet::new();
        for phase in phases {
            if phase >= pulse_count {
                return Err(RegionError::CyclePhaseOutOfRange { phase, pulse_count });
            }
            if !canonical.insert(phase) {
                return Err(RegionError::DuplicateCyclePhase { phase });
            }
        }
        if canonical.is_empty() {
            return Err(RegionError::EmptyCyclePhases);
        }
        Ok(Self {
            cycle,
            phases: canonical,
        })
    }

    /// Return the authoritative core cycle form.
    #[must_use]
    pub const fn cycle(&self) -> &CycleForm {
        &self.cycle
    }

    /// Iterate over selected phases in canonical order.
    pub fn phases(&self) -> impl ExactSizeIterator<Item = u32> + '_ {
        self.phases.iter().copied()
    }

    /// Return whether `tick` is a selected pulse onset.
    #[must_use]
    pub fn contains_tick(&self, tick: Ticks) -> bool {
        tick.rem_euclid(self.cycle.pulse_ticks()) == 0
            && self.phases.contains(&self.cycle.phase_of(tick))
    }
}

impl From<CyclicSupport> for CyclicSupportWire {
    fn from(value: CyclicSupport) -> Self {
        Self {
            cycle: value.cycle,
            phases: value.phases.into_iter().collect(),
        }
    }
}

impl TryFrom<CyclicSupportWire> for CyclicSupport {
    type Error = RegionError;

    fn try_from(value: CyclicSupportWire) -> Result<Self, Self::Error> {
        Self::new(value.cycle, value.phases)
    }
}

/// One validated node path and extent in an analytical hierarchy.
///
/// Paths are semantic, not display labels: a path such as
/// `movement-a / development / transition` can be compared by prefix without
/// storing fragile parent pointers.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "HierarchyNodeWire", into = "HierarchyNodeWire")]
pub struct HierarchyNode {
    path: Vec<String>,
    extent: Box<RegionSupport>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct HierarchyNodeWire {
    path: Vec<String>,
    extent: Box<RegionSupport>,
}

impl HierarchyNode {
    /// Construct a hierarchy root around a non-hierarchical support.
    ///
    /// # Errors
    ///
    /// Returns a reference diagnostic for an invalid label or
    /// [`RegionError::HierarchyExtentIsHierarchy`] for nested hierarchy
    /// wrappers.
    pub fn root(label: impl Into<String>, extent: RegionSupport) -> Result<Self, RegionError> {
        let label = validate_reference("hierarchy label", label)?;
        Self::from_parts(vec![label], extent)
    }

    /// Construct a contained child of `parent`.
    ///
    /// # Errors
    ///
    /// Returns a typed diagnostic when the label is invalid, the extent is
    /// itself hierarchical, containment cannot be established, or the child
    /// falls outside the parent extent.
    pub fn child(
        parent: &Self,
        label: impl Into<String>,
        extent: RegionSupport,
    ) -> Result<Self, RegionError> {
        let label = validate_reference("hierarchy label", label)?;
        if support_contains(&parent.extent, &extent)? {
            let mut path = parent.path.clone();
            path.push(label);
            Self::from_parts(path, extent)
        } else {
            Err(RegionError::HierarchyChildOutsideParent)
        }
    }

    fn from_parts(path: Vec<String>, extent: RegionSupport) -> Result<Self, RegionError> {
        if path.is_empty() {
            return Err(RegionError::EmptyHierarchyPath);
        }
        let path = path
            .into_iter()
            .map(|label| validate_reference("hierarchy label", label))
            .collect::<Result<Vec<_>, _>>()?;
        if matches!(extent, RegionSupport::Hierarchy(_)) {
            return Err(RegionError::HierarchyExtentIsHierarchy);
        }
        Ok(Self {
            path,
            extent: Box::new(extent),
        })
    }

    /// Return the semantic hierarchy path.
    #[must_use]
    pub fn path(&self) -> &[String] {
        &self.path
    }

    /// Return this node's temporal or cyclic extent.
    #[must_use]
    pub const fn extent(&self) -> &RegionSupport {
        &self.extent
    }

    /// Return whether this node is a strict path ancestor of `other`.
    #[must_use]
    pub fn is_ancestor_of(&self, other: &Self) -> bool {
        self.path.len() < other.path.len() && other.path.starts_with(&self.path)
    }
}

impl From<HierarchyNode> for HierarchyNodeWire {
    fn from(value: HierarchyNode) -> Self {
        Self {
            path: value.path,
            extent: value.extent,
        }
    }
}

impl TryFrom<HierarchyNodeWire> for HierarchyNode {
    type Error = RegionError;

    fn try_from(value: HierarchyNodeWire) -> Result<Self, Self::Error> {
        Self::from_parts(value.path, *value.extent)
    }
}

/// Canonically ordered, pairwise-disjoint supports.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "DisjointSupportWire", into = "DisjointSupportWire")]
pub struct DisjointSupport {
    parts: Vec<RegionSupport>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct DisjointSupportWire {
    parts: Vec<RegionSupport>,
}

impl DisjointSupport {
    /// Construct a pairwise-disjoint support union.
    ///
    /// Nested disjoint supports are flattened and canonicalized, making
    /// composition associative and commutative at the support level.
    ///
    /// # Errors
    ///
    /// Returns a typed diagnostic when fewer than two parts remain, any pair
    /// overlaps, or their disjointness cannot be established.
    pub fn new(parts: impl IntoIterator<Item = RegionSupport>) -> Result<Self, RegionError> {
        let mut flattened = Vec::new();
        for part in parts {
            match part {
                RegionSupport::Disjoint(disjoint) => flattened.extend(disjoint.parts),
                other => flattened.push(other),
            }
        }
        if flattened.len() < 2 {
            return Err(RegionError::TooFewDisjointSupports {
                count: flattened.len(),
            });
        }
        flattened.sort_by_key(canonical_support);
        for left_index in 0..flattened.len() {
            for right_index in left_index + 1..flattened.len() {
                if !supports_disjoint(&flattened[left_index], &flattened[right_index])? {
                    return Err(RegionError::OverlappingSupports {
                        left: flattened[left_index].kind(),
                        right: flattened[right_index].kind(),
                    });
                }
            }
        }
        Ok(Self { parts: flattened })
    }

    /// Return the canonical disjoint parts.
    #[must_use]
    pub fn parts(&self) -> &[RegionSupport] {
        &self.parts
    }
}

impl From<DisjointSupport> for DisjointSupportWire {
    fn from(value: DisjointSupport) -> Self {
        Self { parts: value.parts }
    }
}

impl TryFrom<DisjointSupportWire> for DisjointSupport {
    type Error = RegionError;

    fn try_from(value: DisjointSupportWire) -> Result<Self, Self::Error> {
        Self::new(value.parts)
    }
}

/// Validated support attached to a musical region.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum RegionSupport {
    /// One absolute tick point.
    Point(Ticks),
    /// One nonempty finite half-open interval.
    Interval(FiniteInterval),
    /// Recurring phases of a pointed core cycle.
    Cycle(CyclicSupport),
    /// One semantic node in an analytical hierarchy.
    Hierarchy(HierarchyNode),
    /// Bounded or open live horizon.
    LiveHorizon(LiveHorizon),
    /// Pairwise-disjoint support union produced by lawful composition.
    Disjoint(DisjointSupport),
}

impl RegionSupport {
    /// Return the broad support kind.
    #[must_use]
    pub const fn kind(&self) -> SupportKind {
        match self {
            Self::Point(_) => SupportKind::Point,
            Self::Interval(_) => SupportKind::Interval,
            Self::Cycle(_) => SupportKind::Cycle,
            Self::Hierarchy(_) => SupportKind::Hierarchy,
            Self::LiveHorizon(_) => SupportKind::LiveHorizon,
            Self::Disjoint(_) => SupportKind::Disjoint,
        }
    }

    /// Return whether an absolute tick is included when that question is
    /// defined for this support.
    ///
    /// Hierarchy nodes delegate to their extent. Cycles contain selected pulse
    /// onsets. Disjoint supports contain the union of their parts.
    #[must_use]
    pub fn contains_tick(&self, tick: Ticks) -> bool {
        match self {
            Self::Point(point) => *point == tick,
            Self::Interval(interval) => interval.contains(tick),
            Self::Cycle(cycle) => cycle.contains_tick(tick),
            Self::Hierarchy(node) => node.extent.contains_tick(tick),
            Self::LiveHorizon(horizon) => {
                tick >= horizon.starts_at() && horizon.known_until().is_none_or(|end| tick < end)
            }
            Self::Disjoint(disjoint) => disjoint.parts.iter().any(|part| part.contains_tick(tick)),
        }
    }
}

/// Broad region support kind used by diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SupportKind {
    /// Absolute point.
    Point,
    /// Finite interval.
    Interval,
    /// Recurring cycle phases.
    Cycle,
    /// Hierarchy node.
    Hierarchy,
    /// Live horizon.
    LiveHorizon,
    /// Disjoint composite.
    Disjoint,
}

/// A validated region selecting part of one finite musical diagram.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "MusicalRegionWire", into = "MusicalRegionWire")]
pub struct MusicalRegion {
    id: RegionId,
    scope: DiagramScope,
    diagram_id: DiagramId,
    support: RegionSupport,
    entities: BTreeSet<EntityId>,
    relations: BTreeSet<RelationId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MusicalRegionWire {
    id: RegionId,
    scope: DiagramScope,
    diagram_id: DiagramId,
    support: RegionSupport,
    entities: Vec<EntityId>,
    relations: Vec<RelationId>,
}

impl MusicalRegion {
    /// Construct and validate a region over `diagram`.
    ///
    /// Referenced relations require all their endpoints to be selected as
    /// entities, so a region is closed as an attributed subdiagram.
    ///
    /// # Errors
    ///
    /// Returns a typed diagnostic for duplicate, missing, or non-closed
    /// diagram references.
    pub fn new(
        diagram: &MusicalDiagram,
        support: RegionSupport,
        entities: impl IntoIterator<Item = EntityId>,
        relations: impl IntoIterator<Item = RelationId>,
    ) -> Result<Self, RegionError> {
        let entities = collect_entity_ids(entities)?;
        let relations = collect_relation_ids(relations)?;
        validate_members(diagram, &entities, &relations)?;
        Ok(Self::from_valid_parts(
            diagram.scope(),
            diagram.id(),
            support,
            entities,
            relations,
        ))
    }

    /// Return the stable region identity.
    #[must_use]
    pub const fn id(&self) -> RegionId {
        self.id
    }

    /// Return the diagram's theory/model/context scope.
    #[must_use]
    pub const fn scope(&self) -> DiagramScope {
        self.scope
    }

    /// Return the referenced diagram identity.
    #[must_use]
    pub const fn diagram_id(&self) -> DiagramId {
        self.diagram_id
    }

    /// Return the temporal or hierarchical support.
    #[must_use]
    pub const fn support(&self) -> &RegionSupport {
        &self.support
    }

    /// Iterate over selected entities in canonical identity order.
    pub fn entities(&self) -> impl ExactSizeIterator<Item = EntityId> + '_ {
        self.entities.iter().copied()
    }

    /// Iterate over selected relations in canonical identity order.
    pub fn relations(&self) -> impl ExactSizeIterator<Item = RelationId> + '_ {
        self.relations.iter().copied()
    }

    /// Restrict this region's references to another diagram in the same scope.
    ///
    /// Support is preserved exactly. Relations survive only when present in
    /// the target diagram; their endpoint closure follows from the target
    /// diagram's own validity.
    ///
    /// # Errors
    ///
    /// Returns a typed theory, model, or context mismatch when `diagram`
    /// belongs to a different scope.
    pub fn restrict(&self, diagram: &MusicalDiagram) -> Result<Self, RegionError> {
        validate_region_scope(self.scope, diagram.scope())?;
        let entities = self
            .entities
            .iter()
            .filter(|id| diagram.entity(**id).is_some())
            .copied()
            .collect::<BTreeSet<_>>();
        let relations = self
            .relations
            .iter()
            .filter(|id| diagram.relation(**id).is_some())
            .copied()
            .collect::<BTreeSet<_>>();
        validate_members(diagram, &entities, &relations)?;
        Ok(Self::from_valid_parts(
            diagram.scope(),
            diagram.id(),
            self.support.clone(),
            entities,
            relations,
        ))
    }

    /// Compose two regions with provably disjoint supports.
    ///
    /// The operation requires the same source diagram, unions references, and
    /// retains every support component in canonical order. Consequently its
    /// identity is independent of operand order and grouping.
    ///
    /// # Errors
    ///
    /// Returns a typed scope, diagram, overlap, or indeterminate-disjointness
    /// diagnostic.
    pub fn compose(&self, other: &Self) -> Result<Self, RegionError> {
        validate_region_scope(self.scope, other.scope)?;
        if self.diagram_id != other.diagram_id {
            return Err(RegionError::DiagramMismatch {
                expected: self.diagram_id,
                actual: other.diagram_id,
            });
        }
        let support = RegionSupport::Disjoint(DisjointSupport::new([
            self.support.clone(),
            other.support.clone(),
        ])?);
        let entities = self.entities.union(&other.entities).copied().collect();
        let relations = self.relations.union(&other.relations).copied().collect();
        Ok(Self::from_valid_parts(
            self.scope,
            self.diagram_id,
            support,
            entities,
            relations,
        ))
    }

    fn from_valid_parts(
        scope: DiagramScope,
        diagram_id: DiagramId,
        support: RegionSupport,
        entities: BTreeSet<EntityId>,
        relations: BTreeSet<RelationId>,
    ) -> Self {
        let id = derive_region_id(scope, diagram_id, &support, &entities, &relations);
        Self {
            id,
            scope,
            diagram_id,
            support,
            entities,
            relations,
        }
    }
}

impl From<MusicalRegion> for MusicalRegionWire {
    fn from(value: MusicalRegion) -> Self {
        Self {
            id: value.id,
            scope: value.scope,
            diagram_id: value.diagram_id,
            support: value.support,
            entities: value.entities.into_iter().collect(),
            relations: value.relations.into_iter().collect(),
        }
    }
}

impl TryFrom<MusicalRegionWire> for MusicalRegion {
    type Error = RegionError;

    fn try_from(value: MusicalRegionWire) -> Result<Self, Self::Error> {
        let entities = collect_entity_ids(value.entities)?;
        let relations = collect_relation_ids(value.relations)?;
        let region = Self::from_valid_parts(
            value.scope,
            value.diagram_id,
            value.support,
            entities,
            relations,
        );
        if region.id != value.id {
            return Err(RegionError::StoredIdentityMismatch);
        }
        Ok(region)
    }
}

/// Region construction or composition diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RegionError {
    /// Stable hierarchy text was invalid.
    #[error(transparent)]
    Reference(#[from] ReferenceError),
    /// Finite interval endpoints were empty or reversed.
    #[error("region interval must satisfy start < end, got [{start}..{end})")]
    InvalidInterval {
        /// Supplied start tick.
        start: Ticks,
        /// Supplied end tick.
        end: Ticks,
    },
    /// No recurring phases were selected.
    #[error("cyclic support must select at least one phase")]
    EmptyCyclePhases,
    /// A recurring phase lay outside its core cycle.
    #[error("cycle phase {phase} is outside pulse count {pulse_count}")]
    CyclePhaseOutOfRange {
        /// Invalid phase.
        phase: u32,
        /// Cycle pulse count.
        pulse_count: u32,
    },
    /// The same recurring phase was supplied twice.
    #[error("cycle phase {phase} occurs more than once")]
    DuplicateCyclePhase {
        /// Duplicate phase.
        phase: u32,
    },
    /// A serialized hierarchy path had no node.
    #[error("hierarchy path must contain at least one node")]
    EmptyHierarchyPath,
    /// A hierarchy wrapper was used as another node's extent.
    #[error("hierarchy node extent cannot itself be a hierarchy node")]
    HierarchyExtentIsHierarchy,
    /// A child node's support was not contained by its parent.
    #[error("hierarchy child support lies outside its parent")]
    HierarchyChildOutsideParent,
    /// Containment between support kinds cannot be established.
    #[error("containment between {outer:?} and {inner:?} support is not defined")]
    IndeterminateContainment {
        /// Candidate outer support.
        outer: SupportKind,
        /// Candidate inner support.
        inner: SupportKind,
    },
    /// A disjoint support had fewer than two parts.
    #[error("disjoint support needs at least two parts, got {count}")]
    TooFewDisjointSupports {
        /// Supplied part count after flattening.
        count: usize,
    },
    /// Two proposed composition supports overlap.
    #[error("{left:?} and {right:?} supports overlap")]
    OverlappingSupports {
        /// First support kind.
        left: SupportKind,
        /// Second support kind.
        right: SupportKind,
    },
    /// Disjointness between support kinds cannot be established.
    #[error("disjointness between {left:?} and {right:?} support is not defined")]
    IndeterminateDisjointness {
        /// First support kind.
        left: SupportKind,
        /// Second support kind.
        right: SupportKind,
    },
    /// The same entity was referenced more than once.
    #[error("region references entity {entity_id} more than once")]
    DuplicateEntityReference {
        /// Duplicated entity identity.
        entity_id: EntityId,
    },
    /// The same relation was referenced more than once.
    #[error("region references relation {relation_id} more than once")]
    DuplicateRelationReference {
        /// Duplicated relation identity.
        relation_id: RelationId,
    },
    /// An entity reference was absent from the source diagram.
    #[error("region references entity {entity_id} outside its diagram")]
    MissingEntityReference {
        /// Missing entity identity.
        entity_id: EntityId,
    },
    /// A relation reference was absent from the source diagram.
    #[error("region references relation {relation_id} outside its diagram")]
    MissingRelationReference {
        /// Missing relation identity.
        relation_id: RelationId,
    },
    /// A selected relation had an endpoint outside the selected entities.
    #[error(
        "region relation {relation_id} endpoint {endpoint_index} names unselected entity {entity_id}"
    )]
    RelationEndpointOutsideRegion {
        /// Selected relation.
        relation_id: RelationId,
        /// Zero-based endpoint index.
        endpoint_index: usize,
        /// Unselected endpoint entity.
        entity_id: EntityId,
    },
    /// Diagram scope differed by theory.
    #[error("region theory {expected} does not match diagram theory {actual}")]
    TheoryMismatch {
        /// Region theory.
        expected: TheoryId,
        /// Diagram theory.
        actual: TheoryId,
    },
    /// Diagram scope differed by model.
    #[error("region model {expected} does not match diagram model {actual}")]
    ModelMismatch {
        /// Region model.
        expected: ModelId,
        /// Diagram model.
        actual: ModelId,
    },
    /// Diagram scope differed by context.
    #[error("region context {expected} does not match diagram context {actual}")]
    ContextMismatch {
        /// Region context.
        expected: ContextId,
        /// Diagram context.
        actual: ContextId,
    },
    /// Two regions referenced different diagrams in one scope.
    #[error("region diagram {expected} does not match diagram {actual}")]
    DiagramMismatch {
        /// Expected diagram.
        expected: DiagramId,
        /// Actual diagram.
        actual: DiagramId,
    },
    /// Serialized identity did not match canonical region semantics.
    #[error("stored region identity does not match canonical semantic content")]
    StoredIdentityMismatch,
}

fn collect_entity_ids(
    entities: impl IntoIterator<Item = EntityId>,
) -> Result<BTreeSet<EntityId>, RegionError> {
    let mut collected = BTreeSet::new();
    for entity_id in entities {
        if !collected.insert(entity_id) {
            return Err(RegionError::DuplicateEntityReference { entity_id });
        }
    }
    Ok(collected)
}

fn collect_relation_ids(
    relations: impl IntoIterator<Item = RelationId>,
) -> Result<BTreeSet<RelationId>, RegionError> {
    let mut collected = BTreeSet::new();
    for relation_id in relations {
        if !collected.insert(relation_id) {
            return Err(RegionError::DuplicateRelationReference { relation_id });
        }
    }
    Ok(collected)
}

fn validate_members(
    diagram: &MusicalDiagram,
    entities: &BTreeSet<EntityId>,
    relations: &BTreeSet<RelationId>,
) -> Result<(), RegionError> {
    for entity_id in entities {
        if diagram.entity(*entity_id).is_none() {
            return Err(RegionError::MissingEntityReference {
                entity_id: *entity_id,
            });
        }
    }
    for relation_id in relations {
        let relation =
            diagram
                .relation(*relation_id)
                .ok_or(RegionError::MissingRelationReference {
                    relation_id: *relation_id,
                })?;
        for (endpoint_index, endpoint) in relation.endpoints().iter().enumerate() {
            if !entities.contains(&endpoint.entity_id()) {
                return Err(RegionError::RelationEndpointOutsideRegion {
                    relation_id: *relation_id,
                    endpoint_index,
                    entity_id: endpoint.entity_id(),
                });
            }
        }
    }
    Ok(())
}

fn validate_region_scope(expected: DiagramScope, actual: DiagramScope) -> Result<(), RegionError> {
    if expected.theory_id() != actual.theory_id() {
        return Err(RegionError::TheoryMismatch {
            expected: expected.theory_id(),
            actual: actual.theory_id(),
        });
    }
    if expected.model_id() != actual.model_id() {
        return Err(RegionError::ModelMismatch {
            expected: expected.model_id(),
            actual: actual.model_id(),
        });
    }
    if expected.context_id() != actual.context_id() {
        return Err(RegionError::ContextMismatch {
            expected: expected.context_id(),
            actual: actual.context_id(),
        });
    }
    Ok(())
}

fn supports_disjoint(left: &RegionSupport, right: &RegionSupport) -> Result<bool, RegionError> {
    match (left, right) {
        (RegionSupport::Hierarchy(left), right) => supports_disjoint(left.extent(), right),
        (left, RegionSupport::Hierarchy(right)) => supports_disjoint(left, right.extent()),
        (RegionSupport::Disjoint(left), right) => {
            for part in left.parts() {
                if !supports_disjoint(part, right)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (left, RegionSupport::Disjoint(right)) => {
            for part in right.parts() {
                if !supports_disjoint(left, part)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (RegionSupport::Point(left), RegionSupport::Point(right)) => Ok(left != right),
        (RegionSupport::Point(point), RegionSupport::Interval(interval))
        | (RegionSupport::Interval(interval), RegionSupport::Point(point)) => {
            Ok(!interval.contains(*point))
        }
        (RegionSupport::Interval(left), RegionSupport::Interval(right)) => {
            Ok(!left.overlaps(*right))
        }
        (RegionSupport::Point(point), RegionSupport::LiveHorizon(horizon))
        | (RegionSupport::LiveHorizon(horizon), RegionSupport::Point(point)) => {
            Ok(!horizon_contains(horizon, *point))
        }
        (RegionSupport::Interval(interval), RegionSupport::LiveHorizon(horizon))
        | (RegionSupport::LiveHorizon(horizon), RegionSupport::Interval(interval)) => {
            Ok(interval.end() <= horizon.starts_at()
                || horizon
                    .known_until()
                    .is_some_and(|end| end <= interval.start()))
        }
        (RegionSupport::LiveHorizon(left), RegionSupport::LiveHorizon(right)) => Ok(left
            .known_until()
            .is_some_and(|end| end <= right.starts_at())
            || right
                .known_until()
                .is_some_and(|end| end <= left.starts_at())),
        (RegionSupport::Point(point), RegionSupport::Cycle(cycle))
        | (RegionSupport::Cycle(cycle), RegionSupport::Point(point)) => {
            Ok(!cycle.contains_tick(*point))
        }
        (RegionSupport::Cycle(left), RegionSupport::Cycle(right)) if left.cycle == right.cycle => {
            Ok(left.phases.is_disjoint(&right.phases))
        }
        _ => Err(RegionError::IndeterminateDisjointness {
            left: left.kind(),
            right: right.kind(),
        }),
    }
}

fn support_contains(outer: &RegionSupport, inner: &RegionSupport) -> Result<bool, RegionError> {
    match (outer, inner) {
        (RegionSupport::Hierarchy(outer), inner) => support_contains(outer.extent(), inner),
        (outer, RegionSupport::Hierarchy(inner)) => support_contains(outer, inner.extent()),
        (RegionSupport::Point(outer), RegionSupport::Point(inner)) => Ok(outer == inner),
        (RegionSupport::Interval(outer), RegionSupport::Point(inner)) => Ok(outer.contains(*inner)),
        (RegionSupport::Interval(outer), RegionSupport::Interval(inner)) => {
            Ok(outer.start() <= inner.start() && inner.end() <= outer.end())
        }
        (RegionSupport::LiveHorizon(outer), RegionSupport::Point(inner)) => {
            Ok(horizon_contains(outer, *inner))
        }
        (RegionSupport::LiveHorizon(outer), RegionSupport::Interval(inner)) => {
            Ok(outer.starts_at() <= inner.start()
                && outer.known_until().is_none_or(|end| inner.end() <= end))
        }
        (RegionSupport::LiveHorizon(outer), RegionSupport::LiveHorizon(inner)) => {
            Ok(outer.starts_at() <= inner.starts_at()
                && match (outer.known_until(), inner.known_until()) {
                    (None, _) => true,
                    (Some(_), None) => false,
                    (Some(outer_end), Some(inner_end)) => inner_end <= outer_end,
                })
        }
        (RegionSupport::Cycle(outer), RegionSupport::Cycle(inner))
            if outer.cycle == inner.cycle =>
        {
            Ok(inner.phases.is_subset(&outer.phases))
        }
        (RegionSupport::Disjoint(outer), inner) => {
            let mut indeterminate = None;
            for part in outer.parts() {
                match support_contains(part, inner) {
                    Ok(true) => return Ok(true),
                    Ok(false) => {}
                    Err(error) => indeterminate = Some(error),
                }
            }
            indeterminate.map_or(Ok(false), Err)
        }
        _ => Err(RegionError::IndeterminateContainment {
            outer: outer.kind(),
            inner: inner.kind(),
        }),
    }
}

fn horizon_contains(horizon: &LiveHorizon, tick: Ticks) -> bool {
    tick >= horizon.starts_at() && horizon.known_until().is_none_or(|end| tick < end)
}

fn derive_region_id(
    scope: DiagramScope,
    diagram_id: DiagramId,
    support: &RegionSupport,
    entities: &BTreeSet<EntityId>,
    relations: &BTreeSet<RelationId>,
) -> RegionId {
    let mut canonical = CanonicalBytes::new();
    canonical.push_id("theory", scope.theory_id().semantic_id());
    canonical.push_id("model", scope.model_id().semantic_id());
    canonical.push_id("context", scope.context_id().semantic_id());
    canonical.push_id("diagram", diagram_id.semantic_id());
    canonical.push_bytes("support", &canonical_support(support));
    canonical.push_u64(
        "entity_count",
        u64::try_from(entities.len()).expect("entity count must fit u64"),
    );
    for entity in entities {
        canonical.push_id("entity", entity.semantic_id());
    }
    canonical.push_u64(
        "relation_count",
        u64::try_from(relations.len()).expect("relation count must fit u64"),
    );
    for relation in relations {
        canonical.push_id("relation", relation.semantic_id());
    }
    RegionId::from_parent(diagram_id, &canonical)
}

fn canonical_support(support: &RegionSupport) -> Vec<u8> {
    let mut canonical = CanonicalBytes::new();
    match support {
        RegionSupport::Point(tick) => {
            canonical.push_str("kind", "point");
            canonical.push_i64("tick", *tick);
        }
        RegionSupport::Interval(interval) => {
            canonical.push_str("kind", "interval");
            canonical.push_i64("start", interval.start());
            canonical.push_i64("end", interval.end());
        }
        RegionSupport::Cycle(cyclic) => {
            canonical.push_str("kind", "cycle");
            push_cycle(&mut canonical, cyclic.cycle());
            canonical.push_u64(
                "phase_count",
                u64::try_from(cyclic.phases.len()).expect("phase count must fit u64"),
            );
            for phase in &cyclic.phases {
                canonical.push_u64("phase", u64::from(*phase));
            }
        }
        RegionSupport::Hierarchy(node) => {
            canonical.push_str("kind", "hierarchy");
            canonical.push_u64(
                "path_count",
                u64::try_from(node.path.len()).expect("path count must fit u64"),
            );
            for label in &node.path {
                canonical.push_str("path", label);
            }
            canonical.push_bytes("extent", &canonical_support(node.extent()));
        }
        RegionSupport::LiveHorizon(horizon) => {
            canonical.push_str("kind", "live_horizon");
            canonical.push_i64("starts_at", horizon.starts_at());
            match horizon.known_until() {
                Some(end) => {
                    canonical.push_bool("has_end", true);
                    canonical.push_i64("end", end);
                }
                None => canonical.push_bool("has_end", false),
            }
        }
        RegionSupport::Disjoint(disjoint) => {
            canonical.push_str("kind", "disjoint");
            canonical.push_u64(
                "part_count",
                u64::try_from(disjoint.parts.len()).expect("part count must fit u64"),
            );
            for part in &disjoint.parts {
                canonical.push_bytes("part", &canonical_support(part));
            }
        }
    }
    canonical.into_vec()
}

fn push_cycle(canonical: &mut CanonicalBytes, cycle: &CycleForm) {
    canonical.push_i64("pulse_ticks", cycle.pulse_ticks());
    canonical.push_u64(
        "group_count",
        u64::try_from(cycle.groups().len()).expect("group count must fit u64"),
    );
    for group in cycle.groups() {
        canonical.push_u64("group", u64::from(*group));
    }
    canonical.push_u64("anchor", u64::from(cycle.anchor()));
    for label in cycle.group_labels() {
        match label {
            StrokeClass::Anchor => canonical.push_str("label", "anchor"),
            StrokeClass::Stressed => canonical.push_str("label", "stressed"),
            StrokeClass::Unstressed => canonical.push_str("label", "unstressed"),
            StrokeClass::Khali => canonical.push_str("label", "khali"),
            StrokeClass::Open(name) => {
                canonical.push_str("label", "open");
                canonical.push_str("open_label", name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use neume_core::{EIGHTH, QUARTER};
    use serde_json::Value;

    use super::*;
    use crate::{
        DeterministicSeedPath, Entity, EntityKey, EntityKind, ExtensionField, ExtensionKey,
        ExtensionPayload, ExtensionText, ExtensionValue, ModelContextRequirements, ModelRef,
        MusicalContext, Relation, RelationEndpoint, RelationKey, RelationKind, TemporalContext,
        TheoryRef,
    };

    fn context(theory_key: &str, model_key: &str, seed: u64) -> MusicalContext {
        let theory = TheoryRef::new(theory_key, "1").unwrap();
        let model =
            ModelRef::new(&theory, model_key, "1", ModelContextRequirements::default()).unwrap();
        MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(seed),
        )
        .build()
        .unwrap()
    }

    fn extension_key(value: &str) -> ExtensionKey {
        ExtensionKey::new(value).unwrap()
    }

    fn payload(
        fields: impl IntoIterator<Item = (&'static str, ExtensionValue)>,
    ) -> ExtensionPayload {
        ExtensionPayload::from_fields(
            fields
                .into_iter()
                .map(|(key, value)| ExtensionField::new(extension_key(key), value)),
        )
        .unwrap()
    }

    fn entity(
        context: &MusicalContext,
        key: &str,
        kind: &str,
        payload: ExtensionPayload,
    ) -> Entity {
        Entity::new(
            context,
            EntityKey::new(key).unwrap(),
            EntityKind::new(kind).unwrap(),
            payload,
        )
    }

    fn relation(
        context: &MusicalContext,
        key: &str,
        kind: &str,
        endpoints: impl Into<Vec<(&'static str, EntityId)>>,
    ) -> Relation {
        Relation::new(
            context,
            RelationKey::new(key).unwrap(),
            RelationKind::new(kind).unwrap(),
            endpoints
                .into()
                .into_iter()
                .map(|(role, entity_id)| RelationEndpoint::new(extension_key(role), entity_id))
                .collect::<Vec<_>>(),
            ExtensionPayload::new(),
        )
        .unwrap()
    }

    fn diagram(
        context: &MusicalContext,
        entities: impl IntoIterator<Item = Entity>,
        relations: impl IntoIterator<Item = Relation>,
    ) -> MusicalDiagram {
        let mut builder = MusicalDiagram::builder(context);
        for entity in entities {
            builder.add_entity(entity).unwrap();
        }
        for relation in relations {
            builder.add_relation(relation).unwrap();
        }
        builder.build().unwrap()
    }

    fn one_entity_diagram(context: &MusicalContext) -> (MusicalDiagram, Entity) {
        let node = entity(context, "node", "analysis.node", ExtensionPayload::new());
        (diagram(context, [node.clone()], []), node)
    }

    fn additive_cycle() -> CycleForm {
        CycleForm::new(
            EIGHTH,
            vec![2, 2, 3],
            0,
            vec![
                StrokeClass::Anchor,
                StrokeClass::Stressed,
                StrokeClass::Unstressed,
            ],
        )
        .unwrap()
    }

    #[test]
    fn every_region_support_kind_is_a_valid_diagram_carrier() {
        let context = context("theory.supports", "model.supports", 1);
        let (diagram, node) = one_entity_diagram(&context);
        let interval = RegionSupport::Interval(FiniteInterval::new(0, 4 * QUARTER).unwrap());
        let cycle = RegionSupport::Cycle(CyclicSupport::new(additive_cycle(), [0, 2, 4]).unwrap());
        let hierarchy =
            RegionSupport::Hierarchy(HierarchyNode::root("section", interval.clone()).unwrap());
        let supports = [
            RegionSupport::Point(QUARTER),
            interval,
            cycle,
            hierarchy,
            RegionSupport::LiveHorizon(LiveHorizon::open(0)),
        ];
        let expected = [
            SupportKind::Point,
            SupportKind::Interval,
            SupportKind::Cycle,
            SupportKind::Hierarchy,
            SupportKind::LiveHorizon,
        ];

        for (support, expected_kind) in supports.into_iter().zip(expected) {
            let region = MusicalRegion::new(&diagram, support, [node.id()], []).unwrap();
            assert_eq!(region.support().kind(), expected_kind);
            assert_eq!(region.scope(), diagram.scope());
            assert_eq!(region.diagram_id(), diagram.id());
        }
    }

    #[test]
    fn hierarchy_nodes_validate_nested_paths_and_contained_extents() {
        let root = HierarchyNode::root(
            "movement",
            RegionSupport::Interval(FiniteInterval::new(0, 1_000).unwrap()),
        )
        .unwrap();
        let section = HierarchyNode::child(
            &root,
            "development",
            RegionSupport::Interval(FiniteInterval::new(200, 800).unwrap()),
        )
        .unwrap();
        let phrase = HierarchyNode::child(
            &section,
            "transition",
            RegionSupport::Interval(FiniteInterval::new(300, 500).unwrap()),
        )
        .unwrap();

        assert_eq!(
            phrase.path(),
            &[
                "movement".to_owned(),
                "development".to_owned(),
                "transition".to_owned()
            ]
        );
        assert!(root.is_ancestor_of(&section));
        assert!(root.is_ancestor_of(&phrase));
        assert!(section.is_ancestor_of(&phrase));
        assert_eq!(
            HierarchyNode::child(&section, "outside", RegionSupport::Point(900),).unwrap_err(),
            RegionError::HierarchyChildOutsideParent
        );
        assert_eq!(
            HierarchyNode::root("invalid", RegionSupport::Hierarchy(root.clone()),).unwrap_err(),
            RegionError::HierarchyExtentIsHierarchy
        );
    }

    #[test]
    fn intervals_cycles_and_open_horizons_reject_invalid_support() {
        assert_eq!(
            FiniteInterval::new(10, 10).unwrap_err(),
            RegionError::InvalidInterval { start: 10, end: 10 }
        );
        assert_eq!(
            FiniteInterval::new(20, 10).unwrap_err(),
            RegionError::InvalidInterval { start: 20, end: 10 }
        );

        let cycle = additive_cycle();
        assert_eq!(
            CyclicSupport::new(cycle.clone(), []).unwrap_err(),
            RegionError::EmptyCyclePhases
        );
        assert_eq!(
            CyclicSupport::new(cycle.clone(), [2, 2]).unwrap_err(),
            RegionError::DuplicateCyclePhase { phase: 2 }
        );
        assert_eq!(
            CyclicSupport::new(cycle, [7]).unwrap_err(),
            RegionError::CyclePhaseOutOfRange {
                phase: 7,
                pulse_count: 7
            }
        );

        let open = RegionSupport::LiveHorizon(LiveHorizon::open(100));
        assert!(!open.contains_tick(99));
        assert!(open.contains_tick(100));
        assert!(open.contains_tick(i64::MAX));
        let bounded = RegionSupport::LiveHorizon(LiveHorizon::new(100, Some(200)).unwrap());
        assert!(bounded.contains_tick(199));
        assert!(!bounded.contains_tick(200));

        let cyclic = RegionSupport::Cycle(CyclicSupport::new(additive_cycle(), [0, 4]).unwrap());
        assert!(cyclic.contains_tick(0));
        assert!(cyclic.contains_tick(4 * EIGHTH));
        assert!(!cyclic.contains_tick(EIGHTH));
        assert!(!cyclic.contains_tick(1));
    }

    #[test]
    fn restriction_and_disjoint_composition_preserve_support_and_obey_laws() {
        let context = context("theory.operations", "model.regions", 1);
        let a = entity(&context, "a", "node", ExtensionPayload::new());
        let b = entity(&context, "b", "node", ExtensionPayload::new());
        let c = entity(&context, "c", "node", ExtensionPayload::new());
        let ab = relation(&context, "ab", "edge", [("from", a.id()), ("to", b.id())]);
        let bc = relation(&context, "bc", "edge", [("from", b.id()), ("to", c.id())]);
        let full = diagram(
            &context,
            [a.clone(), b.clone(), c.clone()],
            [ab.clone(), bc.clone()],
        );
        let subdiagram = full.restrict([a.id(), b.id()]).unwrap();
        let whole = MusicalRegion::new(
            &full,
            RegionSupport::Interval(FiniteInterval::new(0, 100).unwrap()),
            [a.id(), b.id(), c.id()],
            [ab.id(), bc.id()],
        )
        .unwrap();
        let restricted = whole.restrict(&subdiagram).unwrap();
        assert_eq!(restricted.support(), whole.support());
        assert_eq!(restricted.entities().collect::<Vec<_>>().len(), 2);
        assert_eq!(restricted.relations().collect::<Vec<_>>(), vec![ab.id()]);

        let first = MusicalRegion::new(
            &full,
            RegionSupport::Interval(FiniteInterval::new(0, 10).unwrap()),
            [a.id()],
            [],
        )
        .unwrap();
        let second = MusicalRegion::new(
            &full,
            RegionSupport::Interval(FiniteInterval::new(10, 20).unwrap()),
            [b.id()],
            [],
        )
        .unwrap();
        let third = MusicalRegion::new(&full, RegionSupport::Point(30), [c.id()], []).unwrap();
        assert_eq!(
            first.compose(&second).unwrap(),
            second.compose(&first).unwrap()
        );
        assert_eq!(
            first.compose(&second).unwrap().compose(&third).unwrap(),
            first.compose(&second.compose(&third).unwrap()).unwrap()
        );
        assert!(matches!(
            first.compose(
                &MusicalRegion::new(
                    &full,
                    RegionSupport::Interval(FiniteInterval::new(5, 15).unwrap()),
                    [],
                    [],
                )
                .unwrap()
            ),
            Err(RegionError::OverlappingSupports { .. })
        ));
        let cyclic = MusicalRegion::new(
            &full,
            RegionSupport::Cycle(CyclicSupport::new(additive_cycle(), [0]).unwrap()),
            [],
            [],
        )
        .unwrap();
        assert!(matches!(
            first.compose(&cyclic),
            Err(RegionError::IndeterminateDisjointness { .. })
        ));
    }

    #[test]
    fn invalid_references_and_scope_mismatches_are_typed() {
        let base_context = context("theory.base", "model.base", 1);
        let node = entity(&base_context, "node", "node", ExtensionPayload::new());
        let other = entity(&base_context, "other", "node", ExtensionPayload::new());
        let link = relation(
            &base_context,
            "link",
            "edge",
            [("from", node.id()), ("to", other.id())],
        );
        let full = diagram(&base_context, [node.clone(), other.clone()], [link.clone()]);
        let only_node = diagram(&base_context, [node.clone()], []);

        assert_eq!(
            MusicalRegion::new(&only_node, RegionSupport::Point(0), [other.id()], [],).unwrap_err(),
            RegionError::MissingEntityReference {
                entity_id: other.id()
            }
        );
        assert_eq!(
            MusicalRegion::new(&full, RegionSupport::Point(0), [node.id()], [link.id()],)
                .unwrap_err(),
            RegionError::RelationEndpointOutsideRegion {
                relation_id: link.id(),
                endpoint_index: 1,
                entity_id: other.id(),
            }
        );
        assert_eq!(
            MusicalRegion::new(
                &only_node,
                RegionSupport::Point(0),
                [node.id()],
                [link.id()],
            )
            .unwrap_err(),
            RegionError::MissingRelationReference {
                relation_id: link.id()
            }
        );
        assert_eq!(
            MusicalRegion::new(&full, RegionSupport::Point(0), [node.id(), node.id()], [],)
                .unwrap_err(),
            RegionError::DuplicateEntityReference {
                entity_id: node.id()
            }
        );

        let region = MusicalRegion::new(&full, RegionSupport::Point(0), [node.id()], []).unwrap();
        let (foreign_theory, _) = one_entity_diagram(&context("theory.foreign", "model.base", 1));
        assert!(matches!(
            region.restrict(&foreign_theory),
            Err(RegionError::TheoryMismatch { .. })
        ));
        let (foreign_model, _) = one_entity_diagram(&context("theory.base", "model.foreign", 1));
        assert!(matches!(
            region.restrict(&foreign_model),
            Err(RegionError::ModelMismatch { .. })
        ));
        let (foreign_context, _) = one_entity_diagram(&context("theory.base", "model.base", 2));
        assert!(matches!(
            region.restrict(&foreign_context),
            Err(RegionError::ContextMismatch { .. })
        ));

        let same_scope_other_diagram = full.restrict([node.id()]).unwrap();
        let other_region = MusicalRegion::new(
            &same_scope_other_diagram,
            RegionSupport::Point(10),
            [node.id()],
            [],
        )
        .unwrap();
        assert!(matches!(
            region.compose(&other_region),
            Err(RegionError::DiagramMismatch { .. })
        ));
    }

    #[test]
    fn identity_and_serde_are_order_stable_and_tamper_evident() {
        let context = context("theory.identity", "model.identity", 1);
        let a = entity(&context, "a", "node", ExtensionPayload::new());
        let b = entity(&context, "b", "node", ExtensionPayload::new());
        let edge = relation(&context, "edge", "edge", [("from", a.id()), ("to", b.id())]);
        let diagram = diagram(&context, [a.clone(), b.clone()], [edge.clone()]);

        let first = MusicalRegion::new(
            &diagram,
            RegionSupport::Cycle(CyclicSupport::new(additive_cycle(), [0, 2, 4]).unwrap()),
            [a.id(), b.id()],
            [edge.id()],
        )
        .unwrap();
        let second = MusicalRegion::new(
            &diagram,
            RegionSupport::Cycle(CyclicSupport::new(additive_cycle(), [4, 0, 2]).unwrap()),
            [b.id(), a.id()],
            [edge.id()],
        )
        .unwrap();
        assert_eq!(first.id(), second.id());
        let encoded = serde_json::to_string(&first).unwrap();
        assert_eq!(
            serde_json::from_str::<MusicalRegion>(&encoded).unwrap(),
            first
        );

        let mut tampered_id = serde_json::to_value(&first).unwrap();
        tampered_id["id"] = Value::String(RegionId::from_canonical_slice(b"tampered").to_string());
        let error = serde_json::from_value::<MusicalRegion>(tampered_id).unwrap_err();
        assert!(error.to_string().contains("stored region identity"));

        let mut tampered_member = serde_json::to_value(&first).unwrap();
        tampered_member["entities"][0] =
            Value::String(EntityId::from_canonical_slice(b"foreign").to_string());
        let error = serde_json::from_value::<MusicalRegion>(tampered_member).unwrap_err();
        assert!(error.to_string().contains("stored region identity"));

        let hierarchy = RegionSupport::Hierarchy(
            HierarchyNode::root(
                "root",
                RegionSupport::Interval(FiniteInterval::new(0, 10).unwrap()),
            )
            .unwrap(),
        );
        let mut invalid_hierarchy = serde_json::to_value(hierarchy).unwrap();
        invalid_hierarchy["value"]["path"] = Value::Array(Vec::new());
        let error = serde_json::from_value::<RegionSupport>(invalid_hierarchy).unwrap_err();
        assert!(error.to_string().contains("hierarchy path"));
    }

    #[test]
    fn one_analytical_region_can_span_gestures_textures_and_processes() {
        let context = context("theory.process", "model.non-simultaneous", 1);
        let strum = entity(
            &context,
            "strum",
            "gesture.strummed-sonority",
            payload([(
                "relative-onsets",
                ExtensionValue::Sequence(
                    [0_i64, 18, 43]
                        .map(ExtensionValue::Integer)
                        .into_iter()
                        .collect(),
                ),
            )]),
        );
        let arpeggio = entity(
            &context,
            "arpeggio",
            "gesture.arpeggio",
            payload([(
                "relative-onsets",
                ExtensionValue::Sequence(
                    [120_i64, 260, 440]
                        .map(ExtensionValue::Integer)
                        .into_iter()
                        .collect(),
                ),
            )]),
        );
        let drone = entity(
            &context,
            "drone",
            "texture.sustained-drone",
            payload([("duration", ExtensionValue::Count(1_920))]),
        );
        let spectral_change = entity(
            &context,
            "spectral-change",
            "process.gradual-spectral-change",
            payload([(
                "trajectory",
                ExtensionValue::Text(ExtensionText::new("dark to bright").unwrap()),
            )]),
        );
        let coexistence = relation(
            &context,
            "analytical-coexistence",
            "analysis.coexists-in-region",
            vec![
                ("gesture", strum.id()),
                ("gesture", arpeggio.id()),
                ("texture", drone.id()),
                ("process", spectral_change.id()),
            ],
        );
        let diagram = diagram(
            &context,
            [
                strum.clone(),
                arpeggio.clone(),
                drone.clone(),
                spectral_change.clone(),
            ],
            [coexistence.clone()],
        );
        let region = MusicalRegion::new(
            &diagram,
            RegionSupport::Interval(FiniteInterval::new(0, 1_920).unwrap()),
            [strum.id(), arpeggio.id(), drone.id(), spectral_change.id()],
            [coexistence.id()],
        )
        .unwrap();

        assert_eq!(region.entities().len(), 4);
        assert_eq!(region.relations().len(), 1);
        assert_eq!(region.support().kind(), SupportKind::Interval);
        assert!(region.support().contains_tick(0));
        assert!(region.support().contains_tick(1_919));
        assert!(!region.support().contains_tick(1_920));
    }
}
