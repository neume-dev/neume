//! `neume plugin-list` and `neume plugin-params` subcommands.
//!
//! This module is `unsafe_code`-allowed because both subcommands wrap
//! `neume_rt::vst3_load_entry` / `neume_rt::clap_load_entry`, which are
//! themselves `unsafe fn`s (they `dlopen` arbitrary plugin dylibs). No
//! other unsafe operation appears in this file; the rest of the CLI
//! continues to deny `unsafe_code`.
#![allow(unsafe_code)]
//!
//! Both are introspection-only tools for users writing DSL programs
//! that host an external VST3 or CLAP plugin: they answer "what plugin
//! classes live in this bundle?" and "what parameters does this
//! plugin expose?" without booting the live audio runtime.
//!
//! ## `neume plugin-list <PATH>`
//!
//! Opens the plugin bundle at `<PATH>` and prints one line per plugin
//! class. For `.vst3` bundles each line is
//! `class_id  name  vendor  category`; for `.clap` entries each line
//! is `plugin_id  name  vendor  description`. The output is
//! tab-separated so downstream tooling (shells, IDE pickers) can
//! split on `\t`.
//!
//! ## `neume plugin-params <PATH> <CLASS_OR_ID>`
//!
//! Opens the plugin host, activates it at a fixed sample rate / block
//! size, lists every parameter, then deactivates and drops the host.
//! Each line is `id  name  min..max  default  flags` where `flags`
//! is a comma-separated set drawn from `{automatable, stepped,
//! hidden, readonly}`.

use std::path::PathBuf;

use clap::{Args, Subcommand};
use neume_rt::{
    ClapHost, PluginFormat, PluginHost, PluginParam, PluginParamFlags, Vst3Host, clap_load_entry,
    vst3_load_entry,
};

use crate::CliError;

/// Arguments for the `neume plugin` noun group.
#[derive(Args, Debug)]
pub struct PluginArgs {
    /// Plugin inspection action.
    #[command(subcommand)]
    pub action: PluginCommand,
}

/// Actions available under `neume plugin`.
#[derive(Subcommand, Debug)]
pub enum PluginCommand {
    /// List plugin classes inside a VST3 bundle or CLAP entry.
    #[command(
        after_help = "EXAMPLES:\n  neume plugin list synth.vst3\n  neume plugin list instrument.clap --json"
    )]
    List(PluginListArgs),
    /// List parameters exposed by a plugin class.
    #[command(
        after_help = "EXAMPLES:\n  neume plugin params synth.vst3 CLASS_ID\n  neume plugin params instrument.clap PLUGIN_ID --json"
    )]
    Params(PluginParamsArgs),
}

/// Arguments for `neume plugin-list`.
#[derive(Args, Debug)]
pub struct PluginListArgs {
    /// Path to a `.vst3` bundle or `.clap` dylib.
    pub path: PathBuf,
    /// Emit the descriptor list as machine-readable JSON.
    #[arg(long = "json")]
    pub json: bool,
}

/// Arguments for `neume plugin-params`.
#[derive(Args, Debug)]
pub struct PluginParamsArgs {
    /// Path to a `.vst3` bundle or `.clap` dylib.
    pub path: PathBuf,
    /// VST3 class id (TUID, hyphenated or 32-char hex) or CLAP plugin
    /// id. Matched case-insensitively. Also accepts the plugin's
    /// display name as a fallback.
    pub selector: String,
    /// Sample rate to activate the plugin at, in Hz.
    #[arg(long, default_value_t = 48_000.0)]
    pub sample_rate: f32,
    /// Maximum block size to activate the plugin against, in frames.
    #[arg(long, default_value_t = 128)]
    pub block_size: usize,
    /// Emit plugin and parameter metadata as machine-readable JSON.
    #[arg(long = "json")]
    pub json: bool,
}

/// Dispatch a grouped plugin action to the shared flat-command handlers.
pub fn run(args: &PluginArgs) -> Result<(), CliError> {
    match &args.action {
        PluginCommand::List(args) => run_list(args),
        PluginCommand::Params(args) => run_params(args),
    }
}

