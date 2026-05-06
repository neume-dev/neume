//! `neume parse FILE.neu` subcommand.

use std::path::PathBuf;

use clap::Args;
use tree_sitter::Parser;

use crate::CliError;

/// `neume parse FILE.neu` arguments.
#[derive(Args, Debug)]
pub struct ParseArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
}

/// Parse `args.file` with the bundled tree-sitter grammar and report
/// whether the source is well-formed.
pub fn run(args: &ParseArgs) -> Result<(), CliError> {
    let source = std::fs::read_to_string(&args.file)?;
    let mut parser = Parser::new();
    parser
        .set_language(&neume_grammar::LANGUAGE.into())
        .expect("install neume tree-sitter language");
    let tree = parser.parse(&source, None).ok_or(CliError::ParseFailure)?;
    let root = tree.root_node();
    if root.has_error() {
        eprintln!(
            "parse error in {}: {} byte(s) of source produced an error node",
            args.file.display(),
            source.len()
        );
        return Err(CliError::ParseFailure);
    }
    println!(
        "{}: parsed {} byte(s); root kind = {}",
        args.file.display(),
        source.len(),
        root.kind()
    );
    Ok(())
}
