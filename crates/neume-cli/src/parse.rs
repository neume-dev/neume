//! `neume parse FILE.neu` and `neume unparse FILE.neu` subcommands.

use std::path::PathBuf;

use clap::Args;

use crate::CliError;

/// `neume parse FILE.neu` arguments.
#[derive(Args, Debug)]
pub struct ParseArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
    /// Print the walked AST as JSON instead of a one-line summary.
    #[arg(long = "json")]
    pub json: bool,
}

/// Parse `args.file` and either summarise it or dump the walked AST.
pub fn run(args: &ParseArgs) -> Result<(), CliError> {
    let source = std::fs::read_to_string(&args.file)?;
    let prog = neume_dsl::parse(&source).map_err(|e| {
        eprintln!("parse error in {}: {e}", args.file.display());
        CliError::ParseFailure
    })?;
    if args.json {
        let json = serde_json::to_string_pretty(&prog)?;
        println!("{json}");
    } else {
        println!(
            "{}: parsed {} byte(s); {} statement(s)",
            args.file.display(),
            source.len(),
            prog.statements.len()
        );
    }
    Ok(())
}

/// `neume unparse FILE.neu` arguments.
#[derive(Args, Debug)]
pub struct UnparseArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
}

/// Parse a `.neu` file then emit canonical source.
pub fn run_unparse(args: &UnparseArgs) -> Result<(), CliError> {
    let source = std::fs::read_to_string(&args.file)?;
    let prog = neume_dsl::parse(&source).map_err(|e| {
        eprintln!("parse error in {}: {e}", args.file.display());
        CliError::ParseFailure
    })?;
    print!("{}", neume_dsl::unparse(&prog));
    Ok(())
}
