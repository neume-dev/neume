#![allow(missing_docs)]

use neume_structure::{
    ExtensionKey, ExtensionPayload, ExtensionValue, ModelContextRequirements, ModelRef, PackageRef,
    TheoryRef,
};
use neume_tonal::{
    AlteredDegree, ChordSymbol, DiscoveryPolicy, EnharmonicPreference, PlrGenerator,
    SpelledPitchClass, TonalChord, TonalContext, TonalMode, TonalMorphism,
    register_tonal_transform_primitives, tonal_discovery_term, tonal_transform_term,
};
use neume_transform::{
    TransformClass, TransformDatum, TransformEvaluationError, TransformExecutionEnvironment,
    TransformName, TransformRegistry, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformStepKind, TransformTerm, TransformValue,
};

fn pitch(value: &str) -> SpelledPitchClass {
    value.parse().expect("test pitch is valid")
}

fn chord(value: &str) -> TonalChord {
    match ChordSymbol::parse(value)
        .expect("test chord parses")
        .into_sonority()
    {
        neume_tonal::TonalSonority::Chord(chord) => chord,
        neume_tonal::TonalSonority::Polychord(_) => panic!("test helper expects one chord"),
    }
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
        PackageRef::new("org.neume.tonal.western", "1.0.0").expect("package ref is valid"),
        &model,
        TransformSortName::new("chord").expect("sort name is valid"),
    ))
}

fn registry(sort: &TransformSort) -> TransformRegistry<TonalChord> {
    let mut registry = TransformRegistry::new();
    register_tonal_transform_primitives(&mut registry, sort).expect("tonal primitives register");
    registry
}

fn environment() -> TransformExecutionEnvironment {
    TransformExecutionEnvironment::offline(32, 64).expect("budgets are nonzero")
}

fn output_chord(
    evaluation: &neume_transform::TransformEvaluation<TonalChord>,
    index: usize,
) -> &TonalChord {
    match evaluation.outputs()[index].datum().value() {
        TransformValue::Atom(chord) => chord,
        TransformValue::Tensor(_) => panic!("tonal registry returned a tensor"),
    }
}

fn evidence<'a>(
    evaluation: &'a neume_transform::TransformEvaluation<TonalChord>,
    output: usize,
    name: &str,
) -> &'a ExtensionValue {
    evaluation.outputs()[output].steps()[0]
        .evidence()
        .get(&ExtensionKey::new(name).expect("evidence key is valid"))
        .expect("evidence field exists")
}

#[test]
fn registry_declares_partial_functions_and_relational_discovery() {
    let sort = chord_sort();
    let registry = registry(&sort);

    for operation in [
        "neume.tonal.transform.axis_reflection",
        "neume.tonal.transform.chromatic_mediant",
        "neume.tonal.transform.inversion",
        "neume.tonal.transform.modal_interchange",
        "neume.tonal.transform.plr",
        "neume.tonal.transform.secondary_dominant",
        "neume.tonal.transform.tritone_substitution",
    ] {
        let declaration = registry
            .declaration(&TransformName::new(operation).expect("operation is valid"))
            .expect("deterministic primitive is registered");
        assert_eq!(
            declaration.signature().primitive_class(),
            Some(TransformClass::Partial)
        );
        assert_eq!(declaration.signature().source(), &sort);
        assert_eq!(declaration.signature().target(), &sort);
        assert_eq!(declaration.max_outputs(), 1);
    }

    let discovery = registry
        .declaration(
            &TransformName::new("neume.tonal.discovery.related_chords")
                .expect("operation is valid"),
        )
        .expect("discovery is registered");
    assert_eq!(
        discovery.signature().primitive_class(),
        Some(TransformClass::Relational)
    );
    assert_eq!(discovery.max_outputs(), 32);
}

#[test]
fn deterministic_term_runs_through_shared_registry_with_evidence() {
    let sort = chord_sort();
    let registry = registry(&sort);
    let term = tonal_transform_term(
        sort.clone(),
        &TonalMorphism::Inversion {
            bass_degree: AlteredDegree::natural(3).expect("degree is valid"),
        },
    )
    .expect("typed inversion term builds");
    let evaluation = registry
        .evaluate(
            &term,
            TransformDatum::atom(sort, chord("Cmaj7")),
            &environment(),
        )
        .expect("shared runtime evaluates inversion");

    assert_eq!(evaluation.outputs().len(), 1);
    assert_eq!(
        ChordSymbol::from(output_chord(&evaluation, 0).clone()).emit(),
        "Cmaj7/E"
    );
    assert!(matches!(
        evaluation.outputs()[0].steps()[0].kind(),
        TransformStepKind::Primitive(name)
            if name.as_str() == "neume.tonal.transform.inversion"
    ));
    assert!(matches!(
        evidence(&evaluation, 0, "operation"),
        ExtensionValue::Symbol(value)
            if value.as_str() == "neume.tonal.transform.inversion"
    ));
    assert!(matches!(
        evidence(&evaluation, 0, "explanation"),
        ExtensionValue::Text(value) if value.as_str().contains("degree 3")
    ));
}

