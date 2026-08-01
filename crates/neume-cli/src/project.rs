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
    /// Verify and activate the project's exact sandboxed WebAssembly components.
    #[command(
        name = "extensions",
        after_help = "EXAMPLES:\n  neume project extensions piece.neume-spec.toml --lock piece.neume-lock.json"
    )]
    Extensions(ProjectExtensionsArgs),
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
    /// Pack, inspect, or unpack a checked project transport envelope.
    #[command(
        after_help = "EXAMPLES:\n  neume project bundle pack piece.neume-spec.toml --lock piece.neume-lock.json --project piece.neume-project -o piece.neume-bundle\n  neume project bundle inspect piece.neume-bundle\n  neume project bundle unpack piece.neume-bundle --destination ./piece-copy"
    )]
    Bundle(ProjectBundleArgs),
}

/// Arguments for the `neume project bundle` subgroup.
#[derive(Args, Debug)]
pub struct ProjectBundleArgs {
    /// Bundle action.
    #[command(subcommand)]
    pub action: ProjectBundleCommand,
}

/// Checked project-bundle actions.
#[derive(Subcommand, Debug)]
pub enum ProjectBundleCommand {
    /// Pack exact owner documents and all locked distributable bytes.
    #[command(
        after_help = "EXAMPLES:\n  neume project bundle pack piece.neume-spec.toml --lock piece.neume-lock.json --project piece.neume-project --output piece.neume-bundle\n  neume project bundle pack piece.neume-spec.toml --lock piece.neume-lock.json --project piece.neume-project --output piece.neume-bundle --stem mix/stems/drums.wav"
    )]
    Pack(ProjectBundlePackArgs),
    /// Validate an archive and report external host requirements.
    #[command(
        after_help = "EXAMPLES:\n  neume project bundle inspect piece.neume-bundle\n  neume project bundle inspect piece.neume-bundle --available-plugin org.example.synth@1.2.0"
    )]
    Inspect(ProjectBundleInspectArgs),
    /// Validate, stage, and publish on a compatible host.
    #[command(
        after_help = "EXAMPLES:\n  neume project bundle unpack piece.neume-bundle --destination ./piece-copy\n  neume project bundle unpack piece.neume-bundle --destination ./piece-copy --available-device studio-interface@2"
    )]
    Unpack(ProjectBundleUnpackArgs),
}

/// Arguments for checked project-bundle construction.
#[derive(Args, Debug)]
pub struct ProjectBundlePackArgs {
    /// Declarative `.neume-spec.toml` file.
    pub specification: PathBuf,
    /// Existing verified `.neume-lock.json` file.
    #[arg(long)]
    pub lock: PathBuf,
    /// Existing `.neume-project` snapshot.
    #[arg(long = "project")]
    pub project_snapshot: PathBuf,
    /// Destination `.neume-bundle` archive.
    #[arg(short, long)]
    pub output: PathBuf,
    /// Optional rendered stem path relative to the specification.
    #[arg(long = "stem")]
    pub stems: Vec<String>,
    /// Optional stem-manifest path relative to the specification.
    #[arg(long = "stem-manifest")]
    pub stem_manifests: Vec<String>,
    /// External plugin as `ID`, `ID@VERSION`, or `ID@VERSION#SHA256`.
    #[arg(long = "require-plugin")]
    pub required_plugins: Vec<String>,
    /// External device as `ID`, `ID@VERSION`, or `ID@VERSION#SHA256`.
    #[arg(long = "require-device")]
    pub required_devices: Vec<String>,
}

/// Arguments for bundle validation and requirement inspection.
#[derive(Args, Debug)]
pub struct ProjectBundleInspectArgs {
    /// Existing `.neume-bundle` archive.
    pub bundle: PathBuf,
    /// Available plugin as `ID`, `ID@VERSION`, or `ID@VERSION#SHA256`.
    #[arg(long = "available-plugin")]
    pub available_plugins: Vec<String>,
    /// Available device as `ID`, `ID@VERSION`, or `ID@VERSION#SHA256`.
    #[arg(long = "available-device")]
    pub available_devices: Vec<String>,
    /// Available native package as `ID@VERSION#SHA256`.
    #[arg(long = "available-native-package")]
    pub available_native_packages: Vec<String>,
}

