//! Unified olog projection for Neume's generalized structural schemas.

use std::collections::BTreeMap;

use neume_panproto::{
    analysis_schema, context_schema, diagram_schema, identity_schema, package_schema,
    realization_schema, region_schema, transform_schema,
};
use panproto_gat::Name;
use panproto_schema::{Schema, SchemaError};

use crate::{Olog, OlogError};

type SchemaFactory = fn() -> Result<Schema, SchemaError>;

const SCHEMAS: &[(&str, SchemaFactory)] = &[
    ("identity", identity_schema),
    ("context", context_schema),
    ("diagram", diagram_schema),
    ("region", region_schema),
    ("analysis", analysis_schema),
    ("transform", transform_schema),
    ("realization", realization_schema),
    ("package", package_schema),
];

/// Failure building or unifying the generalized architecture olog.
#[derive(Debug, thiserror::Error)]
pub enum ArchitectureOlogError {
    /// One canonical Panproto schema did not build.
    #[error("could not build {family} schema: {source}")]
    Schema {
        /// Structural family.
        family: &'static str,
        /// Panproto diagnostic.
        source: SchemaError,
    },
    /// Structurally shared concept names disagreed on their kind.
    #[error(transparent)]
    Olog(#[from] OlogError),
}

/// Named schema-level relationship query.
///
/// These queries describe available traversal routes. They do not substitute
/// for instance-level identity queries over a concrete realization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchitectureQuery {
    /// Context to its selected model.
    ContextToModel,
    /// Analysis to its structural provenance.
    AnalysisToProvenance,
    /// Persisted transform step to its package.
    TransformStepToPackage,
    /// Realization result to its correspondence.
    RealizationToCorrespondence,
    /// Realization result to its structural provenance.
    RealizationToProvenance,
    /// Registry projection to an installed package projection.
    RegistryToPackage,
}

impl ArchitectureQuery {
    const fn endpoints(self) -> (&'static str, &'static str) {
        match self {
            Self::ContextToModel => ("musical_context", "musical_context.model"),
            Self::AnalysisToProvenance => ("analysis", "analysis_spec.provenance"),
            Self::TransformStepToPackage => {
                ("transform_trace_step", "transform_trace_step.package")
            }
            Self::RealizationToCorrespondence => ("realization_result", "correspondence_record"),
            Self::RealizationToProvenance => ("realization_result", "structural_provenance"),
            Self::RegistryToPackage => ("registry_projection", "package_projection"),
        }
    }
}

/// Build the structural union of every generalized Panproto schema.
///
/// Shared concepts unify only when their schema kind agrees. A coincident
/// spelling with a different kind is not a shared concept: the incoming
/// carrier is qualified by its schema family before union. No path equations,
/// categorical composition, or instance data are manufactured.
pub fn architecture_olog() -> Result<Olog, ArchitectureOlogError> {
    let mut olog = Olog::empty();
    for (family, factory) in SCHEMAS {
        let schema =
            factory().map_err(|source| ArchitectureOlogError::Schema { family, source })?;
        let renames = schema
            .vertices
            .iter()
            .filter_map(|(id, vertex)| {
                olog.schema()
                    .vertices
                    .get(id)
                    .filter(|existing| existing.kind != vertex.kind)
                    .map(|_| (id.clone(), Name::from(format!("{family}.{}", id.as_str()))))
            })
            .collect::<BTreeMap<_, _>>();
        let projected = Olog::from_schema(schema).rename(&renames)?;
        olog = olog.union(projected)?;
    }
    Ok(olog)
}

/// Execute one named architecture relationship query.
///
/// The returned path includes both endpoint concepts. `None` means the
/// canonical schemas no longer provide the required traversal route.
pub fn architecture_query_path(olog: &Olog, query: ArchitectureQuery) -> Option<Vec<Name>> {
    let (source, target) = query.endpoints();
    olog.shortest_directed_path(source, target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generalized_families_form_one_traversable_presentation() {
        let olog = architecture_olog().unwrap();
        for concept in [
            "theory_ref",
            "model_ref",
            "musical_context",
            "musical_diagram",
            "musical_region",
            "analysis",
            "transform_term",
            "transform_trace_step",
            "realization_result",
            "correspondence_record",
            "structural_provenance",
            "package_projection",
        ] {
            assert!(olog.contains_concept(concept), "missing {concept}");
        }
    }

    #[test]
    fn named_architecture_queries_have_executable_schema_paths() {
        let olog = architecture_olog().unwrap();
        for query in [
            ArchitectureQuery::ContextToModel,
            ArchitectureQuery::AnalysisToProvenance,
            ArchitectureQuery::TransformStepToPackage,
            ArchitectureQuery::RealizationToCorrespondence,
            ArchitectureQuery::RealizationToProvenance,
            ArchitectureQuery::RegistryToPackage,
        ] {
            let (source, target) = query.endpoints();
            let path = architecture_query_path(&olog, query)
                .unwrap_or_else(|| panic!("missing path for {query:?}"));
            assert_eq!(path.first().unwrap().as_str(), source);
            assert_eq!(path.last().unwrap().as_str(), target);
        }
    }

    #[test]
    fn package_projection_is_reachable_without_panproto_test_cycle() {
        let olog = architecture_olog().unwrap();
        let rooted = olog.rooted_at("registry_projection").unwrap();
        for concept in [
            "registry_projection",
            "package_projection",
            "component_projection",
            "model_dependency_projection",
            "model_projection",
            "model_evidence_fingerprint",
        ] {
            assert!(rooted.contains_concept(concept), "missing {concept}");
        }
    }
}
