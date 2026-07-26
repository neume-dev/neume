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

fn workspace_crates() -> Vec<(String, PathBuf)> {
    let mut crates = fs::read_dir(workspace_root().join("crates"))
        .expect("crate directory is readable")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join("Cargo.toml").is_file())
        .filter_map(|path| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_owned)?;
            Some((name, path))
        })
        .collect::<Vec<_>>();
    crates.sort_by(|left, right| left.0.cmp(&right.0));
    crates
}

fn collect_authored_markdown(root: &Path, path: &Path, files: &mut Vec<PathBuf>) {
    if path == root.join(".git")
        || path == root.join("target")
        || path == root.join("book/book")
        || path == root.join("notes")
    {
        return;
    }

    if path.is_dir() {
        for entry in fs::read_dir(path)
            .unwrap_or_else(|error| panic!("{} is unreadable: {error}", path.display()))
        {
            let entry = entry.unwrap_or_else(|error| {
                panic!("an entry under {} is unreadable: {error}", path.display())
            });
            collect_authored_markdown(root, &entry.path(), files);
        }
    } else if path.extension().is_some_and(|extension| extension == "md") {
        files.push(path.to_owned());
    }
}

#[test]
fn authored_markdown_avoids_em_and_en_dashes() {
    let root = workspace_root();
    let mut files = Vec::new();
    collect_authored_markdown(&root, &root, &mut files);
    files.sort();

    assert!(!files.is_empty(), "workspace Markdown inventory is empty");
    for path in files {
        let source = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{} is unreadable: {error}", path.display()));
        for (line_index, line) in source.lines().enumerate() {
            assert!(
                !line.contains('\u{2013}') && !line.contains('\u{2014}'),
                "{}:{} contains a prohibited en dash or em dash",
                path.display(),
                line_index + 1
            );
        }
    }
}

#[test]
fn root_readme_lists_every_workspace_crate() {
    let crates = workspace_crates();
    for crate_name in &crates {
        let marker = format!("`crates/{}`", crate_name.0);
        assert!(
            ROOT_README.contains(&marker),
            "root README omits workspace crate `{}`",
            crate_name.0
        );
    }

    let count_claim = format!("across {} workspace crates", crates.len());
    assert!(
        ROOT_README.contains(&count_claim),
        "root README workspace count must match its crate inventory"
    );
}

#[test]
fn crate_readmes_share_the_user_facing_structure() {
    let required_sections = [
        "## Purpose",
        "## Highlights",
        "## Use",
        "## Boundaries",
        "## Documentation",
    ];

    for (crate_name, crate_path) in workspace_crates() {
        let readme_path = crate_path.join("README.md");
        let readme = fs::read_to_string(&readme_path)
            .unwrap_or_else(|error| panic!("{} is unreadable: {error}", readme_path.display()));
        assert!(
            readme.starts_with(&format!("# {crate_name}\n")),
            "{} must begin with its package name",
            readme_path.display()
        );
        assert!(
            readme.contains("> **Status:** Neume is prerelease."),
            "{} must state the shared prerelease contract",
            readme_path.display()
        );

        let mut cursor = 0;
        for section in required_sections {
            let relative = readme[cursor..].find(section).unwrap_or_else(|| {
                panic!(
                    "{} omits required section `{section}`",
                    readme_path.display()
                )
            });
            cursor += relative + section.len();
        }
    }
}

#[test]
fn root_and_crate_readme_local_links_resolve() {
    let root = workspace_root();
    let mut readmes = vec![root.join("README.md")];
    readmes.extend(
        workspace_crates()
            .into_iter()
            .map(|(_, crate_path)| crate_path.join("README.md")),
    );

    for readme_path in readmes {
        let readme = fs::read_to_string(&readme_path)
            .unwrap_or_else(|error| panic!("{} is unreadable: {error}", readme_path.display()));
        let mut remainder = readme.as_str();
        while let Some(link_start) = remainder.find("](") {
            remainder = &remainder[link_start + 2..];
            let Some(link_end) = remainder.find(')') else {
                panic!("{} contains an unterminated link", readme_path.display());
            };
            let destination = &remainder[..link_end];
            remainder = &remainder[link_end + 1..];
            if destination.starts_with("http://")
                || destination.starts_with("https://")
                || destination.starts_with("mailto:")
            {
                continue;
            }
            let destination = destination
                .strip_prefix('<')
                .and_then(|value| value.strip_suffix('>'))
                .unwrap_or(destination);
            let path = destination
                .split_once('#')
                .map_or(destination, |(path, _)| path);
            if path.is_empty() {
                continue;
            }
            let resolved = readme_path
                .parent()
                .expect("README has a parent directory")
                .join(path);
            assert!(
                resolved.exists(),
                "{} links to missing local path `{destination}`",
                readme_path.display()
            );
        }
    }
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
