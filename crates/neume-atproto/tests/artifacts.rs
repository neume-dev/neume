//! Verify exact checked bytes and Neume-owned render evidence.

use std::fs;

use neume_app::document::DocumentSession;
use neume_atproto::artifacts::{Attachment, attach_bundle, render_preview, verify_attachment};
use neume_atproto::{RevisionMetadata, check_identity, preview};
use neume_bundle::{PackRequest, pack};
use neume_live::{LivePlugins, Project, from_program_with_scheduler};
use serde_json::json;

const SOURCE: &str = include_str!("../../../examples/book/cyclic-interlocking/cycle-flower.neu");

fn draft() -> (DocumentSession, serde_json::Value) {
    let mut document = DocumentSession::default();
    document.load(SOURCE, None).unwrap();
    let record = preview(&document, &RevisionMetadata {
        composition: "at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/org.neumelang.score.composition/3ltest2222222",
        created_at: "2026-11-29T12:00:00.000Z",
        license: "MIT",
        parent: None,
        remix_of: None,
    }).unwrap();
    (document, record)
}

#[test]
fn checked_bundle_reopens_through_its_owner_and_rejects_a_different_source() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("flower.neu");
    let specification = directory.path().join("piece.neume-spec.toml");
    let lock = directory.path().join("piece.neume-lock.json");
    let snapshot = directory.path().join("piece.neume-project");
    let output = directory.path().join("published.neume-bundle");
    fs::write(&source, SOURCE).unwrap();
    fs::write(&specification, "schema_version = 2\n").unwrap();
    let resolved = neume_project::generate_lock(&specification).unwrap();
    neume_project::save_lock(&lock, &resolved).unwrap();
    let program = neume_dsl::parse(SOURCE).unwrap();
    let session =
        from_program_with_scheduler(&program, "flower", neume_standard::schedule).unwrap();
    let plugins = LivePlugins::empty_for(session.tracks.len());
    let project = Project::from_session(
        &session,
        &plugins,
        "flower.neu",
        &neume_live::sha256_hex(SOURCE.as_bytes()),
    );
    fs::write(&snapshot, serde_json::to_vec_pretty(&project).unwrap()).unwrap();
    let manifest = pack(&PackRequest {
        specification: &specification,
        lock: &lock,
        project_snapshot: &snapshot,
        output: &output,
        additional_artifacts: &[],
        external_requirements: &[],
    })
    .unwrap();
    let bytes = fs::read(&output).unwrap();
    let (_, record) = draft();
    let updated = attach_bundle(&record, &bytes, "MIT").unwrap();
    assert_eq!(
        updated["bundle"]["completeInputsSha256"],
        manifest.render_input_witness.complete_inputs_sha256
    );
    assert!(
        !updated["omissions"]
            .as_array()
            .unwrap()
            .contains(&json!("project-lock"))
    );
    verify_attachment(&updated, Attachment::Bundle, &bytes).unwrap();
    check_identity(&updated).unwrap();
    assert!(attach_bundle(&updated, &bytes, "MIT").is_err());
    let mut other = record;
    other["sourceSha256"] = json!("a".repeat(64));
    assert!(attach_bundle(&other, &bytes, "MIT").is_err());
    let mut tampered = bytes;
    tampered[100] ^= 1;
    assert!(verify_attachment(&updated, Attachment::Bundle, &tampered).is_err());
}

#[test]
fn generated_audio_preview_binds_the_source_and_exact_pcm() {
    let (document, record) = draft();
    let (updated, audio) = render_preview(&record, &document, 1, "MIT").unwrap();
    assert_eq!(updated["audioPreview"]["frames"], 48_000);
    assert_eq!(
        updated["audioPreview"]["sourceSha256"],
        record["sourceSha256"]
    );
    let mut pcm = hound::WavReader::new(std::io::Cursor::new(&audio)).unwrap();
    assert!(pcm.samples::<i16>().any(|sample| sample.unwrap() != 0));
    verify_attachment(&updated, Attachment::AudioPreview, &audio).unwrap();
    check_identity(&updated).unwrap();
    assert!(render_preview(&updated, &document, 1, "MIT").is_err());
    assert!(render_preview(&record, &document, 31, "MIT").is_err());
    assert!(
        verify_attachment(
            &updated,
            Attachment::AudioPreview,
            &audio[..audio.len() - 1]
        )
        .is_err()
    );
    let mut unrelated = DocumentSession::default();
    unrelated
        .load("voice motif with synth :pluck = \"c4\"\n", None)
        .unwrap();
    assert!(render_preview(&record, &unrelated, 1, "MIT").is_err());
}
