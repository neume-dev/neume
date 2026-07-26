//! Executable instance-query witnesses for every architecture-plan question.

use neume_olog::{
    competing_analysis_regions, explain_doubling, introducing_transform, operation_packages,
    realizing_entities,
};
use neume_realize::{
    AssignmentRole, CorrespondenceBranch, CorrespondenceRecord, DerivationStep, EntityAssignment,
    ExactCost, ExactQuantity, HardConstraint, HardConstraintKind, RealizationPolicy,
    RealizationRequest, RealizationRequestSpec, RealizationResult, SoftPolicyKind, SoftPolicyTerm,
    StructuralOperation, StructuralProvenance,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath, Entity, EntityId,
    EntityKey, EntityKind, ExtensionPayload, FiniteInterval, ModelContextRequirements, ModelRef,
    MusicalContext, MusicalDiagram, MusicalRegion, PackageRef, ProvenanceSource, RealizationKind,
    RegionSupport, SourceReference, TemporalContext, TheoryRef,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm, TransformTraceStep,
};

struct Fixture {
    request: RealizationRequest,
    result: RealizationResult,
    source: EntityId,
    targets: Vec<EntityId>,
    overlay: AnalysisOverlay,
}

fn context() -> MusicalContext {
    let theory = TheoryRef::new("fixture.theory", "1").unwrap();
    let model = ModelRef::new(
        &theory,
        "fixture.model",
        "1",
        ModelContextRequirements::new(),
    )
    .unwrap();
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(13),
    )
    .build()
    .unwrap()
}

fn diagram(
    context: &MusicalContext,
    prefix: &str,
    count: usize,
) -> (MusicalDiagram, Vec<EntityId>) {
    let mut builder = MusicalDiagram::builder(context);
    let mut ids = Vec::new();
    for index in 0..count {
        let entity = Entity::new(
            context,
            EntityKey::new(format!("{prefix}.{index}")).unwrap(),
            EntityKind::new("fixture.note").unwrap(),
            ExtensionPayload::new(),
        );
        ids.push(entity.id());
        builder.add_entity(entity).unwrap();
    }
    (builder.build().unwrap(), ids)
}

fn package(name: &str) -> PackageRef {
    PackageRef::new(name, "1").unwrap()
}

fn provenance(package_name: &str, operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        package(package_name),
        StructuralOperation::new(operation).unwrap(),
        [ProvenanceSource::whole(
            SourceReference::new("fixture.score").unwrap(),
        )],
        ExtensionPayload::new(),
    )
    .unwrap()
}

fn transform(context: &MusicalContext) -> TransformTerm {
    let sort = TransformSort::atom(TransformSortRef::new(
        package("fixture.transform"),
        context.model(),
        TransformSortName::new("sonority").unwrap(),
    ));
    TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("fixture.realize").unwrap(),
        ExtensionPayload::new(),
        None,
    )
    .unwrap()
}

