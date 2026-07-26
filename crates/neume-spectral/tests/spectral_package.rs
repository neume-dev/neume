#![allow(missing_docs)]

use std::collections::BTreeMap;

use neume_package::{
    ComponentRequest, PackageId, PackageRegistry, PackageValue, RegistryId, StableKey,
};
use neume_spectral::{decode_spectral_realization_plan, spectral_package_definition};
use neume_structure::TuningRatio;

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("test key is valid")
}

fn params<const N: usize>(fields: [(&str, PackageValue); N]) -> BTreeMap<StableKey, PackageValue> {
    fields
        .into_iter()
        .map(|(name, value)| (key(name), value))
        .collect()
}

fn construct(
    snapshot: &neume_package::RegistrySnapshot,
    component: &str,
    input: PackageValue,
    parameters: BTreeMap<StableKey, PackageValue>,
) -> PackageValue {
    snapshot
        .invoke(
            &key(component),
            &ComponentRequest::new(input).with_parameters(parameters),
        )
        .expect("spectral component evaluates")
}

fn ratio(
    snapshot: &neume_package::RegistrySnapshot,
    numerator: i64,
    denominator: i64,
) -> PackageValue {
    construct(
        snapshot,
        "neume.spectral.constructor.ratio",
        PackageValue::Integer(numerator),
        params([("over", PackageValue::Integer(denominator))]),
    )
}

#[test]
fn complete_definition_registers_every_exact_and_target_component() {
    let mut registry = PackageRegistry::new(
        RegistryId::new("test.neume.spectral.package").expect("registry id is valid"),
    );
    let snapshot = registry
        .register(spectral_package_definition().expect("definition builds"))
        .expect("spectral package registers");
    let contract = snapshot
        .package(&PackageId::new("org.neume.ratio-spectral").unwrap())
        .expect("package is installed");

    assert_eq!(contract.constructors.len(), 7);
    assert_eq!(contract.analyses.len(), 1);
    assert_eq!(contract.typed_transforms.len(), 1);
    assert_eq!(contract.realizers.len(), 2);
    assert!(
        contract
            .realizers
            .iter()
            .any(|component| { component.key.as_str() == "neume.spectral.realizer.exact_ratio" })
    );
    assert!(contract.realizers.iter().any(|component| {
        component.key.as_str() == "neume.spectral.realizer.midi_approximation"
    }));
}

#[test]
fn exact_spectrum_trajectory_and_plan_round_trip_without_midi_loss() {
    let mut registry = PackageRegistry::new(
        RegistryId::new("test.neume.spectral.roundtrip").expect("registry id is valid"),
    );
    let snapshot = registry
        .register(spectral_package_definition().expect("definition builds"))
        .expect("spectral package registers");
    let one = ratio(&snapshot, 1, 1);
    let five_four = ratio(&snapshot, 5, 4);
    let three_two = ratio(&snapshot, 3, 2);
    let half = ratio(&snapshot, 1, 2);
    let third = ratio(&snapshot, 1, 3);
    let partials = [
        (one.clone(), 1_i64, one.clone()),
        (five_four.clone(), 3, half),
        (three_two.clone(), 5, third),
    ]
    .into_iter()
    .map(|(frequency, index, amplitude)| {
        construct(
            &snapshot,
            "neume.spectral.constructor.partial",
            frequency,
            params([
                ("amplitude", amplitude),
                ("index", PackageValue::Integer(index)),
            ]),
        )
    })
    .collect::<Vec<_>>();
    let spectrum = construct(
        &snapshot,
        "neume.spectral.constructor.partial_spectrum",
        PackageValue::List(partials),
        BTreeMap::new(),
    );
    let origin = construct(
        &snapshot,
        "neume.spectral.constructor.retuning_point",
        PackageValue::List(vec![one.clone(), five_four.clone(), three_two.clone()]),
        params([("tick", PackageValue::Integer(0))]),
    );
    let destination = construct(
        &snapshot,
        "neume.spectral.constructor.retuning_point",
        PackageValue::List(vec![one, ratio(&snapshot, 6, 5), three_two]),
        params([("tick", PackageValue::Integer(960))]),
    );
    let trajectory = construct(
        &snapshot,
        "neume.spectral.constructor.retuning_trajectory",
        PackageValue::List(vec![origin, destination]),
        BTreeMap::new(),
    );
    let plan = construct(
        &snapshot,
        "neume.spectral.constructor.realization_plan",
        spectrum,
        params([("reference_midi", PackageValue::Integer(57))]),
    );
    let retuned = construct(
        &snapshot,
        "neume.spectral.transform.with_retuning",
        plan,
        params([("trajectory", trajectory)]),
    );
    let decoded =
        decode_spectral_realization_plan(&retuned).expect("exact structural plan decodes");

    assert_eq!(
        decoded.sonority().ratios(),
        &[
            TuningRatio::new(1, 1).unwrap(),
            TuningRatio::new(5, 4).unwrap(),
            TuningRatio::new(3, 2).unwrap(),
        ]
    );
    assert_eq!(decoded.amplitudes()[1], TuningRatio::new(1, 2).unwrap());
    assert_eq!(decoded.reference_midi(), 57);
    assert_eq!(decoded.retuning().unwrap().points().len(), 2);
    assert_eq!(
        decoded.retuning().unwrap().points()[1].ratios()[1],
        TuningRatio::new(6, 5).unwrap()
    );
}

#[test]
fn malformed_exact_inputs_fail_at_the_package_boundary() {
    let mut registry = PackageRegistry::new(
        RegistryId::new("test.neume.spectral.invalid").expect("registry id is valid"),
    );
    let snapshot = registry
        .register(spectral_package_definition().expect("definition builds"))
        .expect("spectral package registers");
    let error = snapshot
        .invoke(
            &key("neume.spectral.constructor.ratio"),
            &ComponentRequest::new(PackageValue::Integer(5))
                .with_parameters(params([("over", PackageValue::Integer(0))])),
        )
        .expect_err("zero denominator is rejected");
    assert!(error.to_string().contains("must be positive"));
}
