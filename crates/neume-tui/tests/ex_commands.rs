//! Comprehensive exercise of every `:`-prefixed ex command that
//! doesn't require the audio runtime.
//!
//! Each test opens the command bar (via `:`), types the command,
//! presses Enter, and asserts the side effect. Commands that need
//! a loaded program first load a small fixture via `load_buffer`.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};

fn fresh() -> E2eApp {
    E2eApp::new(120, 40)
}

fn fresh_with_voice() -> E2eApp {
    let mut h = fresh();
    h.load_source("@bpm 120\nvoice v on drums = \"60 62 64\"\n");
    h
}

// ---------------------------------------------------------------------------
// Quit family
// ---------------------------------------------------------------------------

#[test]
fn quit_command_sets_quit_flag() {
    let mut h = fresh();
    h.run_command("quit");
    assert!(h.app_mut().should_quit);
}

#[test]
fn quit_q_alias_sets_quit_flag() {
    let mut h = fresh();
    h.run_command("q");
    assert!(h.app_mut().should_quit);
}

#[test]
fn quit_refuses_when_modified() {
    let mut h = fresh_with_voice();
    let edit = format!("{}\n# unsaved edit", h.app_mut().current_source());
    h.app_mut().replace_source_text(&edit);
    h.run_command("quit");
    assert!(
        !h.app_mut().should_quit,
        "guarded :quit must not quit a modified buffer"
    );
    let msg = h.app_mut().snapshot.last_message().cloned().unwrap();
    assert!(msg.error, "unsaved-changes hint must be error-level");
    assert!(
        msg.text.contains(":quit!"),
        "hint should mention the force variant; got {:?}",
        msg.text
    );
}

#[test]
fn quit_bang_quits_regardless_of_modified() {
    let mut h = fresh_with_voice();
    let edit = format!("{}\n# unsaved edit", h.app_mut().current_source());
    h.app_mut().replace_source_text(&edit);
    h.run_command("quit!");
    assert!(h.app_mut().should_quit);
}

#[test]
fn quit_bang_q_alias_quits_regardless_of_modified() {
    let mut h = fresh_with_voice();
    let edit = format!("{}\n# unsaved edit", h.app_mut().current_source());
    h.app_mut().replace_source_text(&edit);
    h.run_command("q!");
    assert!(h.app_mut().should_quit);
}

#[test]
fn quit_still_quits_when_unmodified() {
    let mut h = fresh_with_voice();
    h.run_command("quit");
    assert!(h.app_mut().should_quit);
}

// ---------------------------------------------------------------------------
// Help family
// ---------------------------------------------------------------------------

#[test]
fn help_command_toggles_help_overlay() {
    let mut h = fresh();
    let before = h.app_mut().show_help;
    h.run_command("help");
    assert_eq!(h.app_mut().show_help, !before);
}

#[test]
fn help_h_alias_toggles_help_overlay() {
    let mut h = fresh();
    let before = h.app_mut().show_help;
    h.run_command("h");
    assert_eq!(h.app_mut().show_help, !before);
}

// ---------------------------------------------------------------------------
// Language family
// ---------------------------------------------------------------------------

#[test]
fn language_command_opens_picker() {
    let mut h = fresh();
    h.run_command("language");
    assert!(h.app_mut().show_language_view);
}

#[test]
fn lang_alias_opens_picker() {
    let mut h = fresh();
    h.run_command("lang");
    assert!(h.app_mut().show_language_view);
}

#[test]
fn view_alias_opens_picker() {
    let mut h = fresh();
    h.run_command("view");
    assert!(h.app_mut().show_language_view);
}

// ---------------------------------------------------------------------------
// Mode switching
// ---------------------------------------------------------------------------

#[test]
fn run_command_switches_to_improv_mode() {
    let mut h = fresh();
    let before = format!("{:?}", h.app_mut().snapshot.mode);
    h.run_command("run");
    let after = format!("{:?}", h.app_mut().snapshot.mode);
    assert_ne!(before, after);
}

// ---------------------------------------------------------------------------
// Parse / Schedule / Denote / Theory
// ---------------------------------------------------------------------------

#[test]
fn parse_command_runs_without_panic() {
    let mut h = fresh_with_voice();
    h.run_command("parse");
}

#[test]
fn schedule_command_runs_without_panic() {
    let mut h = fresh_with_voice();
    h.run_command("schedule");
}

