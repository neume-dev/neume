#![allow(missing_docs)]

use std::collections::BTreeMap;

use neume_modal::{
    ModalGesturePolicy, ModalRealizationError, decode_modal_realization_plan,
    modal_package_definition,
};
use neume_package::{
    ComponentRequest, PackageId, PackageRegistry, PackageValue, RegistryId, StableKey,
};

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("test key is valid")
}

fn params<const N: usize>(fields: [(&str, PackageValue); N]) -> BTreeMap<StableKey, PackageValue> {
    fields
        .into_iter()
        .map(|(name, value)| (key(name), value))
        .collect()
}

fn invoke(
    snapshot: &neume_package::RegistrySnapshot,
    component: &str,
    input: PackageValue,
    parameters: BTreeMap<StableKey, PackageValue>,
) -> Result<PackageValue, neume_package::PackageRegistryError> {
    snapshot.invoke(
        &key(component),
        &ComponentRequest::new(input).with_parameters(parameters),
    )
}

#[test]
fn package_registers_the_complete_directional_boundary() {
    let mut registry =
        PackageRegistry::new(RegistryId::new("test.neume.modal.package").expect("registry id"));
    let snapshot = registry
        .register(modal_package_definition().expect("modal definition builds"))
        .expect("modal package registers");
    let contract = snapshot
        .package(&PackageId::new("org.neume.theory.directional_modal").unwrap())
        .expect("modal package is installed");

    assert_eq!(contract.constructors.len(), 5);
    assert_eq!(contract.typed_transforms.len(), 1);
    assert_eq!(contract.realizers.len(), 1);
    assert_eq!(
        contract.typed_transforms[0].key.as_str(),
        "neume.modal.transform.target_fixed_midi"
    );
    assert_eq!(
        contract.realizers[0].key.as_str(),
        "neume.modal.realizer.fixed_midi"
    );
}

#[test]
fn target_policy_is_explicit_and_modal_evidence_survives_realization() {
    let mut registry =
        PackageRegistry::new(RegistryId::new("test.neume.modal.realize").expect("registry id"));
    let snapshot = registry
        .register(modal_package_definition().expect("modal definition builds"))
        .expect("modal package registers");
    let framework = invoke(
        &snapshot,
        "neume.modal.constructor.pedagogical_yaman",
        PackageValue::Unit,
        BTreeMap::new(),
    )
    .unwrap();
    let route = invoke(
        &snapshot,
        "neume.modal.constructor.yaman_opening",
        framework.clone(),
        BTreeMap::new(),
    )
    .unwrap();
    let target_parameters = |policy: &str| {
        params([
            ("base_midi", PackageValue::Integer(60)),
            ("framework", framework.clone()),
            ("gesture_policy", PackageValue::Text(policy.to_owned())),
            ("step_ticks", PackageValue::Integer(360)),
            ("velocity", PackageValue::Integer(84)),
        ])
    };

    let rejected = invoke(
        &snapshot,
        "neume.modal.transform.target_fixed_midi",
        route.clone(),
        target_parameters("reject_continuous"),
    )
    .expect_err("continuous gestures need an explicit fixed-target approximation");
    assert!(rejected.to_string().contains("discrete_positions"));

    let encoded = invoke(
        &snapshot,
        "neume.modal.transform.target_fixed_midi",
        route,
        target_parameters("discrete_positions"),
    )
    .unwrap();
    let plan = decode_modal_realization_plan(&encoded).expect("checked plan round trips");
    assert_eq!(
        plan.framework().name(),
        "tradition.hindustani.yaman.pedagogical"
    );
    assert_eq!(plan.gesture_policy(), ModalGesturePolicy::DiscretePositions);

    let events = plan.realize_midi().expect("selected policy realizes");
    assert_eq!(events.len(), 16);
    assert!(events.iter().any(|event| {
        event.movement_label == "approach.Ga.through.Re" && event.movement_kind == "gesture"
    }));
    assert!(events.iter().any(|event| {
        event.register_band.as_deref() == Some("madhya.to.tara") && event.register == 0
    }));
    assert!(events.iter().any(|event| {
        event.movement_kind == "traverse"
            && event.direction == Some(neume_modal::MelodicDirection::Descending)
    }));
    assert!(events.iter().any(|event| {
        event.movement_kind == "cadence"
            && event.movement_reference.as_deref() == Some("return.to.Sa")
            && event.movement_label == "cadence.n.R.S"
    }));
    assert!(events.iter().any(|event| event.continuous_gestures > 0));
}

#[test]
fn unsupported_policy_and_invalid_route_do_not_silently_degrade() {
    let framework = neume_modal::pedagogical_yaman().unwrap();
    let route = neume_modal::pedagogical_yaman_opening().unwrap();
    assert_eq!(
        neume_modal::ModalRealizationPlan::new(
            framework,
            route,
            60,
            360,
            84,
            ModalGesturePolicy::RejectContinuous,
        ),
        Err(ModalRealizationError::UnsupportedContinuousGesture)
    );
}
