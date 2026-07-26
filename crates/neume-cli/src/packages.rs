//! `neume packages`: package discovery through the public registry contract.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand, ValueEnum};
use neume_package::{ComponentContract, ComponentKind, PackageContract, PackageId};
use serde_json::{Value, json};

use crate::{CliError, composition, source};

/// Arguments shared by package-discovery actions.
#[derive(Args, Debug)]
pub struct PackagesArgs {
    /// Emit machine-readable JSON.
    #[arg(long, global = true)]
    pub json: bool,
    /// Restrict results to packages imported by this composition.
    #[arg(long, value_name = "FILE", global = true)]
    pub source: Option<PathBuf>,
    /// Registry query to run.
    #[command(subcommand)]
    pub action: PackagesAction,
}

/// Package-discovery actions.
#[derive(Subcommand, Debug)]
pub enum PackagesAction {
    /// List installed packages.
    #[command(
        after_help = "EXAMPLES:\n  neume packages list\n  neume packages --source song.neu list\n  neume packages --json list"
    )]
    List,
    /// Show one complete package contract.
    #[command(
        after_help = "EXAMPLES:\n  neume packages show org.neume.tonal.western\n  neume packages --source song.neu show org.neume.tonal.western"
    )]
    Show {
        /// Canonical reverse-domain package identity.
        package: String,
    },
    /// List public package components with optional filters.
    #[command(
        after_help = "EXAMPLES:\n  neume packages components\n  neume packages components --kind typed-transform\n  neume packages components --package org.neume.tonal.western"
    )]
    Components {
        /// Restrict results to one package.
        #[arg(long)]
        package: Option<String>,
        /// Restrict results to one component kind.
        #[arg(long, value_enum)]
        kind: Option<PackageComponentKind>,
    },
}

/// CLI spelling of every public package component kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum PackageComponentKind {
    /// Constructor for a package sort.
    Constructor,
    /// Package notation parser or renderer.
    Notation,
    /// Typed structural transform.
    TypedTransform,
    /// Derived analysis.
    Analysis,
    /// Hard constraint.
    Constraint,
    /// Soft policy.
    Policy,
    /// Structural realizer.
    Realizer,
    /// Package diagnostic.
    Diagnostic,
}

impl From<PackageComponentKind> for ComponentKind {
    fn from(value: PackageComponentKind) -> Self {
        match value {
            PackageComponentKind::Constructor => Self::Constructor,
            PackageComponentKind::Notation => Self::Notation,
            PackageComponentKind::TypedTransform => Self::TypedTransform,
            PackageComponentKind::Analysis => Self::Analysis,
            PackageComponentKind::Constraint => Self::Constraint,
            PackageComponentKind::Policy => Self::Policy,
            PackageComponentKind::Realizer => Self::Realizer,
            PackageComponentKind::Diagnostic => Self::Diagnostic,
        }
    }
}

/// Run package discovery against the standard application registry.
pub fn run(args: &PackagesArgs) -> Result<(), CliError> {
    let stdout = std::io::stdout();
    run_into(args, &mut stdout.lock())
}

/// Run package discovery into a caller-selected output sink.
pub fn run_into<W: std::io::Write>(args: &PackagesArgs, out: &mut W) -> Result<(), CliError> {
    let snapshot = composition::standard()
        .map_err(|error| CliError::Runtime(format!("package registry: {error}")))?
        .packages();
    let active = active_package_ids(args.source.as_deref())?;
    let projection = snapshot.projection();

    match &args.action {
        PackagesAction::List => {
            let packages = projection
                .packages
                .iter()
                .filter(|package| is_active(active.as_ref(), &package.id))
                .collect::<Vec<_>>();
            if args.json {
                let values = packages
                    .iter()
                    .map(|package| {
                        let id = PackageId::new(package.id.clone())
                            .expect("validated registry projection contains valid package ids");
                        let contract = snapshot
                            .package(&id)
                            .expect("registry projection refers to an installed package");
                        json!({
                            "id": package.id,
                            "version": version_value(package.version),
                            "summary": contract.summary,
                        })
                    })
                    .collect::<Vec<_>>();
                writeln!(out, "{}", serde_json::to_string_pretty(&values)?)?;
            } else {
                for package in packages {
                    let id = PackageId::new(package.id.clone())
                        .expect("validated registry projection contains valid package ids");
                    let contract = snapshot
                        .package(&id)
                        .expect("registry projection refers to an installed package");
                    writeln!(
                        out,
                        "{}@{}.{}.{}\t{}",
                        package.id,
                        package.version.0,
                        package.version.1,
                        package.version.2,
                        contract.summary
                    )?;
                }
            }
        }
        PackagesAction::Show { package } => {
            require_active(active.as_ref(), package)?;
            let id = PackageId::new(package.clone())
                .map_err(|error| CliError::Usage(format!("invalid package id: {error}")))?;
            let contract = snapshot
                .package(&id)
                .ok_or_else(|| CliError::Usage(format!("unknown package `{package}`")))?;
            if args.json {
                writeln!(
                    out,
                    "{}",
                    serde_json::to_string_pretty(&contract_value(contract))?
                )?;
            } else {
                write_contract(contract, out)?;
            }
        }
        PackagesAction::Components { package, kind } => {
            if let Some(package) = package {
                require_active(active.as_ref(), package)?;
            }
            let kind = kind.map(ComponentKind::from);
            let mut rows = Vec::new();
            for package_projection in &projection.packages {
                if !is_active(active.as_ref(), &package_projection.id)
                    || package
                        .as_ref()
                        .is_some_and(|selected| selected != &package_projection.id)
                {
                    continue;
                }
                let id = PackageId::new(package_projection.id.clone())
                    .expect("validated registry projection contains valid package ids");
                let contract = snapshot
                    .package(&id)
                    .expect("registry projection refers to an installed package");
                rows.extend(
                    contract
                        .components()
                        .filter(|component| kind.is_none_or(|kind| component.kind == kind))
                        .map(|component| (&package_projection.id, component)),
                );
            }
            if args.json {
                let values = rows
                    .iter()
                    .map(|(package, component)| component_value(package, component))
                    .collect::<Vec<_>>();
                writeln!(out, "{}", serde_json::to_string_pretty(&values)?)?;
            } else {
                for (package, component) in rows {
                    writeln!(
                        out,
                        "{package}\t{}\t{}\t{}",
                        component.kind.as_str(),
                        component.key,
                        component.summary
                    )?;
                }
            }
        }
    }
    Ok(())
}

