//! Integration tests for project normalization, locking, and metadata inspection.

use std::path::{Path, PathBuf};

use neume_project::{
    NativePackageSource, ProjectError, ProjectLockStatus, ProvenanceSource, generate_lock,
    inspect_project, load_lock, load_specification, save_lock, verify_lock,
};
use sha2::{Digest, Sha256};

fn write(path: &Path, source: impl AsRef<[u8]>) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, source).unwrap();
}

fn sha(value: char) -> String {
    std::iter::repeat_n(value, 64).collect()
}

fn populate(root: &Path) {
    write(&root.join("modules/a/a.neu"), "let a = \"60\"\n");
    write(&root.join("modules/z/z.neu"), "let z = \"72\"\n");
    write(
        &root.join("profiles/device/controller.toml"),
        "name = 'controller'\n",
    );
    write(
        &root.join("profiles/audio/studio.toml"),
        "device = 'studio'\n",
    );
    write(&root.join("assets/impulse.wav"), b"fixture impulse");
    write(&root.join("adapters/supercollider.toml"), "port = 57120\n");
    write(
        &root.join("extensions/transpose.wasm"),
        b"fixture wasm bytes",
    );
    write(
        &root.join("extensions/transpose.toml"),
        "schema_version = 1\n[[transforms]]\nname = 'transpose'\n",
    );
}

fn specification(reverse: bool) -> String {
    let modules = if reverse {
        "[[module_roots]]\nid = 'z'\npath = 'modules/z'\nlicense = 'MIT'\npermissions = ['read_source']\n\n[[module_roots]]\nid = 'a'\npath = 'modules/a'\nlicense = 'MIT'\npermissions = ['read_source']"
    } else {
        "[[module_roots]]\nid = 'a'\npath = 'modules/a'\nlicense = 'MIT'\npermissions = ['read_source']\n\n[[module_roots]]\nid = 'z'\npath = 'modules/z'\nlicense = 'MIT'\npermissions = ['read_source']"
    };
    format!(
        "schema_version = 1\n\n{modules}\n\n[[components]]\nid = 'transpose'\ncomponent = 'extensions/transpose.wasm'\nmanifest = 'extensions/transpose.toml'\nlicense = 'MIT'\npermissions = ['project_events', 'project_events']\n\n[[device_profile_roots]]\nid = 'devices'\npath = 'profiles/device'\nlicense = 'MIT'\n\n[[audio_profile_roots]]\nid = 'audio'\npath = 'profiles/audio'\nlicense = 'MIT'\n\n[[assets]]\nid = 'impulse'\npath = 'assets/impulse.wav'\nlicense = 'CC0-1.0'\n\n[[adapters]]\nid = 'supercollider'\npath = 'adapters/supercollider.toml'\nlicense = 'MIT'\npermissions = ['network_loopback']\n\n[[native_packages]]\nid = 'org.neume.tonal.western'\nversion = '0.1.0'\napplication_build_sha256 = '{}'\nlicense = 'MIT'\ncapabilities = ['realize', 'analyze', 'analyze']\npermissions = []\n",
        sha('a')
    )
}

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    populate(directory.path());
    let path = directory.path().join("piece.neume-spec.toml");
    write(&path, specification(false));
    (directory, path)
}

#[test]
fn input_order_does_not_change_canonical_specification_or_lock() {
    let (directory, first_path) = fixture();
    let second_path = directory.path().join("reordered.neume-spec.toml");
    write(&second_path, specification(true));

    let first_specification = load_specification(&first_path).unwrap();
    let second_specification = load_specification(&second_path).unwrap();
    assert_eq!(first_specification, second_specification);
    assert_eq!(
        first_specification.to_canonical_toml().unwrap(),
        second_specification.to_canonical_toml().unwrap()
    );
    let first_lock = generate_lock(&first_path).unwrap();
    assert_eq!(first_lock, generate_lock(&second_path).unwrap());
    assert_eq!(
        first_lock.specification_sha256.value,
        format!(
            "{:x}",
            Sha256::digest(first_specification.to_canonical_toml().unwrap().as_bytes())
        )
    );
}

