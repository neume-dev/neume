//! Render-derivation persistence and semantic-diff integration.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use neume_history::History;
use neume_history::derivation::{
    ArtifactDigest, Derivation, SchemaColimitRecord, Trace, TraceInput, TransformApplication,
};
use panproto_gat::Name;
use panproto_schema::SchemaBuilder;
use sha2::{Digest, Sha256};

fn program_schema() -> panproto_schema::Schema {
    SchemaBuilder::new(&neume_core::neume_core_protocol())
        .vertex("program", "program", None)
        .unwrap()
        .entry("program")
        .build()
        .unwrap()
}

fn derivation(seed: u64, artifact: ArtifactDigest) -> Derivation {
    Derivation {
        program: program_schema(),
        trace: Trace::from_input(
            120.0,
            480,
            TraceInput {
                transform_applications: vec![TransformApplication {
                    voice: "lead".to_owned(),
                    transform: "humanize".to_owned(),
                    args: vec!["0.1".to_owned()],
                    seed: Some(seed),
                }],
                crate_versions: BTreeMap::from([("neume-test".to_owned(), "1.0.0".to_owned())]),
                ..TraceInput::default()
            },
        ),
        artifacts: vec![artifact],
    }
}

#[test]
fn artifact_digest_hashes_bytes_actually_written() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("render.mid");
    let bytes = b"deterministic render";
    std::fs::write(&path, bytes).unwrap();
    let artifact = ArtifactDigest::from_file(&path, "midi").unwrap();
    let mut expected = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(&mut expected, "{byte:02x}").unwrap();
    }
    assert_eq!(artifact.sha256, expected);
}

#[test]
fn identical_derivation_commit_is_content_noop() {
    let directory = tempfile::tempdir().unwrap();
    let artifact_path = directory.path().join("out.mid");
    std::fs::write(&artifact_path, b"same").unwrap();
    let artifact = ArtifactDigest::from_file(&artifact_path, "midi").unwrap();
    let derivation = derivation(7, artifact);
    let history_path = directory.path().join("history");
    let mut history = History::init(&history_path).unwrap();
    let first = history
        .commit_derivation(&derivation, "render", "test")
        .unwrap();
    let second = history
        .commit_derivation(&derivation, "render again", "test")
        .unwrap();
    assert_eq!(first, second);
    assert_eq!(history.revisions().unwrap().len(), 1);
}

#[test]
fn seed_change_is_semantically_diffable() {
    let directory = tempfile::tempdir().unwrap();
    let artifact_path = directory.path().join("out.mid");
    std::fs::write(&artifact_path, b"same").unwrap();
    let artifact = ArtifactDigest::from_file(&artifact_path, "midi").unwrap();
    let mut history = History::init(&directory.path().join("history")).unwrap();
    let first = history
        .commit_derivation(&derivation(7, artifact.clone()), "first", "test")
        .unwrap();
    let second = history
        .commit_derivation(&derivation(8, artifact), "second", "test")
        .unwrap();
    assert!(!history.diff(first, second).unwrap().is_empty());
    let report = history.classify(first, second).unwrap();
    assert!(!report.compatible || !report.non_breaking.is_empty());
}

#[test]
fn trace_versions_include_core_dsl_and_history() {
    let trace = Trace::from_input(120.0, 480, TraceInput::default());
    for name in ["neume-core", "neume-dsl", "neume-history"] {
        assert!(trace.crate_versions.contains_key(name));
    }
}

#[test]
fn schema_colimit_trace_is_materialised_with_accurate_structure_names() {
    let derivation = Derivation {
        program: program_schema(),
        trace: Trace::from_input(
            120.0,
            480,
            TraceInput {
                schema_colimits: vec![SchemaColimitRecord {
                    inputs: vec!["ParentA".to_owned(), "ParentB".to_owned()],
                    policy: None,
                }],
                ..TraceInput::default()
            },
        ),
        artifacts: Vec::new(),
    };
    let schema = derivation.to_schema().expect("derivation schema");
    let id = Name::from("derivation.schema_colimit.0");
    let vertex = schema.vertices.get(&id).expect("schema-colimit vertex");

    assert_eq!(vertex.kind.as_str(), "schema_colimit");
    assert!(
        schema
            .edges
            .keys()
            .any(|edge| edge.tgt == id && edge.kind.as_str() == "schema_colimit")
    );
}
