//! Standard input and output entry point for the Neume language server.

fn main() {
    if let Err(error) = neume_lsp::run_stdio() {
        eprintln!("neume-lsp: {error}");
        std::process::exit(1);
    }
}