#[test]
fn denote_command_runs_without_panic() {
    let mut h = fresh_with_voice();
    h.run_command("denote");
}

#[test]
fn theory_command_runs_without_panic() {
    let mut h = fresh_with_voice();
    h.run_command("theory");
}

// ---------------------------------------------------------------------------
// Genres / Recipes
// ---------------------------------------------------------------------------

#[test]
fn genres_command_lists_without_panic() {
    let mut h = fresh();
    h.run_command("genres");
}

#[test]
fn recipes_command_lists_without_panic() {
    let mut h = fresh();
    h.run_command("recipes");
}

// ---------------------------------------------------------------------------
// Groups
// ---------------------------------------------------------------------------

#[test]
fn groups_command_lists_without_panic() {
    let mut h = fresh();
    h.run_command("groups");
}

// ---------------------------------------------------------------------------
// Command bar lifecycle
// ---------------------------------------------------------------------------

#[test]
fn colon_opens_command_bar() {
    let mut h = fresh();
    h.press(&k(KeyCode::Char(':')));
    assert!(h.app_mut().command_bar_open());
}

#[test]
fn esc_closes_command_bar() {
    let mut h = fresh();
    h.press(&k(KeyCode::Char(':')));
    assert!(h.app_mut().command_bar_open());
    h.press(&k(KeyCode::Esc));
    assert!(!h.app_mut().command_bar_open());
}

#[test]
fn unknown_command_surfaces_error_without_quitting() {
    let mut h = fresh();
    let before_quit = h.app_mut().should_quit;
    let before_messages = h.app_mut().snapshot.messages.len();
    h.run_command("not_a_real_command");
    // The app shouldn't quit on a bad command.
    assert_eq!(h.app_mut().should_quit, before_quit);
    // An error message should have been posted.
    assert!(h.app_mut().snapshot.messages.len() > before_messages);
}

#[test]
fn empty_command_is_a_noop() {
    let mut h = fresh();
    let before_quit = h.app_mut().should_quit;
    let before_messages = h.app_mut().snapshot.messages.len();
    h.run_command("");
    assert_eq!(h.app_mut().should_quit, before_quit);
    // An empty command should not post any error.
    assert_eq!(h.app_mut().snapshot.messages.len(), before_messages);
}

// ---------------------------------------------------------------------------
// Completion surface
// ---------------------------------------------------------------------------

#[test]
fn registry_completes_on_prefix() {
    // The CommandRegistry::completions API should return every
    // command whose name starts with the prefix. This is what the
    // command bar's tab-completion logic relies on.
    let reg = neume_tui::commands::registry::CommandRegistry::with_defaults();
    let completions = reg.completions("la");
    assert!(
        completions.iter().any(|c| c == "lang" || c == "language"),
        "expected `lang`/`language` in completions; got {completions:?}"
    );
}

#[test]
fn registry_completes_quit() {
    let reg = neume_tui::commands::registry::CommandRegistry::with_defaults();
    let completions = reg.completions("q");
    assert!(completions.iter().any(|c| c == "quit" || c == "q"));
}

#[test]
fn registry_unknown_prefix_returns_empty() {
    let reg = neume_tui::commands::registry::CommandRegistry::with_defaults();
    let completions = reg.completions("zzz_no_such_command_zzz");
    assert!(completions.is_empty());
}

// ---------------------------------------------------------------------------
// Command bar editing
// ---------------------------------------------------------------------------

#[test]
fn backspace_inside_command_bar_deletes_one_char() {
    let mut h = fresh();
    h.press(&k(KeyCode::Char(':')));
    h.press(&k(KeyCode::Char('h')));
    h.press(&k(KeyCode::Char('e')));
    h.press(&k(KeyCode::Char('l')));
    h.press(&k(KeyCode::Char('p')));
    assert_eq!(h.app_mut().command_text, "help");
    h.press(&k(KeyCode::Backspace));
    assert_eq!(h.app_mut().command_text, "hel");
}

#[test]
fn typing_after_colon_appears_in_buffer() {
    let mut h = fresh();
    h.press(&k(KeyCode::Char(':')));
    h.press(&k(KeyCode::Char('g')));
    h.press(&k(KeyCode::Char('e')));
    h.press(&k(KeyCode::Char('n')));
    h.press(&k(KeyCode::Char('r')));
    h.press(&k(KeyCode::Char('e')));
    h.press(&k(KeyCode::Char('s')));
    assert_eq!(h.app_mut().command_text, "genres");
}
