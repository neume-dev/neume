//! End-to-end `neume inspect` regressions over canonical structural carriers.

use std::collections::{BTreeMap, BTreeSet};

use assert_cmd::Command;
use neume_realize::{
    AssignmentRole, BoundedCandidateGenerator, CandidateGeneratorName, CandidateGeneratorRegistry,
    CardinalityEvent, CardinalityOperation, ConstraintViolation, CorrespondenceBranch,
    CorrespondenceRecord, DerivationStep, EntityAssignment, ExactCost, ExactQuantity,
    GeneratedCandidate, GeneratedLayer, HardConstraint, HardConstraintEvaluator,
    HardConstraintKind, HardConstraintRegistry, RealizationEngine, RealizationPolicy,
    RealizationRequest, RealizationRequestSpec, RealizationResult, SoftPolicyEvaluator,
    SoftPolicyKind, SoftPolicyRegistry, SoftPolicyTerm, StructuralOperation, StructuralProvenance,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath, DiagramId, Entity,
    EntityId, EntityKey, EntityKind, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionText,
    ExtensionValue, FiniteInterval, ModelContextRequirements, ModelRef, MusicalContext,
    MusicalDiagram, MusicalRegion, PackageRef, ProvenanceSource, RealizationKind, RegionSupport,
    SourceReference, TemporalContext, TheoryRef,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm, TransformTraceStep,
};
use predicates::prelude::*;
use serde::Serialize;

struct Fixture {
    abstract_diagram: MusicalDiagram,
    analysis: Analysis,
    request: RealizationRequest,
    candidate: GeneratedCandidate,
    search: neume_realize::RealizationSearchResult,
    result: RealizationResult,
    abstract_entity: EntityId,
    concrete_entity: EntityId,
}

fn context(theory_key: &str, model_key: &str, seed: u64) -> MusicalContext {
    let theory = TheoryRef::new(theory_key, "1").unwrap();
    let model = ModelRef::new(&theory, model_key, "1", ModelContextRequirements::new()).unwrap();
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(seed),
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
            EntityKind::new("fixture.structural-component").unwrap(),
            ExtensionPayload::from_fields([ExtensionField::new(
                ExtensionKey::new("ordinal").unwrap(),
                ExtensionValue::Integer(index as i64),
            )])
            .unwrap(),
        );
        ids.push(entity.id());
        builder.add_entity(entity).unwrap();
    }
    (builder.build().unwrap(), ids)
}

fn provenance(operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new("fixture.inspect", "1").unwrap(),
        StructuralOperation::new(operation).unwrap(),
        [ProvenanceSource::whole(
            SourceReference::new("fixture.score").unwrap(),
        )],
        ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new("decision").unwrap(),
            ExtensionValue::Text(ExtensionText::new(operation).unwrap()),
        )])
        .unwrap(),
    )
    .unwrap()
}

fn transform(context: &MusicalContext, operation: &str) -> TransformTerm {
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new("fixture.inspect", "1").unwrap(),
        context.model(),
        TransformSortName::new("material").unwrap(),
    ));
    TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new(operation).unwrap(),
        ExtensionPayload::new(),
        None,
    )
    .unwrap()
}

