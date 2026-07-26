//! Guards for documentation inventories and architectural boundary claims.

use std::fs;
use std::path::{Path, PathBuf};

const ROOT_README: &str = include_str!("../../../README.md");
const STRUCTURAL_REFERENCE: &str = include_str!("../../../book/src/reference/structural-system.md");
const CRATE_MAP: &str = include_str!("../../../book/src/reference/crate-map.md");
const INSTALL_GUIDE: &str = include_str!("../../../book/src/how-to/install.md");

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("book-test crate is nested directly under the workspace")
        .to_owned()
}

#[test]
fn root_readme_lists_every_workspace_crate() {
    let mut crates = fs::read_dir(workspace_root().join("crates"))
        .expect("crate directory is readable")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join("Cargo.toml").is_file())
        .filter_map(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(str::to_owned)
        })
        .collect::<Vec<_>>();
    crates.sort();

    for crate_name in &crates {
        let marker = format!("`crates/{crate_name}`");
        assert!(
            ROOT_README.contains(&marker),
            "root README omits workspace crate `{crate_name}`"
        );
    }

    let count_claim = format!("across {} workspace crates", crates.len());
    assert!(
        ROOT_README.contains(&count_claim),
        "root README workspace count must match its crate inventory"
    );
}

#[test]
fn current_docs_state_the_actual_panproto_boundary() {
    for (path, source) in [
        (
            "book/src/reference/structural-system.md",
            STRUCTURAL_REFERENCE,
        ),
        ("book/src/reference/crate-map.md", CRATE_MAP),
    ] {
        for stale_claim in [
            "owns all Panproto dependencies",
            "Every semantic bridge into Panproto",
        ] {
            assert!(
                !source.contains(stale_claim),
                "{path} repeats stale ownership claim `{stale_claim}`"
            );
        }
    }

    assert!(
        STRUCTURAL_REFERENCE.contains("single interchange boundary for identities"),
        "structural reference must state the scope of neume-panproto ownership"
    );
    assert!(
        CRATE_MAP.contains("Purpose-specific core schemas"),
        "crate map must name the purpose-specific Panproto integrations"
    );
}

#[test]
fn install_guide_does_not_pin_a_transitive_crate_count() {
    assert!(
        !INSTALL_GUIDE.contains("eighteen panproto crates"),
        "install guide carries a stale transitive dependency count"
    );
    assert!(
        INSTALL_GUIDE.contains("current feature graph"),
        "install guide should direct readers to the current feature graph"
    );
}
