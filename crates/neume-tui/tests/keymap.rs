//! Coverage tests for the App's keybinding dispatch.
//!
//! These tests bypass the crossterm backend by feeding synthesized
//! [`InputEvent`]s directly into [`neume_tui::App::handle_event`].

use crossterm::event::{KeyCode, KeyModifiers};
use neume_tui::App;
use neume_tui::Focus;
use neume_tui::Mode;
use neume_tui::event::{key, key_mod};

#[test]
fn f2_round_trips_modes() {
    let mut app = App::new();
    assert_eq!(app.snapshot.mode, Mode::Composition);
    app.handle_event(&key(KeyCode::F(2)));
    assert_eq!(app.snapshot.mode, Mode::Improv);
    app.handle_event(&key(KeyCode::F(2)));
    assert_eq!(app.snapshot.mode, Mode::Composition);
}

#[test]
fn command_bar_open_and_cancel() {
    let mut app = App::new();
    app.handle_event(&key(KeyCode::Char(':')));
    assert!(app.command_bar_open());
    app.handle_event(&key(KeyCode::Esc));
    assert!(!app.command_bar_open());
}

#[test]
fn tab_cycles_focus_through_composition_panes() {
    let mut app = App::new();
    assert_eq!(app.focus, Focus::Source);
    app.handle_event(&key(KeyCode::Tab));
    assert_eq!(app.focus, Focus::Ast);
    app.handle_event(&key(KeyCode::Tab));
    assert_eq!(app.focus, Focus::Timeline);
    app.handle_event(&key(KeyCode::Tab));
    assert_eq!(app.focus, Focus::Source);
}

#[test]
fn improv_space_toggles_transport() {
    let mut app = App::new();
    app.load_buffer(
        "scratch",
        "voice kick on drums = \"bd ~ bd ~\"\n",
    )
    .unwrap();
    app.handle_event(&key(KeyCode::F(2)));
    assert!(!app.snapshot.transport.playing);
    app.handle_event(&key(KeyCode::Char(' ')));
    assert!(app.snapshot.transport.playing);
    app.handle_event(&key(KeyCode::Char(' ')));
    assert!(!app.snapshot.transport.playing);
}

#[test]
fn improv_cursor_moves_within_grid() {
    let mut app = App::new();
    app.load_buffer(
        "scratch",
        concat!(
            "voice kick on drums = \"bd ~ bd ~\"\n",
            "voice snare on drums = \"~ sd ~ sd\"\n",
            "section 'A' bars 0..16 voices [kick, snare]\n",
        ),
    )
    .unwrap();
    app.handle_event(&key(KeyCode::F(2)));
    assert_eq!(app.improv.cursor_row, 0);
    app.handle_event(&key(KeyCode::Down));
    assert_eq!(app.improv.cursor_row, 1);
    app.handle_event(&key(KeyCode::Up));
    assert_eq!(app.improv.cursor_row, 0);
}

#[test]
fn ctrl_l_toggles_log() {
    let mut app = App::new();
    assert!(!app.show_log);
    app.handle_event(&key_mod(KeyCode::Char('l'), KeyModifiers::CONTROL));
    assert!(app.show_log);
}
