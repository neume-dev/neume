//! Import resolver. Walks `ImportDecl` statements, parses each
//! referenced `.neu` file relative to the importing file, and
//! returns the merged program. A `HashSet<PathBuf>` of visited
//! files surfaces a clear error on circular imports.
//!
//! semantics:
//!
//! - Relative paths only (resolved against the importer's parent
//!   directory). A module reference is first tried verbatim; when no
//!   file exists at that path, the `.neu` extension is appended, so
//!   `import 'genres/techno'` loads a sibling `genres/techno.neu`.
//! - Aliases (`import 'foo' as bar`) are accepted by the parser but
//!   not currently used at the schedule layer; the imported
//!   declarations are merged into the global namespace verbatim.
//! - `export name1, name2` in an imported file filters the merged
//!   declarations: only declarations whose binding-name appears in
//!   the imported file's export list are visible to the host
//!   program. A file without an export declaration is an open module:
//!   all of its declarations are visible.
//! - `import` cycles surface as `ResolverError::CircularImport`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::ast::{Program, Stmt};
use crate::walk::parse;

/// Errors produced while resolving imports.
#[derive(Debug, Error)]
pub enum ResolverError {
    /// I/O failure reading an imported file.
    #[error("I/O reading `{path}`: {source}")]
    Io {
        /// Path that failed to load.
        path: PathBuf,
        /// Inner I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The imported file failed to parse.
    #[error("imported file `{path}` failed to parse")]
    Parse {
        /// Path that failed to parse.
        path: PathBuf,
    },
    /// Circular `import` chain.
    #[error(
        "circular import: {}",
        chain.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(" -> ")
    )]
    CircularImport {
        /// Sequence of files in the cycle (in order of encounter).
        chain: Vec<PathBuf>,
    },
}

/// Resolve every `ImportDecl` reachable from `prog` and return a
/// merged `Program` whose statement list contains every imported
/// declaration in source order followed by the host program's own
/// declarations.
/// Lifecycle hooks belong to the explicitly opened composition.
///
/// `base` is the directory imports are resolved against (typically
/// the parent directory of the host `.neu` file).
pub fn resolve_imports(prog: &Program, base: &Path) -> Result<Program, ResolverError> {
    resolve_imports_with_roots(prog, base, &[])
}

/// Resolve imports relative to the importing file, then through ordered
/// project module roots.
///
/// Project tooling resolves each root relative to its `.neume-spec.toml`
/// before calling this function. The resolver performs no network or registry
/// access. Caller order is significant only when two roots contain the same
/// module path; a normalized project specification supplies roots in stable
/// identity order.
pub fn resolve_imports_with_roots(
    prog: &Program,
    base: &Path,
    module_roots: &[PathBuf],
) -> Result<Program, ResolverError> {
    let mut visited = HashSet::new();
    let mut chain: Vec<PathBuf> = Vec::new();
    let merged = resolve_recursive(prog, base, module_roots, &mut visited, &mut chain)?;
    Ok(merged)
}

fn resolve_recursive(
    prog: &Program,
    base: &Path,
    module_roots: &[PathBuf],
    visited: &mut HashSet<PathBuf>,
    chain: &mut Vec<PathBuf>,
) -> Result<Program, ResolverError> {
    let mut merged_statements: Vec<Stmt> = Vec::new();

    for stmt in &prog.statements {
        if let Stmt::ImportDecl { source, .. } = stmt {
            let resolved = resolve_module_path(base, module_roots, source);
            let canonical = resolved.canonicalize().unwrap_or_else(|_| resolved.clone());
            if chain.contains(&canonical) {
                let mut cycle = chain.clone();
                cycle.push(canonical);
                return Err(ResolverError::CircularImport { chain: cycle });
            }
            if visited.contains(&canonical) {
                continue;
            }
            visited.insert(canonical.clone());
            chain.push(canonical.clone());
            let imported_source =
                std::fs::read_to_string(&canonical).map_err(|e| ResolverError::Io {
                    path: canonical.clone(),
                    source: e,
                })?;
            let imported_prog = parse(&imported_source).map_err(|_| ResolverError::Parse {
                path: canonical.clone(),
            })?;
            let nested_base = canonical
                .parent()
                .map_or_else(|| base.to_path_buf(), Path::to_path_buf);
            let nested =
                resolve_recursive(&imported_prog, &nested_base, module_roots, visited, chain)?;
            chain.pop();
            let exports = collect_exports(&nested);
            for s in nested.statements {
                if matches!(s, Stmt::ExportDecl { .. } | Stmt::HookDecl { .. }) {
                    continue;
                }
                if exports.is_empty() || stmt_is_exported(&s, &exports) {
                    merged_statements.push(s);
                }
            }
        }
    }

    for stmt in &prog.statements {
        if !matches!(stmt, Stmt::ImportDecl { .. }) {
            merged_statements.push(stmt.clone());
        }
    }

    Ok(Program {
        statements: merged_statements,
    })
}

