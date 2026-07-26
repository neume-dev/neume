//! Executable contract for every canonical Neume program in the book.
//!
//! Package-backed programs must cross the same application composition root
//! used by playback and export. This catches examples that parse as generic DSL
//! but lack a wired package realizer, materializer, or scheduling boundary.

use std::path::{Path, PathBuf};

use neume_dsl::{parse, unparse};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn collect_neume_files(root: &Path, output: &mut Vec<PathBuf>) {
    let mut entries = std::fs::read_dir(root)
        .unwrap_or_else(|error| panic!("read {}: {error}", root.display()))
        .map(|entry| entry.expect("book example directory entry").path())
        .collect::<Vec<_>>();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_neume_files(&path, output);
        } else if path.extension().and_then(|value| value.to_str()) == Some("neu") {
            output.push(path);
        }
    }
}

#[test]
fn every_canonical_book_example_executes_through_the_production_root() {
    let examples_root = workspace_root().join("examples/book");
    let mut examples = Vec::new();
    collect_neume_files(&examples_root, &mut examples);
    assert!(
        !examples.is_empty(),
        "expected canonical programs under {}",
        examples_root.display()
    );

    let mut failures = Vec::new();
    for example in examples {
        let result = std::fs::read_to_string(&example)
            .map_err(|error| format!("read: {error}"))
            .and_then(|source| parse(&source).map_err(|error| format!("parse: {error}")))
            .and_then(|program| {
                neume_cli::composition::schedule(&program)
                    .map(|_| program)
                    .map_err(|error| format!("realize and schedule: {error}"))
            })
            .and_then(|program| {
                let rendered = unparse(&program);
                parse(&rendered)
                    .map(|_| ())
                    .map_err(|error| format!("round trip: {error}"))
            });
        if let Err(error) = result {
            failures.push(format!("{}: {error}", example.display()));
        }
    }

    assert!(
        failures.is_empty(),
        "book example failures:\n{}",
        failures.join("\n")
    );
}
