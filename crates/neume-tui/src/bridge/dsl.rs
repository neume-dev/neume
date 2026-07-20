//! Thin wrapper around the `neume-dsl` parsing / walking / scheduling
//! pipeline.
//!
//! The TUI never touches `.neu` source directly; every load, reload,
//! and export round-trips through these helpers. Each function
//! produces an `anyhow::Result` so the command bar can surface a
//! consistent error string.

use std::path::Path;
use std::sync::Arc;

use neume_dsl::diagnostic::Diagnostic;
use neume_dsl::resolver::resolve_imports;
use neume_dsl::{Program, Schedule, parse, schedule};

/// Parsed program plus its source buffer.
#[derive(Clone, Debug)]
pub struct LoadedProgram {
    /// Path the source was read from. Empty when the buffer is a
    /// scratch program.
    pub path: String,
    /// Original source text.
    pub source: String,
    /// Parsed AST.
    pub program: Arc<Program>,
    /// Materialised schedule if the program scheduled cleanly. `None`
    /// when scheduling reported an error (kept off the snapshot so the
    /// UI can show a placeholder).
    pub schedule: Option<Arc<Schedule>>,
    /// Error string from the schedule pass, if any.
    pub schedule_error: Option<String>,
    /// Rust-style diagnostic for the schedule failure, if any. Holds
    /// the offending byte / row / col, the offending source line, a
    /// caret column, and any "did you mean …?" hints.
    pub diagnostic: Option<Diagnostic>,
}

/// Parse a `.neu` source string and try to schedule it. Both parse
/// and schedule failures surface as a structured [`Diagnostic`] so
/// the host can render Rust-style errors with source spans.
pub fn load_source(path: &str, source: &str) -> Result<LoadedProgram, anyhow::Error> {
    let program = match parse(source) {
        Ok(p) => p,
        Err(walk_err) => {
            let diag = Diagnostic::from_walk_error(&walk_err, source, path);
            // Wrap the diagnostic in an anyhow error whose Display is
            // the rendered diagnostic. The TUI bridges from anyhow
            // errors to status messages already; this keeps the
            // pretty form available for hosts that introspect.
            return Err(anyhow::anyhow!("{}", diag.render()).context(LoadDiagnostic(diag)));
        }
    };
    // Resolve `import` statements against the loaded file's directory.
    // `path` carries the source file path for a disk-backed buffer
    // (empty or a scratch label otherwise), so its parent is the
    // module search base; a scratch buffer with no imports resolves to
    // itself unchanged.
    let base = Path::new(path).parent().unwrap_or_else(|| Path::new("."));
    let program = resolve_imports(&program, base)
        .map_err(|e| anyhow::anyhow!("import resolution failed: {e}"))?;
    let (sched, sched_err, sched_diag) = match schedule(&program) {
        Ok(s) => (Some(Arc::new(s)), None, None),
        Err(e) => {
            let diag = Diagnostic::from_schedule_error(&e, Some(&program), source, path);
            (None, Some(e.to_string()), Some(diag))
        }
    };
    Ok(LoadedProgram {
        path: path.to_owned(),
        source: source.to_owned(),
        program: Arc::new(program),
        schedule: sched,
        schedule_error: sched_err,
        diagnostic: sched_diag,
    })
}

/// Internal anyhow context wrapper that carries the diagnostic
/// through `anyhow::Error::context` so a host that wants the
/// structured form can downcast via
/// `err.downcast_ref::<LoadDiagnostic>()`.
#[derive(Debug)]
pub struct LoadDiagnostic(pub Diagnostic);

impl std::fmt::Display for LoadDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.render())
    }
}

impl std::error::Error for LoadDiagnostic {}

/// Read a `.neu` file from disk and run [`load_source`] on it.
pub fn load_file(path: &Path) -> Result<LoadedProgram, anyhow::Error> {
    let source = std::fs::read_to_string(path)?;
    load_source(&path.to_string_lossy(), &source)
}

/// Re-parse and re-schedule the source already in `loaded`,
/// preserving the path field.
pub fn reload(loaded: &LoadedProgram) -> Result<LoadedProgram, anyhow::Error> {
    load_source(&loaded.path, &loaded.source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_schedules_simple_program() {
        let src = "voice kick on drums = \"bd ~ bd ~\"\n";
        let p = load_source("scratch", src).unwrap();
        assert!(p.schedule.is_some());
        assert_eq!(p.path, "scratch");
    }

    #[test]
    fn schedule_error_surfaced_not_thrown() {
        let src = "voice kick on drums = kick |> humanize\n";
        let p = load_source("scratch", src).unwrap();
        assert!(p.schedule.is_none());
        assert!(p.schedule_error.is_some());
    }
}
