//! End-to-end bounded realization engine regressions.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neume_realize::{
    BoundedCandidateGenerator, CandidateGenerator, CandidateGeneratorName,
    CandidateGeneratorRegistry, CandidateTransition, CardinalityEvent, CardinalityOperation,
    ConstraintPatternProjection, ConstraintViolation, CorrespondenceBranch, CorrespondenceRecord,
    ExactCost, ExactQuantity, GeneratedCandidate, GeneratedLayer, HardConstraint,
    HardConstraintEvaluator, HardConstraintKind, HardConstraintRegistry, InspectionPlanBinding,
    LiveRealizationError, LiveRealizer, MaterializationDraft, MaterializationError,
    MaterializationRegistry, Materializer, MaterializerName, OutputProvenance, OutputReference,
    ProjectedConstraintPatterns, RealizationAnchor, RealizationEngine, RealizationError,
    RealizationInspection, RealizationPolicy, RealizationRequest, RealizationRequestSpec,
    RealizationResult, RuleSetConstraintAdapter, SoftPolicyEvaluator, SoftPolicyKind,
    SoftPolicyRegistry, SoftPolicyTerm, StructuralOperation, StructuralProvenance,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, CapabilityCoordinate, CapabilityName,
    CapabilityRange, DeterministicSeedPath, EnsembleCapabilities, Entity, EntityId, EntityKey,
    EntityKind, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionValue, FiniteInterval,
    InstrumentCapabilities, InstrumentDemand, ModelContextRequirements, ModelRef, MusicalContext,
    MusicalDiagram, MusicalRegion, OutputCapability, PackageRef, ProvenanceSource, RealizationId,
    RealizationKind, RegionSupport, SourceReference, TemporalContext, TheoryRef, TuningControl,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

fn context(theory: &str, model: &str, seed: u64) -> MusicalContext {
    let theory = TheoryRef::new(theory, "1").unwrap();
    let model = ModelRef::new(&theory, model, "1", ModelContextRequirements::new()).unwrap();
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(seed),
    )
    .build()
    .unwrap()
}

fn context_with_ensemble(
    theory: &str,
    model: &str,
    seed: u64,
    ensemble: EnsembleCapabilities,
) -> MusicalContext {
    let theory = TheoryRef::new(theory, "1").unwrap();
    let model = ModelRef::new(&theory, model, "1", ModelContextRequirements::new()).unwrap();
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(seed),
    )
    .with_ensemble(ensemble)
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
            EntityKind::new("fixture.material").unwrap(),
            ExtensionPayload::new(),
        );
        ids.push(entity.id());
        builder.add_entity(entity).unwrap();
    }
    (builder.build().unwrap(), ids)
}

fn provenance(operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new("fixture.realization", "1").unwrap(),
        StructuralOperation::new(operation).unwrap(),
        [ProvenanceSource::whole(
            SourceReference::new("fixture.score").unwrap(),
        )],
        ExtensionPayload::new(),
    )
    .unwrap()
}

fn request(
    abstract_context: &MusicalContext,
    target_context: &MusicalContext,
    abstract_material: &MusicalDiagram,
    abstract_entity: EntityId,
    hard: Vec<HardConstraint>,
    soft_terms: Vec<SoftPolicyTerm>,
    seed: u64,
) -> RealizationRequest {
    let region = MusicalRegion::new(
        abstract_material,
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
            AnalysisKind::new("fixture.prescription").unwrap(),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("fixture.authored").unwrap(),
                PackageRef::new("fixture.realization", "1").unwrap(),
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
    let material_sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new("fixture.realization", "1").unwrap(),
        abstract_context.model(),
        TransformSortName::new("material").unwrap(),
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(
            material_sort.clone(),
            material_sort,
            TransformClass::TotalDeterministicPure,
        ),
        TransformName::new("fixture.realize").unwrap(),
        ExtensionPayload::new(),
        None,
    )
    .unwrap();
    let policy = RealizationPolicy::new(hard, soft_terms)
        .unwrap()
        .with_tie_break_order(vec![SoftPolicyKind::new("motion").unwrap()])
        .unwrap();
    RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            abstract_material.clone(),
            target_context.model().clone(),
            target_context.ensemble().clone(),
            transform,
            policy,
            DeterministicSeedPath::root(seed),
            provenance("request"),
        ),
    )
    .unwrap()
}

fn soft_term() -> SoftPolicyTerm {
    SoftPolicyTerm::new(
        SoftPolicyKind::new("motion").unwrap(),
        ExactQuantity::new(1, 1).unwrap(),
        ExtensionPayload::new(),
    )
}

fn hard_term() -> HardConstraint {
    HardConstraint::new(
        HardConstraintKind::new("playable").unwrap(),
        ExtensionPayload::new(),
    )
}

