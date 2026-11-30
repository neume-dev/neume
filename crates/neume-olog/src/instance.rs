//! Identity-preserving queries over concrete structural carriers.

use std::collections::BTreeMap;

use neume_hierarchy::{SharedHierarchyDag, SharedHierarchyNode};
use neume_realize::{
    CorrespondenceBranch, DerivationStep, RealizationPolicy, RealizationRequest, RealizationResult,
    StructuralProvenance,
};
use neume_structure::{Analysis, AnalysisOverlay, EntityId, PackageRef, RegionId};
use neume_transform::TransformTraceStep;
use panproto_schema::{Protocol, SchemaBuilder, SchemaError};

use crate::Olog;

/// Project a shared analytical hierarchy into an identity-preserving olog.
///
/// Every DAG node becomes exactly one concept vertex. Ordered parent-to-child
/// relations refer to those vertices, so a shared node has multiple incoming
/// edges without being duplicated.
///
/// # Errors
///
/// Returns [`SchemaError`] if a node identity cannot be represented by the
/// Panproto schema builder.
pub fn hierarchy_dag_olog<E>(
    hierarchy: &SharedHierarchyDag<E>,
) -> std::result::Result<Olog, SchemaError> {
    let protocol = Protocol {
        name: "neume_hierarchy_instance".to_owned(),
        schema_theory: "ThNeumeHierarchyInstance".to_owned(),
        instance_theory: "ThNeumeHierarchyOlog".to_owned(),
        ..Protocol::default()
    };
    let mut builder = SchemaBuilder::new(&protocol)
        .entry("hierarchy.roots")
        .vertex("hierarchy.roots", "root_set", None)?;

    for (id, node) in hierarchy.nodes() {
        let vertex = format!("hierarchy.node.{}", id.as_str());
        let kind = match node {
            SharedHierarchyNode::Leaf(_) => "event",
            SharedHierarchyNode::Node { .. } => "analysis",
        };
        builder = builder.vertex(&vertex, kind, None)?;
    }
    for (index, root) in hierarchy.roots().iter().enumerate() {
        builder = builder.edge(
            "hierarchy.roots",
            &format!("hierarchy.node.{}", root.as_str()),
            "root",
            Some(&format!("root:{index}")),
        )?;
    }
    for (id, node) in hierarchy.nodes() {
        let SharedHierarchyNode::Node { children, .. } = node else {
            continue;
        };
        let parent = format!("hierarchy.node.{}", id.as_str());
        for (index, child) in children.iter().enumerate() {
            builder = builder.edge(
                &parent,
                &format!("hierarchy.node.{}", child.as_str()),
                "child",
                Some(&format!("child:{index}")),
            )?;
        }
    }
    builder.build().map(Olog::from_schema)
}

/// A region with more than one distinct attached interpretation.
#[derive(Debug)]
pub struct CompetingAnalysisRegion<'a> {
    region_id: RegionId,
    analyses: Vec<&'a Analysis>,
}

impl<'a> CompetingAnalysisRegion<'a> {
    /// Return the immutable subject region.
    #[must_use]
    pub const fn region_id(&self) -> RegionId {
        self.region_id
    }

    /// Return the competing analyses in stable identity order.
    #[must_use]
    pub fn analyses(&self) -> &[&'a Analysis] {
        &self.analyses
    }
}

/// Complete structural evidence for a one-to-many realization branch.
#[derive(Debug)]
pub struct DoublingExplanation<'a> {
    source: EntityId,
    targets: Vec<EntityId>,
    policy: &'a RealizationPolicy,
    branches: Vec<&'a CorrespondenceBranch>,
    derivations: Vec<&'a DerivationStep>,
    provenance: &'a StructuralProvenance,
}

impl<'a> DoublingExplanation<'a> {
    /// Return the abstract entity that was realized more than once.
    #[must_use]
    pub const fn source(&self) -> EntityId {
        self.source
    }

    /// Return its concrete realizations in stable identity order.
    #[must_use]
    pub fn targets(&self) -> &[EntityId] {
        &self.targets
    }

    /// Return the exact policy under which the result was selected.
    #[must_use]
    pub const fn policy(&self) -> &'a RealizationPolicy {
        self.policy
    }

    /// Return the correspondence branches, including package-defined evidence.
    #[must_use]
    pub fn branches(&self) -> &[&'a CorrespondenceBranch] {
        &self.branches
    }

    /// Return derivation nodes responsible for the concrete targets.
    #[must_use]
    pub fn derivations(&self) -> &[&'a DerivationStep] {
        &self.derivations
    }

    /// Return provenance for the selected correspondence.
    #[must_use]
    pub const fn provenance(&self) -> &'a StructuralProvenance {
        self.provenance
    }
}

