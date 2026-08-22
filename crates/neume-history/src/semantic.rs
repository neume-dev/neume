//! Musical-semantic classification for structural history changes.
//!
//! Panproto remains the source of truth for structural diffs and merges. This
//! module adds a read-only classification layer so history clients can discuss
//! abstract structure, analysis, policy, realization, and transform-path
//! changes without reparsing vertex names or flattening the underlying diff.

use std::collections::{BTreeMap, BTreeSet};

use panproto_check::{SchemaDiff, diff as schema_diff};
use panproto_schema::Schema;
use panproto_vcs::merge::MergeConflict;

use crate::Attribution;

/// Stable musical family assigned to a changed schema node.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SemanticNodeKind {
    /// Abstract diagrams, regions, entities, relations, or structural values.
    AbstractStructure,
    /// Descriptive or prescriptive analysis.
    Analysis,
    /// Hard constraints, soft preferences, and realization policy.
    RealizationPolicy,
    /// Selected concrete realization and its assignments.
    ConcreteRealization,
    /// A composer-authored anchor or concrete override.
    ManualOverride,
    /// Transform term, trace, or derivation path.
    TransformPath,
    /// Abstract-to-concrete correspondence.
    Correspondence,
    /// Package, theory, model, constructor, or registered component.
    Package,
    /// Structural provenance or a source reference.
    Provenance,
    /// Schema vocabulary outside the named musical families.
    Other(String),
}

/// Structural aspect changed for one semantic node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SemanticChangeAspect {
    /// Node was introduced.
    Added,
    /// Node was removed.
    Removed,
    /// Node kind changed.
    Kind,
    /// A relationship incident to the node changed.
    Relationship,
    /// A value/constraint attached to the node changed.
    Value,
    /// Schema metadata attached to the node changed.
    Metadata,
}

/// All changes attributed to one stable semantic node identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticNodeChange {
    /// Exact Panproto node identity.
    pub node_id: String,
    /// Musical family derived from the node's schema kind.
    pub kind: SemanticNodeKind,
    /// Distinct changed aspects in deterministic order.
    pub aspects: BTreeSet<SemanticChangeAspect>,
}

/// A complete Panproto diff plus its musical-semantic index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticDiff {
    /// Lossless underlying structural diff.
    pub structural: SchemaDiff,
    /// Changed nodes sorted by exact identity.
    pub nodes: Vec<SemanticNodeChange>,
}

impl SemanticDiff {
    /// Return changes belonging to one semantic family.
    pub fn by_kind(&self, kind: &SemanticNodeKind) -> impl Iterator<Item = &SemanticNodeChange> {
        self.nodes.iter().filter(move |change| &change.kind == kind)
    }

    /// Find the change attributed to an exact semantic node identity.
    #[must_use]
    pub fn node(&self, node_id: &str) -> Option<&SemanticNodeChange> {
        self.nodes.iter().find(|change| change.node_id == node_id)
    }
}