fn correspondence(
    source: &MusicalDiagram,
    target: &MusicalDiagram,
    pairs: &[(EntityId, EntityId)],
    operation: &str,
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
        provenance(operation),
    )
    .unwrap()
}

fn candidate(
    request: &RealizationRequest,
    concrete: &MusicalDiagram,
    pairs: &[(EntityId, EntityId)],
    events: Vec<CardinalityEvent>,
) -> GeneratedCandidate {
    GeneratedCandidate::new(
        request,
        CandidateGeneratorName::new("fixture.generator").unwrap(),
        concrete.clone(),
        correspondence(request.abstract_material(), concrete, pairs, "candidate"),
        Vec::new(),
        Vec::new(),
        events,
        ExtensionPayload::new(),
    )
    .unwrap()
}

fn candidate_with_demand(
    request: &RealizationRequest,
    concrete: &MusicalDiagram,
    pair: (EntityId, EntityId),
    profile: CapabilityName,
    demand: InstrumentDemand,
) -> GeneratedCandidate {
    GeneratedCandidate::new(
        request,
        CandidateGeneratorName::new("fixture.generator").unwrap(),
        concrete.clone(),
        correspondence(
            request.abstract_material(),
            concrete,
            &[pair],
            "candidate-with-demand",
        ),
        Vec::new(),
        vec![neume_realize::CandidateInstrumentDemand::new([pair.1], profile, demand).unwrap()],
        Vec::new(),
        ExtensionPayload::new(),
    )
    .unwrap()
}

#[derive(Clone)]
struct MatrixCosts {
    local: BTreeMap<neume_structure::DiagramId, u64>,
    transitions: BTreeMap<(neume_structure::DiagramId, neume_structure::DiagramId), u64>,
}

#[derive(Clone)]
struct RecordingCosts {
    evaluations: Arc<AtomicUsize>,
    threads: Arc<Mutex<BTreeSet<String>>>,
}

struct DynamicGenerator {
    layers: BTreeMap<RealizationId, Vec<GeneratedCandidate>>,
    name: CandidateGeneratorName,
}

impl CandidateGenerator for DynamicGenerator {
    fn name(&self) -> &CandidateGeneratorName {
        &self.name
    }

    fn maximum_candidates(&self) -> usize {
        8
    }

    fn generate(
        &self,
        request: &RealizationRequest,
        _position: usize,
        preceding: &[GeneratedCandidate],
    ) -> Result<GeneratedLayer, neume_realize::RealizationError> {
        let candidates = self.layers[&request.id()].clone();
        let mut transitions = Vec::new();
        for source in preceding {
            for target in &candidates {
                let source_id = source.concrete().entities().next().unwrap().id();
                let target_id = target.concrete().entities().next().unwrap().id();
                transitions.push(CandidateTransition::new(
                    source.concrete(),
                    target.concrete(),
                    correspondence(
                        source.concrete(),
                        target.concrete(),
                        &[(source_id, target_id)],
                        "dynamic-transition",
                    ),
                    Vec::new(),
                )?);
            }
        }
        GeneratedLayer::new(candidates, transitions)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct FixtureBackendEvent {
    start: i64,
    duration: i64,
    value: i64,
}

impl neume_core::Event for FixtureBackendEvent {
    fn start_tick(&self) -> i64 {
        self.start
    }

    fn duration_ticks(&self) -> i64 {
        self.duration
    }

    fn shift(&self, ticks: i64) -> Self {
        Self {
            start: self.start.saturating_add(ticks).max(0),
            ..self.clone()
        }
    }

    fn with_timing(&self, start_tick: i64, duration_ticks: i64) -> Self {
        Self {
            start: start_tick.max(0),
            duration: duration_ticks.max(0),
            ..self.clone()
        }
    }

    fn event_sort_name() -> &'static str {
        "fixture.backend"
    }
}

struct SearchMaterializer(MaterializerName);

impl Materializer<FixtureBackendEvent> for SearchMaterializer {
    fn name(&self) -> &MaterializerName {
        &self.0
    }

    fn materialize(
        &self,
        result: &RealizationResult,
    ) -> Result<MaterializationDraft<FixtureBackendEvent>, MaterializationError> {
        let fingerprint = ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new("value").unwrap(),
            ExtensionValue::Integer(7),
        )])
        .unwrap();
        Ok(MaterializationDraft {
            pattern: neume_core::Pattern::from_events(
                [FixtureBackendEvent {
                    start: 0,
                    duration: 480,
                    value: 7,
                }],
                "search",
            ),
            controls: Vec::new(),
            provenance: vec![OutputProvenance::from_result(
                result,
                OutputReference::Event(0),
                result.traces()[0].concrete_entity_id(),
                fingerprint,
                ExtensionPayload::new(),
            )?],
        })
    }
}

