//! Test composition root for the typed Western-tonal scheduling boundary.
//!
//! This is deliberately outside `neume-dsl`: applications choose and inject
//! package-specific transform, realization, and materialization registries.

use std::collections::BTreeMap;

use neume_dsl::{
    CoreExpr, CoreForm, ExpandedProgram, NamedMaterialization, NamedMaterializationSegment,
    Program, Schedule, schedule_with_realization,
};
use neume_package::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentRequest,
    ObjectSort, PackageContract, PackageDefinition, PackageId, PackageRegistry, PackageValue,
    PackageVersion, RegistryId, RegistrySnapshot, StableKey, Vocabulary,
};
use neume_realize::{
    CandidateGeneratorRegistry, MaterializationRegistry, MaterializerName, RealizationEngine,
    RealizationPolicy, RealizationRequest, RealizationRequestSpec, SoftPolicyRegistry,
    StructuralOperation, StructuralProvenance,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath, EnsembleCapabilities,
    Entity, EntityKey, EntityKind, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionText,
    ExtensionValue, FiniteInterval, ModelContextRequirements, ModelRef, MusicalContext,
    MusicalDiagram, MusicalRegion, PackageRef, ProvenanceSource, RealizationKind, RegionSupport,
    SourceReference, TemporalContext, TheoryRef,
};
use neume_tonal::{
    ArpeggioMotion, ChordSymbol, Doubling, EnharmonicPreference, KeyboardMaterializer,
    KeyboardVoicingGenerator, KeyboardVoicingPlan, KeyboardVoicingSpec, MidiRange, PhraseMotion,
    PlrGenerator, TonalChord, TonalMorphism, TonalSonority, VoicingTexture, decode_sonority_value,
    encode_sonority_value, register_keyboard_policy_evaluators,
    register_tonal_transform_primitives, tonal_transform_term,
};
use neume_transform::{
    TransformClass, TransformDatum, TransformExecutionEnvironment, TransformName,
    TransformRegistry, TransformSignature, TransformSort, TransformSortName, TransformSortRef,
    TransformTerm, TransformValue,
};

const PACKAGE: &str = "org.neume.tonal.western";
const CONSTRUCTOR: &str = "neume.tonal.constructor.chord_symbol";
const PLR: &str = "neume.tonal.transform.plr";
const SONORITY_SORT: &str = "neume.tonal.sort.sonority";
const TEXT_SORT: &str = "neume.tonal.sort.chord_symbol_text";
const BAR_TICKS: i64 = 1_920;

#[derive(Clone)]
struct ChordConstructor {
    key: StableKey,
}

impl ComponentImplementation for ChordConstructor {
    fn key(&self) -> StableKey {
        self.key.clone()
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let PackageValue::Text(source) = &request.input else {
            return Err(component_error(
                "neume.tonal.invalid_chord_input",
                "chord_symbol expects one text argument",
            ));
        };
        let sonority = ChordSymbol::parse(source)
            .map_err(|error| {
                component_error("neume.tonal.invalid_chord_symbol", error.to_string())
            })?
            .into_sonority();
        Ok(encode_sonority_value(&sonority))
    }
}

#[derive(Clone)]
struct DeclaredPlr {
    key: StableKey,
}

impl ComponentImplementation for DeclaredPlr {
    fn key(&self) -> StableKey {
        self.key.clone()
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        Ok(request.input.clone())
    }
}

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("fixture stable keys are valid")
}

fn component_error(key_value: &str, detail: impl Into<String>) -> ComponentError {
    ComponentError::new(key(key_value), detail)
}

