//! Verified project activation through the public application-edge APIs.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use neume_app::ApplicationCompositionRoot;
use neume_core::ticks::{BAR, Meter, PPQ};
use neume_core::{MidiEvent, Pattern};
use neume_ext::{
    ActivatedExtensionKind, ActivatedExtensionTrust, ActivationError, ExtError, ExtensionHost,
    HostLimits, PatternTransformArg, PatternTransformContext, PatternTransformRegistry,
};
use neume_package::RegistryId;
use neume_project::{ProjectError, generate_lock, load_lock, save_lock};
use neume_stoch::SeedPath;
use sha2::{Digest, Sha256};
use tempfile::{TempDir, tempdir};

const TRANSPOSE: &[u8] = include_bytes!("fixtures/transpose.wat");
const LOOP: &[u8] = include_bytes!("fixtures/loop.wat");
const GENERATOR: &[u8] = include_bytes!("fixtures/generator.wat");

const IMPORTING: &[u8] = br#"
    (component
      (type $clock (func (result u64)))
      (import "wasi:clocks/wall-clock@0.2.0" (func $clock-import (type $clock))))
"#;

struct ComponentFixture<'a> {
    id: &'a str,
    wasm: &'a [u8],
    manifest: &'a str,
    license: &'a str,
    permissions: &'a [&'a str],
}

struct ProjectFixture {
    _directory: TempDir,
    specification: PathBuf,
    lock: PathBuf,
}

impl ProjectFixture {
    fn component_path(&self, id: &str) -> PathBuf {
        self.specification
            .parent()
            .expect("fixture specification has a parent")
            .join("extensions")
            .join(format!("{id}.wat"))
    }

    fn manifest_path(&self, id: &str) -> PathBuf {
        self.specification
            .parent()
            .expect("fixture specification has a parent")
            .join("extensions")
            .join(format!("{id}.toml"))
    }
}

