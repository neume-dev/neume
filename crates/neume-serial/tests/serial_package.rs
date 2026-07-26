#![allow(missing_docs)]

use neume_package::{
    ComponentRequest, PackageId, PackageRegistry, PackageValue, ParameterValueKind, RegistryId,
    StableKey,
};
use neume_serial::{
    OrderedSeries, PitchClassSet, decode_ordered_series_value, decode_pitch_class_set_value,
    decode_serial_realization_plan, encode_ordered_series_value, encode_pitch_class_set_value,
    serial_package_definition,
};
use std::collections::BTreeMap;

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("test key is valid")
}

fn raw(values: impl IntoIterator<Item = i64>) -> PackageValue {
    PackageValue::List(values.into_iter().map(PackageValue::Integer).collect())
}

#[test]
fn unordered_and_ordered_values_have_strictly_distinct_wire_tags() {
    let set = PitchClassSet::try_new([7, 0, 4, 7]).unwrap();
    let series = OrderedSeries::try_new([7, 0, 4, 7]).unwrap();
    let set_value = encode_pitch_class_set_value(set);
    let series_value = encode_ordered_series_value(&series);

    assert_eq!(decode_pitch_class_set_value(&set_value).unwrap(), set);
    assert_eq!(decode_ordered_series_value(&series_value).unwrap(), series);
    assert!(decode_ordered_series_value(&set_value).is_err());
    assert!(decode_pitch_class_set_value(&series_value).is_err());
}

#[test]
fn certified_package_registers_both_models_and_every_component() {
    let mut registry =
        PackageRegistry::new(RegistryId::new("test.neume.serial").expect("registry id is valid"));
    let snapshot = registry
        .register(serial_package_definition().expect("lawful definition builds"))
        .expect("serial package registers");
    let package = snapshot
        .package(
            &PackageId::new("org.neume.theory.pitch_class_set_serial")
                .expect("package id is valid"),
        )
        .expect("package is installed");

    assert_eq!(package.vocabulary.object_sorts.len(), 11);
    assert_eq!(package.constructors.len(), 5);
    assert_eq!(package.analyses.len(), 5);
    assert_eq!(package.typed_transforms.len(), 7);
    assert_eq!(package.realizers.len(), 1);
    assert_eq!(package.model_evidence.len(), 2);
    assert_eq!(package.provenance.sources.len(), 3);
    assert_eq!(package.modeling_limits.len(), 5);
    let set_sort = package
        .vocabulary
        .object_sorts
        .iter()
        .find(|sort| sort.key.as_str() == "neume.serial.sort.pitch_class_set")
        .expect("set sort is declared");
    assert!(set_sort.description.contains("no root or chord quality"));
    let multiply = package
        .typed_transforms
        .iter()
        .find(|component| component.key.as_str() == "neume.serial.transform.set_multiply")
        .expect("set multiplication is declared");
    assert_eq!(multiply.parameters.len(), 1);
    assert_eq!(multiply.parameters[0].key.as_str(), "parameter");
    assert_eq!(
        multiply.parameters[0].value_kind,
        ParameterValueKind::Integer
    );
    assert!(multiply.parameters[0].required);
    let relation = package
        .analyses
        .iter()
        .find(|component| component.key.as_str() == "neume.serial.analysis.set_class_relations")
        .expect("set-class relation is declared");
    assert_eq!(
        relation.parameters[0].value_kind,
        ParameterValueKind::Sort(key("neume.serial.sort.pitch_class_set"))
    );

    let set = snapshot
        .invoke(
            &key("neume.serial.constructor.pitch_class_set"),
            &ComponentRequest::new(raw([7, 0, 4, 7])),
        )
        .expect("set constructs");
    let series = snapshot
        .invoke(
            &key("neume.serial.constructor.ordered_series"),
            &ComponentRequest::new(raw([7, 0, 4, 7])),
        )
        .expect("series constructs");
    assert_eq!(
        decode_pitch_class_set_value(&set).unwrap().pitch_classes(),
        vec![0, 4, 7]
    );
    assert_eq!(
        decode_ordered_series_value(&series)
            .unwrap()
            .pitch_classes(),
        vec![7, 0, 4, 7]
    );

    let prime = snapshot
        .invoke(
            &key("neume.serial.analysis.prime_form"),
            &ComponentRequest::new(set.clone()),
        )
        .expect("prime form evaluates");
    assert_eq!(prime, raw([0, 3, 7]));

    let retrograde = snapshot
        .invoke(
            &key("neume.serial.transform.series_retrograde"),
            &ComponentRequest::new(series),
        )
        .expect("retrograde evaluates");
    assert_eq!(
        decode_ordered_series_value(&retrograde)
            .unwrap()
            .pitch_classes(),
        vec![7, 4, 0, 7]
    );

    let invalid = ComponentRequest::new(set).with_parameters(BTreeMap::from([(
        key("parameter"),
        PackageValue::Integer(6),
    )]));
    assert!(
        snapshot
            .invoke(&key("neume.serial.transform.set_multiply"), &invalid)
            .expect_err("nonunit multiplication is inapplicable")
            .to_string()
            .contains("not a unit")
    );
    let extra_parameter = ComponentRequest::new(retrograde)
        .with_parameters(BTreeMap::from([(key("unused"), PackageValue::Unit)]));
    assert!(
        snapshot
            .invoke(
                &key("neume.serial.transform.series_retrograde"),
                &extra_parameter,
            )
            .expect_err("unknown parameters are rejected")
            .to_string()
            .contains("expects parameters []")
    );

    let projection = snapshot.projection();
    assert_eq!(projection.packages[0].models.len(), 2);
    assert!(projection.packages[0].models.iter().any(|model| {
        model.model == "neume.model.twelve_pitch_class_sets"
            && model.capabilities == ["neume.serial.capability.pitch_class_sets"]
    }));
    assert!(projection.packages[0].models.iter().any(|model| {
        model.model == "neume.model.twelve_pitch_class_ordered_series"
            && model.capabilities == ["neume.serial.capability.affine_order_action"]
    }));
}