/// Detect the plugin format from a path's extension. `.vst3`
/// directories or files are VST3; `.clap` files are CLAP.
fn format_from_path(path: &std::path::Path) -> Result<PluginFormat, CliError> {
    match path.extension().and_then(|s| s.to_str()) {
        Some("vst3") => Ok(PluginFormat::Vst3),
        Some("clap") => Ok(PluginFormat::Clap),
        _ => Err(CliError::Usage(format!(
            "unrecognized plugin extension on `{}`: expected `.vst3` or `.clap`",
            path.display()
        ))),
    }
}

/// Run `neume plugin-list <PATH>`.
pub fn run_list(args: &PluginListArgs) -> Result<(), CliError> {
    let fmt = format_from_path(&args.path)?;
    match fmt {
        PluginFormat::Vst3 => {
            // SAFETY: `vst3_load_entry` is `unsafe` only because it
            // dlopens a user-supplied dylib. The CLI accepts the path
            // from its own caller; the same trust model applies as to
            // any other file path the operator passes in.
            let descs = unsafe { vst3_load_entry(&args.path) }
                .map_err(|e| CliError::Plugin(e.to_string()))?;
            if args.json {
                let values: Vec<_> = descs
                    .iter()
                    .map(|d| {
                        serde_json::json!({
                            "id": d.id,
                            "name": d.name,
                            "vendor": d.vendor,
                            "description": d.description,
                        })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&values)?);
            } else {
                println!(
                    "neume plugin-list: {} (VST3, {} class{})",
                    args.path.display(),
                    descs.len(),
                    if descs.len() == 1 { "" } else { "es" },
                );
                for d in descs {
                    println!("{}\t{}\t{}\t{}", d.id, d.name, d.vendor, d.description);
                }
            }
        }
        PluginFormat::Clap => {
            // SAFETY: see VST3 arm.
            let descs = unsafe { clap_load_entry(&args.path) }
                .map_err(|e| CliError::Plugin(e.to_string()))?;
            if args.json {
                let values: Vec<_> = descs
                    .iter()
                    .map(|d| {
                        serde_json::json!({
                            "id": d.id,
                            "name": d.name,
                            "vendor": d.vendor,
                            "description": d.description,
                        })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&values)?);
            } else {
                println!(
                    "neume plugin-list: {} (CLAP, {} plugin{})",
                    args.path.display(),
                    descs.len(),
                    if descs.len() == 1 { "" } else { "s" },
                );
                for d in descs {
                    println!("{}\t{}\t{}\t{}", d.id, d.name, d.vendor, d.description);
                }
            }
        }
    }
    Ok(())
}

/// Run `neume plugin-params <PATH> <SELECTOR>`.
pub fn run_params(args: &PluginParamsArgs) -> Result<(), CliError> {
    let fmt = format_from_path(&args.path)?;
    let path_str = args.path.display().to_string();
    let mut host: Box<dyn PluginHost> = match fmt {
        PluginFormat::Vst3 => {
            let class_id = resolve_vst3_selector(&args.path, &args.selector)?;
            Box::new(
                Vst3Host::open(&args.path, class_id)
                    .map_err(|e| CliError::Plugin(e.to_string()))?,
            )
        }
        PluginFormat::Clap => {
            let plugin_id = resolve_clap_selector(&args.path, &args.selector)?;
            Box::new(
                ClapHost::open(&args.path, plugin_id)
                    .map_err(|e| CliError::Plugin(e.to_string()))?,
            )
        }
    };
    host.activate(args.sample_rate, args.block_size)
        .map_err(|e| CliError::Plugin(e.to_string()))?;
    let params = host.params();
    if args.json {
        let params_json: Vec<_> = params
            .iter()
            .map(|p| {
                serde_json::json!({
                    "id": p.id,
                    "name": p.name,
                    "min": p.min,
                    "max": p.max,
                    "default": p.default,
                    "flags": flag_names(p.flags),
                })
            })
            .collect();
        let value = serde_json::json!({
            "plugin_name": host.plugin_name(),
            "plugin_vendor": host.plugin_vendor(),
            "sample_rate": args.sample_rate,
            "block_size": args.block_size,
            "params": params_json,
        });
        println!("{}", serde_json::to_string_pretty(&value)?);
    } else {
        println!(
            "neume plugin-params: {} `{}` (vendor `{}`) at {} Hz / block {} -> {} parameter{}",
            path_str,
            host.plugin_name(),
            host.plugin_vendor(),
            args.sample_rate,
            args.block_size,
            params.len(),
            if params.len() == 1 { "" } else { "s" },
        );
        for p in &params {
            println!("{}", format_param(p));
        }
    }
    host.deactivate();
    Ok(())
}

