//! End-to-end coverage for the source-ergonomics commands.

use assert_cmd::Command;
use predicates::prelude::*;

fn neume() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("neume"))
}

#[test]
fn fmt_prints_canonical_source_and_can_replace_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("format.neu");
    std::fs::write(
        &path,
        "@bpm 120\nbus keys : synth 'pluck'\nvoice lead on keys = \"60 62\"\n\n",
    )
    .unwrap();

    neume()
        .args(["fmt", path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::ends_with(
            "voice lead on keys = \"60 62\"\n",
        ));

    neume()
        .args(["fmt", path.to_str().unwrap(), "--write"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
    let written = std::fs::read_to_string(path).unwrap();
    assert!(written.ends_with('\n'));
    assert!(!written.ends_with("\n\n"));
}

#[test]
fn expand_exposes_the_core_bus_and_voice_declarations() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("expand.neu");
    std::fs::write(
        &path,
        "instrument keys = synth :pluck\nvoice lead on keys = \"60\"\n",
    )
    .unwrap();

    neume()
        .args(["expand", path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("bus keys"))
        .stdout(predicate::str::contains("voice lead on keys"))
        .stdout(predicate::str::contains("instrument keys").not());
}

#[test]
fn lint_reports_and_fixes_redundant_surface_syntax() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lint.neu");
    std::fs::write(
        &path,
        concat!(
            "@bars 1\n",
            "@meter 4/4\n",
            "@seed 7\n",
            "@scale 'dorian'\n",
            "bus keys : synth 'pluck'\n",
            "voice lead on keys = \"60\" |> humanize(4, 3, 7) |> quantize(:dorian)\n",
            "section 'A' bars 0..1 voices [lead]\n",
        ),
    )
    .unwrap();

    neume()
        .args(["lint", path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("5 fixable ergonomic issue(s)"))
        .stderr(predicate::str::contains("warning[redundant-bars]"))
        .stderr(predicate::str::contains("warning[redundant-meter]"))
        .stderr(predicate::str::contains("warning[inherited-seed]"))
        .stderr(predicate::str::contains("warning[implicit-quantize]"))
        .stderr(predicate::str::contains("warning[all-voices]"));

    neume()
        .args(["lint", path.to_str().unwrap(), "--fix"])
        .assert()
        .success()
        .stdout(predicate::str::contains("humanize(4, 3)"))
        .stdout(predicate::str::contains("voices all"))
        .stdout(predicate::str::contains("@bars").not())
        .stdout(predicate::str::contains("@meter").not())
        .stdout(predicate::str::contains("quantize").not());
}

#[test]
fn lint_write_requires_fix() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lint.neu");
    std::fs::write(&path, "voice lead on keys = \"60\"\n").unwrap();

    neume()
        .args(["lint", path.to_str().unwrap(), "--write"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--fix"));
}