fn analysis_and_request(
    abstract_context: &MusicalContext,
    target_context: &MusicalContext,
    abstract_diagram: &MusicalDiagram,
    abstract_entity: EntityId,
) -> (Analysis, RealizationRequest) {
    let region = MusicalRegion::new(
        abstract_diagram,
        RegionSupport::Interval(FiniteInterval::new(0, 960).unwrap()),
        [abstract_entity],
        [],
    )
    .unwrap();
    let analysis = Analysis::new(
        abstract_context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("fixture.frame", "1").unwrap(),
            AnalysisKind::new("fixture.high-level-structure").unwrap(),
            ExtensionPayload::from_fields([ExtensionField::new(
                ExtensionKey::new("role").unwrap(),
                ExtensionValue::Text(ExtensionText::new("structural arrival").unwrap()),
            )])
            .unwrap(),
            AnalysisProvenance::new(
                AnalysisMethod::new("fixture.authored").unwrap(),
                PackageRef::new("fixture.inspect", "1").unwrap(),
                [ProvenanceSource::whole(
                    SourceReference::new("fixture.score").unwrap(),
                )],
                ExtensionPayload::new(),
            )
            .unwrap(),
            AnalysisAuthority::Authored,
            AnalysisStatus::Prescriptive,
        ),
    )
    .unwrap();
    let mut overlay = AnalysisOverlay::new(&region);
    overlay.add(analysis.clone()).unwrap();
    let selected = overlay
        .select_for_realization(
            analysis.id(),
            RealizationKind::new("fixture.realize").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();
    let request = RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            abstract_diagram.clone(),
            target_context.model().clone(),
            target_context.ensemble().clone(),
            transform(abstract_context, "fixture.primary-substitution"),
            RealizationPolicy::new(
                vec![HardConstraint::new(
                    HardConstraintKind::new("playable").unwrap(),
                    ExtensionPayload::new(),
                )],
                vec![
                    SoftPolicyTerm::new(
                        SoftPolicyKind::new("spacing").unwrap(),
                        ExactQuantity::new(1, 2).unwrap(),
                        ExtensionPayload::new(),
                    ),
                    SoftPolicyTerm::new(
                        SoftPolicyKind::new("motion").unwrap(),
                        ExactQuantity::new(1, 1).unwrap(),
                        ExtensionPayload::new(),
                    ),
                ],
            )
            .unwrap()
            .with_tie_break_order(vec![SoftPolicyKind::new("motion").unwrap()])
            .unwrap(),
            DeterministicSeedPath::root(19),
            provenance("request"),
        ),
    )
    .unwrap();
    (analysis, request)
}

fn correspondence(
    source: &MusicalDiagram,
    target: &MusicalDiagram,
    pairs: &[(EntityId, EntityId)],
) -> CorrespondenceRecord {
    CorrespondenceRecord::new(
        source,
        target,
        pairs
            .iter()
            .map(|(source, target)| {
                CorrespondenceBranch::new(*source, *target, ExtensionPayload::new())
            })
            .collect::<Vec<_>>(),
        provenance("correspond"),
    )
    .unwrap()
}

fn candidate(
    request: &RealizationRequest,
    concrete: &MusicalDiagram,
    pairs: &[(EntityId, EntityId)],
    cardinality: Vec<CardinalityEvent>,
    decision: &str,
) -> GeneratedCandidate {
    GeneratedCandidate::new(
        request,
        CandidateGeneratorName::new("fixture.global-generator").unwrap(),
        concrete.clone(),
        correspondence(request.abstract_material(), concrete, pairs),
        concrete
            .entities()
            .map(|entity| {
                EntityAssignment::new(
                    entity.id(),
                    AssignmentRole::new("fixture.register").unwrap(),
                    ExtensionPayload::from_fields([ExtensionField::new(
                        ExtensionKey::new("value").unwrap(),
                        ExtensionValue::Integer(4),
                    )])
                    .unwrap(),
                )
            })
            .collect(),
        Vec::new(),
        cardinality,
        ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new("decision").unwrap(),
            ExtensionValue::Text(ExtensionText::new(decision).unwrap()),
        )])
        .unwrap(),
    )
    .unwrap()
}

#[derive(Clone)]
struct FixtureCosts(BTreeMap<DiagramId, u64>);

impl SoftPolicyEvaluator for FixtureCosts {
    fn local_cost(
        &self,
        _request: &RealizationRequest,
        term: &SoftPolicyTerm,
        candidate: &GeneratedCandidate,
    ) -> Result<ExactCost, neume_realize::RealizationError> {
        let base = self.0[&candidate.concrete().id()];
        let raw = if term.kind().as_str() == "spacing" {
            base
        } else {
            0
        };
        Ok(ExactCost::new(ExactQuantity::new(raw, 1).unwrap()))
    }

    fn transition_cost(
        &self,
        _request: &RealizationRequest,
        _term: &SoftPolicyTerm,
        _preceding: &GeneratedCandidate,
        _candidate: &GeneratedCandidate,
        _transition: &neume_realize::CandidateTransition,
    ) -> Result<ExactCost, neume_realize::RealizationError> {
        Ok(ExactCost::zero())
    }
}