/// Arguments for checked project publication.
#[derive(Args, Debug)]
pub struct ProjectBundleUnpackArgs {
    /// Existing `.neume-bundle` archive.
    pub bundle: PathBuf,
    /// New destination directory.
    #[arg(short, long)]
    pub destination: PathBuf,
    /// Available plugin as `ID`, `ID@VERSION`, or `ID@VERSION#SHA256`.
    #[arg(long = "available-plugin")]
    pub available_plugins: Vec<String>,
    /// Available device as `ID`, `ID@VERSION`, or `ID@VERSION#SHA256`.
    #[arg(long = "available-device")]
    pub available_devices: Vec<String>,
    /// Available native package as `ID@VERSION#SHA256`.
    #[arg(long = "available-native-package")]
    pub available_native_packages: Vec<String>,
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

/// Arguments for exact locked WebAssembly extension activation.
#[derive(Args, Debug)]
pub struct ProjectExtensionsArgs {
    /// Declarative `.neume-spec.toml` file.
    pub specification: PathBuf,
    /// Required `.neume-lock.json` file proving the component and manifest bytes.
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
        ProjectCommand::Extensions(args) => {
            let activation = neume_ext::ExtensionHost::new(1_000_000)
                .activate_locked_project(
                    &args.specification,
                    &args.lock,
                    neume_pattern_transform::default_registry(),
                )
                .map_err(|error| {
                    CliError::Runtime(format!("project extension activation failed: {error}"))
                })?;
            let metadata = activation
                .metadata()
                .iter()
                .map(|extension| {
                    serde_json::json!({
                        "identity": extension.identity,
                        "kind": "webassembly_component",
                        "origin": {
                            "component_path": extension.origin.component_path,
                            "component_sha256": extension.origin.component_sha256,
                            "manifest_path": extension.origin.manifest_path,
                            "manifest_sha256": extension.origin.manifest_sha256,
                        },
                        "version": {
                            "abi": extension.version.abi,
                            "manifest_schema": extension.version.manifest_schema,
                        },
                        "license": extension.license,
                        "permissions": extension.permissions,
                        "capabilities": extension.capabilities,
                        "trust": "sandboxed_portable",
                    })
                })
                .collect::<Vec<_>>();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "components": metadata,
                    "transform_names": activation.transforms().names(),
                    "generator_names": activation.generators().names().collect::<Vec<_>>(),
                }))?
            );
            Ok(())
        }
        ProjectCommand::Save(args) => crate::save_project::run(args),
        ProjectCommand::Load(args) => crate::load_project::run(args),
        ProjectCommand::Diff(args) => crate::diff_project::run(args),
        ProjectCommand::Bundle(args) => run_bundle(args),
    }
}

fn run_bundle(args: &ProjectBundleArgs) -> Result<(), CliError> {
    match &args.action {
        ProjectBundleCommand::Pack(args) => {
            let artifacts =
                args.stems
                    .iter()
                    .map(|path| neume_bundle::AdditionalArtifact {
                        path: path.clone(),
                        role: neume_bundle::EntryRole::Stem,
                    })
                    .chain(args.stem_manifests.iter().map(|path| {
                        neume_bundle::AdditionalArtifact {
                            path: path.clone(),
                            role: neume_bundle::EntryRole::StemManifest,
                        }
                    }))
                    .collect::<Vec<_>>();
            let requirements =
                parse_capabilities(&args.required_plugins, &args.required_devices, &[])?;
            let manifest = neume_bundle::pack(&neume_bundle::PackRequest {
                specification: &args.specification,
                lock: &args.lock,
                project_snapshot: &args.project_snapshot,
                output: &args.output,
                additional_artifacts: &artifacts,
                external_requirements: &requirements,
            })
            .map_err(|error| bundle_error(&error))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "output": args.output,
                    "manifest": manifest,
                }))?
            );
            Ok(())
        }
        ProjectBundleCommand::Inspect(args) => {
            let available = parse_capabilities(
                &args.available_plugins,
                &args.available_devices,
                &args.available_native_packages,
            )?;
            let inspection = neume_bundle::inspect(&args.bundle, &available)
                .map_err(|error| bundle_error(&error))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "manifest": inspection.manifest,
                    "missing_requirements": inspection.missing_requirements,
                }))?
            );
            Ok(())
        }
        ProjectBundleCommand::Unpack(args) => {
            let available = parse_capabilities(
                &args.available_plugins,
                &args.available_devices,
                &args.available_native_packages,
            )?;
            let report = neume_bundle::unpack(&args.bundle, &args.destination, &available)
                .map_err(|error| bundle_error(&error))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "destination": report.destination,
                    "owner_documents": report.manifest.owner_documents,
                    "render_input_witness": report.manifest.render_input_witness,
                }))?
            );
            Ok(())
        }
    }
}