/// Map a module reference to a file path under `base`. The reference
/// is tried verbatim first; when no file exists there, the `.neu`
/// extension is appended so `import 'genres/techno'` resolves to a
/// sibling `genres/techno.neu`. When neither exists the verbatim join
/// is returned so the caller's read surfaces an error naming the
/// module exactly as it was written.
pub fn resolve_module_path(base: &Path, module_roots: &[PathBuf], source: &str) -> PathBuf {
    for root in std::iter::once(base).chain(module_roots.iter().map(PathBuf::as_path)) {
        let direct = root.join(source);
        if direct.exists() {
            return direct;
        }
        let with_ext = root.join(format!("{source}.neu"));
        if with_ext.exists() {
            return with_ext;
        }
    }
    base.join(source)
}

/// Return whether one declared binding is visible to an importing source.
///
/// A module without an `export` statement exposes every binding. When one or
/// more export statements are present, only their named bindings are visible.
/// This is the same law used by [`resolve_imports_with_roots`].
#[must_use]
pub fn is_exported_binding(program: &Program, name: &str) -> bool {
    let exports = collect_exports(program);
    exports.is_empty() || exports.contains(name)
}

/// Collect every name declared in an `export` statement at the top
/// level of `prog`. Multiple `export` statements concatenate.
fn collect_exports(prog: &Program) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for s in &prog.statements {
        if let Stmt::ExportDecl { names, .. } = s {
            for n in names {
                out.insert(n.clone());
            }
        }
    }
    out
}