impl SoftPolicyEvaluator for RecordingCosts {
    fn local_cost(
        &self,
        _request: &RealizationRequest,
        _term: &SoftPolicyTerm,
        _candidate: &GeneratedCandidate,
    ) -> Result<ExactCost, neume_realize::RealizationError> {
        self.evaluations.fetch_add(1, Ordering::Relaxed);
        self.threads
            .lock()
            .unwrap()
            .insert(thread::current().name().unwrap_or("<unnamed>").to_owned());
        Ok(ExactCost::new(ExactQuantity::new(0, 1).unwrap()))
    }

    fn transition_cost(
        &self,
        _request: &RealizationRequest,
        _term: &SoftPolicyTerm,
        _preceding: &GeneratedCandidate,
        _candidate: &GeneratedCandidate,
        _transition: &CandidateTransition,
    ) -> Result<ExactCost, neume_realize::RealizationError> {
        self.evaluations.fetch_add(1, Ordering::Relaxed);
        self.threads
            .lock()
            .unwrap()
            .insert(thread::current().name().unwrap_or("<unnamed>").to_owned());
        Ok(ExactCost::new(ExactQuantity::new(0, 1).unwrap()))
    }
}

impl SoftPolicyEvaluator for MatrixCosts {
    fn local_cost(
        &self,
        _request: &RealizationRequest,
        _term: &SoftPolicyTerm,
        candidate: &GeneratedCandidate,
    ) -> Result<ExactCost, neume_realize::RealizationError> {
        Ok(ExactCost::new(
            ExactQuantity::new(self.local[&candidate.concrete().id()], 1).unwrap(),
        ))
    }

    fn transition_cost(
        &self,
        _request: &RealizationRequest,
        _term: &SoftPolicyTerm,
        preceding: &GeneratedCandidate,
        candidate: &GeneratedCandidate,
        _transition: &CandidateTransition,
    ) -> Result<ExactCost, neume_realize::RealizationError> {
        Ok(ExactCost::new(
            ExactQuantity::new(
                self.transitions[&(preceding.concrete().id(), candidate.concrete().id())],
                1,
            )
            .unwrap(),
        ))
    }
}

struct RejectDiagrams(BTreeSet<neume_structure::DiagramId>);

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
            [candidate.concrete().entities().next().unwrap().id()],
            ExtensionPayload::new(),
        )?])
    }
}

fn engine(
    layers: Vec<GeneratedLayer>,
    costs: MatrixCosts,
    rejected: BTreeSet<neume_structure::DiagramId>,
) -> RealizationEngine {
    let mut generators = CandidateGeneratorRegistry::new();
    generators
        .register(
            BoundedCandidateGenerator::new(
                CandidateGeneratorName::new("fixture.generator").unwrap(),
                16,
                layers,
            )
            .unwrap(),
        )
        .unwrap();
    let mut hard = HardConstraintRegistry::new();
    hard.register(
        HardConstraintKind::new("playable").unwrap(),
        RejectDiagrams(rejected),
    )
    .unwrap();
    let mut soft = SoftPolicyRegistry::new();
    soft.register(SoftPolicyKind::new("motion").unwrap(), costs)
        .unwrap();
    RealizationEngine::new(generators, hard, soft)
}

