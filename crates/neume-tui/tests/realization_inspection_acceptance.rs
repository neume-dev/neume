//! Cross-package acceptance tests for the generic realization inspection path.

use std::collections::{BTreeMap, BTreeSet};

use crossterm::event::KeyCode;
use neume_cli::inspect::{InspectDetail, render_realization_inspection};
use neume_core::{MidiEvent, Pattern};
use neume_realize::{
    BoundedCandidateGenerator, CandidateGeneratorName, CandidateGeneratorRegistry,
    CandidateTransition, ConstraintViolation, CorrespondenceBranch, CorrespondenceRecord,
    ExactCost, ExactQuantity, GeneratedCandidate, GeneratedLayer, HardConstraint,
    HardConstraintEvaluator, HardConstraintKind, HardConstraintRegistry, InspectionPlanBinding,
    ManualAnchorEvidence, MaterializationDraft, MaterializationError, MaterializationRegistry,
    Materializer, MaterializerName, OutputProvenance, OutputReference, RealizationAnchor,
    RealizationEngine, RealizationInspection, RealizationPolicy, RealizationRequest,
    RealizationRequestSpec, RealizationResult, RealizationResultInspectionProjection,
    SoftPolicyEvaluator, SoftPolicyKind, SoftPolicyRegistry, SoftPolicyTerm, StructuralOperation,
    StructuralProvenance, project_derivation,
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
    TransformSortRef, TransformTerm,
};
use neume_tui::event::key;
use neume_tui::structure_view::StructurePane;
use neume_tui::{App, Focus};

const PACKAGES: [&str; 6] = [
    "org.neume.tonal.western",
    "org.neume.traditions.counterpoint",
    "org.neume.theory.pitch_class_set_serial",
    "org.neume.ratio_spectral",
    "org.neume.theory.directional_modal",
    "org.neume.structure.cyclic_interlocking",
];

struct InspectionFixture {
    inspection: RealizationInspection,
    selected: RealizationResult,
    alternative: RealizationResult,
    manual_anchor: RealizationAnchor,
}

fn context(package: &str, model_suffix: &str, seed: u64) -> MusicalContext {
    let theory = TheoryRef::new(package, "1").unwrap();
    let model = ModelRef::new(
        &theory,
        format!("{package}.{model_suffix}"),
        "1",
        ModelContextRequirements::new(),
    )
    .unwrap();
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(seed),
    )
    .build()
    .unwrap()
}

fn provenance(package: &str, operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new(package, "1").unwrap(),
        StructuralOperation::new(operation).unwrap(),
        [ProvenanceSource::whole(
            SourceReference::new("acceptance.score").unwrap(),
        )],
        ExtensionPayload::new(),
    )
    .unwrap()
}

fn diagram(context: &MusicalContext, entities: impl IntoIterator<Item = Entity>) -> MusicalDiagram {
    let mut builder = MusicalDiagram::builder(context);
    for entity in entities {
        builder.add_entity(entity).unwrap();
    }
    builder.build().unwrap()
}

fn candidate(
    package: &str,
    request: &RealizationRequest,
    concrete: &MusicalDiagram,
    abstract_entity: EntityId,
    anchored_entity: EntityId,
) -> GeneratedCandidate {
    GeneratedCandidate::new(
        request,
        CandidateGeneratorName::new("acceptance.generator").unwrap(),
        concrete.clone(),
        CorrespondenceRecord::new(
            request.abstract_material(),
            concrete,
            [CorrespondenceBranch::new(
                abstract_entity,
                anchored_entity,
                ExtensionPayload::new(),
            )],
            provenance(package, "correspond"),
        )
        .unwrap(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        ExtensionPayload::new(),
    )
    .unwrap()
}

#[derive(Clone)]
struct DiagramCosts(BTreeMap<DiagramId, u64>);

impl SoftPolicyEvaluator for DiagramCosts {
    fn local_cost(
        &self,
        _request: &RealizationRequest,
        _term: &SoftPolicyTerm,
        candidate: &GeneratedCandidate,
    ) -> Result<ExactCost, neume_realize::RealizationError> {
        Ok(ExactCost::new(
            ExactQuantity::new(self.0[&candidate.concrete().id()], 1).unwrap(),
        ))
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

struct RejectDiagram(BTreeSet<DiagramId>);

impl HardConstraintEvaluator for RejectDiagram {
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
                ExtensionValue::Text(ExtensionText::new("outside package capability").unwrap()),
            )])
            .unwrap(),
        )?])
    }
}

