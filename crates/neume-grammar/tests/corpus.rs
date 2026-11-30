//! Runs the tree-sitter corpus fixtures under `cargo test`.
//!
//! Each `test/corpus/*.txt` file holds one or more blocks in the standard
//! tree-sitter corpus format:
//!
//! ```text
//! ==================
//! block name
//! ==================
//!
//! source text
//!
//! ---
//!
//! (expected s-expression)
//! ```
//!
//! For every block this harness parses the source with
//! [`neume_grammar::LANGUAGE`], asserts the tree carries no error, and
//! compares a whitespace-normalized rendering of `to_sexp()` against the
//! whitespace-normalized expected s-expression.

use std::path::{Path, PathBuf};

use neume_grammar::LANGUAGE;

/// One parsed corpus block.
struct Block {
    name: String,
    source: String,
    expected: String,
}

/// Return `true` iff `line` is a non-empty run of a single delimiter char.
fn is_delimiter(line: &str, ch: char) -> bool {
    let t = line.trim();
    !t.is_empty() && t.chars().all(|c| c == ch)
}

/// Split a corpus file into its `(name, source, expected)` blocks.
///
/// A block is a `=`-fenced name, the source text, a `-`-fenced separator,
/// and the expected s-expression that runs until the next `=` fence or the
/// end of the file.
fn parse_corpus(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        if !is_delimiter(lines[i], '=') {
            i += 1;
            continue;
        }
        // Opening fence.
        i += 1;
        // Name lines up to the closing fence.
        let mut name_lines = Vec::new();
        while i < lines.len() && !is_delimiter(lines[i], '=') {
            name_lines.push(lines[i]);
            i += 1;
        }
        // Closing fence.
        if i < lines.len() {
            i += 1;
        }
        // Source lines up to the `---` separator.
        let mut source_lines = Vec::new();
        while i < lines.len() && !is_delimiter(lines[i], '-') {
            source_lines.push(lines[i]);
            i += 1;
        }
        // Separator.
        if i < lines.len() {
            i += 1;
        }
        // Expected s-expression up to the next `=` fence or end of file.
        let mut expected_lines = Vec::new();
        while i < lines.len() && !is_delimiter(lines[i], '=') {
            expected_lines.push(lines[i]);
            i += 1;
        }

        blocks.push(Block {
            name: name_lines.join(" ").trim().to_string(),
            source: source_lines.join("\n").trim().to_string(),
            expected: expected_lines.join("\n").trim().to_string(),
        });
    }

    blocks
}

/// Collapse every run of whitespace to a single space and trim the ends.
fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Remove field annotations emitted by newer Tree-sitter generators.
///
/// Corpus fixtures describe syntax-tree structure, so generated metadata such
/// as `name:` and `body:` is normalized away before comparison.
fn strip_field_labels(sexp: &str) -> String {
    let bytes = sexp.as_bytes();
    let mut normalized = Vec::with_capacity(bytes.len());
    let mut cursor = 0;

    while cursor < bytes.len() {
        let begins_identifier = bytes[cursor].is_ascii_alphabetic() || bytes[cursor] == b'_';
        let follows_space = cursor == 0 || bytes[cursor - 1].is_ascii_whitespace();

        if begins_identifier && follows_space {
            let mut end = cursor + 1;
            while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                end += 1;
            }

            if end < bytes.len() && bytes[end] == b':' {
                let mut after_label = end + 1;
                if after_label < bytes.len() && bytes[after_label].is_ascii_whitespace() {
                    while after_label < bytes.len() && bytes[after_label].is_ascii_whitespace() {
                        after_label += 1;
                    }
                    cursor = after_label;
                    continue;
                }
            }
        }

        normalized.push(bytes[cursor]);
        cursor += 1;
    }

    String::from_utf8(normalized).expect("s-expression is valid UTF-8")
}

/// Parse `src` under a watchdog so a recovery-mode blowup fails the test
/// rather than hanging the suite; mirrors the pattern in `src/lib.rs`.
fn parse_watchdog(src: &str) -> tree_sitter::Tree {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&LANGUAGE.into())
        .expect("install neume language");
    let bytes = src.as_bytes();
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
    let mut watchdog = move |_s: &tree_sitter::ParseState| -> std::ops::ControlFlow<()> {
        if std::time::Instant::now() >= deadline {
            std::ops::ControlFlow::Break(())
        } else {
            std::ops::ControlFlow::Continue(())
        }
    };
    let opts = tree_sitter::ParseOptions::new().progress_callback(&mut watchdog);
    parser
        .parse_with_options(&mut |off, _pos| &bytes[off..], None, Some(opts))
        .expect("corpus parse should not be cancelled")
}

/// Absolute path to the `test/corpus` directory beside this crate.
fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test")
        .join("corpus")
}

#[test]
fn corpus_blocks_parse_and_match_expected_sexp() {
    let dir = corpus_dir();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read corpus dir {}: {e}", dir.display()))
        .map(|entry| entry.expect("corpus dir entry").path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("txt"))
        .collect();
    files.sort();

    let mut visited = 0usize;

    for file in &files {
        let text = std::fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("?");

        for block in parse_corpus(&text) {
            visited += 1;

            let tree = parse_watchdog(&block.source);
            assert!(
                !tree.root_node().has_error(),
                "corpus block '{stem}: {}' parsed with an error:\nsource:\n{}\ngot:\n{}",
                block.name,
                block.source,
                tree.root_node().to_sexp(),
            );

            let got = normalize_ws(&strip_field_labels(&tree.root_node().to_sexp()));
            let want = normalize_ws(&strip_field_labels(&block.expected));
            assert_eq!(
                got, want,
                "corpus block '{stem}: {}' s-expression mismatch\nsource:\n{}",
                block.name, block.source,
            );
        }
    }

    assert!(
        visited > 0,
        "corpus harness visited no blocks under {}",
        dir.display()
    );
}
