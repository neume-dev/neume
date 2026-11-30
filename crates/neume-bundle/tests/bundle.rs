//! End-to-end and adversarial project-bundle tests.

use std::path::PathBuf;

use neume_bundle::{
    AdditionalArtifact, BundleError, BundleLimits, EntryRole, ExternalRequirement,
    ExternalRequirementKind, PackRequest, inspect, inspect_with_limits, pack, pack_with_limits,
    unpack,
};
use neume_live::{LivePlugins, Project};
use tempfile::TempDir;

struct Fixture {
    temp: TempDir,
    specification: PathBuf,
    lock: PathBuf,
    snapshot: PathBuf,
    source: PathBuf,
    output: PathBuf,
    requirements: Vec<ExternalRequirement>,
    artifacts: Vec<AdditionalArtifact>,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("fixture directory");
        let root = temp.path().join("author-workspace").join("piece");
        std::fs::create_dir_all(root.join("modules/empty")).expect("module tree");
        std::fs::create_dir_all(root.join("stems")).expect("stem directory");
        std::fs::write(root.join("modules/motif.neu"), "let motif = [60, 64, 67]\n")
            .expect("module");
        std::fs::write(root.join("asset.txt"), b"exact asset bytes\n").expect("asset");
        std::fs::write(root.join("stems/master.wav"), b"deterministic stem fixture").expect("stem");
        std::fs::write(root.join("stems/manifest.json"), b"{\"schema\":1}\n")
            .expect("stem manifest");

        let source = root.join("piece.neu");
        let source_text = concat!(
            "@bpm 120\n",
            "bus keys : synth 'default'\n",
            "voice lead on keys = \"60 64 67 72\"\n",
            "section 'all' bars 0..1 voices [lead]\n",
        );
        std::fs::write(&source, source_text).expect("source");
        let specification = root.join("piece.neume-spec.toml");
        std::fs::write(
            &specification,
            concat!(
                "schema_version = 2\n",
                "\n",
                "[[module_roots]]\n",
                "id = \"local\"\n",
                "path = \"modules\"\n",
                "license = \"MIT\"\n",
                "\n",
                "[[assets]]\n",
                "id = \"liner-notes\"\n",
                "path = \"asset.txt\"\n",
                "license = \"MIT\"\n",
                "\n",
                "[[native_packages]]\n",
                "id = \"org.neume.test-native\"\n",
                "version = \"1.2.3\"\n",
                "application_build_sha256 = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n",
                "license = \"MIT\"\n",
            ),
        )
        .expect("specification");
        let lock = root.join("piece.neume-lock.json");
        let resolved = neume_project::generate_lock(&specification).expect("resolve lock");
        neume_project::save_lock(&lock, &resolved).expect("save lock");

        let program = neume_dsl::parse(source_text).expect("parse source");
        let session = neume_live::from_program(&program, "bundle fixture").expect("session");
        let plugins = LivePlugins::empty_for(session.tracks.len());
        let project = Project::from_session(
            &session,
            &plugins,
            "piece.neu",
            &neume_live::sha256_hex(source_text.as_bytes()),
        );
        let snapshot = root.join("piece.neume-project");
        let mut project_json = serde_json::to_string_pretty(&project).expect("project JSON");
        project_json.push('\n');
        std::fs::write(&snapshot, project_json).expect("snapshot");

        let output = temp.path().join("transport").join("piece.neume-bundle");
        let requirements = vec![ExternalRequirement {
            kind: ExternalRequirementKind::Plugin,
            id: "com.example.synth".to_owned(),
            version: Some("4.0".to_owned()),
            sha256: None,
        }];
        let artifacts = vec![
            AdditionalArtifact {
                path: "stems/master.wav".to_owned(),
                role: EntryRole::Stem,
            },
            AdditionalArtifact {
                path: "stems/manifest.json".to_owned(),
                role: EntryRole::StemManifest,
            },
        ];
        Self {
            temp,
            specification,
            lock,
            snapshot,
            source,
            output,
            requirements,
            artifacts,
        }
    }

    fn pack(&self) -> neume_bundle::BundleManifest {
        pack(&PackRequest {
            specification: &self.specification,
            lock: &self.lock,
            project_snapshot: &self.snapshot,
            output: &self.output,
            additional_artifacts: &self.artifacts,
            external_requirements: &self.requirements,
        })
        .expect("pack fixture")
    }

    fn capabilities(&self) -> Vec<ExternalRequirement> {
        vec![
            self.requirements[0].clone(),
            ExternalRequirement {
                kind: ExternalRequirementKind::NativePackage,
                id: "org.neume.test-native".to_owned(),
                version: Some("1.2.3".to_owned()),
                sha256: Some(
                    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned(),
                ),
            },
        ]
    }
}