/// Compute a lossless structural diff and classify every touched node.
#[must_use]
pub fn semantic_diff(old: &Schema, new: &Schema) -> SemanticDiff {
    let structural = schema_diff(old, new);
    let mut aspects: BTreeMap<String, BTreeSet<SemanticChangeAspect>> = BTreeMap::new();

    let mut touch = |id: &str, aspect| {
        aspects.entry(id.to_owned()).or_default().insert(aspect);
    };

    for id in &structural.added_vertices {
        touch(id, SemanticChangeAspect::Added);
    }
    for id in &structural.removed_vertices {
        touch(id, SemanticChangeAspect::Removed);
    }
    for change in &structural.kind_changes {
        touch(&change.vertex_id, SemanticChangeAspect::Kind);
    }
    for edge in structural
        .added_edges
        .iter()
        .chain(&structural.removed_edges)
    {
        touch(edge.src.as_str(), SemanticChangeAspect::Relationship);
        touch(edge.tgt.as_str(), SemanticChangeAspect::Relationship);
    }
    for id in structural.modified_constraints.keys() {
        touch(id, SemanticChangeAspect::Value);
    }
    for id in structural
        .added_required
        .keys()
        .chain(structural.removed_required.keys())
        .chain(structural.added_nsids.keys())
        .chain(&structural.removed_nsids)
        .chain(structural.changed_nsids.iter().map(|(id, _, _)| id))
    {
        touch(id, SemanticChangeAspect::Metadata);
    }
    for variant in structural
        .added_variants
        .iter()
        .chain(&structural.removed_variants)
    {
        touch(
            variant.parent_vertex.as_str(),
            SemanticChangeAspect::Relationship,
        );
    }
    for variant in &structural.modified_variants {
        touch(&variant.parent_vertex, SemanticChangeAspect::Relationship);
    }
    for (edge, _, _) in &structural.order_changes {
        touch(edge.src.as_str(), SemanticChangeAspect::Metadata);
        touch(edge.tgt.as_str(), SemanticChangeAspect::Metadata);
    }
    for (marker, point) in structural
        .added_recursion_points
        .iter()
        .chain(&structural.removed_recursion_points)
    {
        touch(marker.as_str(), SemanticChangeAspect::Relationship);
        touch(
            point.target_vertex.as_str(),
            SemanticChangeAspect::Relationship,
        );
    }
    for point in &structural.modified_recursion_points {
        touch(&point.mu_id, SemanticChangeAspect::Relationship);
        touch(&point.old_target, SemanticChangeAspect::Relationship);
        touch(&point.new_target, SemanticChangeAspect::Relationship);
    }
    for (edge, _, _) in &structural.usage_mode_changes {
        touch(edge.src.as_str(), SemanticChangeAspect::Metadata);
        touch(edge.tgt.as_str(), SemanticChangeAspect::Metadata);
    }
    for span in structural
        .added_spans
        .iter()
        .chain(&structural.removed_spans)
    {
        touch(span, SemanticChangeAspect::Metadata);
    }
    for span in &structural.modified_spans {
        touch(&span.id, SemanticChangeAspect::Metadata);
        for (old, new) in span.left_change.iter().chain(span.right_change.iter()) {
            touch(old, SemanticChangeAspect::Metadata);
            touch(new, SemanticChangeAspect::Metadata);
        }
    }
    for (id, _, _) in &structural.nominal_changes {
        touch(id, SemanticChangeAspect::Metadata);
    }
    for id in structural
        .added_mergers
        .iter()
        .chain(&structural.removed_mergers)
        .chain(&structural.modified_mergers)
        .chain(&structural.added_defaults)
        .chain(&structural.removed_defaults)
        .chain(&structural.modified_defaults)
    {
        touch(id, SemanticChangeAspect::Metadata);
    }
    for id in structural
        .added_policies
        .iter()
        .chain(&structural.removed_policies)
        .chain(&structural.modified_policies)
    {
        touch(id, SemanticChangeAspect::Value);
    }
    for id in structural
        .added_hyper_edges
        .iter()
        .chain(&structural.removed_hyper_edges)
        .chain(
            structural
                .modified_hyper_edges
                .iter()
                .map(|change| &change.id),
        )
    {
        touch(id, SemanticChangeAspect::Relationship);
    }
    for (source, target) in structural
        .added_coercions
        .iter()
        .chain(&structural.removed_coercions)
        .chain(&structural.modified_coercions)
    {
        touch(source, SemanticChangeAspect::Relationship);
        touch(target, SemanticChangeAspect::Relationship);
    }

    let nodes = aspects
        .into_iter()
        .map(|(node_id, aspects)| SemanticNodeChange {
            kind: semantic_kind(old, new, &node_id),
            node_id,
            aspects,
        })
        .collect();
    SemanticDiff { structural, nodes }
}

/// A raw merge conflict indexed by every exact semantic node it touches.
#[derive(Clone, Debug)]
pub struct SemanticMergeConflict {
    /// Exact involved node identities, sorted and deduplicated.
    pub node_ids: Vec<String>,
    /// Musical families corresponding positionally to [`Self::node_ids`].
    pub node_kinds: Vec<SemanticNodeKind>,
    /// Lossless Panproto conflict.
    pub structural: MergeConflict,
}

/// Attribution for one exact node with its musical-semantic family retained.
#[derive(Clone, Debug)]
pub struct SemanticAttribution {
    /// Exact blamed schema node identity.
    pub node_id: String,
    /// Musical family of the blamed node at the requested revision.
    pub kind: SemanticNodeKind,
    /// Revision, author, message, and timestamp for node introduction.
    pub attribution: Attribution,
    /// Per-value attribution for every constraint attached to the node.
    pub values: Vec<SemanticValueAttribution>,
}

