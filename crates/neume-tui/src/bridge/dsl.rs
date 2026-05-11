//! Thin wrapper around the `neume-dsl` parsing / walking / scheduling
//! pipeline.
//!
//! The TUI never touches `.neu` source directly; every load, reload,
//! and export round-trips through these helpers. Each function
//! produces an `anyhow::Result` so the command bar can surface a
//! consistent error string.

use std::path::Path;
use std::sync::Arc;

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
}

/// Parse a `.neu` source string and try to schedule it. Parser errors
/// abort; schedule errors are surfaced via `schedule_error`.
pub fn load_source(path: &str, source: &str) -> Result<LoadedProgram, anyhow::Error> {
    let program = parse(source)?;
    let (sched, sched_err) = match schedule(&program) {
        Ok(s) => (Some(Arc::new(s)), None),
        Err(e) => (None, Some(e.to_string())),
    };
    Ok(LoadedProgram {
        path: path.to_owned(),
        source: source.to_owned(),
        program: Arc::new(program),
        schedule: sched,
        schedule_error: sched_err,
    })
}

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
