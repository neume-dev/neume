//! Verify editable score records against their exact source.

use neume_app::document::DocumentSession;
use neume_atproto::artifacts::{Attachment, verify_attachment};
use neume_atproto::program::{decode_program, encode_program};
use neume_atproto::{
    RevisionMetadata, check_identity, lexicons, preview_program, validate, verify_program_document,
    verify_source,
};
use panproto_protocols::web_document::atproto;
use serde_json::Value;

const METADATA: RevisionMetadata<'static> = RevisionMetadata {
    composition: "at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/org.neumelang.score.composition/3ltest2222222",
    created_at: "2026-11-29T00:00:00Z",
    license: "MIT",
    parent: None,
    remix_of: None,
};

fn document(source: &str) -> DocumentSession {
    let mut document = DocumentSession::default();
    document.load(source, None).unwrap();
    document
}

#[test]
fn panproto_loads_the_public_record_and_program_graph_together() {
    let schema = atproto::parse_lexicon_bundle(&lexicons().unwrap()).unwrap();
    for vertex in [
        "org.neumelang.score.revision:body.program",
        "org.neumelang.program.defs#program",
        "org.neumelang.program.statement#stmt",
    ] {
        assert!(schema.vertices.contains_key(vertex), "missing {vertex}");
    }
}

#[test]
fn inline_revision_preserves_syntax_without_resolving_imports() {
    let source =
        "import 'modules/harmonic'\n@bpm 117.5\nvoice guide on synth = \"[c4 e4] ~ g4 ~\"\n";
    let draft = preview_program(&document(source), &METADATA, false).unwrap();
    assert!(draft.document.is_none());
    assert!(draft.record.get("semantic").is_none());
    let parsed = neume_dsl::parse(source).unwrap();
    assert_eq!(decode_program(&draft.record["program"]).unwrap(), parsed);
    verify_source(&draft.record, source.as_bytes()).unwrap();
    check_identity(&draft.record).unwrap();

    let mut changed = draft.record;
    changed["program"] = encode_program(&neume_dsl::parse("@bpm 110\n").unwrap()).unwrap();
    validate(&changed).unwrap();
    assert!(verify_source(&changed, source.as_bytes()).is_err());
}

#[test]
fn large_program_blob_retains_editable_structure_and_exact_source() {
    use std::fmt::Write as _;

    let mut source = String::from("@bpm 117.5\n");
    for index in 0..1500 {
        writeln!(source, "let motif{index} = \"[c4 e4] ~ g4 ~\"").unwrap();
    }
    let draft = preview_program(&document(&source), &METADATA, true).unwrap();
    let program = draft.document.unwrap();
    assert!(program.len() > neume_atproto::MAX_RECORD_BYTES);
    assert!(draft.record.get("program").is_none());
    assert!(preview_program(&document(&source), &METADATA, false).is_err());
    verify_program_document(&draft.record, &program, source.as_bytes()).unwrap();
    check_identity(&draft.record).unwrap();

    let mut changed = program.clone();
    changed[0] = b' ';
    assert!(verify_attachment(&draft.record, Attachment::ProgramDocument, &changed).is_err());

    let mut ambiguous = draft.record;
    ambiguous["program"] = serde_json::from_slice::<Value>(&program).unwrap();
    assert!(validate(&ambiguous).is_err());
}

#[test]
fn nested_mini_notation_uses_the_separate_document() {
    let source = format!(
        "voice guide on synth = \"{}c4{}\"\n",
        "[".repeat(18),
        "]".repeat(18)
    );
    let document = document(&source);
    let inline = preview_program(&document, &METADATA, false)
        .err()
        .expect("inline record would exceed AT Protocol nesting guidelines");
    assert!(
        inline
            .to_string()
            .contains("use a separate program document")
    );
    let draft = preview_program(&document, &METADATA, true).unwrap();
    verify_program_document(&draft.record, &draft.document.unwrap(), source.as_bytes()).unwrap();
}

#[test]
fn inline_preview_can_be_read_back_with_its_cli_verifier() {
    use std::{fmt::Write as _, fs, process::Command};

    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("score.neu");
    let revision_path = directory.path().join("revision.json");
    let mut source = String::from("@bpm 117.5\n");
    for index in 0..150 {
        writeln!(source, "let phrase{index} = \"[c4 e4] g4 ~\"").unwrap();
    }
    fs::write(&source_path, source).unwrap();
    let binary = env!("CARGO_BIN_EXE_neume-atproto");
    let draft = Command::new(binary)
        .arg("preview-program")
        .arg(&source_path)
        .args([
            "--composition",
            METADATA.composition,
            "--created-at",
            METADATA.created_at,
            "--license",
            METADATA.license,
        ])
        .output()
        .unwrap();
    assert!(draft.status.success(), "{:?}", draft.stderr);
    fs::write(&revision_path, draft.stdout).unwrap();
    let verified = Command::new(binary)
        .arg("verify")
        .arg(&revision_path)
        .arg(&source_path)
        .output()
        .unwrap();
    assert!(verified.status.success(), "{:?}", verified.stderr);
}