/// Blame result for one schema value attached to a semantic node.
#[derive(Clone, Debug)]
pub struct SemanticValueAttribution {
    /// Constraint/value sort.
    pub sort: String,
    /// Revision, author, message, and timestamp for that value.
    pub attribution: Attribution,
}

impl SemanticMergeConflict {
    pub(crate) fn new(conflict: &MergeConflict, merged: &Schema) -> Self {
        let mut node_ids = conflict_nodes(conflict);
        node_ids.sort();
        node_ids.dedup();
        let node_kinds = node_ids
            .iter()
            .map(|id| semantic_kind(merged, merged, id))
            .collect();
        Self {
            node_ids,
            node_kinds,
            structural: conflict.clone(),
        }
    }
}

fn semantic_kind(old: &Schema, new: &Schema, node_id: &str) -> SemanticNodeKind {
    let kind = new
        .vertices
        .get(node_id)
        .or_else(|| old.vertices.get(node_id))
        .map_or(node_id, |vertex| vertex.kind.as_str());
    classify_kind(kind)
}

pub(crate) fn semantic_kind_at(schema: &Schema, node_id: &str) -> SemanticNodeKind {
    semantic_kind(schema, schema, node_id)
}

fn classify_kind(kind: &str) -> SemanticNodeKind {
    let normalized = kind.to_ascii_lowercase();
    if contains_any(
        &normalized,
        &[
            "musical_diagram",
            "musical_region",
            "abstract_structure",
            "structural_value",
            "entity",
            "relation",
            "sonority",
            "voice",
        ],
    ) {
        SemanticNodeKind::AbstractStructure
    } else if normalized.contains("analysis") {
        SemanticNodeKind::Analysis
    } else if contains_any(
        &normalized,
        &[
            "realization_policy",
            "hard_constraint",
            "soft_policy",
            "tie_break",
        ],
    ) {
        SemanticNodeKind::RealizationPolicy
    } else if contains_any(&normalized, &["manual_override", "realization_anchor"]) {
        SemanticNodeKind::ManualOverride
    } else if contains_any(
        &normalized,
        &[
            "realization_result",
            "concrete_entity",
            "entity_assignment",
            "materialization",
        ],
    ) {
        SemanticNodeKind::ConcreteRealization
    } else if contains_any(
        &normalized,
        &["transform", "derivation_step", "derivation_node"],
    ) {
        SemanticNodeKind::TransformPath
    } else if normalized.contains("correspondence") {
        SemanticNodeKind::Correspondence
    } else if contains_any(
        &normalized,
        &[
            "package",
            "registry",
            "constructor",
            "component",
            "theory",
            "model",
        ],
    ) {
        SemanticNodeKind::Package
    } else if contains_any(
        &normalized,
        &["provenance", "source_reference", "source_span"],
    ) {
        SemanticNodeKind::Provenance
    } else {
        SemanticNodeKind::Other(kind.to_owned())
    }
}

fn contains_any(value: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| value.contains(needle))
}