#[test]
fn exact_dp_matches_brute_force_and_beats_greedy() {
    let abstract_context = context("fixture.tonal", "fixture.tonal.abstract", 1);
    let target_context = context("fixture.tonal", "fixture.tonal.piano", 2);
    let (abstract_0, abstract_ids_0) = diagram(&abstract_context, "triad", 1);
    let (abstract_1, abstract_ids_1) = diagram(&abstract_context, "seventh", 1);
    let request_0 = request(
        &abstract_context,
        &target_context,
        &abstract_0,
        abstract_ids_0[0],
        vec![hard_term()],
        vec![soft_term()],
        41,
    );
    let request_1 = request(
        &abstract_context,
        &target_context,
        &abstract_1,
        abstract_ids_1[0],
        vec![hard_term()],
        vec![soft_term()],
        41,
    );
    let (diagram_a, ids_a) = diagram(&target_context, "a", 1);
    let (diagram_b, ids_b) = diagram(&target_context, "b", 1);
    let (diagram_x, ids_x) = diagram(&target_context, "x", 1);
    let (diagram_y, ids_y) = diagram(&target_context, "y", 1);
    let candidate_a = candidate(
        &request_0,
        &diagram_a,
        &[(abstract_ids_0[0], ids_a[0])],
        vec![],
    );
    let candidate_b = candidate(
        &request_0,
        &diagram_b,
        &[(abstract_ids_0[0], ids_b[0])],
        vec![],
    );
    let candidate_x = candidate(
        &request_1,
        &diagram_x,
        &[(abstract_ids_1[0], ids_x[0])],
        vec![],
    );
    let candidate_y = candidate(
        &request_1,
        &diagram_y,
        &[(abstract_ids_1[0], ids_y[0])],
        vec![],
    );
    let candidate_y_id = candidate_y.concrete().id();
    let transition =
        |source: &GeneratedCandidate, target: &GeneratedCandidate| -> CandidateTransition {
            CandidateTransition::new(
                source.concrete(),
                target.concrete(),
                correspondence(
                    source.concrete(),
                    target.concrete(),
                    &[(
                        source.concrete().entities().next().unwrap().id(),
                        target.concrete().entities().next().unwrap().id(),
                    )],
                    "transition",
                ),
                vec![],
            )
            .unwrap()
        };
    let transitions = vec![
        transition(&candidate_a, &candidate_x),
        transition(&candidate_a, &candidate_y),
        transition(&candidate_b, &candidate_x),
        transition(&candidate_b, &candidate_y),
    ];
    let layers = vec![
        GeneratedLayer::new(vec![candidate_a.clone(), candidate_b.clone()], vec![]).unwrap(),
        GeneratedLayer::new(vec![candidate_x.clone(), candidate_y], transitions).unwrap(),
    ];
    let costs = MatrixCosts {
        local: BTreeMap::from([
            (candidate_a.concrete().id(), 0),
            (candidate_b.concrete().id(), 2),
            (candidate_x.concrete().id(), 0),
            (candidate_y_id, 0),
        ]),
        transitions: BTreeMap::from([
            (
                (candidate_a.concrete().id(), candidate_x.concrete().id()),
                100,
            ),
            ((candidate_a.concrete().id(), candidate_y_id), 100),
            (
                (candidate_b.concrete().id(), candidate_x.concrete().id()),
                0,
            ),
            ((candidate_b.concrete().id(), candidate_y_id), 1),
        ]),
    };
    let realization = engine(layers, costs.clone(), BTreeSet::new());
    let result = realization
        .realize(&[request_0.clone(), request_1.clone()])
        .unwrap();

    let local_costs = [0_u64, 2];
    let transition_costs = [[100_u64, 100], [0, 1]];
    let brute_force = local_costs
        .iter()
        .enumerate()
        .flat_map(|(source, local)| {
            transition_costs[source]
                .iter()
                .map(move |transition| local + transition)
        })
        .min()
        .unwrap();
    assert_eq!(result.total_cost().quantity().numerator(), brute_force);
    assert_eq!(result.summary().generated_candidates, 4);
    assert_eq!(result.summary().feasible_candidates, 4);
    assert_eq!(result.summary().evaluated_transitions, 4);
    assert_eq!(result.ranked_candidates().len(), 4);
    assert_eq!(result.ranked_candidates()[0].position(), 0);
    assert_eq!(result.ranked_candidates()[0].rank(), 1);
    assert_eq!(
        result.ranked_candidates()[0].candidate().concrete().id(),
        candidate_a.concrete().id(),
        "audition rank is exact local evidence, independent of global transition choice"
    );
    assert_eq!(result.ranked_candidates()[1].rank(), 2);
    assert_eq!(
        result.ranked_candidates()[1].candidate().concrete().id(),
        candidate_b.concrete().id()
    );
    assert_eq!(
        result.selected()[0].candidate().concrete().id(),
        candidate_b.concrete().id()
    );
    assert_eq!(
        result.selected()[1].candidate().concrete().id(),
        candidate_x.concrete().id()
    );
    assert_ne!(
        result.selected()[0].candidate().concrete().id(),
        candidate_a.concrete().id(),
        "a greedy first-layer choice would choose A and pay 100"
    );
    let audition = result.finalize_ranked(0, 1, &request_0).unwrap();
    assert_eq!(audition.concrete().id(), candidate_a.concrete().id());
    assert_eq!(audition.cost(), &ExactCost::zero());
    assert!(matches!(
        result.finalize_ranked(0, 3, &request_0),
        Err(RealizationError::MissingRankedCandidate {
            position: 0,
            rank: 3
        })
    ));
    let finalized = result.finalize(0, &request_0).unwrap();
    let finalized_again = result.finalize(0, &request_0).unwrap();
    assert_eq!(finalized.id(), finalized_again.id());
    assert_eq!(
        finalized.derivation()[0].id(),
        finalized_again.derivation()[0].id()
    );
    assert_eq!(
        finalized.traces()[0].derivation_node_id(),
        finalized.derivation()[0].id()
    );
    let materializer_name = MaterializerName::new("fixture.search").unwrap();
    let mut materializers = MaterializationRegistry::new();
    materializers
        .register(SearchMaterializer(materializer_name.clone()))
        .unwrap();
    let plan = materializers
        .materialize(&materializer_name, &finalized)
        .unwrap();
    assert_eq!(plan.realization_result_id(), finalized.id());
    assert_eq!(
        materializers
            .materialize(&materializer_name, &finalized_again)
            .unwrap()
            .id(),
        plan.id()
    );
    let finalized_second = result.finalize(1, &request_1).unwrap();
    let second_plan = materializers
        .materialize(&materializer_name, &finalized_second)
        .unwrap();
    let inspection = RealizationInspection::new(
        vec![request_0.clone(), request_1.clone()],
        result.clone(),
        1,
        Vec::new(),
        vec![
            InspectionPlanBinding::from_plan(0, &plan),
            InspectionPlanBinding::from_plan(1, &second_plan),
        ],
    )
    .unwrap();
    assert_eq!(inspection.frozen_prefix(), 1);
    assert_eq!(inspection.ranked_candidates().len(), 4);
    assert_eq!(
        inspection.audition(0, 1).unwrap().concrete().id(),
        candidate_a.concrete().id()
    );
    assert_eq!(
        inspection.selected_provenance(0),
        Some(finalized.provenance())
    );
    let inspection_json = serde_json::to_vec(&inspection).unwrap();
    let decoded: RealizationInspection = serde_json::from_slice(&inspection_json).unwrap();
    assert_eq!(decoded, inspection);
    assert_eq!(
        result,
        realization.realize(&[request_0, request_1]).unwrap(),
        "same seed and inputs must reproduce the complete evidence"
    );
    assert_eq!(
        serde_json::from_str::<neume_realize::RealizationSearchResult>(
            &serde_json::to_string(&result).unwrap()
        )
        .unwrap(),
        result
    );
}

