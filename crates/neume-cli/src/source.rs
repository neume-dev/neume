//! Shared `.neu` source loading for every parse-consuming subcommand.
//!
//! `parse` renders the DSL crate's rustc-grade [`Diagnostic`] (byte
//! offset, caret, source line, and "did you mean …?" hints) on a parse
//! failure. The helpers here give every other subcommand the same
//! behaviour: read a source file, parse it, and on failure render the
//! identical diagnostic to stderr rather than discarding it behind a
//! bare [`CliError::ParseFailure`].
//!
//! [`Diagnostic`]: neume_dsl::diagnostic::Diagnostic

use std::cell::Cell;
use std::path::Path;

use crate::{CliError, DiagnosticFormat};

thread_local! {
    static DIAGNOSTIC_FORMAT: Cell<DiagnosticFormat> = const {
        Cell::new(DiagnosticFormat::Text)
    };
}

pub(crate) fn set_diagnostic_format(format: DiagnosticFormat) {
    DIAGNOSTIC_FORMAT.set(format);
}

fn diagnostic_format() -> DiagnosticFormat {
    DIAGNOSTIC_FORMAT.get()
}

pub(crate) fn emit_diagnostic(diagnostic: &neume_dsl::diagnostic::Diagnostic) {
    if diagnostic_format() == DiagnosticFormat::Json {
        eprintln!("{}", diagnostic_json(diagnostic));
    } else {
        eprintln!("{}", diagnostic.render());
    }
}

/// Render one source diagnostic as a stable versioned JSON record.
#[must_use]
pub fn diagnostic_json(diagnostic: &neume_dsl::diagnostic::Diagnostic) -> serde_json::Value {
    use neume_dsl::diagnostic::Severity;
    serde_json::json!({
        "schema_version": 1,
        "record": "diagnostic",
        "severity": match diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        },
        "code": diagnostic.code.0,
        "message": diagnostic.message,
        "path": diagnostic.path,
        "location": {
            "byte": diagnostic.byte,
            "row": diagnostic.row,
            "column": diagnostic.col,
        },
        "source": {
            "line": diagnostic.snippet,
            "caret_column": diagnostic.caret_col,
            "caret_length": diagnostic.caret_len,
        },
        "hints": diagnostic.hints,
    })
}

/// A `.neu` source read from disk plus its walked program. `bytes`
/// is retained for callers that hash the source (save/load project).
#[derive(Debug)]
pub struct Loaded {
    /// Raw bytes as read from disk.
    pub bytes: Vec<u8>,
    /// The UTF-8 decoded source text.
    pub source: String,
    /// The path label used in rendered diagnostics.
    pub path: String,
    /// The walked program.
    pub program: neume_dsl::Program,
}

