//! End-to-end goldens for `neume check`.

use assert_cmd::Command;

#[test]
fn parallel_fifths_exit_nonzero_and_match_the_golden() {
    let example =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/parallel_fifths.neu");
    Command::cargo_bin("neume")
        .unwrap()
        .args(["check", example.to_str().unwrap()])
        .assert()
        .code(1)
        .stdout(include_str!("golden/check_parallel_fifths.txt"))
        .stderr("");
}

#[test]
fn clean_counterpoint_exits_zero_and_matches_the_golden() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("clean.neu");
    std::fs::write(
        &source,
        "bus counterpoint : synth 'default'\n\
         voice lower on counterpoint = \"48 50\"\n\
         voice upper on counterpoint = \"52 53\"\n",
    )
    .unwrap();

    Command::cargo_bin("neume")
        .unwrap()
        .args(["check", source.to_str().unwrap()])
        .assert()
        .success()
        .stdout(include_str!("golden/check_clean.txt"))
        .stderr("");
}

#[test]
fn failing_check_json_is_complete_even_when_exit_status_is_one() {
    let example =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/parallel_fifths.neu");
    let output = Command::cargo_bin("neume")
        .unwrap()
        .args(["check", example.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["status"], "failed");
    assert!(
        value["violation_count"]
            .as_u64()
            .is_some_and(|count| count > 0)
    );
    assert!(value["violations"][0]["voices"].is_array());
}