#[test]
fn hard_feasibility_prevents_a_forbidden_low_cost_candidate() {
    let abstract_context = context("fixture.ratio", "fixture.ratio.abstract", 4);
    let target_context = context("fixture.ratio", "fixture.ratio.strings", 5);
    let (abstract_material, abstract_ids) = diagram(&abstract_context, "ratio.7-4", 1);
    let request = request(
        &abstract_context,
        &target_context,
        &abstract_material,
        abstract_ids[0],
        vec![hard_term()],
        vec![soft_term()],
        9,
    );
    let (cheap_diagram, cheap_ids) = diagram(&target_context, "unplayable.7-4", 1);
    let (playable_diagram, playable_ids) = diagram(&target_context, "playable.7-4", 1);
    let cheap = candidate(
        &request,
        &cheap_diagram,
        &[(abstract_ids[0], cheap_ids[0])],
        vec![],
    );
    let playable = candidate(
        &request,
        &playable_diagram,
        &[(abstract_ids[0], playable_ids[0])],
        vec![],
    );
    let costs = MatrixCosts {
        local: BTreeMap::from([(cheap.concrete().id(), 0), (playable.concrete().id(), 10)]),
        transitions: BTreeMap::new(),
    };
    let realization = engine(
        vec![GeneratedLayer::new(vec![cheap.clone(), playable.clone()], vec![]).unwrap()],
        costs,
        BTreeSet::from([cheap.concrete().id()]),
    );
    let result = realization.realize(&[request]).unwrap();
    assert_eq!(
        result.selected()[0].candidate().concrete().id(),
        playable.concrete().id()
    );
    assert_eq!(result.rejected_candidates().len(), 1);
    assert_eq!(
        result.rejected_candidates()[0].violations()[0].entities(),
        &[cheap.concrete().entities().next().unwrap().id()]
    );
}

