//! `neume project load <path.neume-project>`: read a project, locate
//! its `.neu` source, and start a runtime with the project's overrides
//! applied.
//!
//! This subcommand is the headless verifier for project files: it
//! reads the file, runs the apply path against a freshly-built
//! runtime, prints every diagnostic ([`neume_live::ProjectApplyDiagnostic`]),
//! and exits. The TUI's `:load-project` does the same dance with a
//! long-lived runtime.

use std::path::PathBuf;

use clap::Args;
use neume_dsl::lifecycle::HookPhase;

use crate::CliError;

/// Arguments for `neume project load`.
#[derive(Args, Debug)]
pub struct LoadProjectArgs {
    /// Path to a `.neume-project` JSON file.
    pub project: PathBuf,
    /// Explicit audio profile used while applying the performance snapshot.
    #[arg(long = "audio-profile", value_name = "PATH")]
    pub audio_profile: PathBuf,
}

/// Dispatch entry point.
pub fn run(args: &LoadProjectArgs) -> Result<(), CliError> {
    let project = neume_live::Project::load(&args.project).map_err(map_project_err)?;
    println!(
        "neume project load: {} (source `{}`)",
        args.project.display(),
        project.source_file
    );
    // Resolve the source path: respect absolute paths, otherwise
    // look beside the project file.
    let source_path = resolve_source_path(&args.project, &project.source_file);
    let loaded = crate::source::load_program(&source_path)?;
    let actual_sha = neume_live::sha256_hex(&loaded.bytes);
    if actual_sha != project.source_sha256 {
        crate::DiagnosticEmitter::current().warning(
            "project_source_digest_mismatch",
            format!(
                "neume project load: source SHA mismatch (expected {}, got {})",
                project.source_sha256, actual_sha
            ),
        );
    }
    let program = loaded.program;
    let session_name = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("session")
        .to_owned();
    let mut session =
        crate::source::session_from_program(&program, &session_name).map_err(|e| match e {
            neume_live::FromProgramError::Schedule(s) => CliError::Schedule(s),
            other => CliError::FromProgram(other.to_string()),
        })?;
    let hooks = crate::source::stage_hooks(
        &program,
        &loaded.source,
        &loaded.path,
        &[HookPhase::Compile, HookPhase::Load],
    )?;
    // Reconstruct any persisted audio takes into the session so a
    // launched clip plays the reloaded samples. Relative take WAV paths
    // resolve against the project file's directory.
    let base_dir = args
        .project
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."));
    for d in project.inject_takes(&mut session, base_dir) {
        crate::DiagnosticEmitter::current().warning(
            "project_take_restore",
            format!("neume project load: {}", d.summary()),
        );
    }
    let plugins = neume_live::live_plugins::from_program(&program, &mut session);

    let options = neume_live::RuntimeOptions {
        auto_start_arrangement: false,
        enable_builtin_synth: true,
        audio_profile: Some(crate::load_explicit_audio_profile(&args.audio_profile)?),
        ..neume_live::RuntimeOptions::default()
    };
    let runtime = neume_live::LiveRuntime::start_with_plugins(session, plugins, &options)
        .map_err(|e| CliError::Runtime(e.to_string()))?;
    for diagnostic in runtime.restore_project_plugin_states(&project) {
        crate::DiagnosticEmitter::current().warning(
            "project_plugin_state_restore",
            format!("neume project load: {}", diagnostic.summary()),
        );
    }
    let diagnostics = project.apply_with_source(&runtime, &actual_sha);
    if diagnostics.is_empty() {
        println!("neume project load: applied cleanly");
    } else {
        for d in &diagnostics {
            crate::DiagnosticEmitter::current().warning(
                "project_apply",
                format!("neume project load: {}", d.summary()),
            );
        }
    }
    runtime.shutdown();
    crate::source::emit_hooks(hooks);
    Ok(())
}

fn resolve_source_path(project_path: &std::path::Path, source_file: &str) -> PathBuf {
    let candidate = PathBuf::from(source_file);
    if candidate.is_absolute() && candidate.exists() {
        return candidate;
    }
    if let Some(parent) = project_path.parent() {
        let beside = parent.join(&candidate);
        if beside.exists() {
            return beside;
        }
    }
    candidate
}

fn map_project_err(err: neume_live::ProjectError) -> CliError {
    match err {
        neume_live::ProjectError::Json(e) => CliError::Json(e),
        neume_live::ProjectError::Io(e) => CliError::Io(e),
        error @ (neume_live::ProjectError::ProjectTooLarge { .. }
        | neume_live::ProjectError::InvalidPluginState { .. }) => CliError::Io(
            std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string()),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_source_path_uses_parent_dir_for_relative_paths() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.neu");
        std::fs::write(&src, "voice lead on keys = \"60\"\n").unwrap();
        let project = dir.path().join("a.neume-project");
        std::fs::write(&project, "{}").unwrap();
        let resolved = resolve_source_path(&project, "a.neu");
        assert_eq!(resolved, src);
    }
}