fn package_registry() -> RegistrySnapshot {
    let mut contract = PackageContract::new(
        PackageId::new(PACKAGE).expect("fixture package id is valid"),
        PackageVersion::new(1, 0, 0),
        "Typed Western tonal chord construction and PLR transformation.",
    );
    contract.vocabulary = Vocabulary {
        object_sorts: [
            (TEXT_SORT, "Lead-sheet chord-symbol text."),
            (SONORITY_SORT, "A spelling-aware Western tonal sonority."),
        ]
        .into_iter()
        .map(|(sort, description)| ObjectSort {
            key: key(sort),
            description: description.to_owned(),
        })
        .collect(),
    };
    contract.constructors.push(
        ComponentContract::new(
            key(CONSTRUCTOR),
            ComponentKind::Constructor,
            "Parse a spelling-aware chord symbol.",
        )
        .with_input_sort(key(TEXT_SORT))
        .with_output_sort(key(SONORITY_SORT)),
    );
    contract.typed_transforms.push(
        ComponentContract::new(
            key(PLR),
            ComponentKind::TypedTransform,
            "Apply one typed neo-Riemannian P, L, or R transformation.",
        )
        .with_input_sort(key(SONORITY_SORT))
        .with_output_sort(key(SONORITY_SORT)),
    );

    let definition = PackageDefinition::new(contract)
        .with_component(ChordConstructor {
            key: key(CONSTRUCTOR),
        })
        .with_component(DeclaredPlr { key: key(PLR) });
    let mut registry =
        PackageRegistry::new(RegistryId::new("test.dsl.tonal").expect("registry id is valid"));
    registry
        .register(definition)
        .expect("typed tonal fixture package registers")
}

fn chord_sort() -> TransformSort {
    let theory = TheoryRef::new("neume.tonal.theory", "1").expect("theory ref is valid");
    let model = ModelRef::new(
        &theory,
        "neume.tonal.model.twelve_tet",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model ref is valid");
    TransformSort::atom(TransformSortRef::new(
        PackageRef::new(PACKAGE, "1.0.0").expect("package ref is valid"),
        &model,
        TransformSortName::new("chord").expect("sort name is valid"),
    ))
}

fn expression_chord(
    expression: &CoreExpr,
    registry: &TransformRegistry<TonalChord>,
    sort: &TransformSort,
) -> Result<TonalChord, String> {
    match &expression.form {
        CoreForm::Component { identity, .. } if identity.component == CONSTRUCTOR => {
            let value = expression.value.as_ref().ok_or_else(|| {
                "chord constructor did not elaborate a structural value".to_owned()
            })?;
            match decode_sonority_value(value).map_err(|error| error.to_string())? {
                TonalSonority::Chord(chord) => Ok(chord),
                TonalSonority::Polychord(_) => {
                    Err("keyboard PLR example expects individual chords".to_owned())
                }
            }
        }
        CoreForm::Apply { value, transform } => {
            let input = expression_chord(value, registry, sort)?;
            let morphism = plr_morphism(transform)?;
            let term =
                tonal_transform_term(sort.clone(), &morphism).map_err(|error| error.to_string())?;
            let evaluation = registry
                .evaluate(
                    &term,
                    TransformDatum::atom(sort.clone(), input),
                    &TransformExecutionEnvironment::offline(32, 64)
                        .expect("fixed evaluation budgets are valid"),
                )
                .map_err(|error| error.to_string())?;
            match evaluation
                .outputs()
                .first()
                .ok_or_else(|| "PLR transform produced no chord".to_owned())?
                .datum()
                .value()
            {
                TransformValue::Atom(chord) => Ok(chord.clone()),
                TransformValue::Tensor(_) => {
                    Err("PLR transform unexpectedly produced a tensor".to_owned())
                }
            }
        }
        other => Err(format!(
            "expected a chord constructor or typed PLR application, got {other:?}"
        )),
    }
}

fn plr_morphism(expression: &CoreExpr) -> Result<TonalMorphism, String> {
    let CoreForm::Component {
        identity,
        parameters,
        ..
    } = &expression.form
    else {
        return Err("right side of typed PLR application is not a component".to_owned());
    };
    if identity.component != PLR {
        return Err(format!(
            "typed tonal adapter does not provide transform `{}`",
            identity.component
        ));
    }
    let generator = parameter_text(parameters, "generator")?;
    let generator = match generator {
        "parallel" => PlrGenerator::Parallel,
        "leading_tone_exchange" => PlrGenerator::LeadingTone,
        "relative" => PlrGenerator::Relative,
        other => return Err(format!("unknown PLR generator `{other}`")),
    };
    let spelling = match parameter_text(parameters, "spelling")? {
        "flats" => EnharmonicPreference::Flats,
        "sharps" => EnharmonicPreference::Sharps,
        other => return Err(format!("unknown enharmonic preference `{other}`")),
    };
    Ok(TonalMorphism::Plr {
        generator,
        spelling,
    })
}

fn parameter_text<'a>(
    parameters: &'a BTreeMap<String, CoreExpr>,
    name: &str,
) -> Result<&'a str, String> {
    let value = parameters
        .get(name)
        .and_then(|expression| expression.value.as_ref())
        .ok_or_else(|| format!("typed PLR transform requires structural `{name}`"))?;
    match value {
        PackageValue::Text(value) => Ok(value),
        _ => Err(format!("typed PLR parameter `{name}` must be text")),
    }
}

