//! Schema-level structural graph projection carriers.
//!
//! The semantic [`MusicalDiagram`] remains in the complement. Editable view
//! state refers to its entities and relations only through stable typed IDs.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{DiagramError, EntityId, ExtensionPayload, MusicalDiagram, RelationId};

/// Whether a generic graph projection admits lawful replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphProjectionFidelity {
    /// Complete identity-preserving view state supports replacement.
    LosslessEditable,
    /// The projection discarded graph semantics and is inspection-only.
    LossyReadOnly,
}

/// Exact integral position for one stable diagram entity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GraphNodeProjection {
    source: EntityId,
    x: i64,
    y: i64,
}

impl GraphNodeProjection {
    /// Construct a stable-ID node position.
    #[must_use]
    pub const fn new(source: EntityId, x: i64, y: i64) -> Self {
        Self { source, x, y }
    }

    /// Canonical source entity.
    #[must_use]
    pub const fn source(self) -> EntityId {
        self.source
    }

    /// Exact horizontal coordinate.
    #[must_use]
    pub const fn x(self) -> i64 {
        self.x
    }

    /// Exact vertical coordinate.
    #[must_use]
    pub const fn y(self) -> i64 {
        self.y
    }
}

/// Presentation-order entry for one stable diagram relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GraphRelationProjection {
    source: RelationId,
}

impl GraphRelationProjection {
    /// Construct a stable-ID relation entry.
    #[must_use]
    pub const fn new(source: RelationId) -> Self {
        Self { source }
    }

    /// Canonical source relation.
    #[must_use]
    pub const fn source(self) -> RelationId {
        self.source
    }
}

/// Complete generic graph layout and presentation-order focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructuralGraphProjection {
    nodes: Vec<GraphNodeProjection>,
    relations: Vec<GraphRelationProjection>,
}

impl StructuralGraphProjection {
    /// Construct a complete projection over one canonical diagram.
    pub fn new(
        diagram: &MusicalDiagram,
        nodes: impl Into<Vec<GraphNodeProjection>>,
        relations: impl Into<Vec<GraphRelationProjection>>,
    ) -> Result<Self, GraphViewError> {
        let projection = Self {
            nodes: nodes.into(),
            relations: relations.into(),
        };
        projection.validate_against(diagram)?;
        Ok(projection)
    }

    /// Construct a deterministic one-row layout in canonical identity order.
    #[must_use]
    pub fn canonical(diagram: &MusicalDiagram) -> Self {
        let nodes = diagram
            .entities()
            .enumerate()
            .map(|(index, entity)| {
                GraphNodeProjection::new(entity.id(), i64::try_from(index).unwrap_or(i64::MAX), 0)
            })
            .collect();
        let relations = diagram
            .relations()
            .map(|relation| GraphRelationProjection::new(relation.id()))
            .collect();
        Self { nodes, relations }
    }

    /// Stable-ID node positions in requested presentation order.
    #[must_use]
    pub fn nodes(&self) -> &[GraphNodeProjection] {
        &self.nodes
    }

    /// Stable-ID relations in requested presentation order.
    #[must_use]
    pub fn relations(&self) -> &[GraphRelationProjection] {
        &self.relations
    }

    /// This complete projection supports lawful replacement.
    #[must_use]
    pub const fn fidelity(&self) -> GraphProjectionFidelity {
        GraphProjectionFidelity::LosslessEditable
    }

    fn validate_against(&self, diagram: &MusicalDiagram) -> Result<(), GraphViewError> {
        let node_ids = self
            .nodes
            .iter()
            .map(|node| node.source)
            .collect::<BTreeSet<_>>();
        if node_ids.len() != self.nodes.len() {
            return Err(GraphViewError::DuplicateNodeIdentity);
        }
        let diagram_nodes = diagram
            .entities()
            .map(crate::Entity::id)
            .collect::<BTreeSet<_>>();
        if let Some(entity_id) = node_ids.difference(&diagram_nodes).next() {
            return Err(GraphViewError::UnknownNode {
                entity_id: *entity_id,
            });
        }
        if let Some(entity_id) = diagram_nodes.difference(&node_ids).next() {
            return Err(GraphViewError::MissingNode {
                entity_id: *entity_id,
            });
        }

        let relation_ids = self
            .relations
            .iter()
            .map(|relation| relation.source)
            .collect::<BTreeSet<_>>();
        if relation_ids.len() != self.relations.len() {
            return Err(GraphViewError::DuplicateRelationIdentity);
        }
        let diagram_relations = diagram
            .relations()
            .map(crate::Relation::id)
            .collect::<BTreeSet<_>>();
        if let Some(relation_id) = relation_ids.difference(&diagram_relations).next() {
            return Err(GraphViewError::UnknownRelation {
                relation_id: *relation_id,
            });
        }
        if let Some(relation_id) = diagram_relations.difference(&relation_ids).next() {
            return Err(GraphViewError::MissingRelation {
                relation_id: *relation_id,
            });
        }
        Ok(())
    }
}

/// Explicit complement around generic graph presentation state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphViewComplement {
    diagram: MusicalDiagram,
    context: ExtensionPayload,
}

