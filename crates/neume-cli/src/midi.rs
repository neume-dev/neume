//! `neume midi list-inputs` / `list-outputs`: enumerate MIDI ports.

use clap::{Args, Subcommand};

use crate::CliError;

/// Arguments for the `neume midi` family of subcommands.
#[derive(Args, Debug)]
pub struct MidiArgs {
    /// Specific midi subcommand.
    #[command(subcommand)]
    pub command: MidiCommand,
}

/// MIDI helper subcommands.
#[derive(Subcommand, Debug)]
pub enum MidiCommand {
    /// List available MIDI input ports as advertised by the host.
    #[command(after_help = "EXAMPLES:\n  neume midi list-inputs")]
    ListInputs,
    /// List available MIDI output ports as advertised by the host.
    #[command(after_help = "EXAMPLES:\n  neume midi list-outputs")]
    ListOutputs,
}

/// Dispatch entry point.
pub fn run(args: &MidiArgs) -> Result<(), CliError> {
    match &args.command {
        MidiCommand::ListInputs => {
            let ports = neume_rt::list_input_ports();
            if ports.is_empty() {
                println!("(no MIDI input ports available)");
            } else {
                for p in ports {
                    println!("{p}");
                }
            }
        }
        MidiCommand::ListOutputs => {
            let ports = neume_rt::list_output_ports();
            if ports.is_empty() {
                println!("(no MIDI output ports available)");
            } else {
                for p in ports {
                    println!("{p}");
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_inputs_runs_without_panic() {
        let args = MidiArgs {
            command: MidiCommand::ListInputs,
        };
        run(&args).expect("list-inputs returns Ok");
    }

    #[test]
    fn list_outputs_runs_without_panic() {
        let args = MidiArgs {
            command: MidiCommand::ListOutputs,
        };
        run(&args).expect("list-outputs returns Ok");
    }
}