#[allow(clippy::too_many_lines)]
fn conflict_nodes(conflict: &MergeConflict) -> Vec<String> {
    match conflict {
        MergeConflict::BothModifiedVertex { vertex_id, .. }
        | MergeConflict::BothAddedVertexDifferently { vertex_id, .. }
        | MergeConflict::DeleteModifyVertex { vertex_id, .. }
        | MergeConflict::BothModifiedConstraint { vertex_id, .. }
        | MergeConflict::BothAddedConstraintDifferently { vertex_id, .. }
        | MergeConflict::DeleteModifyConstraint { vertex_id, .. }
        | MergeConflict::BothModifiedNsid { vertex_id, .. }
        | MergeConflict::DeleteModifyNsid { vertex_id, .. }
        | MergeConflict::BothModifiedRequired { vertex_id }
        | MergeConflict::DeleteModifyRequired { vertex_id, .. }
        | MergeConflict::BothModifiedNominal { vertex_id, .. }
        | MergeConflict::BothModifiedMerger { vertex_id }
        | MergeConflict::BothAddedMergerDifferently { vertex_id }
        | MergeConflict::DeleteModifyMerger { vertex_id, .. }
        | MergeConflict::BothModifiedDefault { vertex_id }
        | MergeConflict::BothAddedDefaultDifferently { vertex_id }
        | MergeConflict::DeleteModifyDefault { vertex_id, .. } => vec![vertex_id.clone()],
        MergeConflict::DeleteModifyEdge { edge, .. }
        | MergeConflict::BothModifiedOrdering { edge, .. }
        | MergeConflict::BothModifiedUsageMode { edge, .. } => {
            vec![edge.src.to_string(), edge.tgt.to_string()]
        }
        MergeConflict::DeleteModifyHyperEdge { hyper_edge_id, .. }
        | MergeConflict::BothModifiedHyperEdge { hyper_edge_id }
        | MergeConflict::BothAddedHyperEdgeDifferently { hyper_edge_id } => {
            vec![hyper_edge_id.clone()]
        }
        MergeConflict::DeleteModifyVariant {
            variant_id,
            parent_vertex,
            ..
        }
        | MergeConflict::BothModifiedVariant {
            variant_id,
            parent_vertex,
            ..
        } => vec![parent_vertex.clone(), variant_id.clone()],
        MergeConflict::BothModifiedRecursionPoint {
            mu_id,
            ours_target,
            theirs_target,
        } => vec![mu_id.clone(), ours_target.clone(), theirs_target.clone()],
        MergeConflict::DeleteModifyRecursionPoint { mu_id, .. } => vec![mu_id.clone()],
        MergeConflict::BothModifiedSpan { span_id }
        | MergeConflict::DeleteModifySpan { span_id, .. }
        | MergeConflict::BothAddedSpanDifferently { span_id } => vec![span_id.clone()],
        MergeConflict::BothModifiedCoercion { key }
        | MergeConflict::BothAddedCoercionDifferently { key }
        | MergeConflict::DeleteModifyCoercion { key, .. } => vec![key.0.clone(), key.1.clone()],
        MergeConflict::BothModifiedPolicy { sort_name }
        | MergeConflict::BothAddedPolicyDifferently { sort_name }
        | MergeConflict::DeleteModifyPolicy { sort_name, .. } => vec![sort_name.clone()],
        _ => vec!["unknown-panproto-conflict".to_owned()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use panproto_gat::Name;
    use panproto_schema::{RecursionPoint, SchemaBuilder};

    fn schema(structure: &str, policy: &str) -> Schema {
        let protocol = neume_core::neume_core_protocol();
        SchemaBuilder::new(&protocol)
            .vertex("phrase", "musical_diagram", None)
            .unwrap()
            .constraint("phrase", "value", structure)
            .vertex("voicing-policy", "realization_policy", None)
            .unwrap()
            .constraint("voicing-policy", "value", policy)
            .build()
            .unwrap()
    }

    #[test]
    fn classifies_independent_structure_and_policy_edits() {
        let original = schema("A", "close");
        let changed = schema("B", "open");
        let diff = semantic_diff(&original, &changed);
        assert_eq!(
            diff.node("phrase").unwrap().kind,
            SemanticNodeKind::AbstractStructure
        );
        assert_eq!(
            diff.node("voicing-policy").unwrap().kind,
            SemanticNodeKind::RealizationPolicy
        );
        assert!(
            diff.node("phrase")
                .unwrap()
                .aspects
                .contains(&SemanticChangeAspect::Value)
        );
        assert_eq!(diff.structural.modified_constraints.len(), 2);
    }

    #[test]
    fn classifies_the_marker_and_target_of_an_added_recursion_point() {
        let protocol = neume_core::neume_core_protocol();
        let original = SchemaBuilder::new(&protocol)
            .vertex("mu", "musical_diagram", None)
            .unwrap()
            .vertex("body", "musical_diagram", None)
            .unwrap()
            .build()
            .unwrap();
        let mut changed = original.clone();
        changed.recursion_points.insert(
            Name::from("mu"),
            RecursionPoint {
                target_vertex: Name::from("body"),
            },
        );

        let diff = semantic_diff(&original, &changed);
        for node_id in ["mu", "body"] {
            assert!(
                diff.node(node_id)
                    .unwrap()
                    .aspects
                    .contains(&SemanticChangeAspect::Relationship),
                "{node_id} should be classified as part of the recursion relationship"
            );
        }
    }
}