fn analyses_and_request(
    context: &MusicalContext,
    abstract_diagram: &MusicalDiagram,
    source: EntityId,
) -> (AnalysisOverlay, RealizationRequest) {
    let region = MusicalRegion::new(
        abstract_diagram,
        RegionSupport::Interval(FiniteInterval::new(0, 960).unwrap()),
        [source],
        [],
    )
    .unwrap();
    let frame = AnalysisFrameRef::new("fixture.frame", "1").unwrap();
    let mut overlay = AnalysisOverlay::new(&region);
    for (kind, package_name, status) in [
        (
            "fixture.tonal",
            "tradition.tonal",
            AnalysisStatus::Prescriptive,
        ),
        (
            "fixture.set-class",
            "tradition.serial",
            AnalysisStatus::Descriptive,
        ),
    ] {
        let analysis = Analysis::new(
            context,
            &region,
            AnalysisSpec::new(
                frame.clone(),
                AnalysisKind::new(kind).unwrap(),
                ExtensionPayload::new(),
                AnalysisProvenance::new(
                    AnalysisMethod::new("fixture.method").unwrap(),
                    package(package_name),
                    [],
                    ExtensionPayload::new(),
                )
                .unwrap(),
                AnalysisAuthority::Authored,
                status,
            ),
        )
        .unwrap();
        overlay.add(analysis).unwrap();
    }
    let selected = overlay
        .analyses()
        .find(|analysis| analysis.status() == AnalysisStatus::Prescriptive)
        .unwrap();
    let analysis_request = overlay
        .select_for_realization(
            selected.id(),
            RealizationKind::new("fixture.keyboard").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();
    let request = RealizationRequest::new(
        analysis_request,
        RealizationRequestSpec::new(
            abstract_diagram.clone(),
            context.model().clone(),
            context.ensemble().clone(),
            transform(context),
            RealizationPolicy::new(
                [HardConstraint::new(
                    HardConstraintKind::new("fixture.playable").unwrap(),
                    ExtensionPayload::new(),
                )],
                [SoftPolicyTerm::new(
                    SoftPolicyKind::new("fixture.doubling").unwrap(),
                    ExactQuantity::new(3, 1).unwrap(),
                    ExtensionPayload::new(),
                )],
            )
            .unwrap(),
            DeterministicSeedPath::root(21),
            provenance("tradition.tonal", "construct"),
        ),
    )
    .unwrap();
    (overlay, request)
}

fn fixture() -> Fixture {
    let context = context();
    let (abstract_diagram, abstract_ids) = diagram(&context, "abstract", 1);
    let (concrete, targets) = diagram(&context, "concrete", 2);
    let source = abstract_ids[0];
    let (overlay, request) = analyses_and_request(&context, &abstract_diagram, source);
    let correspondence = CorrespondenceRecord::new(
        &abstract_diagram,
        &concrete,
        targets
            .iter()
            .map(|target| CorrespondenceBranch::new(source, *target, ExtensionPayload::new()))
            .collect::<Vec<_>>(),
        provenance("tradition.tonal", "double"),
    )
    .unwrap();
    let transform_trace = TransformTraceStep::new(
        request.id(),
        context.id(),
        request.transform().clone(),
        [source],
        targets.iter().copied(),
        package("tradition.tonal"),
        ExtensionPayload::new(),
    )
    .unwrap();
    let derivation = DerivationStep::new(
        request.id(),
        [],
        transform_trace.clone(),
        ExtensionPayload::new(),
        provenance("tradition.tonal", "construct"),
    )
    .unwrap();
    let traces = targets
        .iter()
        .map(|target| {
            neume_realize::ConcreteEntityTrace::new(
                *target,
                [source],
                correspondence.id(),
                derivation.id(),
                transform_trace.id(),
            )
            .unwrap()
        })
        .collect::<Vec<_>>();
    let assignments = targets
        .iter()
        .map(|target| {
            EntityAssignment::new(
                *target,
                AssignmentRole::new("fixture.voice").unwrap(),
                ExtensionPayload::new(),
            )
        })
        .collect::<Vec<_>>();
    let result = RealizationResult::new(
        &request,
        &abstract_diagram,
        concrete,
        correspondence,
        [derivation],
        traces,
        assignments,
        ExactCost::new(ExactQuantity::new(2, 1).unwrap()),
        [],
        provenance("tradition.tonal", "select"),
    )
    .unwrap();
    Fixture {
        request,
        result,
        source,
        targets,
        overlay,
    }
}

#[test]
fn correspondence_answers_which_notes_realize_a_member() {
    let fixture = fixture();
    assert_eq!(
        realizing_entities(&fixture.result, fixture.source),
        fixture.targets
    );
}

#[test]
fn trace_answers_which_transform_introduced_a_pitch() {
    let fixture = fixture();
    let trace = introducing_transform(&fixture.result, fixture.targets[0]).unwrap();
    assert_eq!(trace.package().key(), "tradition.tonal");
    assert_eq!(trace.input_entities(), &[fixture.source]);
    assert_eq!(trace.output_entities(), fixture.targets);
}

#[test]
fn overlay_query_finds_regions_with_competing_analyses() {
    let fixture = fixture();
    let overlays = [fixture.overlay];
    let competing = competing_analysis_regions(&overlays);
    assert_eq!(competing.len(), 1);
    assert_eq!(competing[0].analyses().len(), 2);
    let packages = competing[0]
        .analyses()
        .iter()
        .map(|analysis| analysis.provenance().package().key())
        .collect::<Vec<_>>();
    assert_eq!(packages, ["tradition.tonal", "tradition.serial"]);
}

#[test]
fn doubling_query_retains_policy_branches_derivation_and_provenance() {
    let fixture = fixture();
    let explanation = explain_doubling(&fixture.request, &fixture.result, fixture.source)
        .unwrap()
        .unwrap();
    assert_eq!(explanation.targets(), fixture.targets);
    assert_eq!(explanation.policy().hard_constraints().len(), 1);
    assert_eq!(explanation.policy().soft_terms().len(), 1);
    assert_eq!(explanation.branches().len(), 2);
    assert_eq!(explanation.derivations().len(), 1);
    assert_eq!(explanation.provenance().operation().as_str(), "double");
}

#[test]
fn operation_query_answers_which_package_supplied_a_constructor() {
    let fixture = fixture();
    let packages = operation_packages(&fixture.result, "construct");
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].key(), "tradition.tonal");
}
