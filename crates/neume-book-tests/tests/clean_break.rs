//! Repository-wide guards for Neume's prerelease clean break.

use std::fs;
use std::path::{Path, PathBuf};

use neume_dsl::parse;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("book-test crate is nested directly under the workspace")
        .to_owned()
}

fn rust_sources(path: &Path, output: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(path).expect("source directory is readable") {
        let path = entry.expect("directory entry is readable").path();
        if path.is_dir() {
            rust_sources(&path, output);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            output.push(path);
        }
    }
}

#[test]
fn removed_domain_syntax_has_no_compatibility_parser() {
    for source in [
        "harmony 'changes' = Cmaj7 Am7\n",
        "harmony 'changes' : progression ii_v_i start Dm7 seed 42\n",
        "voice pads on synth = walk pads over :plr from 'C' step { P:1 } every 1 bar\n",
    ] {
        assert!(
            parse(source).is_err(),
            "removed prerelease source unexpectedly parsed: {source}"
        );
    }
}

#[test]
fn removed_universal_harmony_api_cannot_reappear_in_production_sources() {
    let mut sources = Vec::new();
    for entry in fs::read_dir(workspace_root().join("crates")).expect("crate directory is readable")
    {
        let source_root = entry.expect("crate entry is readable").path().join("src");
        if source_root.is_dir() {
            rust_sources(&source_root, &mut sources);
        }
    }
    let banned = [
        "pub struct ChordObject",
        "pub enum QualityId",
        "pub struct HarmonicTimeline",
        "pub enum HarmonyBody",
        "HarmonyDecl",
        "Expr::PlrWalk",
        "pub mod harmony;",
    ];
    for path in sources {
        let source = fs::read_to_string(&path).expect("Rust source is UTF-8");
        for symbol in banned {
            assert!(
                !source.contains(symbol),
                "removed compatibility API `{symbol}` reappeared in {}",
                path.display()
            );
        }
    }
}

#[test]
fn manifests_expose_no_legacy_or_compatibility_feature() {
    let root = workspace_root();
    let root_manifest = fs::read_to_string(root.join("Cargo.toml")).expect("manifest is readable");
    assert!(
        !root_manifest.contains("neume-harmony"),
        "deleted universal harmony crate reappeared in the workspace"
    );

    for entry in fs::read_dir(root.join("crates")).expect("crate directory is readable") {
        let manifest = entry
            .expect("crate entry is readable")
            .path()
            .join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        let source = fs::read_to_string(&manifest).expect("manifest is UTF-8");
        let mut in_features = false;
        for line in source.lines() {
            let trimmed = line.trim();
            if trimmed == "[features]" {
                in_features = true;
                continue;
            }
            if trimmed.starts_with('[') {
                in_features = false;
            }
            if in_features {
                let key = trimmed.split_once('=').map(|(key, _)| key.trim());
                assert!(
                    !matches!(key, Some("legacy" | "compat" | "compatibility")),
                    "compatibility feature reappeared in {}: {trimmed}",
                    manifest.display()
                );
            }
        }
    }
}
