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
//!   program. When an imported file declares no exports, everything
//!   it declares is visible (backward-compatible behaviour).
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
///
/// `base` is the directory imports are resolved against (typically
/// the parent directory of the host `.neu` file).
pub fn resolve_imports(prog: &Program, base: &Path) -> Result<Program, ResolverError> {
    let mut visited = HashSet::new();
    let mut chain: Vec<PathBuf> = Vec::new();
    let merged = resolve_recursive(prog, base, &mut visited, &mut chain)?;
    Ok(merged)
}

fn resolve_recursive(
    prog: &Program,
    base: &Path,
    visited: &mut HashSet<PathBuf>,
    chain: &mut Vec<PathBuf>,
) -> Result<Program, ResolverError> {
    let mut merged_statements: Vec<Stmt> = Vec::new();

    for stmt in &prog.statements {
        if let Stmt::ImportDecl { source, .. } = stmt {
            let resolved = resolve_module_path(base, source);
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
            let nested = resolve_recursive(&imported_prog, &nested_base, visited, chain)?;
            chain.pop();
            let exports = collect_exports(&nested);
            for s in nested.statements {
                if matches!(s, Stmt::ExportDecl { .. }) {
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
fn resolve_module_path(base: &Path, source: &str) -> PathBuf {
    let direct = base.join(source);
    if direct.exists() {
        return direct;
    }
    let with_ext = base.join(format!("{source}.neu"));
    if with_ext.exists() {
        return with_ext;
    }
    direct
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
    fn missing_file_surfaces_io_error() {
        let dir = temp_dir();
        let main = "import 'nope.neu'\n";
        let prog = parse(main).expect("parse");
        let err = resolve_imports(&prog, dir.path()).expect_err("should fail");
        assert!(matches!(err, ResolverError::Io { .. }));
    }
}
