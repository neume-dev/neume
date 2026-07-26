#![allow(missing_docs)]

use neume_serial::{
    OrderedSeries, PitchClassSet, SerialValue, SeriesTransform, SetTransform,
    register_serial_transform_primitives, series_transform_term, set_transform_term,
};
use neume_structure::{
    ExtensionKey, ExtensionValue, ModelContextRequirements, ModelRef, PackageRef, TheoryRef,
};
use neume_transform::{
    TransformClass, TransformDatum, TransformEvaluation, TransformEvaluationError,
    TransformExecutionEnvironment, TransformName, TransformRegistry, TransformSort,
    TransformSortName, TransformSortRef, TransformValue,
};

fn sorts() -> (TransformSort, TransformSort) {
    let theory = TheoryRef::new("neume.serial.theory", "1").expect("theory reference is valid");
    let model = ModelRef::new(
        &theory,
        "neume.serial.model",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model reference is valid");
    let package = PackageRef::new("org.neume.theory.pitch_class_set_serial", "1.0.0")
        .expect("package reference is valid");
    let set = TransformSort::atom(TransformSortRef::new(
        package.clone(),
        &model,
        TransformSortName::new("pitch_class_set").expect("sort name is valid"),
    ));
    let series = TransformSort::atom(TransformSortRef::new(
        package,
        &model,
        TransformSortName::new("ordered_series").expect("sort name is valid"),
    ));
    (set, series)
}

fn registry(set: &TransformSort, series: &TransformSort) -> TransformRegistry<SerialValue> {
    let mut registry = TransformRegistry::new();
    register_serial_transform_primitives(&mut registry, set, series)
        .expect("serial primitives register");
    registry
}

fn environment() -> TransformExecutionEnvironment {
    TransformExecutionEnvironment::offline(8, 32).expect("budgets are positive")
}

fn atom(evaluation: &TransformEvaluation<SerialValue>) -> &SerialValue {
    match evaluation.outputs()[0].datum().value() {
        TransformValue::Atom(value) => value,
        TransformValue::Tensor(_) => panic!("serial primitive returned a tensor"),
    }
}

fn evidence<'a>(
    evaluation: &'a TransformEvaluation<SerialValue>,
    name: &str,
) -> &'a ExtensionValue {
    evaluation.outputs()[0].steps()[0]
        .evidence()
        .get(&ExtensionKey::new(name).expect("evidence key is valid"))
        .expect("evidence field exists")
}

#[test]
fn declarations_distinguish_sorts_classes_and_applicability() {
    let (set, series) = sorts();
    let registry = registry(&set, &series);
    for (name, expected_sort, expected_class) in [
        (
            "neume.serial.set.transpose",
            &set,
            TransformClass::TotalDeterministicPure,
        ),
        (
            "neume.serial.set.invert",
            &set,
            TransformClass::TotalDeterministicPure,
        ),
        ("neume.serial.set.multiply", &set, TransformClass::Partial),
        (
            "neume.serial.series.transpose",
            &series,
            TransformClass::TotalDeterministicPure,
        ),
        (
            "neume.serial.series.invert",
            &series,
            TransformClass::TotalDeterministicPure,
        ),
        (
            "neume.serial.series.multiply",
            &series,
            TransformClass::Partial,
        ),
        (
            "neume.serial.series.retrograde",
            &series,
            TransformClass::TotalDeterministicPure,
        ),
    ] {
        let declaration = registry
            .declaration(&TransformName::new(name).expect("operation name is valid"))
            .expect("primitive is registered");
        assert_eq!(declaration.signature().source(), expected_sort);
        assert_eq!(declaration.signature().target(), expected_sort);
        assert_eq!(
            declaration.signature().primitive_class(),
            Some(expected_class)
        );
        assert_eq!(declaration.max_outputs(), 1);
    }
    assert!(
        registry
            .declaration(
                &TransformName::new("neume.serial.set.retrograde")
                    .expect("operation name is valid")
            )
            .is_err(),
        "unordered sets must not acquire a meaningless retrograde"
    );
}

