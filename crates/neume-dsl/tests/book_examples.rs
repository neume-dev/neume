//! Source contract for the mdBook's canonical Neume programs.
//!
//! Tutorials can link a complete program under `examples/book/` and show
//! a short excerpt or edit in the chapter. Every program must be referenced,
//! parse, and survive a parse/unparse round trip. The CLI integration
//! suite executes the same programs through the production package composition
//! root, since this package-independent crate cannot install application
//! packages itself.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use neume_dsl::{parse, unparse};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn collect_files(root: &Path, extension: &str, output: &mut Vec<PathBuf>) {
    let mut entries = std::fs::read_dir(root)
        .unwrap_or_else(|error| panic!("read {}: {error}", root.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect::<Vec<_>>();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_files(&path, extension, output);
        } else if path.extension().and_then(|value| value.to_str()) == Some(extension) {
            output.push(path);
        }
    }
}

fn all_tutorial_markdown_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files(
        &workspace_root().join("book/src/tutorials"),
        "md",
        &mut files,
    );
    files
}

fn include_path(line: &str) -> Option<&str> {
    let start = line.find("{{#include ")? + "{{#include ".len();
    let tail = &line[start..];
    let end = tail.find("}}")?;
    Some(tail[..end].trim())
}

#[test]
fn every_canonical_book_example_is_referenced_and_round_trips() {
    let root = workspace_root();
    let examples_root = root.join("examples/book");
    let mut examples = Vec::new();
    collect_files(&examples_root, "neu", &mut examples);
    assert!(
        !examples.is_empty(),
        "expected canonical programs under {}",
        examples_root.display()
    );

    let canonical = examples
        .iter()
        .map(|path| path.canonicalize().expect("canonical example path"))
        .collect::<BTreeSet<_>>();
    let mut referenced = BTreeSet::new();
    let mut failures = Vec::new();

    for markdown in all_tutorial_markdown_files() {
        let source = std::fs::read_to_string(&markdown)
            .unwrap_or_else(|error| panic!("read {}: {error}", markdown.display()));

        for example in &examples {
            let relative = example.strip_prefix(&root).expect("workspace example");
            if source.contains(
                relative
                    .to_str()
                    .expect("UTF-8 example path")
                    .replace('\\', "/")
                    .as_str(),
            ) {
                referenced.insert(example.canonicalize().expect("canonical example path"));
            }
        }
        for spec in source.lines().filter_map(include_path) {
            let relative = spec.split_once(':').map_or(spec, |(path, _)| path).trim();
            if Path::new(relative)
                .extension()
                .and_then(|value| value.to_str())
                != Some("neu")
            {
                continue;
            }
            let resolved = markdown
                .parent()
                .expect("Markdown parent")
                .join(relative)
                .canonicalize()
                .unwrap_or_else(|error| {
                    panic!(
                        "resolve include `{relative}` in {}: {error}",
                        markdown.display()
                    )
                });
            assert!(
                canonical.contains(&resolved),
                "{} includes {}, which is outside examples/book",
                markdown.display(),
                resolved.display()
            );
            referenced.insert(resolved);
        }
    }

    for example in &examples {
        let source = std::fs::read_to_string(example)
            .unwrap_or_else(|error| panic!("read {}: {error}", example.display()));
        let result = parse(&source)
            .map_err(|error| format!("parse: {error}"))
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

    let missing = canonical.difference(&referenced).collect::<Vec<_>>();
    assert!(
        missing.is_empty(),
        "canonical book examples not referenced by any tutorial:\n{}",
        missing
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        failures.is_empty(),
        "book example failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn every_inline_tutorial_program_parses() {
    let mut failures = Vec::new();
    let mut checked = 0_usize;
    let root = workspace_root();
    for markdown in all_tutorial_markdown_files() {
        let source = std::fs::read_to_string(&markdown)
            .unwrap_or_else(|error| panic!("read {}: {error}", markdown.display()));
        let mut start_line = 0_usize;
        let mut lines: Vec<&str> = Vec::new();
        let mut in_neume_fence = false;
        for (line_index, line) in source.lines().enumerate() {
            if line.trim_start().starts_with("```neume") {
                in_neume_fence = true;
                start_line = line_index + 2;
                lines.clear();
                continue;
            }
            if !in_neume_fence {
                continue;
            }
            if line.trim() == "```" {
                in_neume_fence = false;
                if lines.iter().any(|line| include_path(line).is_some()) {
                    continue;
                }
                checked += 1;
                let program = lines.join("\n") + "\n";
                if let Err(error) = parse(&program) {
                    failures.push(format!(
                        "{}:{start_line}: {error}",
                        markdown.strip_prefix(&root).unwrap_or(&markdown).display()
                    ));
                }
                continue;
            }
            lines.push(line);
        }
    }
    assert!(checked > 0, "expected inline Neume tutorial programs");
    assert!(
        failures.is_empty(),
        "inline tutorial programs with parse failures:\n{}",
        failures.join("\n")
    );
}