fn project(components: &[ComponentFixture<'_>]) -> ProjectFixture {
    let directory = tempdir().expect("temporary project directory is available");
    let extensions = directory.path().join("extensions");
    fs::create_dir(&extensions).expect("extension directory is created");
    let mut source = "schema_version = 2\n".to_owned();
    for component in components {
        fs::write(
            extensions.join(format!("{}.wat", component.id)),
            component.wasm,
        )
        .expect("component fixture is written");
        fs::write(
            extensions.join(format!("{}.toml", component.id)),
            component.manifest,
        )
        .expect("manifest fixture is written");
        writeln!(
            source,
            "\n[[components]]\nid = {:?}\ncomponent = {:?}\nmanifest = {:?}\nlicense = {:?}",
            component.id,
            format!("extensions/{}.wat", component.id),
            format!("extensions/{}.toml", component.id),
            component.license,
        )
        .expect("project source remains writable");
        if !component.permissions.is_empty() {
            writeln!(source, "permissions = {:?}", component.permissions)
                .expect("project source remains writable");
        }
    }
    let specification = directory.path().join("fixture.neume-spec.toml");
    let lock_path = directory.path().join("fixture.neume-lock.json");
    fs::write(&specification, source).expect("project specification is written");
    let lock = generate_lock(&specification).expect("fixture project resolves");
    save_lock(&lock_path, &lock).expect("fixture lock is written");
    ProjectFixture {
        _directory: directory,
        specification,
        lock: lock_path,
    }
}

fn manifest(transform: &str) -> String {
    format!("schema_version = 1\n[[transforms]]\nname = {transform:?}\n")
}

fn generator_manifest(transform: &str, generator: &str) -> String {
    format!(
        "schema_version = 1\n[[transforms]]\nname = {transform:?}\n[generator]\nname = {generator:?}\n"
    )
}

fn context() -> PatternTransformContext {
    PatternTransformContext {
        span: BAR,
        cycle: Meter::standard().to_cycle(),
        ppq: PPQ as u32,
        channel: 0,
        voice_name: "activation-fixture".to_owned(),
        seed_path: SeedPath::root(42),
        seed_occurrence: 0,
        seed_override: None,
    }
}

fn pattern() -> Pattern<MidiEvent> {
    Pattern::from_events(
        [
            MidiEvent::new(0, 120, 60, 100, 0).expect("fixture event is valid"),
            MidiEvent::new(240, 120, 64, 96, 0).expect("fixture event is valid"),
        ],
        "activation-fixture",
    )
}

#[test]
fn exact_out_of_workspace_project_activates_deterministically_and_drives_the_generic_root() {
    let manifest = generator_manifest("echo", "pulse");
    let fixture = project(&[ComponentFixture {
        id: "fixture",
        wasm: GENERATOR,
        manifest: &manifest,
        license: "MIT",
        permissions: &[],
    }]);
    assert!(
        !fixture
            .specification
            .starts_with(env!("CARGO_MANIFEST_DIR")),
        "the acceptance fixture must live outside the workspace"
    );

    let activation = ExtensionHost::new(1_000_000)
        .activate_locked_project(
            &fixture.specification,
            &fixture.lock,
            PatternTransformRegistry::new(),
        )
        .expect("exact project activates");
    assert_eq!(activation.transforms().names(), ["echo"]);
    assert_eq!(
        activation.generators().names().collect::<Vec<_>>(),
        ["pulse"]
    );

    let input = pattern();
    let first = activation
        .transforms()
        .apply("echo", &input, &[], &context())
        .expect("Wasm transform applies");
    let second = activation
        .transforms()
        .apply("echo", &input, &[], &context())
        .expect("same Wasm transform applies again");
    assert_eq!(first, second);
    assert_eq!(first, (input, BAR));

    let generator = activation
        .generators()
        .get("pulse")
        .expect("stateful generator is published");
    let initial_a = generator
        .unfold(&[0], 0, 120)
        .expect("first unfold succeeds");
    let initial_b = generator
        .unfold(&[0], 0, 120)
        .expect("repeat unfold succeeds");
    assert_eq!(initial_a, initial_b);
    let progressed = generator
        .unfold(&initial_a.next_state, 120, 240)
        .expect("next state unfolds");
    assert_eq!(initial_a.events[0].pitch(), 60);
    assert_eq!(progressed.events[0].pitch(), 61);

    let metadata = activation.metadata().to_vec();
    assert_eq!(metadata.len(), 1);
    assert_eq!(metadata[0].identity, "fixture");
    assert_eq!(
        metadata[0].kind,
        ActivatedExtensionKind::WebAssemblyComponent
    );
    assert_eq!(
        metadata[0].trust,
        ActivatedExtensionTrust::SandboxedPortable
    );
    assert_eq!(metadata[0].version.manifest_schema, 1);
    assert_eq!(metadata[0].license, "MIT");
    assert!(metadata[0].permissions.is_empty());
    assert_eq!(metadata[0].capabilities.len(), 2);
    assert_eq!(metadata[0].origin.component_path, "extensions/fixture.wat");

    let (transforms, generators, retained_metadata) = activation.into_parts();
    assert!(generators.get("pulse").is_some());
    assert_eq!(retained_metadata, metadata);
    let root = ApplicationCompositionRoot::assemble(
        RegistryId::new("org.neume.test.wasm-activation")
            .expect("fixture registry identity is valid"),
        std::iter::empty(),
        transforms,
    )
    .expect("generic root retains only injected transform trait objects");
    let program =
        neume_dsl::parse("bus synth : synth 'default'\nvoice lead on synth = \"60 64\" |> echo\n")
            .expect("fixture program parses");
    let schedule = root.schedule(&program).expect("Wasm transform dispatches");
    assert_eq!(
        schedule.voices["lead"]
            .events()
            .iter()
            .map(MidiEvent::pitch)
            .collect::<Vec<_>>(),
        [60, 64]
    );
}

#[test]
fn malformed_components_and_ambient_imports_fail_through_existing_host_errors() {
    let transform = manifest("fixture");
    for (id, wasm, expected) in [
        ("malformed", b"not a component".as_slice(), "compile"),
        ("ambient", IMPORTING, "imports"),
    ] {
        let fixture = project(&[ComponentFixture {
            id,
            wasm,
            manifest: &transform,
            license: "MIT",
            permissions: &[],
        }]);
        let error = ExtensionHost::new(1_000_000)
            .activate_locked_project(
                &fixture.specification,
                &fixture.lock,
                PatternTransformRegistry::new(),
            )
            .expect_err("untrusted component fails before publication");
        match (expected, error) {
            (
                "compile",
                ActivationError::Host {
                    source: ExtError::Compile(_),
                    ..
                },
            )
            | (
                "imports",
                ActivationError::Host {
                    source: ExtError::Imports(_),
                    ..
                },
            ) => {}
            (_, other) => panic!("unexpected activation failure: {other}"),
        }
    }
}

#[test]
fn fuel_and_memory_limits_remain_owned_by_the_existing_host() {
    let loop_manifest = manifest("looping");
    let loop_project = project(&[ComponentFixture {
        id: "looping",
        wasm: LOOP,
        manifest: &loop_manifest,
        license: "MIT",
        permissions: &[],
    }]);
    let activation = ExtensionHost::new(2_000)
        .activate_locked_project(
            &loop_project.specification,
            &loop_project.lock,
            PatternTransformRegistry::new(),
        )
        .expect("bounded loop component prepares");
    let error = activation
        .transforms()
        .apply(
            "looping",
            &pattern(),
            &[PatternTransformArg::Int(1)],
            &context(),
        )
        .expect_err("infinite guest exhausts fuel");
    assert!(error.to_string().contains("fuel"));

    let large_manifest = generator_manifest("echo", "pulse");
    let large_project = project(&[ComponentFixture {
        id: "large-memory",
        wasm: GENERATOR,
        manifest: &large_manifest,
        license: "MIT",
        permissions: &[],
    }]);
    let limits = HostLimits {
        max_memory_bytes: 65_536,
        ..HostLimits::default()
    };
    let error = ExtensionHost::with_limits(1_000_000, limits)
        .expect("one-page host limit is valid")
        .activate_locked_project(
            &large_project.specification,
            &large_project.lock,
            PatternTransformRegistry::new(),
        )
        .expect_err("two-page guest exceeds the existing host limit");
    assert!(
        matches!(
            error,
            ActivationError::Host {
                source: ExtError::Limit(_),
                ..
            }
        ),
        "unexpected memory-limit classification: {error}"
    );
}

#[test]
fn selection_rejects_undeclared_and_repeated_component_identities() {
    let transform = manifest("fixture");
    let fixture = project(&[ComponentFixture {
        id: "fixture",
        wasm: TRANSPOSE,
        manifest: &transform,
        license: "MIT",
        permissions: &[],
    }]);
    let host = ExtensionHost::new(1_000_000);

    assert!(matches!(
        host.activate_locked_project_components(
            &fixture.specification,
            &fixture.lock,
            ["missing"],
            PatternTransformRegistry::new(),
        ),
        Err(ActivationError::UndeclaredComponent { .. })
    ));
    assert!(matches!(
        host.activate_locked_project_components(
            &fixture.specification,
            &fixture.lock,
            ["fixture", "fixture"],
            PatternTransformRegistry::new(),
        ),
        Err(ActivationError::DuplicateRequestedComponent { .. })
    ));
}

#[test]
fn changed_and_missing_locked_bytes_fail_before_wasmtime() {
    let transform = manifest("fixture");
    let changed = project(&[ComponentFixture {
        id: "fixture",
        wasm: TRANSPOSE,
        manifest: &transform,
        license: "MIT",
        permissions: &[],
    }]);
    fs::write(changed.component_path("fixture"), GENERATOR).expect("fixture component changes");
    assert!(matches!(
        ExtensionHost::new(1_000_000).activate_locked_project(
            &changed.specification,
            &changed.lock,
            PatternTransformRegistry::new(),
        ),
        Err(ActivationError::Project(
            ProjectError::ContentChanged { .. }
        ))
    ));

    let missing = project(&[ComponentFixture {
        id: "fixture",
        wasm: TRANSPOSE,
        manifest: &transform,
        license: "MIT",
        permissions: &[],
    }]);
    fs::remove_file(missing.manifest_path("fixture")).expect("fixture manifest is removed");
    assert!(matches!(
        ExtensionHost::new(1_000_000).activate_locked_project(
            &missing.specification,
            &missing.lock,
            PatternTransformRegistry::new(),
        ),
        Err(ActivationError::Project(
            ProjectError::MissingContent { .. }
        ))
    ));
}

#[test]
fn invalid_changed_manifest_is_reported_by_the_manifest_contract_owner() {
    let transform = manifest("fixture");
    let fixture = project(&[ComponentFixture {
        id: "fixture",
        wasm: TRANSPOSE,
        manifest: &transform,
        license: "MIT",
        permissions: &[],
    }]);
    let invalid = b"schema_version = 1\nunknown = true\n";
    fs::write(fixture.manifest_path("fixture"), invalid).expect("invalid manifest is written");
    let mut lock = load_lock(&fixture.lock).expect("fixture lock loads");
    lock.components[0].manifest_sha256.value = format!("{:x}", Sha256::digest(invalid));
    save_lock(&fixture.lock, &lock).expect("updated exact-byte lock is written");

    assert!(matches!(
        ExtensionHost::new(1_000_000).activate_locked_project(
            &fixture.specification,
            &fixture.lock,
            PatternTransformRegistry::new(),
        ),
        Err(ActivationError::Project(
            ProjectError::ComponentManifest { .. }
        ))
    ));
}

#[test]
fn abi_capability_permission_and_license_lock_mismatches_are_precise() {
    for field in ["abi", "capabilities", "permissions", "license"] {
        let transform = manifest("fixture");
        let fixture = project(&[ComponentFixture {
            id: "fixture",
            wasm: TRANSPOSE,
            manifest: &transform,
            license: "MIT",
            permissions: &["project.read"],
        }]);
        let mut lock = load_lock(&fixture.lock).expect("fixture lock loads");
        let component = &mut lock.components[0];
        match field {
            "abi" => component.abi.value.push_str("-changed"),
            "capabilities" => component.capabilities.value[0].version += 1,
            "permissions" => component.permissions.value.push("extra".to_owned()),
            "license" => component.license.value = "Apache-2.0".to_owned(),
            _ => unreachable!("all metadata fields are covered"),
        }
        save_lock(&fixture.lock, &lock).expect("mutated lock is written");
        let error = ExtensionHost::new(1_000_000)
            .activate_locked_project(
                &fixture.specification,
                &fixture.lock,
                PatternTransformRegistry::new(),
            )
            .expect_err("metadata mismatch fails before activation");
        let ActivationError::Project(ProjectError::LockMetadataChanged { field: actual }) = error
        else {
            panic!("unexpected metadata failure: {error}");
        };
        assert!(actual.contains(field), "expected {field} in {actual}");
    }
}

#[test]
fn duplicate_names_fail_across_components_generators_and_the_base_registry() {
    let first_manifest = manifest("same");
    let second_manifest = manifest("same");
    let duplicate_components = project(&[
        ComponentFixture {
            id: "first",
            wasm: TRANSPOSE,
            manifest: &first_manifest,
            license: "MIT",
            permissions: &[],
        },
        ComponentFixture {
            id: "second",
            wasm: TRANSPOSE,
            manifest: &second_manifest,
            license: "MIT",
            permissions: &[],
        },
    ]);
    assert!(matches!(
        ExtensionHost::new(1_000_000).activate_locked_project(
            &duplicate_components.specification,
            &duplicate_components.lock,
            PatternTransformRegistry::new(),
        ),
        Err(ActivationError::DuplicateExportName { ref name, .. }) if name == "same"
    ));

    let base_manifest = manifest("transpose");
    let duplicate_base = project(&[ComponentFixture {
        id: "base-collision",
        wasm: TRANSPOSE,
        manifest: &base_manifest,
        license: "MIT",
        permissions: &[],
    }]);
    assert!(matches!(
        ExtensionHost::new(1_000_000).activate_locked_project(
            &duplicate_base.specification,
            &duplicate_base.lock,
            neume_pattern_transform::default_registry(),
        ),
        Err(ActivationError::DuplicateExportName { ref name, .. }) if name == "transpose"
    ));

    let generator_collision_manifest = generator_manifest("voice", "same");
    let generator_collision = project(&[
        ComponentFixture {
            id: "first",
            wasm: TRANSPOSE,
            manifest: &first_manifest,
            license: "MIT",
            permissions: &[],
        },
        ComponentFixture {
            id: "generator",
            wasm: GENERATOR,
            manifest: &generator_collision_manifest,
            license: "MIT",
            permissions: &[],
        },
    ]);
    assert!(matches!(
        ExtensionHost::new(1_000_000).activate_locked_project(
            &generator_collision.specification,
            &generator_collision.lock,
            PatternTransformRegistry::new(),
        ),
        Err(ActivationError::DuplicateExportName { ref name, .. }) if name == "same"
    ));
}

#[test]
fn activation_rejects_locked_parent_traversal_even_when_project_locking_can_hash_it() {
    let directory = tempdir().expect("temporary fixture is available");
    let project_directory = directory.path().join("project");
    fs::create_dir(&project_directory).expect("project directory is created");
    fs::write(directory.path().join("outside.wat"), TRANSPOSE)
        .expect("outside component is written");
    fs::write(project_directory.join("manifest.toml"), manifest("outside"))
        .expect("manifest is written");
    let specification = project_directory.join("unsafe.neume-spec.toml");
    fs::write(
        &specification,
        "schema_version = 2\n\n[[components]]\nid = 'outside'\ncomponent = '../outside.wat'\nmanifest = 'manifest.toml'\nlicense = 'MIT'\n",
    )
    .expect("unsafe project specification is written");
    let lock_path = project_directory.join("unsafe.neume-lock.json");
    let lock = generate_lock(&specification).expect("metadata owner can lock relative content");
    save_lock(&lock_path, &lock).expect("unsafe fixture lock is written");

    assert!(matches!(
        ExtensionHost::new(1_000_000).activate_locked_project(
            &specification,
            &lock_path,
            PatternTransformRegistry::new(),
        ),
        Err(ActivationError::UnsafePath {
            field: "component",
            ..
        })
    ));
}

#[cfg(unix)]
#[test]
fn activation_rejects_symlinked_ancestors() {
    use std::os::unix::fs::symlink;

    let directory = tempdir().expect("temporary fixture is available");
    let real = directory.path().join("real");
    let project_directory = directory.path().join("project");
    fs::create_dir(&real).expect("real component directory is created");
    fs::create_dir(&project_directory).expect("project directory is created");
    fs::write(real.join("fixture.wat"), TRANSPOSE).expect("component is written");
    fs::write(real.join("fixture.toml"), manifest("fixture")).expect("manifest is written");
    symlink(&real, project_directory.join("extensions")).expect("component ancestor is linked");
    let specification = project_directory.join("symlink.neume-spec.toml");
    fs::write(
        &specification,
        "schema_version = 2\n\n[[components]]\nid = 'fixture'\ncomponent = 'extensions/fixture.wat'\nmanifest = 'extensions/fixture.toml'\nlicense = 'MIT'\n",
    )
    .expect("symlink project specification is written");
    let lock_path = project_directory.join("symlink.neume-lock.json");
    let lock = generate_lock(&specification).expect("metadata owner resolves the linked ancestor");
    save_lock(&lock_path, &lock).expect("symlink fixture lock is written");

    assert!(matches!(
        ExtensionHost::new(1_000_000).activate_locked_project(
            &specification,
            &lock_path,
            PatternTransformRegistry::new(),
        ),
        Err(ActivationError::UnsafePath { .. })
    ));
}

#[test]
fn project_and_application_manifests_keep_metadata_paths_engine_free() {
    let project_manifest = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../neume-project/Cargo.toml"),
    )
    .expect("project manifest is readable");
    let app_manifest =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../neume-app/Cargo.toml"))
            .expect("application manifest is readable");
    for (owner, source) in [
        ("neume-project", project_manifest),
        ("neume-app", app_manifest),
    ] {
        for forbidden in ["neume-ext", "wasmtime", "neume-live", "neume-rt", "cpal"] {
            let declaration = format!("{forbidden} =");
            assert!(
                !source
                    .lines()
                    .any(|line| line.trim_start().starts_with(&declaration)),
                "{owner} must not depend on {forbidden}"
            );
        }
    }
}