struct RejectDiagrams(BTreeSet<DiagramId>);

impl HardConstraintEvaluator for RejectDiagrams {
    fn evaluate(
        &self,
        _request: &RealizationRequest,
        constraint: &HardConstraint,
        candidate: &GeneratedCandidate,
    ) -> Result<Vec<ConstraintViolation>, neume_realize::RealizationError> {
        if !self.0.contains(&candidate.concrete().id()) {
            return Ok(Vec::new());
        }
        Ok(vec![ConstraintViolation::new(
            constraint.kind().clone(),
            candidate
                .concrete()
                .entities()
                .map(neume_structure::Entity::id)
                .collect::<Vec<_>>(),
            ExtensionPayload::from_fields([ExtensionField::new(
                ExtensionKey::new("reason").unwrap(),
                ExtensionValue::Text(ExtensionText::new("outside capability").unwrap()),
            )])
            .unwrap(),
        )?])
    }
}

fn fixture() -> Fixture {
    let abstract_context = context("fixture.theory", "fixture.abstract", 1);
    let target_context = context("fixture.theory", "fixture.concrete", 2);
    let (abstract_diagram, abstract_ids) = diagram(&abstract_context, "abstract", 1);
    let abstract_entity = abstract_ids[0];
    let (analysis, request) = analysis_and_request(
        &abstract_context,
        &target_context,
        &abstract_diagram,
        abstract_ids[0],
    );
    let (chosen_diagram, chosen_ids) = diagram(&target_context, "chosen", 2);
    let (rejected_diagram, rejected_ids) = diagram(&target_context, "rejected", 1);
    let chosen = candidate(
        &request,
        &chosen_diagram,
        &[
            (abstract_ids[0], chosen_ids[0]),
            (abstract_ids[0], chosen_ids[1]),
        ],
        vec![
            CardinalityEvent::new(
                CardinalityOperation::Doubling,
                [abstract_ids[0]],
                chosen_ids.clone(),
            )
            .unwrap(),
        ],
        "retain both structural voices",
    );
    let rejected = candidate(
        &request,
        &rejected_diagram,
        &[(abstract_ids[0], rejected_ids[0])],
        Vec::new(),
        "discarded alternative",
    );
    let costs = FixtureCosts(BTreeMap::from([
        (chosen_diagram.id(), 3),
        (rejected_diagram.id(), 1),
    ]));
    let mut generators = CandidateGeneratorRegistry::new();
    generators
        .register(
            BoundedCandidateGenerator::new(
                CandidateGeneratorName::new("fixture.global-generator").unwrap(),
                4,
                vec![GeneratedLayer::new(vec![chosen.clone(), rejected], Vec::new()).unwrap()],
            )
            .unwrap(),
        )
        .unwrap();
    let mut hard = HardConstraintRegistry::new();
    hard.register(
        HardConstraintKind::new("playable").unwrap(),
        RejectDiagrams(BTreeSet::from([rejected_diagram.id()])),
    )
    .unwrap();
    let mut soft = SoftPolicyRegistry::new();
    soft.register(SoftPolicyKind::new("spacing").unwrap(), costs.clone())
        .unwrap();
    soft.register(SoftPolicyKind::new("motion").unwrap(), costs)
        .unwrap();
    let search = RealizationEngine::new(generators, hard, soft)
        .realize(std::slice::from_ref(&request))
        .unwrap();
    let finalized = search.finalize(0, &request).unwrap();

    // One concrete output can have several valid derivations. Preserve both
    // persisted traces so the CLI must distinguish them instead of flattening
    // them to one prose label.
    let alternate_trace = TransformTraceStep::new(
        request.id(),
        abstract_context.id(),
        transform(&abstract_context, "fixture.alternate-substitution"),
        abstract_ids,
        chosen_ids.clone(),
        PackageRef::new("fixture.inspect", "1").unwrap(),
        ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new("alternative").unwrap(),
            ExtensionValue::Text(ExtensionText::new("common-tone route").unwrap()),
        )])
        .unwrap(),
    )
    .unwrap();
    let alternate_derivation = DerivationStep::new(
        request.id(),
        Vec::new(),
        alternate_trace,
        ExtensionPayload::new(),
        provenance("alternate-derive"),
    )
    .unwrap();
    let result = RealizationResult::new(
        &request,
        &abstract_diagram,
        finalized.concrete().clone(),
        finalized.correspondence().clone(),
        finalized
            .derivation()
            .iter()
            .cloned()
            .chain([alternate_derivation])
            .collect::<Vec<_>>(),
        finalized.traces().to_vec(),
        finalized.assignments().to_vec(),
        *finalized.cost(),
        finalized.tie_break_diagnostics().to_vec(),
        finalized.provenance().clone(),
    )
    .unwrap();
    Fixture {
        abstract_diagram,
        analysis,
        request,
        candidate: chosen,
        search,
        result,
        abstract_entity,
        concrete_entity: chosen_ids[0],
    }
}

