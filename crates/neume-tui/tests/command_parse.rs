//! Command-bar tokenisation + dispatch tests.

use crossterm::event::KeyCode;
use neume_tui::App;
use neume_tui::commands::registry::{CommandContext, CommandRegistry};
use neume_tui::event::key;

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

#[test]
fn command_bar_supports_cursor_movement_and_midline_editing() {
    let mut app = App::new();
    app.open_command_bar();
    for c in "hlp".chars() {
        app.handle_event(&key(KeyCode::Char(c)));
    }
    app.handle_event(&key(KeyCode::Left));
    app.handle_event(&key(KeyCode::Left));
    app.handle_event(&key(KeyCode::Char('e')));
    assert_eq!(app.command_text, "help");
    assert_eq!(app.command_cursor, 2);

    app.handle_event(&key(KeyCode::Home));
    app.handle_event(&key(KeyCode::Delete));
    assert_eq!(app.command_text, "elp");
    app.handle_event(&key(KeyCode::Char('h')));
    app.handle_event(&key(KeyCode::End));
    app.handle_event(&key(KeyCode::Backspace));
    assert_eq!(app.command_text, "hel");
}

#[test]
fn command_bar_recalls_history_and_restores_draft() {
    let mut app = App::new();
    for line in ["help", "errors"] {
        app.open_command_bar();
        for c in line.chars() {
            app.handle_event(&key(KeyCode::Char(c)));
        }
        app.handle_event(&key(KeyCode::Enter));
    }

    app.open_command_bar();
    app.handle_event(&key(KeyCode::Char('d')));
    app.handle_event(&key(KeyCode::Up));
    assert_eq!(app.command_text, "errors");
    app.handle_event(&key(KeyCode::Up));
    assert_eq!(app.command_text, "help");
    app.handle_event(&key(KeyCode::Down));
    assert_eq!(app.command_text, "errors");
    app.handle_event(&key(KeyCode::Down));
    assert_eq!(app.command_text, "d");
    assert_eq!(app.command_cursor, 1);
}