fn progression(program: &ExpandedProgram) -> Result<Vec<TonalChord>, String> {
    let expression = program
        .definitions
        .iter()
        .find_map(|(name, expression)| (name == "plr_path").then_some(expression))
        .ok_or_else(|| "typed tonal example has no `plr_path` definition".to_owned())?;
    let CoreForm::List(expressions) = &expression.form else {
        return Err("`plr_path` must be a structural list".to_owned());
    };
    let sort = chord_sort();
    let mut registry = TransformRegistry::new();
    register_tonal_transform_primitives(&mut registry, &sort).map_err(|error| error.to_string())?;
    expressions
        .iter()
        .map(|expression| expression_chord(expression, &registry, &sort))
        .collect()
}

fn musical_context() -> MusicalContext {
    let theory = TheoryRef::new("neume.tonal.theory", "1").expect("theory is valid");
    let model = ModelRef::new(
        &theory,
        "neume.tonal.model.keyboard",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model is valid");
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(23),
    )
    .with_ensemble(
        EnsembleCapabilities::new()
            .with_max_simultaneous_entities(8)
            .expect("polyphony is valid"),
    )
    .build()
    .expect("context is valid")
}

fn provenance(operation: &str) -> StructuralProvenance {
    StructuralProvenance::new(
        PackageRef::new(PACKAGE, "1.0.0").expect("package is valid"),
        StructuralOperation::new(operation).expect("operation is valid"),
        [ProvenanceSource::whole(
            SourceReference::new("examples/gis_walk.neu").expect("source is valid"),
        )],
        ExtensionPayload::new(),
    )
    .expect("provenance is valid")
}

fn realization_request(
    context: &MusicalContext,
    chord: &TonalChord,
    position: usize,
    policy: RealizationPolicy,
) -> RealizationRequest {
    let entity = Entity::new(
        context,
        EntityKey::new(format!("plr_path.{position}")).expect("entity key is valid"),
        EntityKind::new("neume.tonal.chord").expect("entity kind is valid"),
        ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new("symbol").expect("field key is valid"),
            ExtensionValue::Text(
                ExtensionText::new(ChordSymbol::from(chord.clone()).emit())
                    .expect("symbol text is valid"),
            ),
        )])
        .expect("payload is valid"),
    );
    let entity_id = entity.id();
    let mut builder = MusicalDiagram::builder(context);
    builder.add_entity(entity).expect("entity inserts");
    let diagram = builder.build().expect("diagram builds");
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, BAR_TICKS).expect("bar interval is valid")),
        [entity_id],
        [],
    )
    .expect("region is valid");
    let analysis = Analysis::new(
        context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("neume.tonal.frame", "1").expect("frame is valid"),
            AnalysisKind::new("neume.tonal.keyboard_voicing").expect("analysis kind is valid"),
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("neume.tonal.authored").expect("method is valid"),
                PackageRef::new(PACKAGE, "1.0.0").expect("package is valid"),
                [],
                ExtensionPayload::new(),
            )
            .expect("analysis provenance is valid"),
            AnalysisAuthority::Authored,
            AnalysisStatus::Prescriptive,
        ),
    )
    .expect("analysis is valid");
    let analysis_id = analysis.id();
    let mut overlay = AnalysisOverlay::new(&region);
    overlay.add(analysis).expect("analysis inserts");
    let selected = overlay
        .select_for_realization(
            analysis_id,
            RealizationKind::new("neume.tonal.keyboard").expect("kind is valid"),
            ExtensionPayload::new(),
        )
        .expect("analysis selects");
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new(PACKAGE, "1.0.0").expect("package is valid"),
        context.model(),
        TransformSortName::new("chord").expect("sort is valid"),
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("neume.tonal.realize.keyboard").expect("transform name is valid"),
        ExtensionPayload::new(),
        None,
    )
    .expect("transform term is valid");
    RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            diagram,
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            policy,
            DeterministicSeedPath::root(100 + u64::try_from(position).expect("position fits u64")),
            provenance("keyboard.request"),
        ),
    )
    .expect("request is valid")
}