#[test]
fn instrument_profiles_reject_range_position_tuning_divisi_polyphony_and_output_before_cost() {
    let dimension = |name: &str| CapabilityName::new(name).unwrap();
    let profile_name = dimension("gamelan.metallophone");
    let profile = InstrumentCapabilities::new()
        .with_sounding_range(
            CapabilityRange::new(
                dimension("sounding.degree"),
                dimension("scale-step"),
                48,
                60,
            )
            .unwrap(),
        )
        .unwrap()
        .with_physical_position(
            CapabilityRange::new(dimension("key.position"), dimension("ordinal"), 0, 12).unwrap(),
        )
        .unwrap()
        .with_max_simultaneous_entities(2)
        .unwrap()
        .with_tuning_control(TuningControl::SharedStepwise)
        .with_max_divisi_parts(2)
        .unwrap();
    let ensemble = EnsembleCapabilities::new()
        .with_instrument_profile(profile_name.clone(), profile)
        .unwrap();
    let abstract_context = context("fixture.profile", "fixture.profile.abstract", 20);
    let target_context =
        context_with_ensemble("fixture.profile", "fixture.profile.gamelan", 21, ensemble);
    let (abstract_material, abstract_ids) = diagram(&abstract_context, "balungan", 1);
    let request = request(
        &abstract_context,
        &target_context,
        &abstract_material,
        abstract_ids[0],
        Vec::new(),
        vec![soft_term()],
        22,
    );
    let without_profile = RealizationRequest::new(
        request.analysis_request().clone(),
        RealizationRequestSpec::new(
            request.abstract_material().clone(),
            request.target_model().clone(),
            EnsembleCapabilities::new(),
            request.transform().clone(),
            request.policy().clone(),
            request.seed_path().clone(),
            request.provenance().clone(),
        ),
    )
    .unwrap();
    assert_ne!(
        request.id(),
        without_profile.id(),
        "instrument profiles are semantic request identity, not runtime decoration"
    );
    let sounding = |value| {
        CapabilityCoordinate::new(dimension("sounding.degree"), dimension("scale-step"), value)
    };
    let position =
        |value| CapabilityCoordinate::new(dimension("key.position"), dimension("ordinal"), value);
    let demands = [
        InstrumentDemand::new().with_sounding_coordinate(sounding(61)),
        InstrumentDemand::new().with_physical_position(position(13)),
        InstrumentDemand::new().with_tuning_control(TuningControl::PerEntityContinuous),
        InstrumentDemand::new().with_divisi_parts(3),
        InstrumentDemand::new().with_simultaneous_entities(3),
        InstrumentDemand::new().with_output(OutputCapability::ContinuousSignals),
        InstrumentDemand::new()
            .with_sounding_coordinate(sounding(55))
            .with_physical_position(position(10))
            .with_tuning_control(TuningControl::SharedStepwise)
            .with_divisi_parts(2)
            .with_simultaneous_entities(2)
            .with_output(OutputCapability::DiscreteEvents),
    ];
    let mut candidates = Vec::new();
    let mut local = BTreeMap::new();
    for (index, demand) in demands.into_iter().enumerate() {
        let (concrete, concrete_ids) =
            diagram(&target_context, &format!("profile-candidate.{index}"), 1);
        let candidate = candidate_with_demand(
            &request,
            &concrete,
            (abstract_ids[0], concrete_ids[0]),
            profile_name.clone(),
            demand,
        );
        local.insert(candidate.concrete().id(), if index == 6 { 10 } else { 0 });
        candidates.push(candidate);
    }
    let valid_id = candidates[6].concrete().id();
    let realization = engine(
        vec![GeneratedLayer::new(candidates, Vec::new()).unwrap()],
        MatrixCosts {
            local,
            transitions: BTreeMap::new(),
        },
        BTreeSet::new(),
    );
    let result = realization.realize(&[request]).unwrap();
    assert_eq!(
        result.selected()[0].candidate().concrete().id(),
        valid_id,
        "all lower-cost capability violations must be rejected before scoring"
    );
    assert_eq!(result.rejected_candidates().len(), 6);
    assert!(result.rejected_candidates().iter().all(|candidate| {
        candidate.violations()[0].constraint().as_str() == "instrument.capability"
            && candidate.violations()[0].entities().len() == 1
    }));
}

#[test]
fn cardinality_events_cover_entry_split_merge_omission_doubling_and_exit() {
    let source_context = context("fixture.nonpitched", "fixture.nonpitched.abstract", 11);
    let target_context = context("fixture.nonpitched", "fixture.nonpitched.ensemble", 12);
    let (source, source_ids) = diagram(&source_context, "gesture", 3);
    let (target, target_ids) = diagram(&target_context, "interlock", 4);
    let relation = correspondence(
        &source,
        &target,
        &[
            (source_ids[0], target_ids[0]),
            (source_ids[0], target_ids[1]),
            (source_ids[1], target_ids[2]),
        ],
        "changing-cardinality",
    );
    let events = vec![
        CardinalityEvent::new(
            CardinalityOperation::Split,
            [source_ids[0]],
            [target_ids[0], target_ids[1]],
        )
        .unwrap(),
        CardinalityEvent::new(CardinalityOperation::Omission, [source_ids[2]], []).unwrap(),
        CardinalityEvent::new(CardinalityOperation::Entry, [], [target_ids[3]]).unwrap(),
    ];
    CandidateTransition::new(&source, &target, relation, events).unwrap();

    let (merged, merged_ids) = diagram(&target_context, "merged", 1);
    let merge_relation = correspondence(
        &target,
        &merged,
        &[
            (target_ids[0], merged_ids[0]),
            (target_ids[1], merged_ids[0]),
        ],
        "merge-exit",
    );
    CandidateTransition::new(
        &target,
        &merged,
        merge_relation,
        vec![
            CardinalityEvent::new(
                CardinalityOperation::Merge,
                [target_ids[0], target_ids[1]],
                [merged_ids[0]],
            )
            .unwrap(),
            CardinalityEvent::new(CardinalityOperation::Exit, [target_ids[2]], []).unwrap(),
            CardinalityEvent::new(CardinalityOperation::Exit, [target_ids[3]], []).unwrap(),
        ],
    )
    .unwrap();

    let (doubled, doubled_ids) = diagram(&target_context, "doubled", 2);
    let doubling_relation = correspondence(
        &merged,
        &doubled,
        &[
            (merged_ids[0], doubled_ids[0]),
            (merged_ids[0], doubled_ids[1]),
        ],
        "doubling",
    );
    CandidateTransition::new(
        &merged,
        &doubled,
        doubling_relation,
        vec![
            CardinalityEvent::new(CardinalityOperation::Doubling, [merged_ids[0]], doubled_ids)
                .unwrap(),
        ],
    )
    .unwrap();

    assert!(
        CardinalityEvent::new(
            CardinalityOperation::Merge,
            [source_ids[0]],
            [target_ids[0]]
        )
        .is_err()
    );
}

