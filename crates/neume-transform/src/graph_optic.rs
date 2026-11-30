//! Executable optic adapter for canonical structural graph views.

use neume_cat::registration::StableKey;
use neume_structure::{
    GraphViewComplement, GraphViewDocument, ModelContextRequirements, ModelRef, PackageRef,
    StructuralGraphProjection, TheoryRef,
};

use crate::{
    FocusDeclaration, FocusName, StructuralOptic, TransformSort, TransformSortName,
    TransformSortRef,
};

/// Lawful executable adapter over schema-level graph split/rebuild carriers.
#[derive(Clone, Debug)]
pub struct StructuralGraphOptic {
    declaration: FocusDeclaration,
}

impl StructuralGraphOptic {
    /// Construct the stable generic structural-graph optic.
    #[must_use]
    pub fn new() -> Self {
        Self {
            declaration: FocusDeclaration::new(
                FocusName::new("neume.structure.focus.graph_projection")
                    .expect("built-in focus name is valid"),
                StableKey::new("neume.structure.model.graph_views.v1")
                    .expect("built-in graph-view model key is valid"),
                graph_sort("structural_graph_projection"),
                graph_sort("graph_view_complement"),
            ),
        }
    }
}

impl Default for StructuralGraphOptic {
    fn default() -> Self {
        Self::new()
    }
}

impl StructuralOptic<GraphViewDocument, StructuralGraphProjection, GraphViewComplement>
    for StructuralGraphOptic
{
    fn declaration(&self) -> &FocusDeclaration {
        &self.declaration
    }

    fn decompose(
        &self,
        whole: &GraphViewDocument,
    ) -> Result<(StructuralGraphProjection, GraphViewComplement), String> {
        Ok(whole.decompose())
    }

    fn rebuild(
        &self,
        focus: StructuralGraphProjection,
        complement: GraphViewComplement,
    ) -> Result<GraphViewDocument, String> {
        GraphViewDocument::rebuild(focus, complement).map_err(|error| error.to_string())
    }
}

fn graph_sort(local_name: &str) -> TransformSort {
    let theory = TheoryRef::new("neume.structure.theory.graph_views", "1")
        .expect("built-in graph-view theory identity is valid");
    let model = ModelRef::new(
        &theory,
        "neume.structure.model.graph_views",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("built-in graph-view model identity is valid");
    TransformSort::atom(TransformSortRef::new(
        PackageRef::new("org.neume.structure", "1.0.0")
            .expect("built-in structure package identity is valid"),
        &model,
        TransformSortName::new(local_name).expect("built-in graph-view sort is valid"),
    ))
}
