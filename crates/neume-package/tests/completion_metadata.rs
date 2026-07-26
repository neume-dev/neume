//! Completion metadata contract tests.

use std::collections::BTreeSet;

use neume_package::{
    CompletionApplicability, CompletionQuery, ComponentContract, ComponentError,
    ComponentImplementation, ComponentKind, ComponentParameter, ComponentRequest, ObjectSort,
    PackageContract, PackageDefinition, PackageId, PackageRegistry, PackageValue, PackageVersion,
    ParameterValueKind, RegistryId, StableKey, completion_items,
};

#[derive(Clone)]
struct Echo(StableKey);

impl ComponentImplementation for Echo {
    fn key(&self) -> StableKey {
        self.0.clone()
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        Ok(request.input.clone())
    }
}

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("fixture key")
}

fn package(value: &str) -> PackageId {
    PackageId::new(value).expect("fixture package")
}

fn fixture_registry() -> neume_package::RegistrySnapshot {
    let version = PackageVersion::new(1, 0, 0);
    let mut registry =
        PackageRegistry::new(RegistryId::new("test.completion").expect("registry id"));

    let transpose_key = key("example.transform.transpose");
    let interlock_key = key("example.transform.interlock");
    let mut contract = PackageContract::new(package("org.example.music"), version, "Music model");
    contract.vocabulary.object_sorts = [
        ("example.sort.pitch", "Pitch material."),
        ("example.sort.cycle", "Cyclic material."),
        ("example.sort.ensemble", "Ensemble material."),
    ]
    .into_iter()
    .map(|(sort, description)| ObjectSort {
        key: key(sort),
        description: description.to_owned(),
    })
    .collect();
    contract.typed_transforms.extend([
        ComponentContract::new(
            transpose_key.clone(),
            ComponentKind::TypedTransform,
            "Transpose pitch material.",
            "Pitch material supporting signed transposition.",
            "Select pitch material and supply an integer interval.",
        )
        .with_input_sort(key("example.sort.pitch"))
        .with_output_sort(key("example.sort.pitch"))
        .requiring(vec![key("example.capability.transpose")])
        .providing(vec![key("example.capability.transpose")])
        .with_parameters(vec![ComponentParameter::required(
            key("interval"),
            ParameterValueKind::Integer,
            "Signed transposition interval.",
        )]),
        ComponentContract::new(
            interlock_key.clone(),
            ComponentKind::TypedTransform,
            "Split one cyclic line into complementary roles.",
            "Pointed cyclic material with a complete phase grid.",
            "Select cyclic material or insert an explicit bridge into that sort.",
        )
        .with_input_sort(key("example.sort.cycle"))
        .with_output_sort(key("example.sort.ensemble")),
    ]);
    registry
        .register(
            PackageDefinition::new(contract)
                .with_component(Echo(transpose_key))
                .with_component(Echo(interlock_key)),
        )
        .expect("music package registers")
}

#[test]
fn completion_filters_by_sort_capability_and_active_package() {
    let registry = fixture_registry();
    let query = CompletionQuery {
        active_packages: BTreeSet::from([package("org.example.music")]),
        inferred_sort: Some(key("example.sort.pitch")),
        available_capabilities: BTreeSet::from([key("example.capability.transpose")]),
        include_requires_bridge: false,
    };
    let items = completion_items(&registry, &query);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].key.as_str(), "example.transform.transpose");
    assert_eq!(items[0].parameters[0].key.as_str(), "interval");
    assert!(items[0].theory_requirements.is_empty());
    assert_eq!(items[0].applicability, CompletionApplicability::Applicable);
    assert_eq!(
        items[0].applicability_explanation,
        "Pitch material supporting signed transposition."
    );
    assert_eq!(
        items[0].remediation,
        "Select pitch material and supply an integer interval."
    );

    let no_capability = CompletionQuery {
        available_capabilities: BTreeSet::new(),
        ..query
    };
    assert!(completion_items(&registry, &no_capability).is_empty());
}

#[test]
fn sort_mismatches_are_hidden_or_explicitly_require_a_bridge() {
    let registry = fixture_registry();
    let hidden = CompletionQuery {
        active_packages: BTreeSet::from([package("org.example.music")]),
        inferred_sort: Some(key("example.sort.pitch")),
        available_capabilities: BTreeSet::from([key("example.capability.transpose")]),
        include_requires_bridge: false,
    };
    assert_eq!(completion_items(&registry, &hidden).len(), 1);

    let visible = CompletionQuery {
        include_requires_bridge: true,
        ..hidden
    };
    let items = completion_items(&registry, &visible);
    assert_eq!(items.len(), 2);
    let interlock = items
        .iter()
        .find(|item| item.key.as_str() == "example.transform.interlock")
        .expect("bridge-labeled item");
    assert_eq!(
        interlock.applicability,
        CompletionApplicability::RequiresBridge {
            from: key("example.sort.pitch"),
            to: key("example.sort.cycle"),
        }
    );
}
