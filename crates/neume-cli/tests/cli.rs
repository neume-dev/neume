//! Integration tests for the `neume` binary.

use assert_cmd::Command;
use predicates::prelude::*;

fn sample_pattern_json() -> String {
    r#"{
        "events": [
            {"start_tick": 0,   "duration_ticks": 240, "pitch": 60, "velocity": 100, "channel": 0},
            {"start_tick": 240, "duration_ticks": 240, "pitch": 62, "velocity": 100, "channel": 0},
            {"start_tick": 480, "duration_ticks": 240, "pitch": 64, "velocity": 100, "channel": 0}
        ],
        "name": "demo"
    }"#
    .to_owned()
}

#[test]
fn export_writes_a_midi_file_that_starts_with_mthd() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("p.json");
    std::fs::write(&input, sample_pattern_json()).unwrap();
    let output = dir.path().join("out.mid");

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "export",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
            "--format",
            "midi",
            "--bpm",
            "120",
            "--ppq",
            "480",
        ])
        .assert()
        .success();

    let bytes = std::fs::read(&output).unwrap();
    assert!(bytes.starts_with(b"MThd"));
}

#[test]
fn export_lilypond_emits_score_and_notes() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("p.json");
    std::fs::write(&input, sample_pattern_json()).unwrap();
    let output = dir.path().join("out.ly");

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "export",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
            "--format",
            "lilypond",
        ])
        .assert()
        .success();

    let body = std::fs::read_to_string(&output).unwrap();
    assert!(body.contains("\\score"));
    assert!(body.contains("\\fixed c''"));
}

#[test]
fn export_invalid_json_exits_non_zero() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("bad.json");
    std::fs::write(&input, "not json").unwrap();
    let output = dir.path().join("out.mid");

    Command::cargo_bin("neume")
        .unwrap()
        .args([
            "export",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
            "--format",
            "midi",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("parse error").or(predicate::str::contains("error:")));
}

#[test]
fn parse_subcommand_reports_root_kind_for_empty_source() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("a.neu");
    std::fs::write(&input, "").unwrap();

    Command::cargo_bin("neume")
        .unwrap()
        .args(["parse", input.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("root kind"));
}