#[test]
fn sequential_plr_term_preserves_both_registered_morphism_steps() {
    let sort = chord_sort();
    let registry = registry(&sort);
    let parallel = tonal_transform_term(
        sort.clone(),
        &TonalMorphism::Plr {
            generator: PlrGenerator::Parallel,
            spelling: EnharmonicPreference::Flats,
        },
    )
    .expect("parallel term builds");
    let relative = tonal_transform_term(
        sort.clone(),
        &TonalMorphism::Plr {
            generator: PlrGenerator::Relative,
            spelling: EnharmonicPreference::Flats,
        },
    )
    .expect("relative term builds");
    let term = TransformTerm::sequential(
        TransformSignature::new(sort.clone(), sort.clone(), TransformClass::Partial),
        vec![parallel, relative],
    )
    .expect("PLR terms compose");
    let evaluation = registry
        .evaluate(
            &term,
            TransformDatum::atom(sort, chord("C")),
            &environment(),
        )
        .expect("shared runtime evaluates PLR path");

    assert_eq!(
        ChordSymbol::from(output_chord(&evaluation, 0).clone()).emit(),
        "Eb"
    );
    assert_eq!(evaluation.outputs()[0].steps().len(), 2);
    for step in evaluation.outputs()[0].steps() {
        assert!(matches!(
            step.evidence()
                .get(&ExtensionKey::new("plr_source_root").expect("evidence key is valid")),
            Some(ExtensionValue::Count(_))
        ));
        assert!(matches!(
            step.evidence()
                .get(&ExtensionKey::new("plr_target_root").expect("evidence key is valid")),
            Some(ExtensionValue::Count(_))
        ));
    }
}

#[test]
fn discovery_runs_as_bounded_ranked_relation() {
    let sort = chord_sort();
    let registry = registry(&sort);
    let term = tonal_discovery_term(
        sort.clone(),
        TonalContext::new(pitch("C"), TonalMode::Major),
        DiscoveryPolicy::Adventurous,
    )
    .expect("discovery term builds");
    let evaluation = registry
        .evaluate(
            &term,
            TransformDatum::atom(sort, chord("C")),
            &environment(),
        )
        .expect("shared runtime evaluates discovery");

    assert!(evaluation.outputs().len() > 4);
    for (rank, output) in evaluation.outputs().iter().enumerate() {
        let step = &output.steps()[0];
        assert!(step.profile().contains(TransformClass::Relational));
        let expected_rank = u64::try_from(rank).expect("test rank fits u64");
        assert!(matches!(
            step.evidence()
                .get(&ExtensionKey::new("rank").expect("evidence key is valid")),
            Some(ExtensionValue::Count(value)) if *value == expected_rank
        ));
        assert!(matches!(
            step.evidence().get(
                &ExtensionKey::new("ranking_policy").expect("evidence key is valid")
            ),
            Some(ExtensionValue::Symbol(value))
                if value.as_str() == "common_tones_then_root_motion"
        ));
        assert!(matches!(
            step.evidence().get(
                &ExtensionKey::new("context_tonic").expect("evidence key is valid")
            ),
            Some(ExtensionValue::Text(value)) if value.as_str() == "C"
        ));
    }
}

#[test]
fn applicability_and_argument_failures_surface_at_one_shared_boundary() {
    let sort = chord_sort();
    let registry = registry(&sort);
    let tritone = tonal_transform_term(
        sort.clone(),
        &TonalMorphism::TritoneSubstitution {
            spelling: EnharmonicPreference::Flats,
        },
    )
    .expect("tritone term builds");
    assert!(matches!(
        registry.evaluate(
            &tritone,
            TransformDatum::atom(sort.clone(), chord("Cmaj7")),
            &environment(),
        ),
        Err(TransformEvaluationError::PrimitiveFailed { reason, .. })
            if reason.contains("requires a major triad with a minor seventh")
    ));

    let malformed = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort.clone(), TransformClass::Partial),
        TransformName::new("neume.tonal.transform.inversion").expect("operation is valid"),
        ExtensionPayload::new(),
        None,
    )
    .expect("the generic term is structurally valid");
    assert!(matches!(
        registry.evaluate(
            &malformed,
            TransformDatum::atom(sort, chord("C")),
            &environment(),
        ),
        Err(TransformEvaluationError::PrimitiveFailed { reason, .. })
            if reason.contains("expected fields alteration, degree")
    ));
}