fn write_json(path: &std::path::Path, value: &impl Serialize) {
    std::fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

#[test]
fn help_exposes_each_structural_view_and_detail_modes() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["inspect", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("abstract"))
        .stdout(predicate::str::contains("analysis"))
        .stdout(predicate::str::contains("candidate"))
        .stdout(predicate::str::contains("selected-path"))
        .stdout(predicate::str::contains("cost"))
        .stdout(predicate::str::contains("provenance"))
        .stdout(predicate::str::contains("concise"))
        .stdout(predicate::str::contains("expanded"));
}

#[test]
fn abstract_analysis_and_candidate_views_expand_open_structure() {
    let fixture = fixture();
    let dir = tempfile::tempdir().unwrap();
    let abstract_path = dir.path().join("abstract.json");
    let analysis_path = dir.path().join("analysis.json");
    let candidate_path = dir.path().join("candidate.json");
    write_json(&abstract_path, &fixture.abstract_diagram);
    write_json(&analysis_path, &fixture.analysis);
    write_json(&candidate_path, &fixture.candidate);

    Command::cargo_bin("neume")
        .unwrap()
        .args(["inspect", "abstract", abstract_path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("entities=1 relations=0"))
        .stdout(predicate::str::contains("payload").not());

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "inspect",
            "analysis",
            analysis_path.to_str().unwrap(),
            "--detail",
            "expanded",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("fixture.high-level-structure"))
        .stdout(predicate::str::contains("structural arrival"))
        .stdout(predicate::str::contains("fixture.score"));

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "inspect",
            "candidate",
            candidate_path.to_str().unwrap(),
            "--detail",
            "expanded",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("fixture.global-generator"))
        .stdout(predicate::str::contains("cardinality Doubling"))
        .stdout(predicate::str::contains("retain both structural voices"));
}

#[test]
fn selected_path_and_cost_views_retain_exact_cost_and_rejection_evidence() {
    let fixture = fixture();
    let dir = tempfile::tempdir().unwrap();
    let search_path = dir.path().join("search.json");
    write_json(&search_path, &fixture.search);

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "inspect",
            "selected-path",
            search_path.to_str().unwrap(),
            "--detail",
            "expanded",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("positions=1 transitions=0"))
        .stdout(predicate::str::contains("fixture.global-generator"))
        .stdout(predicate::str::contains("local-cost"))
        .stdout(predicate::str::contains("weighted=3/2"));

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "inspect",
            "cost",
            search_path.to_str().unwrap(),
            "--detail",
            "expanded",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("total cost 3/2"))
        .stdout(predicate::str::contains("global-cost policy=spacing"))
        .stdout(predicate::str::contains("hard-rejections=1"))
        .stdout(predicate::str::contains("violation=playable"))
        .stdout(predicate::str::contains("outside capability"));
}

