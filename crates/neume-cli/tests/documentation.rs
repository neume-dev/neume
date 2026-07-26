//! Keeps the hand-written CLI reference synchronized with Clap's command tree.

use clap::CommandFactory;
use neume_cli::Cli;

const CLI_REFERENCE: &str = include_str!("../../../book/src/reference/cli.md");

#[test]
fn reference_table_lists_every_top_level_subcommand() {
    for command in Cli::command().get_subcommands() {
        if command.get_name() == "help" {
            continue;
        }
        let marker = format!("| `{}` |", command.get_name());
        assert!(
            CLI_REFERENCE.contains(&marker),
            "CLI reference omits top-level subcommand `{}`",
            command.get_name()
        );
    }
}