/// `true` if `stmt` declares a name listed in `exports`. Statements
/// that don't introduce a binding (e.g. side-effecting directives)
/// are *always* re-exported because they don't have a single owning
/// name; an import that wants to suppress them should not pull them
/// in to begin with.
fn stmt_is_exported(stmt: &Stmt, exports: &std::collections::BTreeSet<String>) -> bool {
    match stmt {
        Stmt::LetDecl { name, .. }
        | Stmt::TransformDecl { name, .. }
        | Stmt::ConstraintDecl { name, .. }
        | Stmt::MacroDecl { name, .. }
        | Stmt::ModuleDecl { name, .. }
        | Stmt::VoiceDecl { name, .. }
        | Stmt::BusDecl { name, .. }
        | Stmt::CueDecl { name, .. }
        | Stmt::OnCueDecl { name, .. }
        | Stmt::ModDecl { name, .. } => exports.contains(name),
        // Sections, theory declarations, directives, scenes, sends,
        // surfaces, mappings, on-load handlers, etc. carry no
        // single "binding name", so by convention they are always
        // re-exported when present in an imported file. The host
        // program can shadow them with its own.
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().expect("tempdir")
    }

    fn write_file(dir: &Path, name: &str, content: &str) -> PathBuf {
        let path = dir.join(name);
        let mut f = std::fs::File::create(&path).expect("create");
        f.write_all(content.as_bytes()).expect("write");
        path
    }

    #[test]
    fn merges_imported_statements_in_source_order() {
        let dir = temp_dir();
        write_file(
            dir.path(),
            "lib.neu",
            "let subj = \"60 62 64 65\"\nbus piano : synth 'epiano'\n",
        );
        let main = "import 'lib.neu'\nvoice melody on piano = subj\n";
        let prog = parse(main).expect("parse");
        let merged = resolve_imports(&prog, dir.path()).expect("resolve");
        // lib.neu contributed `let subj` and `bus piano`; main
        // contributed `voice melody`.
        let names: Vec<&'static str> = merged
            .statements
            .iter()
            .map(|s| match s {
                Stmt::LetDecl { .. } => "let",
                Stmt::BusDecl { .. } => "bus",
                Stmt::VoiceDecl { .. } => "voice",
                _ => "other",
            })
            .collect();
        assert_eq!(names, vec!["let", "bus", "voice"]);
    }

    #[test]
    fn surfaces_circular_imports() {
        let dir = temp_dir();
        write_file(dir.path(), "a.neu", "import 'b.neu'\n");
        write_file(dir.path(), "b.neu", "import 'a.neu'\n");
        let main = "import 'a.neu'\n";
        let prog = parse(main).expect("parse");
        let err = resolve_imports(&prog, dir.path()).expect_err("should cycle");
        match err {
            ResolverError::CircularImport { chain } => {
                assert!(chain.iter().any(|p| p.ends_with("a.neu")));
                assert!(chain.iter().any(|p| p.ends_with("b.neu")));
            }
            other => panic!("expected CircularImport, got {other:?}"),
        }
    }

    #[test]
    fn export_list_filters_imported_decls() {
        let dir = temp_dir();
        write_file(
            dir.path(),
            "lib.neu",
            "let public = \"60 62\"\nlet private = \"64 65\"\nexport public\n",
        );
        let main = "import 'lib.neu'\n";
        let prog = parse(main).expect("parse");
        let merged = resolve_imports(&prog, dir.path()).expect("resolve");
        // Only `let public` should survive; `let private` is dropped
        // because the imported file's `export` list excludes it.
        let let_names: Vec<&str> = merged
            .statements
            .iter()
            .filter_map(|s| match s {
                Stmt::LetDecl { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(let_names, vec!["public"]);
    }

    #[test]
    fn no_export_list_imports_everything() {
        let dir = temp_dir();
        write_file(dir.path(), "lib.neu", "let a = \"60\"\nlet b = \"64\"\n");
        let main = "import 'lib.neu'\n";
        let prog = parse(main).expect("parse");
        let merged = resolve_imports(&prog, dir.path()).expect("resolve");
        let let_names: Vec<&str> = merged
            .statements
            .iter()
            .filter_map(|s| match s {
                Stmt::LetDecl { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(let_names, vec!["a", "b"]);
    }

    #[test]
    fn extensionless_reference_resolves_to_neu_sibling() {
        let dir = temp_dir();
        std::fs::create_dir_all(dir.path().join("genres")).expect("mkdir");
        write_file(
            &dir.path().join("genres"),
            "techno.neu",
            "let techno_pulse = \"bd bd bd bd\"\n",
        );
        // The import omits the `.neu` extension; the resolver appends
        // it when the verbatim path is absent.
        let main = "import 'genres/techno'\n";
        let prog = parse(main).expect("parse");
        let merged = resolve_imports(&prog, dir.path()).expect("resolve");
        let let_names: Vec<&str> = merged
            .statements
            .iter()
            .filter_map(|s| match s {
                Stmt::LetDecl { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(let_names, vec!["techno_pulse"]);
    }

    #[test]
    fn project_module_roots_are_searched_after_the_importing_directory() {
        let dir = temp_dir();
        let source_dir = dir.path().join("source");
        let module_root = dir.path().join("modules");
        std::fs::create_dir_all(&source_dir).expect("source dir");
        std::fs::create_dir_all(&module_root).expect("module root");
        write_file(
            &module_root,
            "shared.neu",
            "let shared_motif = \"60 64 67\"\n",
        );
        let program = parse("import 'shared'\n").expect("parse");
        let merged = resolve_imports_with_roots(&program, &source_dir, &[module_root])
            .expect("resolve through project root");
        assert!(merged.statements.iter().any(|statement| matches!(
            statement,
            Stmt::LetDecl { name, .. } if name == "shared_motif"
        )));
    }

    #[test]
    fn public_path_resolution_has_the_same_local_then_project_precedence() {
        let dir = temp_dir();
        let source_dir = dir.path().join("source");
        let module_root = dir.path().join("modules");
        std::fs::create_dir_all(&source_dir).expect("source dir");
        std::fs::create_dir_all(&module_root).expect("module root");
        write_file(&source_dir, "shared.neu", "let local = 1\n");
        write_file(&module_root, "shared.neu", "let project = 1\n");

        let resolved = resolve_module_path(&source_dir, &[module_root], "shared");
        assert_eq!(resolved, source_dir.join("shared.neu"));
    }

    #[test]
    fn public_path_resolution_preserves_parent_relative_imports() {
        let dir = temp_dir();
        let source_dir = dir.path().join("pieces").join("study");
        let module_dir = dir.path().join("pieces").join("modules");
        std::fs::create_dir_all(&source_dir).unwrap();
        std::fs::create_dir_all(&module_dir).unwrap();
        write_file(&module_dir, "shared.neu", "let shared = 1\n");
        assert_eq!(
            resolve_module_path(&source_dir, &[], "../modules/shared"),
            source_dir.join("../modules/shared.neu")
        );
    }

    #[test]
    fn public_path_resolution_preserves_missing_source_for_io_diagnostics() {
        let dir = temp_dir();
        let resolved = resolve_module_path(dir.path(), &[], "missing");
        assert_eq!(resolved, dir.path().join("missing"));
    }

    #[test]
    fn exported_binding_query_matches_import_visibility() {
        let program = parse("let public = 1\nlet private = 2\nexport public\n").unwrap();
        assert!(is_exported_binding(&program, "public"));
        assert!(!is_exported_binding(&program, "private"));
        let open = parse("let visible = 1\n").unwrap();
        assert!(is_exported_binding(&open, "visible"));
    }

    #[test]
    fn missing_file_surfaces_io_error() {
        let dir = temp_dir();
        let main = "import 'nope.neu'\n";
        let prog = parse(main).expect("parse");
        let err = resolve_imports(&prog, dir.path()).expect_err("should fail");
        assert!(matches!(err, ResolverError::Io { .. }));
    }
}
