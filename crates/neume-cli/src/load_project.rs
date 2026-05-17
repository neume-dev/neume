//! `neume load-project <path.neume-project>`: read a project, locate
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

use crate::CliError;

/// Arguments for `neume load-project`.
#[derive(Args, Debug)]
pub struct LoadProjectArgs {
    /// Path to a `.neume-project` JSON file.
    pub project: PathBuf,
}

/// Dispatch entry point.
pub fn run(args: &LoadProjectArgs) -> Result<(), CliError> {
    let project = neume_live::Project::load(&args.project).map_err(map_project_err)?;
    println!(
        "neume load-project: {} (version {}, source `{}`)",
        args.project.display(),
        project.version,
        project.source_file
    );
    // Resolve the source path: respect absolute paths, otherwise
    // look beside the project file.
    let source_path = resolve_source_path(&args.project, &project.source_file);
    let source_bytes = std::fs::read(&source_path)?;
    let actual_sha = neume_live::sha256_hex(&source_bytes);
    if actual_sha != project.source_sha256 {
        eprintln!(
            "neume load-project: source SHA mismatch (expected {}, got {})",
            project.source_sha256, actual_sha
        );
    }
    let source_text = std::str::from_utf8(&source_bytes)
        .map_err(|e| CliError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
    let program = neume_dsl::parse(source_text).map_err(|_| CliError::ParseFailure)?;
    let session_name = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("session")
        .to_owned();
    let mut session = neume_live::from_program(&program, &session_name).map_err(|e| match e {
        neume_live::FromProgramError::Schedule(s) => CliError::Schedule(s),
        other => CliError::FromProgram(other.to_string()),
    })?;
    let plugins = neume_live::live_plugins::from_program(&program, &mut session);

    let options = neume_live::RuntimeOptions {
        auto_start_arrangement: false,
        enable_builtin_synth: true,
        ..neume_live::RuntimeOptions::default()
    };
    let runtime = neume_live::LiveRuntime::start_with_plugins(session, plugins, &options)
        .map_err(|e| CliError::Io(std::io::Error::other(e.to_string())))?;
    let diagnostics = project.apply_with_source(&runtime, &actual_sha);
    if diagnostics.is_empty() {
        println!("neume load-project: applied cleanly");
    } else {
        for d in &diagnostics {
            eprintln!("neume load-project: {}", d.summary());
        }
    }
    runtime.shutdown();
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
        neume_live::ProjectError::VersionTooNew { found, supported } => {
            CliError::Io(std::io::Error::other(format!(
                "project version {found} is newer than supported version {supported}"
            )))
        }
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