#[test]
fn moved_host_recovers_exact_owner_documents_and_complete_inputs() {
    let fixture = Fixture::new();
    let manifest = fixture.pack();
    let destination = fixture
        .temp
        .path()
        .join("clean-compatible-host")
        .join("received-piece");
    let report = unpack(&fixture.output, &destination, &fixture.capabilities()).expect("unpack");
    assert_eq!(report.manifest, manifest);

    for (original, archived) in [
        (
            &fixture.specification,
            &manifest.owner_documents.specification,
        ),
        (&fixture.lock, &manifest.owner_documents.lock),
        (
            &fixture.snapshot,
            &manifest.owner_documents.project_snapshot,
        ),
        (&fixture.source, &manifest.owner_documents.source),
    ] {
        assert_eq!(
            std::fs::read(original).expect("original owner bytes"),
            std::fs::read(destination.join(archived)).expect("unpacked owner bytes")
        );
    }
    assert!(destination.join("modules/empty").is_dir());
    assert_eq!(
        std::fs::read(destination.join("stems/master.wav")).expect("unpacked stem"),
        b"deterministic stem fixture"
    );
    let restored = Project::load(destination.join(&manifest.owner_documents.project_snapshot))
        .expect("restored snapshot");
    let original = Project::load(&fixture.snapshot).expect("original snapshot");
    assert_eq!(restored.content_hash(), original.content_hash());

    // Exercise Neume's existing offline renderer on both hosts. The live
    // snapshot in this fixture is captured directly from the source session
    // and has no later operator overrides, so no separate project-state
    // application path is needed or invented by the bundle crate.
    let before = render_source(&fixture.source);
    let after = render_source(&destination.join(&manifest.owner_documents.source));
    assert_eq!(before, after);
    assert!(before.iter().any(|sample| *sample != 0.0));
}

fn render_source(path: &std::path::Path) -> Vec<f32> {
    let source = std::fs::read_to_string(path).expect("render source");
    let program = neume_dsl::parse(&source).expect("parse render source");
    let session = neume_live::from_program(&program, "bundle moved-host render")
        .expect("build render session");
    let plugins = LivePlugins::empty_for(session.tracks.len());
    neume_live::runtime::render_offline(
        session,
        plugins,
        &neume_live::RuntimeOptions::default(),
        48_000,
        512,
        24_000,
    )
    .expect("offline render")
}

#[test]
fn missing_external_requirements_are_reported_before_publication() {
    let fixture = Fixture::new();
    fixture.pack();
    let inspection = inspect(&fixture.output, &[]).expect("inspect");
    assert_eq!(inspection.missing_requirements.len(), 2);
    let destination = fixture.temp.path().join("must-not-exist");
    let error = unpack(&fixture.output, &destination, &[]).expect_err("missing requirement");
    assert!(matches!(error, BundleError::MissingRequirements(values) if values.len() == 2));
    assert!(!destination.exists());
}

#[test]
fn payload_digest_drift_is_rejected_before_publication() {
    let fixture = Fixture::new();
    fixture.pack();
    let mut bytes = std::fs::read(&fixture.output).expect("bundle bytes");
    let last = bytes.last_mut().expect("nonempty payload");
    *last ^= 0x55;
    let corrupted = fixture.temp.path().join("corrupted.neume-bundle");
    std::fs::write(&corrupted, bytes).expect("corrupted bundle");
    let destination = fixture.temp.path().join("corrupted-output");
    let error =
        unpack(&corrupted, &destination, &fixture.capabilities()).expect_err("digest mismatch");
    assert!(matches!(error, BundleError::DigestDrift { .. }));
    assert!(!destination.exists());
}

#[test]
fn exact_inputs_produce_identical_archive_bytes() {
    let fixture = Fixture::new();
    fixture.pack();
    let second = fixture.temp.path().join("second.neume-bundle");
    pack(&PackRequest {
        specification: &fixture.specification,
        lock: &fixture.lock,
        project_snapshot: &fixture.snapshot,
        output: &second,
        additional_artifacts: &fixture.artifacts,
        external_requirements: &fixture.requirements,
    })
    .expect("second deterministic pack");
    assert_eq!(
        std::fs::read(&fixture.output).expect("first archive"),
        std::fs::read(second).expect("second archive")
    );
}

