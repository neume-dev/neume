//! Lifecycle operations through the real CLI entry point.

use std::path::Path;
use std::process::{Command, Output};

const COMPOSITION: &str = "\
@on_load
    let notice = perform report('loaded')

@on_save
    let notice = perform report('saved')

@on_export
    let notice = perform report('exported')

@on_compile
    let notice = perform report('compiled')

voice lead on synth = \"60\"
";

fn command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_neume"));
    command.args(["--diagnostic-format", "json"]);
    command
}

fn export(source: &Path, output: &Path) -> Output {
    command()
        .args(["export", "-f", "midi", "-i"])
        .arg(source)
        .arg("-o")
        .arg(output)
        .output()
        .unwrap()
}

fn notices(result: &Output) -> Vec<String> {
    String::from_utf8(result.stderr.clone())
        .unwrap()
        .lines()
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            let record: serde_json::Value = serde_json::from_str(line).unwrap();
            if record["record"] == "status" && record["kind"] == "lifecycle_hook" {
                return Some(record["message"].as_str().unwrap().to_owned());
            }
            None
        })
        .collect()
}

#[test]
fn export_and_save_publish_only_their_actual_phases() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("source.neu");
    let midi = dir.path().join("result.mid");
    std::fs::write(&src, COMPOSITION).unwrap();
    let result = export(&src, &midi);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        notices(&result),
        ["@on_compile: compiled", "@on_export: exported"]
    );
    assert!(std::fs::read(midi).unwrap().starts_with(b"MThd"));
    serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap();

    let project = dir.path().join("result.neume-project");
    let result = command()
        .args(["project", "save"])
        .arg(src)
        .arg("-o")
        .arg(&project)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        notices(&result),
        ["@on_compile: compiled", "@on_save: saved"]
    );
    assert!(project.is_file());
}

#[test]
fn blocked_export_leaves_existing_output_and_suppresses_earlier_notices() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("source.neu");
    let midi = dir.path().join("result.mid");
    std::fs::write(
        &src,
        COMPOSITION.replace("report('exported')", "require(false, 'blocked export')"),
    )
    .unwrap();
    std::fs::write(&midi, b"previous export").unwrap();
    let result = export(&src, &midi);
    assert_eq!(result.status.code(), Some(8));
    assert!(notices(&result).is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("E_LIFECYCLE_HOOK")
    );
    assert_eq!(std::fs::read(midi).unwrap(), b"previous export");
}

#[test]
fn observations_and_failed_writes_do_not_publish_hooks() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("source.neu");
    std::fs::write(&src, COMPOSITION).unwrap();
    for operation in ["parse", "check", "lint", "fmt"] {
        let result = command().arg(operation).arg(&src).output().unwrap();
        assert!(result.status.success(), "{operation}: {result:?}");
        assert!(notices(&result).is_empty());
    }
    let result = command()
        .args(["fmt", "--write"])
        .arg(&src)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(notices(&result).is_empty());
    let result = export(&src, &src.join("out.mid"));
    assert!(!result.status.success());
    assert!(notices(&result).is_empty());
}

#[test]
fn offline_play_reports_explicit_load_only_after_wav_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("source.neu");
    let wav = dir.path().join("out.wav");
    std::fs::write(&src, COMPOSITION).unwrap();
    let result = command()
        .arg("play")
        .arg(src)
        .arg("--output")
        .arg(&wav)
        .args(["--seconds", "0.1"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        notices(&result),
        [
            "@on_compile: compiled",
            "@on_load: loaded",
            "@on_export: exported"
        ]
    );
    assert!(std::fs::read(wav).unwrap().starts_with(b"RIFF"));
}

#[test]
fn semantic_conversion_keeps_hook_reports_separate_from_the_carrier() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("source.neu");
    std::fs::write(&src, COMPOSITION.replace("\"60\"", "\"c4 e4 g4 b4\"")).unwrap();
    let convert = || {
        command()
            .args([
                "convert",
                "--from",
                "neume",
                "--to",
                "lilypond",
                "--capability",
                "score",
            ])
            .arg(&src)
            .output()
            .unwrap()
    };
    let result = convert();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        notices(&result),
        ["@on_compile: compiled", "@on_export: exported"]
    );
    std::fs::write(&src, "voice lead on synth = \"c4 e4 g4 b4\"\n").unwrap();
    let ordinary = convert();
    assert!(ordinary.status.success(), "{ordinary:?}");
    assert!(notices(&ordinary).is_empty());
    assert_eq!(result.stdout, ordinary.stdout);
}
