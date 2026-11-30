//! Black-box coverage for upward `.neume-history` discovery.

use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn history_log_discovers_nearest_ancestor_store() {
    let project = tempfile::tempdir().unwrap();
    let history_dir = project.path().join(".neume-history");
    let nested = project.path().join("scores").join("set");
    std::fs::create_dir_all(&nested).unwrap();
    {
        let mut history = neume_history::History::init(&history_dir).expect("init history");
        history
            .commit_schema(
                &neume_core::midi_event_schema().expect("schema"),
                "discovered commit",
                "alice",
            )
            .expect("commit");
    }

    Command::cargo_bin("neume")
        .unwrap()
        .current_dir(nested)
        .args(["history", "log"])
        .assert()
        .success()
        .stdout(predicate::str::contains("discovered commit"));
}

#[test]
fn history_log_without_store_reports_search_origin() {
    let project = tempfile::tempdir().unwrap();

    Command::cargo_bin("neume")
        .unwrap()
        .current_dir(project.path())
        .args(["history", "log"])
        .assert()
        .code(12)
        .stderr(predicate::str::contains("no history found"))
        .stderr(predicate::str::contains(
            project.path().display().to_string(),
        ));
}
