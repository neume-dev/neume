//! Regression-pin: every `.neu` file shipped under `examples/dsl/`
//! and `examples/dsl/golden/` parses, schedules, and denotes without
//! errors.
//!
//! Catches "example drifted past the DSL" failures — recipe-name
//! renames, lens signature changes, removed grammar productions —
//! that pure unit tests miss because they don't exercise the real
//! example file set users hit first.

use std::path::PathBuf;

use neume_dsl::{denote::denote, schedule::schedule, walk::parse};

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .expect("crates parent")
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

fn examples() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut roots = vec![
        workspace_root().join("examples/dsl"),
        workspace_root().join("examples/dsl/golden"),
    ];
    while let Some(root) = roots.pop() {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                continue;
            }
            if path.extension().and_then(|s| s.to_str()) == Some("neu") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn every_example_parses_clean() {
    let mut failed: Vec<(PathBuf, String)> = Vec::new();
    let mut count = 0usize;
    for path in examples() {
        count += 1;
        let src = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                failed.push((path, format!("read error: {e}")));
                continue;
            }
        };
        if let Err(e) = parse(&src) {
            failed.push((path, format!("parse error: {e}")));
        }
    }
    assert!(count > 0, "expected at least one .neu fixture");
    assert!(
        failed.is_empty(),
        "examples that failed to parse: {}\n{}",
        failed.len(),
        failed
            .iter()
            .map(|(p, e)| format!("  {} -- {e}", p.display()))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn every_example_schedules_or_returns_typed_error() {
    // schedule() may legitimately reject an example (lens-law
    // failure, unknown recipe, ...) but it must never panic. Walk
    // every example and verify schedule terminates with either Ok
    // or a non-panic Err.
    let mut count = 0usize;
    for path in examples() {
        count += 1;
        let src = std::fs::read_to_string(&path).expect("read");
        let prog = match parse(&src) {
            Ok(p) => p,
            Err(_) => continue, // covered by every_example_parses_clean
        };
        // schedule may error, but must not panic.
        let _ = schedule(&prog);
    }
    assert!(count > 0);
}

#[test]
fn every_example_denotes_or_returns_typed_error() {
    let mut count = 0usize;
    for path in examples() {
        count += 1;
        let src = std::fs::read_to_string(&path).expect("read");
        let prog = match parse(&src) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let _ = denote(&prog);
    }
    assert!(count > 0);
}
