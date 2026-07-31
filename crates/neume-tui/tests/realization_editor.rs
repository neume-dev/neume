//! Ranked audition and provenance-bearing manual-anchor regressions.

use std::cell::RefCell;

use neume_realize::{
    LiveRealizationError, ManualAnchorEvidence, RealizationAnchor, RealizationPolicy,
    RealizationRequest, RealizationRequestSpec, StructuralOperation, StructuralProvenance,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath, DiagramId, Entity,
    EntityId, EntityKey, EntityKind, ExtensionPayload, FiniteInterval, ModelContextRequirements,
    ModelRef, MusicalContext, MusicalDiagram, MusicalRegion, PackageRef, ProvenanceSource,
    RealizationId, RealizationKind, RegionSupport, SourceReference, TemporalContext, TheoryRef,
};
use neume_transform::{TransformSort, TransformSortName, TransformSortRef, TransformTerm};
use neume_tui::realization_editor::{
    FutureRealizationControl, RealizationEditorError, RealizationEditorState,
};

fn id<T>(bytes: &[u8]) -> T
where
    T: FromCanonical,
{
    T::from_canonical(bytes)
}

trait FromCanonical {
    fn from_canonical(bytes: &[u8]) -> Self;
}

impl FromCanonical for RealizationId {
    fn from_canonical(bytes: &[u8]) -> Self {
        Self::from_canonical_slice(bytes)
    }
}

impl FromCanonical for DiagramId {
    fn from_canonical(bytes: &[u8]) -> Self {
        Self::from_canonical_slice(bytes)
    }
}

impl FromCanonical for EntityId {
    fn from_canonical(bytes: &[u8]) -> Self {
        Self::from_canonical_slice(bytes)
    }
}

fn provenance(operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new("fixture.editor", "1").unwrap(),
        StructuralOperation::new(operation).unwrap(),
        [ProvenanceSource::whole(
            SourceReference::new("fixture.score").unwrap(),
        )],
        ExtensionPayload::new(),
    )
    .unwrap()
}

fn request() -> (RealizationRequest, EntityId) {
    let theory = TheoryRef::new("fixture.editor", "1").unwrap();
    let model = ModelRef::new(
        &theory,
        "fixture.editor",
        "1",
        ModelContextRequirements::new(),
    )
    .unwrap();
    let context = MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(19),
    )
    .build()
    .unwrap();
    let entity = Entity::new(
        &context,
        EntityKey::new("fixture.voice").unwrap(),
        EntityKind::new("fixture.material").unwrap(),
        ExtensionPayload::new(),
    );
    let entity_id = entity.id();
    let mut builder = MusicalDiagram::builder(&context);
    builder.add_entity(entity).unwrap();
    let diagram = builder.build().unwrap();
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, 960).unwrap()),
        [entity_id],
        [],
    )
    .unwrap();
    let analysis = Analysis::new(
        &context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("fixture.frame", "1").unwrap(),
            AnalysisKind::new("fixture.analysis").unwrap(),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("fixture.authored").unwrap(),
                PackageRef::new("fixture.editor", "1").unwrap(),
                [],
                ExtensionPayload::new(),
            )
            .unwrap(),
            AnalysisAuthority::Authored,
            AnalysisStatus::Prescriptive,
        ),
    )
    .unwrap();
    let analysis_id = analysis.id();
    let mut overlay = AnalysisOverlay::new(&region);
    overlay.add(analysis).unwrap();
    let selected = overlay
        .select_for_realization(
            analysis_id,
            RealizationKind::new("fixture.realize").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new("fixture.editor", "1").unwrap(),
        context.model(),
        TransformSortName::new("material").unwrap(),
    ));
    let request = RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            diagram,
            context.model().clone(),
            context.ensemble().clone(),
            TransformTerm::identity(sort),
            RealizationPolicy::new([], []).unwrap(),
            DeterministicSeedPath::root(23),
            provenance("request"),
        ),
    )
    .unwrap();
    (request, entity_id)
}

#[derive(Default)]
struct FakeControl {
    frozen: usize,
    replacements: RefCell<Vec<(usize, Vec<RealizationRequest>)>>,
}

impl FutureRealizationControl for FakeControl {
    fn frozen_prefix(&self) -> usize {
        self.frozen
    }

    fn replace_future(
        &self,
        from_position: usize,
        replacement: Vec<RealizationRequest>,
    ) -> Result<(), LiveRealizationError> {
        self.replacements
            .borrow_mut()
            .push((from_position, replacement));
        Ok(())
    }
}

#[test]
fn manual_anchor_is_added_to_request_and_only_unfrozen_suffix_is_replaced() {
    let (request, abstract_entity) = request();
    let concrete_entity = id(b"concrete.voice");
    let anchor_provenance = provenance("manual-pin");
    let manual = ManualAnchorEvidence::new(
        3,
        RealizationAnchor::new(abstract_entity, concrete_entity),
        anchor_provenance.clone(),
    );
    let control = FakeControl {
        frozen: 3,
        ..FakeControl::default()
    };
    let mut editor = RealizationEditorState::default();

    editor
        .pin_and_reoptimize(&control, manual, vec![request])
        .unwrap();

    let replacements = control.replacements.borrow();
    assert_eq!(replacements.len(), 1);
    assert_eq!(replacements[0].0, 3);
    assert_eq!(
        replacements[0].1[0].anchors(),
        [RealizationAnchor::new(abstract_entity, concrete_entity)]
    );
    assert_eq!(editor.manual_anchors()[0].provenance(), &anchor_provenance);
}

#[test]
fn manual_anchor_cannot_rewrite_the_committed_prefix() {
    let control = FakeControl {
        frozen: 4,
        ..FakeControl::default()
    };
    let manual = ManualAnchorEvidence::new(
        3,
        RealizationAnchor::new(id(b"abstract"), id(b"concrete")),
        provenance("manual-pin"),
    );
    let mut editor = RealizationEditorState::default();
    let error = editor
        .pin_and_reoptimize(&control, manual, Vec::new())
        .unwrap_err();

    assert_eq!(
        error,
        RealizationEditorError::Live(LiveRealizationError::EditBehindFreeze {
            requested: 3,
            frozen_prefix: 4,
        })
    );
    assert!(control.replacements.borrow().is_empty());
    assert!(editor.manual_anchors().is_empty());
}