fn materialize(program: &ExpandedProgram) -> Result<Vec<NamedMaterialization>, Box<str>> {
    let progression = progression(program).map_err(String::into_boxed_str)?;
    let range = MidiRange::new(48, 84).map_err(|error| error.to_string().into_boxed_str())?;
    let spec = KeyboardVoicingSpec::close(range)
        .with_texture(VoicingTexture::Drop2)
        .with_doubling(Doubling::Root)
        .with_motion(ArpeggioMotion::Block, PhraseMotion::Sustain);
    let plan = KeyboardVoicingPlan::new(progression.clone(), spec.clone())
        .and_then(|plan| plan.with_maximum_candidates(24))
        .map_err(|error| error.to_string().into_boxed_str())?;
    let context = musical_context();
    let policy = plan
        .realization_policy()
        .map_err(|error| error.to_string().into_boxed_str())?;
    let requests = progression
        .iter()
        .enumerate()
        .map(|(position, chord)| realization_request(&context, chord, position, policy.clone()))
        .collect::<Vec<_>>();

    let mut generators = CandidateGeneratorRegistry::new();
    generators
        .register(
            KeyboardVoicingGenerator::new(context, plan)
                .map_err(|error| error.to_string().into_boxed_str())?,
        )
        .map_err(|error| error.to_string().into_boxed_str())?;
    let mut hard = neume_realize::HardConstraintRegistry::new();
    let mut soft = SoftPolicyRegistry::new();
    register_keyboard_policy_evaluators(&mut hard, &mut soft)
        .map_err(|error| error.to_string().into_boxed_str())?;
    let search = RealizationEngine::new(generators, hard, soft)
        .realize(&requests)
        .map_err(|error| error.to_string().into_boxed_str())?;

    let mut materializers = MaterializationRegistry::new();
    materializers
        .register(
            KeyboardMaterializer::from_spec(BAR_TICKS, 76, 0, &spec)
                .map_err(|error| error.to_string().into_boxed_str())?,
        )
        .map_err(|error| error.to_string().into_boxed_str())?;
    let materializer = MaterializerName::new("neume.tonal.keyboard.materializer.midi")
        .map_err(|error| error.to_string().into_boxed_str())?;
    let segments = requests
        .iter()
        .enumerate()
        .map(|(position, request)| {
            let result = search
                .finalize(position, request)
                .map_err(|error| error.to_string().into_boxed_str())?;
            let plan = materializers
                .materialize(&materializer, &result)
                .map_err(|error| error.to_string().into_boxed_str())?;
            let offset = BAR_TICKS
                .checked_mul(i64::try_from(position).expect("position fits i64"))
                .ok_or_else(|| {
                    "PLR progression offset overflow"
                        .to_owned()
                        .into_boxed_str()
                })?;
            NamedMaterializationSegment::new(offset, plan)
                .map_err(|error| error.to_string().into_boxed_str())
        })
        .collect::<Result<Vec<_>, Box<str>>>()?;
    NamedMaterialization::sequence("plr_path", segments)
        .map(|materialization| vec![materialization])
        .map_err(|error| error.to_string().into_boxed_str())
}

pub(crate) fn schedule(program: &Program) -> Result<Schedule, String> {
    let packages = package_registry();
    schedule_with_realization(program, &packages, &materialize)
        .map_err(|error| format!("schedule: {error}"))
}