#[test]
fn package_builds_an_explicit_checked_realization_plan() {
    let mut registry = PackageRegistry::new(
        RegistryId::new("test.neume.serial.realization").expect("registry id is valid"),
    );
    let snapshot = registry
        .register(serial_package_definition().expect("lawful definition builds"))
        .expect("serial package registers");
    let source = encode_ordered_series_value(&OrderedSeries::try_new([0, 1, 4, 2]).unwrap());
    let series = encode_ordered_series_value(&OrderedSeries::try_new([2, 4, 1, 0]).unwrap());
    let pitch = snapshot
        .invoke(
            &key("neume.serial.constructor.register_path"),
            &ComponentRequest::new(raw([60, 64, 67, 72])),
        )
        .expect("register path constructs");
    let rhythm = snapshot
        .invoke(
            &key("neume.serial.constructor.event_rhythm"),
            &ComponentRequest::new(raw([0, 240, 600, 960])).with_parameters(BTreeMap::from([
                (key("durations"), raw([180, 300, 180, 420])),
                (key("velocities"), raw([84, 70, 90, 76])),
            ])),
        )
        .expect("event rhythm constructs");
    let encoded = snapshot
        .invoke(
            &key("neume.serial.constructor.realization_plan"),
            &ComponentRequest::new(series).with_parameters(BTreeMap::from([
                (key("form"), PackageValue::Text("retrograde".to_owned())),
                (key("parameter"), PackageValue::Integer(0)),
                (key("partitions"), raw([2, 2])),
                (key("registers"), pitch),
                (key("source"), source),
                (key("timing"), rhythm),
            ])),
        )
        .expect("realization plan constructs");
    let plan = decode_serial_realization_plan(&encoded).expect("realization plan decodes");
    assert_eq!(plan.form().label(), "R0");
    assert_eq!(plan.partitions(), &[2, 2]);
    assert_eq!(plan.series().pitch_classes(), &[2, 4, 1, 0]);
}

#[test]
fn package_relation_adapters_retain_structural_evidence() {
    let mut registry = PackageRegistry::new(
        RegistryId::new("test.neume.serial.relations").expect("registry id is valid"),
    );
    let snapshot = registry
        .register(serial_package_definition().expect("lawful definition builds"))
        .expect("serial package registers");
    let z15 = encode_pitch_class_set_value(PitchClassSet::try_new([0, 1, 4, 6]).unwrap());
    let z29 = encode_pitch_class_set_value(PitchClassSet::try_new([0, 1, 3, 7]).unwrap());
    let request = ComponentRequest::new(z15).with_parameters(BTreeMap::from([(key("other"), z29)]));
    let PackageValue::Record(fields) = snapshot
        .invoke(&key("neume.serial.analysis.set_class_relations"), &request)
        .expect("set relation evaluates")
    else {
        panic!("relation analysis must return a record");
    };
    let PackageValue::List(relations) = fields
        .get(&key("relations"))
        .expect("relations field exists")
    else {
        panic!("relations must be a list");
    };
    assert_eq!(relations.len(), 1);
    assert!(format!("{relations:?}").contains("z_related"));
}