fn format_param(p: &PluginParam) -> String {
    let flags = format_flags(p.flags);
    let flags_s = if flags.is_empty() {
        "-".to_owned()
    } else {
        flags
    };
    format!(
        "{}\t{}\t{}..{}\t{}\t{}",
        p.id, p.name, p.min, p.max, p.default, flags_s
    )
}

fn format_flags(flags: PluginParamFlags) -> String {
    flag_names(flags).join(",")
}

fn flag_names(flags: PluginParamFlags) -> Vec<&'static str> {
    let mut parts = Vec::new();
    if flags.is_automatable {
        parts.push("automatable");
    }
    if flags.is_stepped {
        parts.push("stepped");
    }
    if flags.is_hidden {
        parts.push("hidden");
    }
    if flags.is_readonly {
        parts.push("readonly");
    }
    parts
}

fn resolve_vst3_selector(path: &std::path::Path, selector: &str) -> Result<String, CliError> {
    // SAFETY: see `run_list`.
    let descs = unsafe { vst3_load_entry(path) }.map_err(|e| CliError::Plugin(e.to_string()))?;
    if descs.is_empty() {
        return Err(CliError::Plugin(format!(
            "vst3 bundle `{}` has no plugin classes",
            path.display()
        )));
    }
    for d in &descs {
        if d.id.eq_ignore_ascii_case(selector) {
            return Ok(d.id.clone());
        }
    }
    for d in &descs {
        if d.name.eq_ignore_ascii_case(selector) {
            return Ok(d.id.clone());
        }
    }
    Err(CliError::Plugin(format!(
        "vst3 bundle `{}` has no class id or name `{}`",
        path.display(),
        selector
    )))
}

fn resolve_clap_selector(path: &std::path::Path, selector: &str) -> Result<String, CliError> {
    // SAFETY: see `run_list`.
    let descs = unsafe { clap_load_entry(path) }.map_err(|e| CliError::Plugin(e.to_string()))?;
    if descs.is_empty() {
        return Err(CliError::Plugin(format!(
            "clap entry `{}` has no plugin classes",
            path.display()
        )));
    }
    for d in &descs {
        if d.id == selector {
            return Ok(d.id.clone());
        }
    }
    for d in &descs {
        if d.name.eq_ignore_ascii_case(selector) {
            return Ok(d.id.clone());
        }
    }
    Err(CliError::Plugin(format!(
        "clap entry `{}` has no plugin id or name `{}`",
        path.display(),
        selector
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_flags_emits_canonical_order() {
        let f = PluginParamFlags {
            is_automatable: true,
            is_stepped: true,
            is_hidden: false,
            is_readonly: true,
        };
        assert_eq!(format_flags(f), "automatable,stepped,readonly");
    }

    #[test]
    fn format_flags_empty_when_all_unset() {
        let f = PluginParamFlags::default();
        assert!(format_flags(f).is_empty());
    }

    #[test]
    fn format_param_is_tab_separated() {
        let p = PluginParam {
            id: 7,
            name: "Cutoff".into(),
            min: 0.0,
            max: 1.0,
            default: 0.5,
            value: 0.5,
            flags: PluginParamFlags {
                is_automatable: true,
                ..PluginParamFlags::default()
            },
        };
        let line = format_param(&p);
        let cols: Vec<&str> = line.split('\t').collect();
        assert_eq!(cols.len(), 5);
        assert_eq!(cols[0], "7");
        assert_eq!(cols[1], "Cutoff");
        assert_eq!(cols[2], "0..1");
        assert_eq!(cols[3], "0.5");
        assert_eq!(cols[4], "automatable");
    }

    #[test]
    fn format_from_path_accepts_vst3_and_clap() {
        assert_eq!(
            format_from_path(std::path::Path::new("/x/y.vst3")).unwrap(),
            PluginFormat::Vst3
        );
        assert_eq!(
            format_from_path(std::path::Path::new("/x/y.clap")).unwrap(),
            PluginFormat::Clap
        );
    }

    #[test]
    fn format_from_path_rejects_unknown_extension() {
        assert!(format_from_path(std::path::Path::new("/x/y.dll")).is_err());
        assert!(format_from_path(std::path::Path::new("/x/y")).is_err());
    }
}