struct AuditionMaterializer(MaterializerName);

impl Materializer<MidiEvent> for AuditionMaterializer {
    fn name(&self) -> &MaterializerName {
        &self.0
    }

    fn materialize(
        &self,
        result: &RealizationResult,
    ) -> Result<MaterializationDraft<MidiEvent>, MaterializationError> {
        let event =
            MidiEvent::new(0, 480, 60, 96, 0).expect("the acceptance event has valid MIDI fields");
        let fingerprint = ExtensionPayload::from_fields([
            ExtensionField::new(
                ExtensionKey::new("pitch").unwrap(),
                ExtensionValue::Integer(i64::from(event.pitch())),
            ),
            ExtensionField::new(
                ExtensionKey::new("velocity").unwrap(),
                ExtensionValue::Integer(i64::from(event.velocity())),
            ),
        ])
        .unwrap();
        Ok(MaterializationDraft {
            pattern: Pattern::from_events([event], "acceptance"),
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

fn fixture(package: &str) -> InspectionFixture {
    let abstract_context = context(package, "abstract", 1);
    let target_context = context(package, "instrument", 2);
    let abstract_entity = Entity::new(
        &abstract_context,
        EntityKey::new("abstract.material").unwrap(),
        EntityKind::new("acceptance.material").unwrap(),
        ExtensionPayload::new(),
    );
    let abstract_entity_id = abstract_entity.id();
    let abstract_diagram = diagram(&abstract_context, [abstract_entity]);
    let region = MusicalRegion::new(
        &abstract_diagram,
        RegionSupport::Interval(FiniteInterval::new(0, 960).unwrap()),
        [abstract_entity_id],
        [],
    )
    .unwrap();
    let analysis = Analysis::new(
        &abstract_context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("acceptance.frame", "1").unwrap(),
            AnalysisKind::new("acceptance.structure").unwrap(),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("acceptance.authored").unwrap(),
                PackageRef::new(package, "1").unwrap(),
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
    let selected_analysis = overlay
        .select_for_realization(
            analysis_id,
            RealizationKind::new("acceptance.realize").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();

    let anchored_entity = Entity::new(
        &target_context,
        EntityKey::new("anchored.voice").unwrap(),
        EntityKind::new("acceptance.voice").unwrap(),
        ExtensionPayload::new(),
    );
    let anchored_entity_id = anchored_entity.id();
    let manual_anchor = RealizationAnchor::new(abstract_entity_id, anchored_entity_id);
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new(package, "1").unwrap(),
        abstract_context.model(),
        TransformSortName::new("material").unwrap(),
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("acceptance.realize").unwrap(),
        ExtensionPayload::new(),
        None,
    )
    .unwrap();
    let request = RealizationRequest::new(
        selected_analysis,
        RealizationRequestSpec::new(
            abstract_diagram,
            target_context.model().clone(),
            target_context.ensemble().clone(),
            transform,
            RealizationPolicy::new(
                [HardConstraint::new(
                    HardConstraintKind::new("playable").unwrap(),
                    ExtensionPayload::new(),
                )],
                [SoftPolicyTerm::new(
                    SoftPolicyKind::new("distance").unwrap(),
                    ExactQuantity::new(1, 1).unwrap(),
                    ExtensionPayload::new(),
                )],
            )
            .unwrap(),
            DeterministicSeedPath::root(3),
            provenance(package, "request"),
        )
        .with_anchors([manual_anchor.clone()]),
    )
    .unwrap();

    let unique = |key: &str| {
        Entity::new(
            &target_context,
            EntityKey::new(key).unwrap(),
            EntityKind::new("acceptance.voice").unwrap(),
            ExtensionPayload::new(),
        )
    };
    let cheap_diagram = diagram(
        &target_context,
        [anchored_entity.clone(), unique("cheap.detail")],
    );
    let expensive_diagram = diagram(
        &target_context,
        [anchored_entity.clone(), unique("expensive.detail")],
    );
    let rejected_diagram = diagram(
        &target_context,
        [anchored_entity, unique("rejected.detail")],
    );
    let cheap = candidate(
        package,
        &request,
        &cheap_diagram,
        abstract_entity_id,
        anchored_entity_id,
    );
    let expensive = candidate(
        package,
        &request,
        &expensive_diagram,
        abstract_entity_id,
        anchored_entity_id,
    );
    let rejected = candidate(
        package,
        &request,
        &rejected_diagram,
        abstract_entity_id,
        anchored_entity_id,
    );
    let transitions = [&expensive, &rejected, &cheap]
        .into_iter()
        .flat_map(|source| {
            [&expensive, &rejected, &cheap]
                .into_iter()
                .map(move |target| {
                    let source_entity = source.concrete().entities().next().unwrap().id();
                    let target_entity = target.concrete().entities().next().unwrap().id();
                    CandidateTransition::new(
                        source.concrete(),
                        target.concrete(),
                        CorrespondenceRecord::new(
                            source.concrete(),
                            target.concrete(),
                            [CorrespondenceBranch::new(
                                source_entity,
                                target_entity,
                                ExtensionPayload::new(),
                            )],
                            provenance(package, "transition"),
                        )
                        .unwrap(),
                        Vec::new(),
                    )
                    .unwrap()
                })
        })
        .collect::<Vec<_>>();
    let mut generators = CandidateGeneratorRegistry::new();
    generators
        .register(
            BoundedCandidateGenerator::new(
                CandidateGeneratorName::new("acceptance.generator").unwrap(),
                3,
                vec![
                    GeneratedLayer::new(
                        vec![expensive.clone(), rejected.clone(), cheap.clone()],
                        Vec::new(),
                    )
                    .unwrap(),
                    GeneratedLayer::new(vec![expensive, rejected, cheap], transitions).unwrap(),
                ],
            )
            .unwrap(),
        )
        .unwrap();
    let mut hard = HardConstraintRegistry::new();
    hard.register(
        HardConstraintKind::new("playable").unwrap(),
        RejectDiagram(BTreeSet::from([rejected_diagram.id()])),
    )
    .unwrap();
    let mut policies = SoftPolicyRegistry::new();
    policies
        .register(
            SoftPolicyKind::new("distance").unwrap(),
            DiagramCosts(BTreeMap::from([
                (cheap_diagram.id(), 1),
                (expensive_diagram.id(), 4),
                (rejected_diagram.id(), 0),
            ])),
        )
        .unwrap();
    let requests = vec![request.clone(), request.clone()];
    let search = RealizationEngine::new(generators, hard, policies)
        .realize(&requests)
        .unwrap();
    let selected = search.finalize(0, &request).unwrap();
    let alternative = search.finalize_ranked(0, 2, &request).unwrap();
    let selected_second = search.finalize(1, &request).unwrap();

    let materializer_name = MaterializerName::new("acceptance.midi").unwrap();
    let mut materializers = MaterializationRegistry::new();
    materializers
        .register(AuditionMaterializer(materializer_name.clone()))
        .unwrap();
    let plan = materializers
        .materialize(&materializer_name, &selected)
        .unwrap();
    let second_plan = materializers
        .materialize(&materializer_name, &selected_second)
        .unwrap();
    let inspection = RealizationInspection::new(
        requests,
        search,
        2,
        vec![ManualAnchorEvidence::new(
            0,
            manual_anchor.clone(),
            provenance(package, "manual-anchor"),
        )],
        vec![
            InspectionPlanBinding::from_plan(1, &second_plan),
            InspectionPlanBinding::from_plan(0, &plan),
        ],
    )
    .unwrap();
    InspectionFixture {
        inspection,
        selected,
        alternative,
        manual_anchor,
    }
}

#[test]
fn generic_cli_and_tui_inspection_is_package_agnostic_and_transport_safe() {
    neume_tui::widgets::instrument_picker::skip_plugin_scan_for_tests();

    for package in PACKAGES {
        let fixture = fixture(package);
        let rendered = render_realization_inspection(&fixture.inspection, InspectDetail::Expanded);
        assert!(rendered.contains("frozen-prefix=2"));
        assert!(rendered.contains("manual-anchors=1"));
        assert!(rendered.contains("rank=1"));
        assert!(rendered.contains("rank=2"));
        assert!(rendered.contains("violation=playable"));
        assert!(rendered.contains("outside package capability"));
        assert!(rendered.contains(&format!("package={package}@1")));

        let mut app = App::new();
        app.realization_editor
            .install_inspection(fixture.inspection, 0)
            .unwrap();
        assert_eq!(app.realization_editor.frozen_prefix(), Some(2));
        assert_eq!(app.realization_editor.manual_anchors().len(), 1);
        assert_eq!(
            app.realization_editor.manual_anchors()[0].constraint(),
            &fixture.manual_anchor
        );
        assert_eq!(app.realization_editor.rejected_candidates().len(), 2);
        assert_eq!(app.realization_editor.candidates().len(), 2);
        assert_eq!(
            app.realization_editor.candidates()[0]
                .candidate()
                .concrete()
                .id(),
            fixture.selected.concrete().id()
        );

        app.realization_editor.select_next();
        app.structure_view.set_pane(StructurePane::Realization);
        app.focus = Focus::Ast;
        app.snapshot.request_playing(true);
        app.snapshot.request_transport_tick(1_920);
        app.handle_event(&key(KeyCode::Enter));

        let audition = app
            .realization_editor
            .take_pending_audition()
            .expect("Enter queues an identity-based audition");
        assert_eq!(audition.rank, 2);
        assert_eq!(audition.result_id, fixture.alternative.id());
        let auditioned = app
            .realization_editor
            .audition_result(audition)
            .expect("the identity resolves through the retained inspection");
        assert_eq!(auditioned, fixture.alternative);
        assert_eq!(auditioned.provenance().package().key(), package);
        assert!(app.snapshot.effective_playing());
        assert_eq!(app.snapshot.effective_transport_tick(), 1_920);
    }
}

#[test]
fn cli_tui_and_json_share_the_frozen_owner_revision_in_position_order() {
    neume_tui::widgets::instrument_picker::skip_plugin_scan_for_tests();

    let fixture = fixture("org.neume.tonal.western");
    let frozen = fixture.inspection.frozen_revision();
    let plans = frozen.plans();
    assert_eq!(
        plans
            .iter()
            .map(|binding| binding.position())
            .collect::<Vec<_>>(),
        vec![0, 1]
    );

    let stable_json = serde_json::to_value(&frozen).unwrap();
    assert_eq!(
        stable_json,
        serde_json::json!({
            "frozen_prefix": 2,
            "plans": [
                {
                    "position": 0,
                    "result_id": plans[0].result_id(),
                    "plan_id": plans[0].plan_id(),
                },
                {
                    "position": 1,
                    "result_id": plans[1].result_id(),
                    "plan_id": plans[1].plan_id(),
                },
            ],
        })
    );

    let rendered = render_realization_inspection(&fixture.inspection, InspectDetail::Concise);
    let cli_positions = plans
        .iter()
        .map(|binding| {
            let witness = format!(
                "selected position={} result={}",
                binding.position(),
                binding.result_id()
            );
            rendered
                .find(&witness)
                .unwrap_or_else(|| panic!("CLI omitted owner witness: {witness}"))
        })
        .collect::<Vec<_>>();
    assert!(cli_positions.windows(2).all(|pair| pair[0] < pair[1]));
    for binding in plans {
        assert!(rendered.contains(&format!("plan={}", binding.plan_id())));
    }

    let selected_projection = RealizationResultInspectionProjection::from(&fixture.selected);
    let derivation_projection = project_derivation(&fixture.selected);
    let mut app = App::new();
    app.structure_view
        .refresh(&[], &[], Some(&fixture.selected));
    assert_eq!(app.structure_view.realization(), Some(&selected_projection));
    assert_eq!(app.structure_view.derivation(), derivation_projection);
    app.realization_editor
        .install_inspection(fixture.inspection, 0)
        .unwrap();
    assert_eq!(app.realization_editor.frozen_revision(), Some(&frozen));
}