#[test]
fn stable_identity_anchors_are_mandatory_candidate_relations() {
    let abstract_context = context("fixture.anchor", "fixture.anchor.abstract", 30);
    let target_context = context("fixture.anchor", "fixture.anchor.target", 31);
    let (abstract_material, abstract_ids) = diagram(&abstract_context, "line", 1);
    let base = request(
        &abstract_context,
        &target_context,
        &abstract_material,
        abstract_ids[0],
        Vec::new(),
        vec![soft_term()],
        32,
    );
    let (anchored_concrete, anchored_ids) = diagram(&target_context, "stable.voice", 1);
    let anchored = RealizationRequest::new(
        base.analysis_request().clone(),
        RealizationRequestSpec::new(
            base.abstract_material().clone(),
            base.target_model().clone(),
            base.capabilities().clone(),
            base.transform().clone(),
            base.policy().clone(),
            base.seed_path().clone(),
            base.provenance().clone(),
        )
        .with_anchors([RealizationAnchor::new(abstract_ids[0], anchored_ids[0])]),
    )
    .unwrap();
    candidate(
        &anchored,
        &anchored_concrete,
        &[(abstract_ids[0], anchored_ids[0])],
        Vec::new(),
    );

    let (substitute, substitute_ids) = diagram(&target_context, "substitute.voice", 1);
    assert!(matches!(
        GeneratedCandidate::new(
            &anchored,
            CandidateGeneratorName::new("fixture.generator").unwrap(),
            substitute.clone(),
            correspondence(
                anchored.abstract_material(),
                &substitute,
                &[(abstract_ids[0], substitute_ids[0])],
                "anchor-negative",
            ),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            ExtensionPayload::new(),
        ),
        Err(neume_realize::RealizationError::UnsatisfiedAnchor { .. })
    ));
}

struct EmptyProjection;

impl ConstraintPatternProjection for EmptyProjection {
    fn project(
        &self,
        _request: &RealizationRequest,
        _candidate: &GeneratedCandidate,
    ) -> Result<ProjectedConstraintPatterns, neume_realize::RealizationError> {
        Ok(ProjectedConstraintPatterns {
            voices: BTreeMap::new(),
            voice_entities: BTreeMap::new(),
        })
    }
}

