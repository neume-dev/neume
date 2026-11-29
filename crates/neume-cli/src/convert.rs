//! `neume convert` subcommand.
//!
//! Reads one native source carrier and selects a valid semantic score,
//! pattern, transform, tuning, routing, automation, or harmony route for the
//! current document. Unsupported constructs fail explicitly.

use std::io::{Read, Write};
use std::path::PathBuf;

use clap::{Args, ValueEnum};

use crate::CliError;

/// A music DSL selectable on the `--from` / `--to` flags. The kebab-case
/// value names clap derives (`tidal-mini`, `supercollider`, ...) are the
/// user-facing names; each maps to a [`neume_foreign::Language`] through
/// [`Lang::language`].
#[derive(ValueEnum, Copy, Clone, Debug, PartialEq, Eq)]
pub enum Lang {
    /// Native neume DSL.
    Neume,
    /// Lilypond music notation.
    Lilypond,
    /// ABC music notation.
    Abc,
    /// SuperCollider audio language.
    Supercollider,
    /// Csound audio DSL.
    Csound,
    /// Tidal Cycles mini-notation.
    TidalMini,
    /// Full Tidal Cycles (Haskell host).
    Tidal,
    /// MusicXML score notation.
    MusicXml,
    /// Standard MIDI File binary data.
    Smf,
    /// Scala tuning definition.
    Scl,
}

impl Lang {
    /// The `neume_foreign::Language` this selector names.
    #[must_use]
    pub fn language(self) -> neume_foreign::Language {
        match self {
            Self::Neume => neume_foreign::Language::Neume,
            Self::Lilypond => neume_foreign::Language::Lilypond,
            Self::Abc => neume_foreign::Language::Abc,
            Self::Supercollider => neume_foreign::Language::SuperCollider,
            Self::Csound => neume_foreign::Language::Csound,
            Self::TidalMini => neume_foreign::Language::TidalMini,
            Self::Tidal => neume_foreign::Language::Tidal,
            Self::MusicXml => neume_foreign::Language::MusicXml,
            Self::Smf => neume_foreign::Language::Smf,
            Self::Scl => neume_foreign::Language::Scl,
        }
    }
}

/// Semantic capability selected for an otherwise ambiguous translation.
#[derive(ValueEnum, Copy, Clone, Debug, PartialEq, Eq)]
pub enum Capability {
    /// Finite annotated score.
    Score,
    /// Named one-cycle patterns.
    Pattern,
    /// Typed structural pattern transforms.
    Transform,
    /// Tuning intervals and reference state.
    Tuning,
    /// Typed bus routing and voice attachments.
    Routing,
    /// Parameter automation indexed by native addresses.
    Automation,
    /// Explicit spelling-aware tonal harmony.
    Harmony,
}

impl Capability {
    fn route(self) -> neume_foreign::routes::RouteCapability {
        match self {
            Self::Score => neume_foreign::routes::RouteCapability::Score,
            Self::Pattern => neume_foreign::routes::RouteCapability::Pattern,
            Self::Transform => neume_foreign::routes::RouteCapability::Transform,
            Self::Tuning => neume_foreign::routes::RouteCapability::Tuning,
            Self::Routing => neume_foreign::routes::RouteCapability::Routing,
            Self::Automation => neume_foreign::routes::RouteCapability::Automation,
            Self::Harmony => neume_foreign::routes::RouteCapability::Harmony,
        }
    }
}

/// `neume convert` arguments.
#[derive(Args, Debug)]
pub struct ConvertArgs {
    /// Source language.
    #[arg(long = "from", value_enum)]
    pub from: Lang,
    /// Target language.
    #[arg(long = "to", value_enum)]
    pub to: Lang,
    /// Semantic capability to use when multiple routes are valid.
    #[arg(long, value_enum)]
    pub capability: Option<Capability>,
    /// Permit losses that the selected target reports explicitly.
    #[arg(long)]
    pub allow_lossy: bool,
    /// Input file, or `-` for stdin (default).
    #[arg(default_value = "-")]
    pub file: String,
    /// Write to this path instead of stdout.
    #[arg(short = 'o', long = "output")]
    pub output: Option<PathBuf>,
}

/// Read the convert input: stdin when `file` is `-`, otherwise the file
/// at that path. Mirrors `export::read_input` so both subcommands share
/// the same `-`-aware convention.
fn read_input(file: &str) -> Result<Vec<u8>, CliError> {
    if file == "-" {
        let mut buf = Vec::new();
        std::io::stdin().read_to_end(&mut buf)?;
        Ok(buf)
    } else {
        Ok(std::fs::read(file)?)
    }
}

/// Run the convert subcommand through a valid typed semantic route and write
/// the target carrier to stdout or `--output`.
pub fn run(args: &ConvertArgs) -> Result<(), CliError> {
    use neume_dsl::lifecycle::HookPhase;
    use neume_foreign::routes::ScoreSource;

    let src = read_input(&args.file)?;
    let from = args.from.language();
    let to = args.to.language();
    let mut hook_source = None;
    let document = if from == neume_foreign::Language::Smf {
        neume_foreign::routes::ForeignDocument::binary(from, src)
    } else {
        let source = String::from_utf8(src).map_err(|error| {
            CliError::Output(format!(
                "{} input must be UTF-8 text: {error}",
                from.protocol_name()
            ))
        })?;
        let carrier = if from == neume_foreign::Language::Neume
            && to != from
            && let Ok(program) = neume_dsl::parse(&source)
        {
            // Lifecycle declarations belong to the source host. Preserve the
            // exact remaining syntax before handing the carrier to a route.
            let hooks = program
                .statements
                .iter()
                .filter_map(|statement| match statement {
                    neume_dsl::Stmt::HookDecl { span, .. } => Some(*span),
                    _ => None,
                });
            let mut projected = String::new();
            let mut next_byte = 0;
            for span in hooks {
                projected.push_str(&source[next_byte..span.start as usize]);
                next_byte = span.end as usize;
            }
            if next_byte != 0 {
                projected.push_str(&source[next_byte..]);
                hook_source = Some((program, source));
                projected
            } else {
                source
            }
        } else {
            source
        };
        neume_foreign::routes::ForeignDocument::text(from, carrier)
    };
    let policy = neume_foreign::routes::TranslationPolicy {
        allow_lossy: args.allow_lossy,
    };
    let emitted = args
        .capability
        .map_or_else(
            || neume_foreign::routes::translate_document(&document, to, policy),
            |capability| {
                neume_foreign::routes::translate_with_capability(
                    &document,
                    to,
                    capability.route(),
                    policy,
                )
            },
        )
        .map_err(|err| {
            CliError::Output(format!(
                "converting {} -> {}: {err}",
                from.protocol_name(),
                to.protocol_name()
            ))
        })?;
    let hooks = hook_source
        .as_ref()
        .map(|(program, source)| {
            crate::source::stage_hooks(
                program,
                source,
                &args.file,
                &[HookPhase::Compile, HookPhase::Export],
            )
        })
        .transpose()?;
    let bytes = match emitted.source() {
        ScoreSource::Text(source) => source.as_bytes(),
        ScoreSource::Binary(source) => source.as_slice(),
    };
    match &args.output {
        Some(path) => std::fs::write(path, bytes)?,
        None => std::io::stdout().write_all(bytes)?,
    }
    if let Some(hooks) = hooks {
        crate::source::emit_hooks(hooks);
    }
    Ok(())
}