#[test]
fn directory_digest_is_independent_of_creation_order() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    for (root, order) in [
        (first.path(), ["a.neu", "z.neu"]),
        (second.path(), ["z.neu", "a.neu"]),
    ] {
        for file in order {
            write(&root.join("modules/tree").join(file), file);
        }
        write(
            &root.join("tree.neume-spec.toml"),
            "schema_version = 1\n[[module_roots]]\nid = 'tree'\npath = 'modules/tree'\nlicense = 'MIT'\n",
        );
    }
    let first_lock = generate_lock(&first.path().join("tree.neume-spec.toml")).unwrap();
    let second_lock = generate_lock(&second.path().join("tree.neume-spec.toml")).unwrap();
    assert_eq!(
        first_lock.module_roots[0].content_sha256.value,
        second_lock.module_roots[0].content_sha256.value
    );
}

#[test]
fn lock_records_component_contract_policy_and_field_provenance() {
    let (_directory, specification_path) = fixture();
    let lock = generate_lock(&specification_path).unwrap();
    let component = &lock.components[0];
    assert_eq!(component.abi.value, "neume:ext/transform@1.0.0");
    assert_eq!(component.capabilities.value[0].name, "transpose");
    assert_eq!(component.license.value, "MIT");
    assert_eq!(component.permissions.value, ["project_events"]);
    assert!(matches!(
        component.capabilities.provenance.source,
        ProvenanceSource::ComponentManifest { .. }
    ));
    assert!(matches!(
        component.license.provenance.source,
        ProvenanceSource::ProjectSpecification
    ));

    let package = &lock.native_packages[0];
    assert_eq!(
        package.source.value,
        NativePackageSource::ApplicationBuildRequirement
    );
    assert!(matches!(
        package.version.provenance.source,
        ProvenanceSource::ProjectSpecification
    ));
    assert_eq!(
        package.source.provenance.field,
        "native_packages[org.neume.tonal.western]"
    );
    assert_eq!(package.capabilities.value, ["analyze", "realize"]);
}

#[test]
fn changed_and_missing_locked_content_fail_precisely() {
    let (directory, specification_path) = fixture();
    let lock = generate_lock(&specification_path).unwrap();
    write(
        &directory.path().join("assets/impulse.wav"),
        b"changed fixture",
    );
    assert!(matches!(
        verify_lock(&specification_path, &lock),
        Err(ProjectError::ContentChanged { ref field, .. }) if field == "assets[impulse].path"
    ));

    std::fs::remove_file(directory.path().join("assets/impulse.wav")).unwrap();
    assert!(matches!(
        verify_lock(&specification_path, &lock),
        Err(ProjectError::MissingContent { ref field, .. }) if field == "assets[impulse].path"
    ));
}

#[test]
fn atomic_save_replaces_a_lock_and_round_trips() {
    let (directory, specification_path) = fixture();
    let lock = generate_lock(&specification_path).unwrap();
    let path = directory.path().join("piece.neume-lock.json");
    save_lock(&path, &lock).unwrap();
    save_lock(&path, &lock).unwrap();
    assert_eq!(load_lock(&path).unwrap(), lock);
}

#[test]
fn metadata_only_inspection_does_not_require_component_or_profile_files() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing.neume-spec.toml");
    write(
        &path,
        "schema_version = 1\n[[components]]\nid = 'missing'\ncomponent = 'missing.wasm'\nmanifest = 'missing.toml'\nlicense = 'MIT'\n",
    );
    let metadata = inspect_project(&path, None).unwrap();
    assert_eq!(metadata.lock_status, ProjectLockStatus::NotSupplied);
    assert_eq!(metadata.specification.components[0].id, "missing");
}

#[test]
fn lock_backed_inspection_verifies_local_content() {
    let (directory, specification_path) = fixture();
    let lock = generate_lock(&specification_path).unwrap();
    let lock_path = directory.path().join("piece.neume-lock.json");
    save_lock(&lock_path, &lock).unwrap();
    let metadata = inspect_project(&specification_path, Some(&lock_path)).unwrap();
    assert_eq!(metadata.lock_status, ProjectLockStatus::Verified);
    assert_eq!(metadata.lock, Some(lock));
}

#[test]
fn absolute_local_paths_are_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("absolute.neume-spec.toml");
    write(
        &path,
        "schema_version = 1\n[[assets]]\nid = 'bad'\npath = '/tmp/bad'\nlicense = 'MIT'\n",
    );
    assert!(matches!(
        load_specification(&path),
        Err(ProjectError::AbsolutePath { .. })
    ));
}
