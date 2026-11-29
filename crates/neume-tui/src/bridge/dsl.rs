//! Thin wrapper around the `neume-dsl` parsing / walking / scheduling
//! pipeline.
//!
//! The TUI never touches `.neu` source directly; every load, reload,
//! and export round-trips through these helpers. Each function
//! produces an `anyhow::Result` so the command bar can surface a
//! consistent error string.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use neume_constraint::Violation;
use neume_dsl::diagnostic::Diagnostic;
use neume_dsl::resolver::resolve_imports;
use neume_dsl::{Program, Schedule, parse};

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
    /// Ordered multi-voice constraint violations for a successful schedule.
    pub constraint_violations: Vec<Violation>,
}

/// Parse a `.neu` source string and try to schedule it. Both parse
/// and schedule failures surface as a structured [`Diagnostic`] so
/// the host can render Rust-style errors with source spans.
pub fn load_source(path: &str, source: &str) -> Result<LoadedProgram, anyhow::Error> {
    load_source_observed(path, source, None)
}

/// Parse and schedule source while recording the existing compiler phase
/// boundaries into one live-revision evidence value.
pub(crate) fn load_source_with_timing(
    path: &str,
    source: &str,
    timing: &neume_live::LiveRevisionTiming,
) -> Result<LoadedProgram, anyhow::Error> {
    load_source_observed(path, source, Some(timing))
}

fn load_source_observed(
    path: &str,
    source: &str,
    timing: Option<&neume_live::LiveRevisionTiming>,
) -> Result<LoadedProgram, anyhow::Error> {
    let program = match parse(source) {
        Ok(p) => p,
        Err(walk_err) => {
            if let Some(timing) = timing {
                timing.record_parse_complete_now();
            }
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
    let program = match resolve_imports(&program, base) {
        Ok(program) => program,
        Err(error) => {
            if let Some(timing) = timing {
                timing.record_parse_complete_now();
            }
            return Err(anyhow::anyhow!("import resolution failed: {error}"));
        }
    };
    if let Some(timing) = timing {
        timing.record_parse_complete_now();
    }
    let schedule_result = neume_standard::schedule(&program);
    if let Some(timing) = timing {
        timing.record_schedule_complete_now();
    }
    let (sched, sched_err, sched_diag, constraint_violations) = match schedule_result {
        Ok(s) => {
            let violations = neume_genres::rule_set("fux_species")
                .map_or_else(Vec::new, |rules| rules.check(&s.voices));
            (Some(Arc::new(s)), None, None, violations)
        }
        Err(e) => {
            let diag = Diagnostic::from_schedule_error(&e, Some(&program), source, path);
            (None, Some(e.to_string()), Some(diag), Vec::new())
        }
    };
    Ok(LoadedProgram {
        path: path.to_owned(),
        source: source.to_owned(),
        program: Arc::new(program),
        schedule: sched,
        schedule_error: sched_err,
        diagnostic: sched_diag,
        constraint_violations,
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

/// Read the source text of a `.neu` file from disk.
///
/// Keeping file I/O separate from semantic loading lets editor hosts
/// install a malformed, mid-edit document in their text buffer before
/// reporting its parse diagnostic. The last valid program can then keep
/// running while the author repairs the source.
pub fn read_source_file(path: &Path) -> Result<String, anyhow::Error> {
    let limit = neume_app::document::MAX_SOURCE_BYTES;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(neume_app::document::DocumentError::SourceTooLarge.into());
    }
    Ok(String::from_utf8(bytes)?)
}

/// Read a `.neu` file from disk and run [`load_source`] on it.
pub fn load_file(path: &Path) -> Result<LoadedProgram, anyhow::Error> {
    let source = read_source_file(path)?;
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
    fn timed_load_marks_actual_parse_and_schedule_boundaries() {
        let timing = neume_live::LiveRevisionTiming::begin();
        let src = "voice kick on drums = \"bd ~ bd ~\"\n";

        load_source_with_timing("scratch", src, &timing).expect("timed source loads");
        assert!(timing.record_delta_prepared_now());
        assert!(timing.record_sparse_noop_now());

        let snapshot = timing.snapshot().expect("timing is classified");
        assert!(snapshot.parse_complete.is_some());
        assert!(snapshot.schedule_complete.is_some());
        assert!(snapshot.schedule_complete >= snapshot.parse_complete);
    }

    #[test]
    fn schedule_error_surfaced_not_thrown() {
        let src = "voice kick on drums = kick |> humanize\n";
        let p = load_source("scratch", src).unwrap();
        assert!(p.schedule.is_none());
        assert!(p.schedule_error.is_some());
        assert!(p.constraint_violations.is_empty());
    }

    #[test]
    fn successful_schedule_is_checked_for_voice_leading_violations() {
        let src = "voice lower on keys = \"48 50\"\nvoice upper on keys = \"55 57\"\n";
        let p = load_source("scratch", src).unwrap();
        assert!(p.schedule.is_some());
        assert_eq!(p.constraint_violations.len(), 1);
        assert_eq!(p.constraint_violations[0].tick, 960);
    }

    #[test]
    fn tonal_schedule_projects_the_retained_result_into_the_inspector() {
        let source = "\
use org.neume.tonal.western exposing [chord_symbol, keyboard_voicing_plan]
bus synth : synth 'default'
plan = keyboard_voicing_plan([chord_symbol('Cmaj7')], texture=:shell, low=40, high=76, voices=3, doubling=:none, maximum_candidates=16)
voice pads on synth = plan
";
        let loaded = load_source("tonal.neu", source).expect("tonal source loads");
        let schedule = loaded.schedule.as_deref().expect("tonal plan schedules");
        let retained = schedule.materializations["plan"].segments()[0]
            .plan()
            .realization();
        let mut view = crate::structure_view::StructureViewState::default();

        view.refresh_from_schedule(Some(schedule));

        let projected = view.realization().expect("TUI projects selected result");
        assert_eq!(projected.id, retained.id());
        assert_eq!(projected.package, "org.neume.tonal.western@1.0.0");
        assert_eq!(projected.operation, "keyboard.request");
        assert!(!view.derivation().is_empty());
    }
}