#[test]
fn existing_empty_destination_is_refused_during_preflight() {
    let fixture = Fixture::new();
    fixture.pack();
    let destination = fixture.temp.path().join("already-present");
    std::fs::create_dir(&destination).expect("existing empty destination");
    let error = unpack(&fixture.output, &destination, &fixture.capabilities())
        .expect_err("existing destination");
    assert!(matches!(error, BundleError::DestinationExists(path) if path == destination));
    assert!(destination.is_dir());
}

#[test]
fn configured_limits_fail_before_payload_publication() {
    let fixture = Fixture::new();
    let tiny = BundleLimits {
        max_entry_bytes: 4,
        ..BundleLimits::default()
    };
    let error = pack_with_limits(
        &PackRequest {
            specification: &fixture.specification,
            lock: &fixture.lock,
            project_snapshot: &fixture.snapshot,
            output: &fixture.output,
            additional_artifacts: &fixture.artifacts,
            external_requirements: &fixture.requirements,
        },
        &tiny,
    )
    .expect_err("entry limit");
    assert!(matches!(error, BundleError::InvalidArchive(_)));
    assert!(!fixture.output.exists());

    let tiny_owner = BundleLimits {
        max_owner_document_bytes: 4,
        ..BundleLimits::default()
    };
    let error = pack_with_limits(
        &PackRequest {
            specification: &fixture.specification,
            lock: &fixture.lock,
            project_snapshot: &fixture.snapshot,
            output: &fixture.output,
            additional_artifacts: &[],
            external_requirements: &[],
        },
        &tiny_owner,
    )
    .expect_err("owner document preflight");
    assert!(matches!(error, BundleError::InvalidArchive(_)));
    assert!(!fixture.output.exists());

    for invalid in [
        BundleLimits {
            max_manifest_bytes: 0,
            ..BundleLimits::default()
        },
        BundleLimits {
            max_manifest_bytes: BundleLimits::default().max_manifest_bytes + 1,
            ..BundleLimits::default()
        },
    ] {
        let error = pack_with_limits(
            &PackRequest {
                specification: &fixture.specification,
                lock: &fixture.lock,
                project_snapshot: &fixture.snapshot,
                output: &fixture.output,
                additional_artifacts: &[],
                external_requirements: &[],
            },
            &invalid,
        )
        .expect_err("invalid configured ceiling");
        assert!(matches!(error, BundleError::InvalidArchive(_)));
        assert!(!fixture.output.exists());
        let error = inspect_with_limits(
            &fixture.temp.path().join("not-even-opened.neume-bundle"),
            &[],
            &invalid,
        )
        .expect_err("invalid limits precede archive allocation and I/O");
        assert!(matches!(error, BundleError::InvalidArchive(_)));
    }

    fixture.pack();
    let tiny_total = BundleLimits {
        max_payload_bytes: 1,
        ..BundleLimits::default()
    };
    let error = inspect_with_limits(&fixture.output, &fixture.capabilities(), &tiny_total)
        .expect_err("payload limit");
    assert!(matches!(error, BundleError::InvalidArchive(_)));
}

#[cfg(unix)]
#[test]
fn pack_rejects_symlinks() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new();
    let root = fixture
        .source
        .parent()
        .expect("fixture source has a parent");
    symlink("motif.neu", root.join("modules/alias.neu")).expect("symlink");
    let error = pack(&PackRequest {
        specification: &fixture.specification,
        lock: &fixture.lock,
        project_snapshot: &fixture.snapshot,
        output: &fixture.output,
        additional_artifacts: &fixture.artifacts,
        external_requirements: &fixture.requirements,
    })
    .expect_err("symlink");
    assert!(matches!(error, BundleError::Project(_)));
}

#[test]
fn absolute_snapshot_source_is_rejected_instead_of_becoming_host_bound() {
    let fixture = Fixture::new();
    let mut project = Project::load(&fixture.snapshot).expect("project");
    project.source_file = fixture.source.display().to_string();
    let mut bytes = serde_json::to_string_pretty(&project).expect("JSON");
    bytes.push('\n');
    std::fs::write(&fixture.snapshot, bytes).expect("rewrite snapshot");
    let error = pack(&PackRequest {
        specification: &fixture.specification,
        lock: &fixture.lock,
        project_snapshot: &fixture.snapshot,
        output: &fixture.output,
        additional_artifacts: &[],
        external_requirements: &[],
    })
    .expect_err("absolute source");
    assert!(matches!(error, BundleError::InvalidPath { .. }));
}