#[test]
fn provenance_uses_canonical_concise_and_expanded_transform_explanations() {
    let fixture = fixture();
    let dir = tempfile::tempdir().unwrap();
    let result_path = dir.path().join("result.json");
    write_json(&result_path, &fixture.result);
    let entity = fixture.concrete_entity.to_string();

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "inspect",
            "provenance",
            result_path.to_str().unwrap(),
            "--entity",
            &entity,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("why fixture.primary-substitution"))
        .stdout(predicate::str::contains(
            "why fixture.alternate-substitution",
        ))
        .stdout(predicate::str::contains("step id:").not());

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "inspect",
            "provenance",
            result_path.to_str().unwrap(),
            "--entity",
            &entity,
            "--detail",
            "expanded",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("step id:"))
        .stdout(predicate::str::contains("context id:"))
        .stdout(predicate::str::contains("effect profile:"))
        .stdout(predicate::str::contains("evidence fields: decision"))
        .stdout(predicate::str::contains("evidence fields: alternative"))
        .stdout(predicate::str::contains("one-to-many source="))
        .stdout(predicate::str::contains("retain both structural voices"))
        .stdout(predicate::str::contains("assignment role=fixture.register"));
}

#[test]
fn provenance_rejects_an_unknown_concrete_entity() {
    let fixture = fixture();
    let dir = tempfile::tempdir().unwrap();
    let result_path = dir.path().join("result.json");
    write_json(&result_path, &fixture.result);
    let unknown = EntityId::from_canonical_slice(b"absent").to_string();

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "inspect",
            "provenance",
            result_path.to_str().unwrap(),
            "--entity",
            &unknown,
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains(format!(
            "no transform trace produces entity {unknown}"
        )));
}

#[test]
fn olog_instance_queries_traverse_canonical_evidence() {
    let fixture = fixture();
    let dir = tempfile::tempdir().unwrap();
    let request_path = dir.path().join("request.json");
    let result_path = dir.path().join("result.json");
    write_json(&request_path, &fixture.request);
    write_json(&result_path, &fixture.result);
    let source = fixture.abstract_entity.to_string();
    let concrete = fixture.concrete_entity.to_string();

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "olog",
            "query",
            "realizes",
            "--result",
            result_path.to_str().unwrap(),
            "--source",
            &source,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(&concrete));

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "olog",
            "query",
            "introduced-by",
            "--result",
            result_path.to_str().unwrap(),
            "--entity",
            &concrete,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("package=fixture.inspect@1"));

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "olog",
            "query",
            "doubling",
            "--request",
            request_path.to_str().unwrap(),
            "--result",
            result_path.to_str().unwrap(),
            "--source",
            &source,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("targets=["))
        .stdout(predicate::str::contains("hard playable"))
        .stdout(predicate::str::contains("soft spacing weight=1/2"))
        .stdout(predicate::str::contains("operation=correspond"));

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "olog",
            "query",
            "package",
            "--result",
            result_path.to_str().unwrap(),
            "--operation",
            "alternate-derive",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("fixture.inspect@1"));
}

#[test]
fn olog_query_reports_competing_analysis_packages() {
    let fixture = fixture();
    let region = MusicalRegion::new(
        &fixture.abstract_diagram,
        RegionSupport::Interval(FiniteInterval::new(0, 960).unwrap()),
        [fixture.abstract_entity],
        [],
    )
    .unwrap();
    let mut overlay = AnalysisOverlay::new(&region);
    overlay.add(fixture.analysis).unwrap();
    overlay
        .add(
            Analysis::new(
                &context("fixture.theory", "fixture.abstract", 1),
                &region,
                AnalysisSpec::new(
                    AnalysisFrameRef::new("fixture.frame", "1").unwrap(),
                    AnalysisKind::new("fixture.competing-analysis").unwrap(),
                    ExtensionPayload::new(),
                    AnalysisProvenance::new(
                        AnalysisMethod::new("fixture.alternate-method").unwrap(),
                        PackageRef::new("fixture.alternate-package", "1").unwrap(),
                        [],
                        ExtensionPayload::new(),
                    )
                    .unwrap(),
                    AnalysisAuthority::Editorial,
                    AnalysisStatus::Descriptive,
                ),
            )
            .unwrap(),
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let overlay_path = dir.path().join("overlay.json");
    write_json(&overlay_path, &overlay);

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "olog",
            "query",
            "competing-analyses",
            overlay_path.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("fixture.high-level-structure"))
        .stdout(predicate::str::contains("fixture.competing-analysis"))
        .stdout(predicate::str::contains("fixture.alternate-package@1"));
}