impl GraphViewComplement {
    /// Untouched canonical typed hypergraph.
    #[must_use]
    pub const fn diagram(&self) -> &MusicalDiagram {
        &self.diagram
    }

    /// Every schema field not selected by graph presentation.
    #[must_use]
    pub const fn context(&self) -> &ExtensionPayload {
        &self.context
    }
}

/// Canonical graph plus one complete editable structural presentation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphViewDocument {
    diagram: MusicalDiagram,
    projection: StructuralGraphProjection,
    context: ExtensionPayload,
}

impl GraphViewDocument {
    /// Construct a view document after checking every stable source identity.
    pub fn new(
        diagram: MusicalDiagram,
        projection: StructuralGraphProjection,
        context: ExtensionPayload,
    ) -> Result<Self, GraphViewError> {
        projection.validate_against(&diagram)?;
        Ok(Self {
            diagram,
            projection,
            context,
        })
    }

    /// Canonical semantic graph.
    #[must_use]
    pub const fn diagram(&self) -> &MusicalDiagram {
        &self.diagram
    }

    /// Current complete graph projection.
    #[must_use]
    pub const fn projection(&self) -> &StructuralGraphProjection {
        &self.projection
    }

    /// Unselected open schema context.
    #[must_use]
    pub const fn context(&self) -> &ExtensionPayload {
        &self.context
    }

    /// Purely split editable presentation from canonical graph complement.
    #[must_use]
    pub fn decompose(&self) -> (StructuralGraphProjection, GraphViewComplement) {
        (
            self.projection.clone(),
            GraphViewComplement {
                diagram: self.diagram.clone(),
                context: self.context.clone(),
            },
        )
    }

    /// Purely rebuild a document after validating every source ID.
    pub fn rebuild(
        projection: StructuralGraphProjection,
        complement: GraphViewComplement,
    ) -> Result<Self, GraphViewError> {
        Self::new(complement.diagram, projection, complement.context)
    }

    /// Produce a deliberately lossy undirected adjacency summary.
    pub fn adjacency_summary(&self) -> Result<GraphAdjacencySummary, GraphViewError> {
        let adjacency = self
            .diagram
            .entities()
            .map(|entity| {
                self.diagram
                    .neighbors(entity.id())
                    .map(|neighbors| (entity.id(), neighbors))
            })
            .collect::<Result<Vec<_>, DiagramError>>()?;
        Ok(GraphAdjacencySummary {
            adjacency,
            complement: self.decompose().1,
        })
    }
}

/// Undirected adjacency which omits relation identity, roles, and payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphAdjacencySummary {
    adjacency: Vec<(EntityId, Vec<EntityId>)>,
    complement: GraphViewComplement,
}

impl GraphAdjacencySummary {
    /// Canonical entity IDs paired with their undirected neighbors.
    #[must_use]
    pub fn adjacency(&self) -> &[(EntityId, Vec<EntityId>)] {
        &self.adjacency
    }

    /// Exact canonical graph and unselected context.
    #[must_use]
    pub const fn complement(&self) -> &GraphViewComplement {
        &self.complement
    }

    /// This semantics-forgetting projection is deliberately read-only.
    #[must_use]
    pub const fn fidelity(&self) -> GraphProjectionFidelity {
        GraphProjectionFidelity::LossyReadOnly
    }

    /// Reject write-back rather than inventing relations and endpoint roles.
    pub fn write_back(
        &self,
        _edited: impl Into<Vec<(EntityId, Vec<EntityId>)>>,
    ) -> Result<GraphViewDocument, GraphViewError> {
        Err(GraphViewError::ReadOnlyWriteBack {
            projection: "undirected_adjacency",
            reason: "adjacency omits relation identity, endpoint roles, ordering, and payload"
                .to_owned(),
        })
    }
}

/// Generic structural graph projection diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GraphViewError {
    /// One node identity occurred more than once.
    #[error("graph projection repeats a node source identity")]
    DuplicateNodeIdentity,
    /// One relation identity occurred more than once.
    #[error("graph projection repeats a relation source identity")]
    DuplicateRelationIdentity,
    /// A projected node is absent from the canonical graph.
    #[error("graph projection contains unknown node {entity_id}")]
    UnknownNode {
        /// Unknown stable entity identity.
        entity_id: EntityId,
    },
    /// A canonical graph node is absent from a complete projection.
    #[error("graph projection omits node {entity_id}")]
    MissingNode {
        /// Missing stable entity identity.
        entity_id: EntityId,
    },
    /// A projected relation is absent from the canonical graph.
    #[error("graph projection contains unknown relation {relation_id}")]
    UnknownRelation {
        /// Unknown stable relation identity.
        relation_id: RelationId,
    },
    /// A canonical graph relation is absent from a complete projection.
    #[error("graph projection omits relation {relation_id}")]
    MissingRelation {
        /// Missing stable relation identity.
        relation_id: RelationId,
    },
    /// Existing graph invariants rejected an operation.
    #[error(transparent)]
    Diagram(#[from] DiagramError),
    /// A deliberately lossy projection rejected attempted write-back.
    #[error("lossy projection `{projection}` is read-only: {reason}")]
    ReadOnlyWriteBack {
        /// Stable projection label.
        projection: &'static str,
        /// Information discarded by the projection.
        reason: String,
    },
}