fn parse_capabilities(
    plugins: &[String],
    devices: &[String],
    native_packages: &[String],
) -> Result<Vec<neume_bundle::HostCapability>, CliError> {
    plugins
        .iter()
        .map(|value| parse_capability(neume_bundle::ExternalRequirementKind::Plugin, value))
        .chain(
            devices.iter().map(|value| {
                parse_capability(neume_bundle::ExternalRequirementKind::Device, value)
            }),
        )
        .chain(native_packages.iter().map(|value| {
            parse_capability(neume_bundle::ExternalRequirementKind::NativePackage, value)
        }))
        .collect()
}

fn parse_capability(
    kind: neume_bundle::ExternalRequirementKind,
    value: &str,
) -> Result<neume_bundle::HostCapability, CliError> {
    let (identity_and_version, sha256) = value
        .split_once('#')
        .map_or((value, None), |(left, right)| {
            (left, Some(right.to_owned()))
        });
    let (id, version) = identity_and_version
        .rsplit_once('@')
        .map_or((identity_and_version, None), |(left, right)| {
            (left, Some(right.to_owned()))
        });
    if id.trim().is_empty()
        || version.as_ref().is_some_and(|item| item.trim().is_empty())
        || sha256.as_ref().is_some_and(|item| item.trim().is_empty())
    {
        return Err(CliError::Usage(format!(
            "invalid external capability `{value}`; expected ID, ID@VERSION, or ID@VERSION#SHA256"
        )));
    }
    Ok(neume_bundle::ExternalRequirement {
        kind,
        id: id.to_owned(),
        version,
        sha256,
    })
}

fn bundle_error(error: &neume_bundle::BundleError) -> CliError {
    CliError::Runtime(error.to_string())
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
    use clap::Parser;

    #[test]
    fn default_lock_path_uses_unambiguous_suffix() {
        assert_eq!(
            default_lock_path(Path::new("music/piece.neume-spec.toml")),
            Path::new("music/piece.neume-lock.json")
        );
    }

    #[test]
    fn capability_parser_keeps_identity_version_and_digest_distinct() {
        let value = parse_capability(
            neume_bundle::ExternalRequirementKind::Plugin,
            "com.example.synth@4.0#aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        )
        .unwrap();
        assert_eq!(value.id, "com.example.synth");
        assert_eq!(value.version.as_deref(), Some("4.0"));
        assert_eq!(
            value.sha256.as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
    }

    #[test]
    fn bundle_subgroup_parses_through_the_existing_project_command() {
        let cli = crate::Cli::try_parse_from([
            "neume",
            "project",
            "bundle",
            "inspect",
            "piece.neume-bundle",
            "--available-plugin",
            "com.example.synth@4.0",
        ])
        .unwrap();
        let Some(crate::Command::Project(ProjectArgs {
            action:
                ProjectCommand::Bundle(ProjectBundleArgs {
                    action: ProjectBundleCommand::Inspect(args),
                }),
        })) = cli.command
        else {
            panic!("bundle command did not parse through project dispatch");
        };
        assert_eq!(args.bundle, PathBuf::from("piece.neume-bundle"));
        assert_eq!(args.available_plugins, ["com.example.synth@4.0"]);
    }

    #[test]
    fn extension_activation_parses_through_the_existing_project_command() {
        let cli = crate::Cli::try_parse_from([
            "neume",
            "project",
            "extensions",
            "piece.neume-spec.toml",
            "--lock",
            "piece.neume-lock.json",
        ])
        .unwrap();
        let Some(crate::Command::Project(ProjectArgs {
            action: ProjectCommand::Extensions(args),
        })) = cli.command
        else {
            panic!("extension command did not parse through project dispatch");
        };
        assert_eq!(args.specification, PathBuf::from("piece.neume-spec.toml"));
        assert_eq!(args.lock, PathBuf::from("piece.neume-lock.json"));
    }
}