/// Read `path`, decode UTF-8, and parse. On a walk error, render
/// `Diagnostic::from_walk_error` to stderr and return
/// `CliError::ParseFailure`; on non-UTF-8 return `CliError::Io`.
pub fn read_and_parse(path: &Path) -> Result<Loaded, CliError> {
    let bytes = std::fs::read(path)?;
    let source = String::from_utf8(bytes.clone())
        .map_err(|e| CliError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
    let path_label = path.to_string_lossy().into_owned();
    let program = parse_source(&source, &path_label)?;
    Ok(Loaded {
        bytes,
        source,
        path: path_label,
        program,
    })
}

/// Read, parse, and import-resolve a `.neu` file. `import` statements
/// resolve relative to the file's parent directory; the returned
/// `Loaded` carries the import-resolved program alongside the original
/// bytes and source (retained for hashing and diagnostics). An
/// unresolvable import surfaces as `CliError::ImportResolution` naming
/// the offending module rather than a silent no-op.
pub fn load_program(path: &Path) -> Result<Loaded, CliError> {
    let loaded = read_and_parse(path)?;
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    let program = resolve_program(&loaded.program, base)?;
    Ok(Loaded { program, ..loaded })
}

/// Resolve every `import` reachable from `program` against `base`
/// (the importing file's parent directory), mapping a resolver
/// failure to a typed `CliError::ImportResolution`.
pub fn resolve_program(
    program: &neume_dsl::Program,
    base: &Path,
) -> Result<neume_dsl::Program, CliError> {
    Ok(neume_dsl::resolver::resolve_imports(program, base)?)
}

/// Parse an in-memory source string (for stdin / synthetic input).
/// On a walk error render the diagnostic against `path_label` and
/// return `CliError::ParseFailure`.
pub fn parse_source(source: &str, path_label: &str) -> Result<neume_dsl::Program, CliError> {
    match neume_dsl::parse(source) {
        Ok(p) => Ok(p),
        Err(e) => {
            let diag = neume_dsl::diagnostic::Diagnostic::from_walk_error(&e, source, path_label);
            emit_diagnostic(&diag);
            Err(CliError::ParseFailure)
        }
    }
}

/// Run the schedule pass, rendering `Diagnostic::from_schedule_error`
/// to stderr on failure and returning `CliError::Schedule`.
pub fn render_schedule(
    program: &neume_dsl::Program,
    source: &str,
    path_label: &str,
) -> Result<neume_dsl::Schedule, CliError> {
    match neume_standard::schedule(program) {
        Ok(sched) => Ok(sched),
        Err(e) => {
            let diag = neume_dsl::diagnostic::Diagnostic::from_schedule_error(
                &e,
                Some(program),
                source,
                path_label,
            );
            emit_diagnostic(&diag);
            Err(CliError::Schedule(e))
        }
    }
}

/// Run the traced schedule pass with the same diagnostic rendering as
/// [`render_schedule`].
pub fn render_schedule_traced(
    program: &neume_dsl::Program,
    source: &str,
    path_label: &str,
) -> Result<neume_dsl::TracedSchedule, CliError> {
    match neume_standard::schedule_traced(program) {
        Ok(traced) => Ok(traced),
        Err(error) => {
            let diagnostic = neume_dsl::diagnostic::Diagnostic::from_schedule_error(
                &error,
                Some(program),
                source,
                path_label,
            );
            emit_diagnostic(&diagnostic);
            Err(CliError::Schedule(error))
        }
    }
}

/// Lower one parsed program into a live session through the standard
/// package-aware application composition root.
///
/// # Errors
///
/// Returns [`neume_live::FromProgramError`] when structural scheduling,
/// routing validation, or session construction fails.
pub fn session_from_program(
    program: &neume_dsl::Program,
    name: &str,
) -> Result<neume_live::Session, neume_live::FromProgramError> {
    neume_live::from_program_with_scheduler(program, name, neume_standard::schedule)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_and_parse_surfaces_walk_error_as_parse_failure() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.neu");
        // A dangling `|>` is a genuine tree-sitter parse (walk) error.
        std::fs::write(&path, "voice v on drums = \"60\" |>\n").unwrap();
        match read_and_parse(&path) {
            Err(CliError::ParseFailure) => {}
            other => panic!("expected ParseFailure, got {other:?}"),
        }
    }

    #[test]
    fn read_and_parse_returns_bytes_source_and_program_for_valid_input() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ok.neu");
        let text = "voice lead on keys = \"60\"\n";
        std::fs::write(&path, text).unwrap();
        let loaded = read_and_parse(&path).expect("valid source loads");
        assert_eq!(loaded.bytes, text.as_bytes());
        assert_eq!(loaded.source, text);
        assert!(loaded.path.ends_with("ok.neu"));
        assert_eq!(loaded.program.statements.len(), 1);
    }

    #[test]
    fn read_and_parse_reports_non_utf8_as_io() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.neu");
        std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        match read_and_parse(&path) {
            Err(CliError::Io(_)) => {}
            other => panic!("expected Io, got {other:?}"),
        }
    }

    #[test]
    fn parse_source_accepts_valid_and_rejects_invalid() {
        let ok = parse_source("voice v on drums = \"60\"\n", "mem").expect("valid parses");
        assert_eq!(ok.statements.len(), 1);
        match parse_source("voice v on drums = \"60\" |>\n", "mem") {
            Err(CliError::ParseFailure) => {}
            other => panic!("expected ParseFailure, got {other:?}"),
        }
    }

    #[test]
    fn diagnostic_format_is_isolated_per_cli_thread() {
        use std::sync::{Arc, Barrier};

        let ready = Arc::new(Barrier::new(3));
        let release = Arc::new(Barrier::new(3));
        let spawn = |format| {
            let ready = Arc::clone(&ready);
            let release = Arc::clone(&release);
            std::thread::spawn(move || {
                set_diagnostic_format(format);
                ready.wait();
                release.wait();
                diagnostic_format()
            })
        };
        let text = spawn(DiagnosticFormat::Text);
        let json = spawn(DiagnosticFormat::Json);

        ready.wait();
        release.wait();

        assert_eq!(text.join().expect("text thread"), DiagnosticFormat::Text);
        assert_eq!(json.join().expect("JSON thread"), DiagnosticFormat::Json);
        assert_eq!(diagnostic_format(), DiagnosticFormat::Text);
    }

    #[test]
    fn load_program_resolves_imported_binding_into_host_scope() {
        let dir = tempfile::tempdir().unwrap();
        // A sibling module exports `subj`; the host references it as a
        // voice body. Resolution must inline `subj` so scheduling
        // finds it in scope.
        std::fs::write(
            dir.path().join("foo.neu"),
            "let subj = \"60 62 64 65\"\nexport subj\n",
        )
        .unwrap();
        let main = dir.path().join("main.neu");
        std::fs::write(
            &main,
            "import 'foo'\nbus keys : synth 'default'\nvoice lead on keys = subj\n",
        )
        .unwrap();
        let loaded = load_program(&main).expect("import resolves");
        // The imported `let subj` is present in the merged program and
        // the `import` statement has been consumed.
        let has_subj = loaded
            .program
            .statements
            .iter()
            .any(|s| matches!(s, neume_dsl::Stmt::LetDecl { name, .. } if name == "subj"));
        assert!(has_subj, "imported binding not merged into host scope");
        assert!(
            !loaded
                .program
                .statements
                .iter()
                .any(|s| matches!(s, neume_dsl::Stmt::ImportDecl { .. })),
            "import statement should be consumed by resolution"
        );
        // The host voice references the imported binding; the program
        // schedules with `subj` in scope.
        neume_standard::schedule(&loaded.program).expect("resolved program schedules");
    }

    #[test]
    fn load_program_surfaces_unresolvable_import_as_typed_error() {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("main.neu");
        std::fs::write(&main, "import 'genres/nope'\n").unwrap();
        match load_program(&main) {
            Err(CliError::ImportResolution(neume_dsl::resolver::ResolverError::Io {
                path,
                ..
            })) => {
                assert!(
                    path.to_string_lossy().contains("genres/nope"),
                    "error should name the missing module, got {}",
                    path.display()
                );
            }
            other => panic!("expected ImportResolution Io error, got {other:?}"),
        }
    }

    #[test]
    fn render_schedule_surfaces_schedule_error() {
        let prog =
            neume_dsl::parse("voice v on drums = \"60 62\" |> humaize(5)\n").expect("parses");
        match render_schedule(&prog, "voice v on drums = \"60 62\" |> humaize(5)\n", "mem") {
            Err(CliError::Schedule(_)) => {}
            other => panic!("expected Schedule, got {other:?}"),
        }
    }
}
