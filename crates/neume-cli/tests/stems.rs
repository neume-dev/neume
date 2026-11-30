//! Command-line stem artifact acceptance tests.

use std::fs;

use assert_cmd::Command;
use neume_live::StemManifest;

#[test]
fn play_output_with_stems_writes_aligned_wavs_and_manifest() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("piece.neu");
    let master_path = directory.path().join("master.wav");
    let stems_path = directory.path().join("stems");
    fs::write(
        &source_path,
        "@bpm 120\n\
         @meter 4/4\n\
         bus lead : synth 'default'\n\
         voice lead on lead = \"60 64 67 72\"\n\
         section 'A' bars 0..1 voices [lead]\n",
    )
    .unwrap();

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "--quiet",
            "play",
            source_path.to_str().unwrap(),
            "--output",
            master_path.to_str().unwrap(),
            "--stems",
            stems_path.to_str().unwrap(),
            "--seconds",
            "0.1",
        ])
        .assert()
        .success();

    let manifest_path = stems_path.join("stems.neume-stems.json");
    let manifest: StemManifest =
        serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    assert_eq!(manifest.sample_rate_hz, 48_000);
    assert_eq!(manifest.channels, 2);
    assert!((4_800..=4_801).contains(&manifest.total_frames));
    assert_eq!(manifest.rendered_blocks, 10);
    assert_eq!(manifest.transport_advances, 10);
    assert_eq!(manifest.mixer_traversals, 10);
    assert_eq!(manifest.stems.len(), 1);

    let master = hound::WavReader::open(&master_path).unwrap();
    assert_eq!(u64::from(master.len()), manifest.total_frames * 2);
    for entry in &manifest.stems {
        let wav = hound::WavReader::open(stems_path.join(&entry.relative_path)).unwrap();
        assert_eq!(u64::from(wav.len()), manifest.total_frames * 2);
        assert_eq!(entry.start_frame, manifest.start_frame);
        assert_eq!(entry.frame_count, manifest.total_frames);
    }
}

#[test]
fn stems_requires_an_offline_master_output() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["play", "piece.neu", "--stems", "stems"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "the following required arguments were not provided",
        ));
}
