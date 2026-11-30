//! Runtime shell-completion generation.

use clap::{Args, CommandFactory};

use crate::{Cli, CliError};

/// Arguments for `neume completions`.
#[derive(Args, Debug)]
pub struct CompletionsArgs {
    /// Shell whose completion script should be generated.
    #[arg(value_enum)]
    pub shell: clap_complete::Shell,
}

/// Write a completion script for the selected shell to standard output.
pub fn run(args: &CompletionsArgs) -> Result<(), CliError> {
    let mut command = Cli::command();
    clap_complete::generate(args.shell, &mut command, "neume", &mut std::io::stdout());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_supported_shell_generates_non_empty_output() {
        for shell in [
            clap_complete::Shell::Bash,
            clap_complete::Shell::Elvish,
            clap_complete::Shell::Fish,
            clap_complete::Shell::PowerShell,
            clap_complete::Shell::Zsh,
        ] {
            let mut output = Vec::new();
            let mut command = Cli::command();
            clap_complete::generate(shell, &mut command, "neume", &mut output);
            assert!(!output.is_empty(), "{shell:?}");
        }
    }
}