fn active_package_ids(source_path: Option<&Path>) -> Result<Option<BTreeSet<String>>, CliError> {
    let Some(source_path) = source_path else {
        return Ok(None);
    };
    let loaded = source::load_program(source_path)?;
    Ok(Some(
        loaded
            .program
            .statements
            .iter()
            .filter_map(|statement| match statement {
                neume_dsl::Stmt::UseDecl(import) => Some(import.package.join(".")),
                _ => None,
            })
            .collect(),
    ))
}

fn is_active(active: Option<&BTreeSet<String>>, package: &str) -> bool {
    active.is_none_or(|active| active.contains(package))
}

fn require_active(active: Option<&BTreeSet<String>>, package: &str) -> Result<(), CliError> {
    if is_active(active, package) {
        Ok(())
    } else {
        Err(CliError::Usage(format!(
            "package `{package}` is not imported by the active composition"
        )))
    }
}

fn version_value(version: (u64, u64, u64)) -> Value {
    json!({
        "major": version.0,
        "minor": version.1,
        "patch": version.2,
    })
}

fn contract_value(contract: &PackageContract) -> Value {
    json!({
        "id": contract.id.as_str(),
        "version": {
            "major": contract.version.major,
            "minor": contract.version.minor,
            "patch": contract.version.patch,
        },
        "summary": contract.summary,
        "dependencies": contract.dependencies.iter().map(|dependency| json!({
            "package": dependency.package.as_str(),
            "version": dependency.version.to_string(),
        })).collect::<Vec<_>>(),
        "theory_dependencies": contract.theory_dependencies.iter().map(|dependency| json!({
            "theory": dependency.theory.as_str(),
            "provider": dependency.provider.package.as_str(),
            "version": dependency.provider.version.to_string(),
        })).collect::<Vec<_>>(),
        "model_dependencies": contract.model_dependencies.iter().map(|dependency| json!({
            "theory": dependency.theory.as_str(),
            "model": dependency.model.as_str(),
            "provider": dependency.provider.package.as_str(),
            "version": dependency.provider.version.to_string(),
            "required_capabilities": dependency.required_capabilities.iter().map(neume_package::StableKey::as_str).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "object_sorts": contract.vocabulary.object_sorts.iter().map(|sort| json!({
            "key": sort.key.as_str(),
            "description": sort.description,
        })).collect::<Vec<_>>(),
        "components": contract.components().map(|component| component_value(contract.id.as_str(), component)).collect::<Vec<_>>(),
        "model_evidence": contract.model_evidence.iter().map(|requirement| json!({
            "theory": requirement.theory.as_str(),
            "model": requirement.model.as_str(),
            "fingerprint": requirement.fingerprint.to_string(),
        })).collect::<Vec<_>>(),
        "provenance": {
            "authors": contract.provenance.authors,
            "attribution": contract.provenance.attribution,
            "sources": contract.provenance.sources.iter().map(|source| json!({
                "key": source.key.as_str(),
                "citation": source.citation,
                "locator": source.locator,
            })).collect::<Vec<_>>(),
        },
        "documentation": {
            "overview": contract.documentation.overview,
            "tutorials": contract.documentation.tutorials,
            "reference": contract.documentation.reference,
        },
        "modeling_limits": contract.modeling_limits.iter().map(|limit| json!({
            "key": limit.key.as_str(),
            "description": limit.description,
        })).collect::<Vec<_>>(),
    })
}

fn component_value(package: &str, component: &ComponentContract) -> Value {
    json!({
        "package": package,
        "key": component.key.as_str(),
        "kind": component.kind.as_str(),
        "input_sort": component.input_sort.as_ref().map(neume_package::StableKey::as_str),
        "output_sort": component.output_sort.as_ref().map(neume_package::StableKey::as_str),
        "requires": component.requires.iter().map(neume_package::StableKey::as_str).collect::<Vec<_>>(),
        "provides": component.provides.iter().map(neume_package::StableKey::as_str).collect::<Vec<_>>(),
        "summary": component.summary,
        "applicability": component.applicability,
        "remediation": component.remediation,
    })
}

fn write_contract<W: std::io::Write>(
    contract: &PackageContract,
    out: &mut W,
) -> Result<(), std::io::Error> {
    writeln!(out, "{}@{}", contract.id, contract.version)?;
    writeln!(out, "{}", contract.summary)?;
    writeln!(out, "sorts:")?;
    for sort in &contract.vocabulary.object_sorts {
        writeln!(out, "  {} — {}", sort.key, sort.description)?;
    }
    writeln!(out, "components:")?;
    for component in contract.components() {
        writeln!(
            out,
            "  {} {} — {}",
            component.kind.as_str(),
            component.key,
            component.summary
        )?;
        writeln!(out, "    applies to: {}", component.applicability)?;
        writeln!(out, "    help: {}", component.remediation)?;
    }
    writeln!(out, "sources:")?;
    for source in &contract.provenance.sources {
        writeln!(
            out,
            "  {} — {}{}",
            source.key,
            source.citation,
            source
                .locator
                .as_ref()
                .map_or_else(String::new, |locator| format!(" ({locator})"))
        )?;
    }
    writeln!(out, "documentation:")?;
    if !contract.documentation.overview.is_empty() {
        writeln!(out, "  {}", contract.documentation.overview)?;
    }
    for tutorial in &contract.documentation.tutorials {
        writeln!(out, "  tutorial — {tutorial}")?;
    }
    for reference in &contract.documentation.reference {
        writeln!(out, "  reference — {reference}")?;
    }
    writeln!(out, "modeling limits:")?;
    for limit in &contract.modeling_limits {
        writeln!(out, "  {} — {}", limit.key, limit.description)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn capture(args: &PackagesArgs) -> (Result<(), CliError>, String) {
        let mut output = Cursor::new(Vec::new());
        let result = run_into(args, &mut output);
        let output = String::from_utf8(output.into_inner()).expect("output is UTF-8");
        (result, output)
    }

    #[test]
    fn list_and_show_expose_complete_tonal_contract() {
        let (result, listed) = capture(&PackagesArgs {
            json: false,
            source: None,
            action: PackagesAction::List,
        });
        result.expect("package list succeeds");
        assert!(listed.contains("org.neume.tonal.western@1.0.0"), "{listed}");

        let (result, shown) = capture(&PackagesArgs {
            json: false,
            source: None,
            action: PackagesAction::Show {
                package: "org.neume.tonal.western".to_owned(),
            },
        });
        result.expect("package show succeeds");
        assert!(shown.contains("sorts:"), "{shown}");
        assert!(shown.contains("components:"), "{shown}");
        assert!(shown.contains("sources:"), "{shown}");
        assert!(shown.contains("documentation:"), "{shown}");
        assert!(shown.contains("modeling limits:"), "{shown}");
    }

    #[test]
    fn component_kind_filter_uses_public_contract_taxonomy() {
        let (result, output) = capture(&PackagesArgs {
            json: true,
            source: None,
            action: PackagesAction::Components {
                package: None,
                kind: Some(PackageComponentKind::TypedTransform),
            },
        });
        result.expect("component query succeeds");
        let values: Vec<Value> = serde_json::from_str(&output).expect("valid JSON");
        assert!(!values.is_empty());
        assert!(
            values
                .iter()
                .all(|component| component["kind"] == "typed_transform")
        );
    }

    #[test]
    fn source_filter_hides_packages_outside_the_active_context() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let active = directory.path().join("active.neu");
        std::fs::write(
            &active,
            "use org.neume.tonal.western exposing [chord_symbol]\n",
        )
        .expect("fixture writes");
        let inactive = directory.path().join("inactive.neu");
        std::fs::write(&inactive, "let pulse = [1, 0, 1, 0]\n").expect("fixture writes");

        let (_, active_output) = capture(&PackagesArgs {
            json: false,
            source: Some(active),
            action: PackagesAction::List,
        });
        assert!(active_output.contains("org.neume.tonal.western"));

        let (_, inactive_output) = capture(&PackagesArgs {
            json: false,
            source: Some(inactive),
            action: PackagesAction::List,
        });
        assert!(inactive_output.is_empty(), "{inactive_output}");
    }
}
