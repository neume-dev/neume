//! `neume convert` subcommand.
//!
//! Reads source in one music DSL and writes it in another through the
//! `neume_foreign` translation hub: `parse_view -> ProgramView ->
//! emit_view` across all seven registered languages. The hub returns a
//! [`neume_foreign::LanguageError`] on a parse or emit failure, which
//! this handler surfaces as a non-zero exit rather than an empty file.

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
fn read_input(file: &str) -> Result<String, CliError> {
    if file == "-" {
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf)?;
        Ok(buf)
    } else {
        Ok(std::fs::read_to_string(file)?)
    }
}

/// Run the convert subcommand: translate the input from `--from` to
/// `--to` through [`neume_foreign::views::translate`] and write the
/// result to stdout or `--output`.
pub fn run(args: &ConvertArgs) -> Result<(), CliError> {
    let src = read_input(&args.file)?;
    let from = args.from.language();
    let to = args.to.language();
    let emitted = neume_foreign::views::translate(from, to, &src).map_err(|err| {
        CliError::Output(format!(
            "converting {} -> {}: {err}",
            from.protocol_name(),
            to.protocol_name()
        ))
    })?;
    match &args.output {
        Some(path) => std::fs::write(path, emitted.as_bytes())?,
        None => std::io::stdout().write_all(emitted.as_bytes())?,
    }
    Ok(())
}