/// Failure to relate two otherwise valid structural carriers.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InstanceQueryError {
    /// The result was produced for a different realization request.
    #[error("result request {result} does not match supplied request {request}")]
    RequestMismatch {
        /// Supplied request identity.
        request: String,
        /// Result's request identity.
        result: String,
    },
}

/// Return every concrete entity related to one abstract entity.
///
/// This follows the canonical correspondence rather than comparing pitch,
/// onset, notation, or any other display-level coincidence.
#[must_use]
pub fn realizing_entities(result: &RealizationResult, source: EntityId) -> Vec<EntityId> {
    result
        .correspondence()
        .branches()
        .iter()
        .filter(|branch| branch.source() == source)
        .map(CorrespondenceBranch::target)
        .collect()
}

/// Return the persisted transform trace that introduced a concrete entity.
///
/// The trace lookup follows `ConcreteEntityTrace::transform_step_id` into the
/// immutable derivation graph. Missing entities produce `None`.
#[must_use]
pub fn introducing_transform(
    result: &RealizationResult,
    concrete: EntityId,
) -> Option<&TransformTraceStep> {
    let transform_step = result
        .traces()
        .iter()
        .find(|trace| trace.concrete_entity_id() == concrete)?
        .transform_step_id();
    result
        .derivation()
        .iter()
        .map(DerivationStep::trace)
        .find(|trace| trace.id() == transform_step)
}

/// Group regions that carry more than one distinct analysis.
///
/// Several overlay slices for the same region are combined by stable analysis
/// identity, which makes the query useful across package-owned overlays.
#[must_use]
pub fn competing_analysis_regions(
    overlays: &[AnalysisOverlay],
) -> Vec<CompetingAnalysisRegion<'_>> {
    let mut grouped = BTreeMap::<RegionId, Vec<&Analysis>>::new();
    for overlay in overlays {
        grouped
            .entry(overlay.region_id())
            .or_default()
            .extend(overlay.analyses());
    }
    grouped
        .into_iter()
        .filter_map(|(region_id, mut analyses)| {
            analyses.sort_by_key(|analysis| analysis.id());
            analyses.dedup_by_key(|analysis| analysis.id());
            (analyses.len() > 1).then_some(CompetingAnalysisRegion {
                region_id,
                analyses,
            })
        })
        .collect()
}

/// Explain a selected doubling without guessing a package-specific cause.
///
/// The answer retains the complete policy, branch evidence, derivation nodes,
/// and correspondence provenance. A package may identify a more specific
/// policy term in its typed branch or derivation evidence; this generic query
/// does not infer one from pitch coincidence.
pub fn explain_doubling<'a>(
    request: &'a RealizationRequest,
    result: &'a RealizationResult,
    source: EntityId,
) -> Result<Option<DoublingExplanation<'a>>, InstanceQueryError> {
    if request.id() != result.request_id() {
        return Err(InstanceQueryError::RequestMismatch {
            request: request.id().to_string(),
            result: result.request_id().to_string(),
        });
    }
    let branches = result
        .correspondence()
        .branches()
        .iter()
        .filter(|branch| branch.source() == source)
        .collect::<Vec<_>>();
    if branches.len() < 2 {
        return Ok(None);
    }
    let targets = branches
        .iter()
        .map(|branch| branch.target())
        .collect::<Vec<_>>();
    let derivations = result
        .derivation()
        .iter()
        .filter(|step| {
            result.traces().iter().any(|trace| {
                targets.contains(&trace.concrete_entity_id())
                    && trace.derivation_node_id() == step.id()
            })
        })
        .collect();
    Ok(Some(DoublingExplanation {
        source,
        targets,
        policy: request.policy(),
        branches,
        derivations,
        provenance: result.correspondence().provenance(),
    }))
}

/// Return packages attributed to a named structural operation.
///
/// Result, correspondence, and derivation provenance are searched. Duplicate
/// package references are collapsed without erasing their exact versions.
#[must_use]
pub fn operation_packages<'a>(
    result: &'a RealizationResult,
    operation: &str,
) -> Vec<&'a PackageRef> {
    let provenance = std::iter::once(result.provenance())
        .chain(std::iter::once(result.correspondence().provenance()))
        .chain(result.derivation().iter().map(DerivationStep::provenance));
    let mut packages = Vec::new();
    for attribution in provenance.filter(|entry| entry.operation().as_str() == operation) {
        if !packages.contains(&attribution.package()) {
            packages.push(attribution.package());
        }
    }
    packages
}
