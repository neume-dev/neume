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
fn genres_list_prints_known_genre_names() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["genres", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("western_12tet"))
        .stdout(predicate::str::contains("balinese_kebyar"))
        .stdout(predicate::str::contains("ambient"));
}

#[test]
fn genres_show_prints_axis_features_as_json() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["genres", "show", "spectral"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"name\": \"spectral\""))
        .stdout(predicate::str::contains("\"is_spectral\": true"));
}

#[test]
fn genres_show_unknown_name_exits_non_zero() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["genres", "show", "does-not-exist"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown genre"));
}

#[test]
fn recipes_list_groove_axis_includes_swing_and_shuffle() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["recipes", "-a", "groove", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("swing"))
        .stdout(predicate::str::contains("shuffle"))
        .stdout(predicate::str::contains("vinyl_drift"));
}

#[test]
fn recipes_show_groove_template_emits_offsets() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["recipes", "-a", "groove-templates", "show", "deep_tech"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"timing\""))
        .stdout(predicate::str::contains("\"velocity\""));
}

#[test]
fn genres_compose_pushout_includes_both_parents() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["genres", "compose", "ambient", "techno"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"name\": \"ambient + techno\""))
        .stdout(predicate::str::contains("\"sectional_ambient\""))
        .stdout(predicate::str::contains("\"western_44\""));
}

#[test]
fn genres_compose_with_no_names_exits_non_zero() {
    Command::cargo_bin("neume")
        .unwrap()
        .args(["genres", "compose"])
        .assert()
        .failure();
}

#[test]
fn parse_subcommand_reports_statement_count_for_empty_source() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("a.neu");
    std::fs::write(&input, "").unwrap();

    Command::cargo_bin("neume")
        .unwrap()
        .args(["parse", input.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("0 statement(s)"));
}

#[test]
fn parse_json_dumps_walked_ast() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("a.neu");
    std::fs::write(&input, "voice kick on drums = mid\n").unwrap();
    Command::cargo_bin("neume")
        .unwrap()
        .args(["parse", input.to_str().unwrap(), "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"stmt\": \"voice\""))
        .stdout(predicate::str::contains("\"name\": \"kick\""));
}

#[test]
fn parse_summary_prints_metadata_for_titled_program() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("a.neu");
    std::fs::write(
        &input,
        "@bpm 120\n@title 'Piece'\n@composer 'Tester'\nvoice v on drums = \"60\"\n",
    )
    .unwrap();
    Command::cargo_bin("neume")
        .unwrap()
        .args(["parse", input.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("metadata:"))
        .stdout(predicate::str::contains("title             Piece"))
        .stdout(predicate::str::contains("composer          Tester"));
}

#[test]
fn parse_diagnostic_for_unknown_lens_includes_did_you_mean() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("bad.neu");
    std::fs::write(&input, "voice v on drums = \"60 62\" |> humaize(5)\n").unwrap();
    Command::cargo_bin("neume")
        .unwrap()
        .args(["parse", input.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("E_UNKNOWN_LENS"))
        .stdout(predicate::str::contains("did you mean `humanize`"));
}

#[test]
fn unparse_emits_canonical_source() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("a.neu");
    std::fs::write(&input, "@bpm 128\nvoice kick on drums = mid\n").unwrap();
    Command::cargo_bin("neume")
        .unwrap()
        .args(["unparse", input.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("@bpm 128"))
        .stdout(predicate::str::contains("voice kick on drums = mid"));
}