#[test]
fn total_set_operation_runs_with_inverse_and_applicability_evidence() {
    let (set_sort, series_sort) = sorts();
    let registry = registry(&set_sort, &series_sort);
    let term =
        set_transform_term(set_sort.clone(), SetTransform::Transpose(5)).expect("term builds");
    let source = PitchClassSet::try_new([0, 4, 7]).unwrap();
    let evaluation = registry
        .evaluate(
            &term,
            TransformDatum::atom(set_sort, SerialValue::Set(source)),
            &environment(),
        )
        .expect("total transform evaluates");
    assert_eq!(
        atom(&evaluation),
        &SerialValue::Set(PitchClassSet::try_new([0, 5, 9]).unwrap())
    );
    assert_eq!(
        evidence(&evaluation, "applicable"),
        &ExtensionValue::Boolean(true)
    );
    assert_eq!(
        evidence(&evaluation, "invertible"),
        &ExtensionValue::Boolean(true)
    );
    assert_eq!(
        evidence(&evaluation, "inverse_parameter"),
        &ExtensionValue::Count(7)
    );
}

#[test]
fn nonunit_multiplication_is_a_zero_output_partial_transform() {
    let (set_sort, series_sort) = sorts();
    let registry = registry(&set_sort, &series_sort);
    let term = series_transform_term(series_sort.clone(), SeriesTransform::Multiply(6))
        .expect("partial term builds before applicability is known");
    let source = OrderedSeries::try_new(0_u8..12).unwrap();
    let evaluation = registry
        .evaluate(
            &term,
            TransformDatum::atom(series_sort, SerialValue::Series(source)),
            &environment(),
        )
        .expect("inapplicable partial transform evaluates to no alternatives");
    assert!(evaluation.outputs().is_empty());

    let unit = series_transform_term(
        term.signature().source().clone(),
        SeriesTransform::Multiply(5),
    )
    .expect("unit term builds");
    let evaluation = registry
        .evaluate(
            &unit,
            TransformDatum::atom(
                unit.signature().source().clone(),
                SerialValue::Series(OrderedSeries::try_new([0, 1, 2]).unwrap()),
            ),
            &environment(),
        )
        .expect("unit multiplication applies");
    assert_eq!(
        atom(&evaluation),
        &SerialValue::Series(OrderedSeries::try_new([0, 5, 10]).unwrap())
    );
    assert_eq!(
        evidence(&evaluation, "applicability"),
        &ExtensionValue::Symbol(
            ExtensionKey::new("unit_modulo_twelve").expect("evidence symbol is valid")
        )
    );
    assert_eq!(
        evidence(&evaluation, "inverse_parameter"),
        &ExtensionValue::Count(5)
    );
}

#[test]
fn series_retrograde_preserves_ordered_sort_and_rejects_forged_set_value() {
    let (set_sort, series_sort) = sorts();
    let registry = registry(&set_sort, &series_sort);
    let term = series_transform_term(series_sort.clone(), SeriesTransform::Retrograde).unwrap();
    let row = OrderedSeries::try_new([0, 1, 4, 2]).unwrap();
    let evaluation = registry
        .evaluate(
            &term,
            TransformDatum::atom(series_sort.clone(), SerialValue::Series(row)),
            &environment(),
        )
        .expect("retrograde evaluates");
    assert_eq!(
        atom(&evaluation),
        &SerialValue::Series(OrderedSeries::try_new([2, 4, 1, 0]).unwrap())
    );

    assert!(matches!(
        registry.evaluate(
            &term,
            TransformDatum::atom(
                series_sort,
                SerialValue::Set(PitchClassSet::try_new([0, 1, 4, 2]).unwrap())
            ),
            &environment(),
        ),
        Err(TransformEvaluationError::PrimitiveFailed { reason, .. })
            if reason.contains("unordered-set")
    ));

    let set_term = set_transform_term(set_sort.clone(), SetTransform::Invert(0)).unwrap();
    assert!(matches!(
        registry.evaluate(
            &set_term,
            TransformDatum::atom(
                set_sort,
                SerialValue::Series(OrderedSeries::try_new([0, 1]).unwrap())
            ),
            &environment(),
        ),
        Err(TransformEvaluationError::PrimitiveFailed { reason, .. })
            if reason.contains("ordered-series")
    ));
}
