//! Grouped declarative project-environment and performance-snapshot commands.

use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};

use crate::CliError;

/// Arguments for the `neume project` noun group.
#[derive(Args, Debug)]
pub struct ProjectArgs {
    /// Project snapshot action.
    #[command(subcommand)]
    pub action: ProjectCommand,
}

/// Actions available under `neume project`.
#[derive(Subcommand, Debug)]
pub enum ProjectCommand {
    /// Resolve a `.neume-spec.toml` environment into a deterministic lock.
    #[command(
        after_help = "EXAMPLES:\n  neume project lock piece.neume-spec.toml\n  neume project lock piece.neume-spec.toml --output piece.neume-lock.json"
    )]
    Lock(ProjectLockArgs),
    /// Inspect declarative project metadata without starting audio or Wasm.
    #[command(
        after_help = "EXAMPLES:\n  neume project metadata piece.neume-spec.toml\n  neume project metadata piece.neume-spec.toml --lock piece.neume-lock.json"
    )]
    Metadata(ProjectMetadataArgs),
    /// Verify and inspect the selected audio profile at the application edge.
    #[command(
        name = "audio-profile",
        after_help = "EXAMPLES:\n  neume project audio-profile piece.neume-spec.toml --lock piece.neume-lock.json"
    )]
    AudioProfile(ProjectAudioProfileArgs),
    /// Capture a `.neu` file's default project state.
    #[command(
        after_help = "EXAMPLES:\n  neume project save song.neu\n  neume project save song.neu --output song.neume-project"
    )]
    Save(crate::save_project::SaveProjectArgs),
    /// Load and apply a `.neume-project` file.
    #[command(
        after_help = "EXAMPLES:\n  neume project load song.neume-project --audio-profile studio.toml"
    )]
    Load(crate::load_project::LoadProjectArgs),
    /// Print a human-readable diff between two project files.
    #[command(
        after_help = "EXAMPLES:\n  neume project diff before.neume-project after.neume-project"
    )]
    Diff(crate::diff_project::DiffProjectArgs),
}

/// Arguments for deterministic project-lock generation.
#[derive(Args, Debug)]
pub struct ProjectLockArgs {
    /// Declarative `.neume-spec.toml` file.
    pub specification: PathBuf,
    /// Lock output path. Defaults to the sibling `.neume-lock.json` file.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

/// Arguments for metadata-only project inspection.
#[derive(Args, Debug)]
pub struct ProjectMetadataArgs {
    /// Declarative `.neume-spec.toml` file.
    pub specification: PathBuf,
    /// Optional `.neume-lock.json` file to verify.
    #[arg(long)]
    pub lock: Option<PathBuf>,
}

/// Arguments for lock-verified audio-profile inspection.
#[derive(Args, Debug)]
pub struct ProjectAudioProfileArgs {
    /// Declarative `.neume-spec.toml` file.
    pub specification: PathBuf,
    /// Required `.neume-lock.json` file proving the selected bytes.
    #[arg(long)]
    pub lock: PathBuf,
}

/// Dispatch a grouped project action.
pub fn run(args: &ProjectArgs) -> Result<(), CliError> {
    match &args.action {
        ProjectCommand::Lock(args) => {
            let lock = neume_project::generate_lock(&args.specification)?;
            let output = args
                .output
                .clone()
                .unwrap_or_else(|| default_lock_path(&args.specification));
            neume_project::save_lock(&output, &lock)?;
            println!("{}", output.display());
            Ok(())
        }
        ProjectCommand::Metadata(args) => {
            let metadata =
                neume_project::inspect_project(&args.specification, args.lock.as_deref())?;
            println!("{}", serde_json::to_string_pretty(&metadata)?);
            Ok(())
        }
        ProjectCommand::AudioProfile(args) => {
            let verified =
                neume_project::load_verified_audio_profile(&args.specification, &args.lock)?
                    .ok_or_else(|| {
                        CliError::Usage(format!(
                            "project specification `{}` has no selected audio profile",
                            args.specification.display()
                        ))
                    })?;
            let source = std::str::from_utf8(&verified.bytes).map_err(|error| {
                CliError::Runtime(format!(
                    "verified audio profile `{}` is not UTF-8: {error}",
                    verified.path.display()
                ))
            })?;
            let profile = neume_rt::AudioProfile::from_toml(source)
                .map_err(|error| CliError::Runtime(error.to_string()))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "path": verified.path,
                    "sha256": verified.sha256,
                    "byte_length": verified.bytes.len(),
                    "profile_id": profile.id,
                    "schema_version": profile.schema_version,
                }))?
            );
            Ok(())
        }
        ProjectCommand::Save(args) => crate::save_project::run(args),
        ProjectCommand::Load(args) => crate::load_project::run(args),
        ProjectCommand::Diff(args) => crate::diff_project::run(args),
    }
}

fn default_lock_path(specification: &Path) -> PathBuf {
    let Some(file_name) = specification.file_name().and_then(|name| name.to_str()) else {
        return specification.with_extension("neume-lock.json");
    };
    if let Some(stem) = file_name.strip_suffix(".neume-spec.toml") {
        return specification.with_file_name(format!("{stem}.neume-lock.json"));
    }
    specification.with_extension("neume-lock.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_lock_path_uses_unambiguous_suffix() {
        assert_eq!(
            default_lock_path(Path::new("music/piece.neume-spec.toml")),
            Path::new("music/piece.neume-lock.json")
        );
    }
}
