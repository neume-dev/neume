//! Standard input and output entry point for the Neume language server.

fn main() {
    let mut arguments = std::env::args().skip(1);
    if let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--version" | "-V" if arguments.next().is_none() => {
                println!("neume-lsp {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" if arguments.next().is_none() => {
                println!(
                    "neume-lsp {}\n\nUSAGE:\n    neume-lsp\n\nRuns the Neume language server over standard input and standard output.",
                    env!("CARGO_PKG_VERSION")
                );
                return;
            }
            _ => {
                eprintln!("neume-lsp: unexpected argument: {argument}");
                eprintln!("Run neume-lsp --help for usage.");
                std::process::exit(2);
            }
        }
    }
    if let Err(error) = neume_lsp::run_stdio() {
        eprintln!("neume-lsp: {error}");
        std::process::exit(1);
    }
}
