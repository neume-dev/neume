//! Command-bar tokenisation + dispatch tests.

use neume_tui::App;
use neume_tui::commands::registry::{CommandContext, CommandRegistry};

#[test]
fn parse_alias_runs_reparse() {
    let mut app = App::new();
    app.load_buffer("scratch", "voice k on drums = \"bd ~\"\n")
        .unwrap();
    app.run_command_line("parse");
    // No error message expected; the most recent message should be the
    // post-load "reparsed" notice or the load message.
    let msg = app.snapshot.last_message().unwrap();
    assert!(!msg.error, "got error: {}", msg.text);
}

#[test]
fn unknown_command_pushes_error() {
    let mut app = App::new();
    app.run_command_line("does-not-exist");
    let msg = app.snapshot.last_message().unwrap();
    assert!(msg.error);
    assert!(msg.text.contains("unknown"));
}

#[test]
fn export_requires_arguments() {
    let mut app = App::new();
    app.load_buffer("scratch", "voice k on drums = \"bd ~\"\n")
        .unwrap();
    app.run_command_line("export midi");
    let msg = app.snapshot.last_message().unwrap();
    assert!(msg.error);
}

#[test]
fn registry_completions_find_export() {
    let r = CommandRegistry::with_defaults();
    let c = r.completions("expo");
    assert!(c.contains(&"export".to_owned()));
}

#[test]
fn registry_dispatch_runs_handler() {
    let r = CommandRegistry::with_defaults();
    let mut app = App::new();
    let mut ctx = CommandContext { app: &mut app };
    r.dispatch("help", &mut ctx).unwrap();
    assert!(app.show_help);
}
