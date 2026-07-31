#![allow(missing_docs)]

#[path = "fixtures/external-tradition/src/package.rs"]
mod external_tradition;

use std::fs;
use std::path::Path;

use neume_package::{
    ComponentRequest, PackageContract, PackageDefinition, PackageId, PackageRegistry, PackageValue,
    PackageVersion, RegistryId, StableKey,
};

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("test key is valid")
}

#[test]
fn bounded_registry_fixture_resolves_exactly_without_discovery() {
    const PACKAGE_COUNT: usize = 128;
    let mut registry =
        PackageRegistry::new(RegistryId::new("test.budget.registry").expect("valid registry id"));
    for index in 0..PACKAGE_COUNT {
        let id = PackageId::new(format!("org.example.budget-{index}")).expect("valid package id");
        registry
            .register(PackageDefinition::new(PackageContract::new(
                id,
                PackageVersion::new(1, 0, 0),
                "deterministic resolution budget fixture",
            )))
            .expect("independent empty package registers");
    }
    let snapshot = registry.snapshot();
    assert_eq!(snapshot.revision(), u64::try_from(PACKAGE_COUNT).unwrap());
    for index in (0..PACKAGE_COUNT).rev() {
        let id = PackageId::new(format!("org.example.budget-{index}")).unwrap();
        assert!(snapshot.package(&id).is_some());
    }
    assert!(
        snapshot
            .package(&PackageId::new("org.example.absent").unwrap())
            .is_none(),
        "resolution must not fall back to discovery"
    );
}

#[test]
fn downstream_package_supplies_novel_behavior_without_core_edits() {
    let mut registry =
        PackageRegistry::new(RegistryId::new("test.registry").expect("registry id is valid"));
    let snapshot = registry
        .register(external_tradition::definition())
        .expect("downstream package registers");

    let notation = snapshot
        .invoke(
            &key("fixture.echo.notation"),
            &ComponentRequest::new(PackageValue::Text("call answer return".to_owned())),
        )
        .expect("notation parses");
    let transformed = snapshot
        .invoke(
            &key("fixture.echo.reverse"),
            &ComponentRequest::new(notation),
        )
        .expect("transform runs");
    assert_eq!(
        transformed,
        PackageValue::List(vec![
            PackageValue::Text("return".to_owned()),
            PackageValue::Text("answer".to_owned()),
            PackageValue::Text("call".to_owned()),
        ])
    );

    let realized = snapshot
        .invoke(
            &key("fixture.echo.realize"),
            &ComponentRequest::new(transformed),
        )
        .expect("realizer runs");
    assert!(matches!(realized, PackageValue::List(events) if events.len() == 3));

    let diagnostic = snapshot
        .invoke(
            &key("fixture.echo.diagnose"),
            &ComponentRequest::new(PackageValue::List(Vec::new())),
        )
        .expect("diagnostic runs");
    assert!(matches!(diagnostic, PackageValue::Record(_)));

    let projection = snapshot.projection();
    assert_eq!(projection.packages.len(), 1);
    assert_eq!(projection.packages[0].id, "org.example.echo");
    assert_eq!(projection.packages[0].object_sorts, ["fixture.echo.call"]);
    assert_eq!(
        projection.packages[0]
            .components
            .iter()
            .map(|component| component.kind.as_str())
            .collect::<Vec<_>>(),
        [
            "constructor",
            "diagnostic",
            "notation",
            "realizer",
            "typed_transform"
        ]
    );
    assert!(
        snapshot
            .package(&PackageId::new("org.example.echo").expect("package id is valid"))
            .is_some()
    );

    assert_core_never_names_fixture(Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
}

fn assert_core_never_names_fixture(path: impl AsRef<Path>) {
    for entry in fs::read_dir(path).expect("core source directory exists") {
        let entry = entry.expect("source entry is readable");
        let path = entry.path();
        if path.is_dir() {
            assert_core_never_names_fixture(path);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let source = fs::read_to_string(&path).expect("core source is UTF-8");
            assert!(
                !source.contains("fixture.echo"),
                "core source unexpectedly names downstream fixture: {}",
                path.display()
            );
        }
    }
}

#[test]
fn snapshots_are_send_and_sync_but_registration_stays_control_side() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<neume_package::RegistrySnapshot>();
}
