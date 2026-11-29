//! `neume project save <file.neu> [--output path]`: capture the
//! default-state project for a `.neu` source.
//!
//! The capture starts a fresh in-process [`LiveRuntime`] just long
//! enough to materialise the audio-thread `Session` + `LivePlugins`
//! state, snapshots it via
//! [`neume_live::LiveRuntime::capture_project`], and writes the JSON
//! file. This subcommand is the headless equivalent of the TUI's
//! `:save-project`; the TUI saves *live* state while this CLI saves
//! the *default* state (no user mutations applied).
//!
//! Output path defaults to `<source>.neume-project` next to the
//! source.

use std::path::PathBuf;

use clap::Args;
use neume_dsl::lifecycle::HookPhase;

use crate::CliError;

/// Arguments for `neume project save`.
#[derive(Args, Debug)]
pub struct SaveProjectArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
    /// Output path. Defaults to `<source>.neume-project` next to the
    /// source file.
    #[arg(short = 'o', long = "output", value_name = "PATH")]
    pub out: Option<PathBuf>,
}

/// Dispatch entry point.
pub fn run(args: &SaveProjectArgs) -> Result<(), CliError> {
    let loaded = crate::source::load_program(&args.file)?;
    let source_bytes = loaded.bytes;
    let program = loaded.program;
    let session_name = args
        .file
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
        &[HookPhase::Compile, HookPhase::Save],
    )?;
    let mut plugins = neume_live::live_plugins::from_program(&program, &mut session);

    let source_file = args.file.to_string_lossy().to_string();
    let source_sha = neume_live::sha256_hex(&source_bytes);
    let mut project =
        neume_live::Project::from_session(&session, &plugins, &source_file, &source_sha);
    for diagnostic in project.capture_plugin_states(&session, &mut plugins) {
        crate::DiagnosticEmitter::current().warning(
            "project_plugin_state_capture",
            format!("neume project save: {}", diagnostic.summary()),
        );
    }
    let out_path = args.out.clone().unwrap_or_else(|| {
        let mut p = args.file.clone();
        let new_name = match p.file_name().and_then(|s| s.to_str()) {
            Some(name) => format!("{name}.neume-project"),
            None => "out.neume-project".to_owned(),
        };
        p.set_file_name(new_name);
        p
    });
    project.save(&out_path).map_err(map_project_err)?;
    crate::source::emit_hooks(hooks);
    println!(
        "neume project save: wrote {} ({} track state(s))",
        out_path.display(),
        project.tracks.len()
    );
    Ok(())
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
    fn save_writes_default_project_to_disk() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.neu");
        std::fs::write(&src, "voice lead on keys = \"60\"\n").unwrap();
        let args = SaveProjectArgs {
            file: src.clone(),
            out: None,
        };
        run(&args).unwrap();
        let out = dir.path().join("a.neu.neume-project");
        assert!(out.exists(), "default output path");
        let text = std::fs::read_to_string(&out).unwrap();
        let parsed: neume_live::Project = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.tracks.len(), 1);
        assert_eq!(parsed.tracks[0].name, "lead");
    }

    #[test]
    fn save_honors_explicit_out_path() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.neu");
        let out = dir.path().join("custom.neume-project");
        std::fs::write(&src, "voice lead on keys = \"60\"\n").unwrap();
        let args = SaveProjectArgs {
            file: src,
            out: Some(out.clone()),
        };
        run(&args).unwrap();
        assert!(out.exists());
    }
}