#[test]
fn existing_constraint_rule_sets_are_usable_through_the_typed_adapter() {
    let adapter =
        RuleSetConstraintAdapter::new(neume_constraint::RuleSet::new("empty", []), EmptyProjection);
    let abstract_context = context("fixture.adapter", "fixture.adapter.abstract", 14);
    let target_context = context("fixture.adapter", "fixture.adapter.target", 15);
    let (abstract_material, abstract_ids) = diagram(&abstract_context, "abstract", 1);
    let request = request(
        &abstract_context,
        &target_context,
        &abstract_material,
        abstract_ids[0],
        vec![hard_term()],
        vec![soft_term()],
        16,
    );
    let (concrete, concrete_ids) = diagram(&target_context, "concrete", 1);
    let candidate = candidate(
        &request,
        &concrete,
        &[(abstract_ids[0], concrete_ids[0])],
        vec![],
    );
    assert!(
        adapter
            .evaluate(&request, &hard_term(), &candidate)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn live_realizer_searches_only_on_worker_and_freezes_identity() {
    let abstract_context = context("fixture.live", "fixture.live.abstract", 30);
    let target_context = context("fixture.live", "fixture.live.target", 31);
    let mut requests = Vec::new();
    let mut generated = BTreeMap::new();
    for (index, label) in ["zero", "one", "two", "one-edited", "two-edited"]
        .into_iter()
        .enumerate()
    {
        let (abstract_material, abstract_ids) =
            diagram(&abstract_context, &format!("abstract.{label}"), 1);
        let request = request(
            &abstract_context,
            &target_context,
            &abstract_material,
            abstract_ids[0],
            vec![hard_term()],
            vec![soft_term()],
            32 + u64::try_from(index).unwrap(),
        );
        let (concrete, concrete_ids) = diagram(&target_context, &format!("concrete.{label}"), 1);
        generated.insert(
            request.id(),
            vec![candidate(
                &request,
                &concrete,
                &[(abstract_ids[0], concrete_ids[0])],
                Vec::new(),
            )],
        );
        requests.push(request);
    }
    let initial_requests = requests[..3].to_vec();
    let edited_future = requests[3..].to_vec();

    let evaluations = Arc::new(AtomicUsize::new(0));
    let threads = Arc::new(Mutex::new(BTreeSet::new()));
    let mut generators = CandidateGeneratorRegistry::new();
    generators
        .register(DynamicGenerator {
            layers: generated,
            name: CandidateGeneratorName::new("fixture.generator").unwrap(),
        })
        .unwrap();
    let mut hard = HardConstraintRegistry::new();
    hard.register(
        HardConstraintKind::new("playable").unwrap(),
        RejectDiagrams(BTreeSet::new()),
    )
    .unwrap();
    let mut soft = SoftPolicyRegistry::new();
    soft.register(
        SoftPolicyKind::new("motion").unwrap(),
        RecordingCosts {
            evaluations: Arc::clone(&evaluations),
            threads: Arc::clone(&threads),
        },
    )
    .unwrap();
    let handle = LiveRealizer::new(
        RealizationEngine::new(generators, hard, soft),
        initial_requests,
        2,
    )
    .unwrap()
    .spawn();

    let deadline = Instant::now() + Duration::from_secs(2);
    let initial = loop {
        let snapshot = handle.snapshot();
        if snapshot.incumbent().is_some() {
            break snapshot;
        }
        assert!(Instant::now() < deadline, "live worker did not publish");
        thread::sleep(Duration::from_millis(2));
    };
    assert_eq!(initial.worker_searches(), 1);
    assert_eq!(initial.window_start(), 0);
    assert_eq!(initial.incumbent().unwrap().selected().len(), 2);
    let committed_id = initial.incumbent().unwrap().selected()[0].id();
    assert_eq!(
        *threads.lock().unwrap(),
        BTreeSet::from(["neume-realization-worker".to_owned()])
    );

    let evaluations_before_audio = evaluations.load(Ordering::Relaxed);
    for _ in 0..128 {
        let _ = handle.observe_audio(1);
    }
    assert_eq!(
        evaluations.load(Ordering::Relaxed),
        evaluations_before_audio
    );
    assert_eq!(handle.frozen_prefix(), 1);

    let deadline = Instant::now() + Duration::from_secs(2);
    let frozen = loop {
        let snapshot = handle.snapshot();
        if snapshot.frozen_prefix() == 1 && snapshot.window_start() == 1 {
            break snapshot;
        }
        assert!(
            Instant::now() < deadline,
            "worker did not publish freeze boundary"
        );
        thread::sleep(Duration::from_millis(2));
    };
    assert_eq!(frozen.committed().len(), 1);
    assert_eq!(frozen.committed()[0].result_id, committed_id);
    assert_eq!(frozen.incumbent().unwrap().selected().len(), 2);

    handle.replace_future(1, edited_future).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let edited = loop {
        let snapshot = handle.snapshot();
        if snapshot.revision() == 1 {
            break snapshot;
        }
        assert!(Instant::now() < deadline, "future edit was not realized");
        thread::sleep(Duration::from_millis(2));
    };
    assert_eq!(edited.window_start(), 1);
    assert_eq!(edited.committed()[0].result_id, committed_id);
    assert_ne!(
        edited.incumbent().unwrap().selected()[0].id(),
        frozen.incumbent().unwrap().selected()[0].id()
    );

    let _ = handle.observe_audio(2);
    let deadline = Instant::now() + Duration::from_secs(2);
    let slid_again = loop {
        let snapshot = handle.snapshot();
        if snapshot.window_start() == 2 {
            break snapshot;
        }
        assert!(Instant::now() < deadline, "future horizon did not slide");
        thread::sleep(Duration::from_millis(2));
    };
    assert_eq!(slid_again.committed().len(), 2);
    assert_eq!(slid_again.committed()[0].result_id, committed_id);
    assert_eq!(slid_again.incumbent().unwrap().selected().len(), 1);
    assert_eq!(
        slid_again.worker_searches(),
        4,
        "initial search, first slide, one edit rebuild, and second slide"
    );
    assert!(matches!(
        handle.replace_future(0, vec![requests[0].clone()]),
        Err(LiveRealizationError::EditBehindFreeze {
            requested: 0,
            frozen_prefix: 2
        })
    ));
    assert!(matches!(
        handle.seek(0),
        Err(LiveRealizationError::RewindBehindFreeze {
            requested: 0,
            frozen_prefix: 2
        })
    ));
    let _ = handle.observe_audio(usize::MAX);
    assert_eq!(
        handle.frozen_prefix(),
        3,
        "audio observation must clamp to the safely published request extent"
    );
}
