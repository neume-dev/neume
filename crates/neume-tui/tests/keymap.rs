//! Coverage tests for the App's keybinding dispatch.
//!
//! These tests bypass the crossterm backend by feeding synthesized
//! [`InputEvent`]s directly into [`neume_tui::App::handle_event`].

use crossterm::event::{KeyCode, KeyModifiers};
use neume_tui::App;
use neume_tui::Focus;
use neume_tui::Mode;
use neume_tui::event::{key, key_mod};

/// Build an App with the background plugin scan disabled. Some installed
/// CLAP and VST3 plugins fault during non-host-driven inspection and take
/// the test process down at teardown even after every test reports ok, so
/// keybinding tests, which never exercise real plugins, opt out of the scan.
fn app() -> App {
    neume_tui::widgets::instrument_picker::skip_plugin_scan_for_tests();
    App::new()
}

#[test]
fn f2_round_trips_modes() {
    let mut app = app();
    assert_eq!(app.snapshot.mode, Mode::Composition);
    app.handle_event(&key(KeyCode::F(2)));
    assert_eq!(app.snapshot.mode, Mode::Improv);
    app.handle_event(&key(KeyCode::F(2)));
    assert_eq!(app.snapshot.mode, Mode::Composition);
}

#[test]
fn command_bar_open_and_cancel() {
    let mut app = app();
    app.handle_event(&key(KeyCode::Char(':')));
    assert!(app.command_bar_open());
    app.handle_event(&key(KeyCode::Esc));
    assert!(!app.command_bar_open());
}

#[test]
fn tab_cycles_focus_through_composition_panes() {
    let mut app = app();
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
    let mut app = app();
    app.load_buffer("scratch", "voice kick on drums = \"bd ~ bd ~\"\n")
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
    let mut app = app();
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
fn meta_l_toggles_log() {
    let mut app = app();
    assert!(!app.show_log);
    // M-l, in line with emacs conventions (C-l is recenter; M-l
    // is downcase-word in standard emacs but unused in tui-textarea).
    app.handle_event(&key_mod(KeyCode::Char('l'), KeyModifiers::ALT));
    assert!(app.show_log);
}

#[test]
fn f4_toggles_instrument_picker() {
    let mut app = app();
    // Pre-seed the cache so the toggle doesn't kick off a real
    // background plugin scan during this unit test.
    app.instrument_picker.set_cache(Vec::new());
    assert!(!app.instrument_picker.open);
    // F4 is the cross-terminal primary; M-i is the emacs-aligned
    // secondary. Ctrl-I is not bound because it is indistinguishable
    // from Tab on every standard terminal.
    app.handle_event(&key(KeyCode::F(4)));
    assert!(app.instrument_picker.open);
    app.handle_event(&key(KeyCode::F(4)));
    assert!(!app.instrument_picker.open);
}

#[test]
fn instrument_picker_enter_inserts_canonical_bus_dsl() {
    use neume_rt::discovery::{PluginCategory, PluginDescriptor, PluginFormat};
    use std::path::PathBuf;
    use tui_textarea::TextArea;
    let mut app = app();
    // Seed the buffer with an existing bus declaration to exercise
    // uniqueness. Setting the buffer directly avoids spinning up the
    // audio runtime through `load_buffer`.
    app.source = TextArea::from(vec![
        "bus prophet_5_v : device 'old'".to_owned(),
        "voice v on prophet_5_v = \"60\"".to_owned(),
        String::new(),
    ]);
    let descriptor = PluginDescriptor {
        path: PathBuf::from("/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3"),
        format: PluginFormat::Vst3,
        class_id: "ABCDEF0123456789ABCDEF0123456789".into(),
        name: "Prophet-5 V".into(),
        vendor: "Arturia".into(),
        version: "1.0".into(),
        category: PluginCategory::Instrument,
        subcategories: vec!["Instrument".into(), "Synth".into()],
    };
    app.instrument_picker.set_cache(vec![descriptor]);
    app.instrument_picker.open = true;
    // Expand the vendor (cursor starts on empty path; move to first row).
    app.handle_event(&key(KeyCode::Down)); // Arturia
    app.handle_event(&key(KeyCode::Right)); // expand vendor
    app.handle_event(&key(KeyCode::Down)); // Synth
    app.handle_event(&key(KeyCode::Right)); // expand subcategory
    app.handle_event(&key(KeyCode::Down)); // Prophet-5 V leaf
    app.handle_event(&key(KeyCode::Enter));
    assert!(!app.instrument_picker.open, "Enter should close the picker");
    let text = app.source.lines().join("\n");
    assert!(
        text.contains(
            "bus prophet_5_v_2 : vst3 '/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3' plugin 'ABCDEF0123456789ABCDEF0123456789'"
        ),
        "expected canonical bus statement (with uniquified name) in:\n{text}"
    );
}

#[test]
fn instrument_picker_filter_mode_consumes_keystrokes() {
    let mut app = app();
    app.instrument_picker.open = true;
    app.handle_event(&key(KeyCode::Char('/')));
    assert!(app.instrument_picker.filter_focused);
    app.handle_event(&key(KeyCode::Char('p')));
    app.handle_event(&key(KeyCode::Char('r')));
    app.handle_event(&key(KeyCode::Char('o')));
    assert_eq!(app.instrument_picker.filter, "pro");
    app.handle_event(&key(KeyCode::Enter));
    assert!(!app.instrument_picker.filter_focused);
}

// ---------------------------------------------------------------------------
// KEYMAP single-source-of-truth liveness.
//
// Widget titles and help rows draw their chord names from
// `keymap::KEYMAP`. This test enumerates every chord in that table and
// asserts each one resolves to something the dispatcher actually
// handles, so a rendered hint can never advertise a dead chord: an
// ex-command chord must be registered, and a key chord must produce an
// observable global-dispatch effect.
// ---------------------------------------------------------------------------

use neume_tui::commands::registry::CommandRegistry;
use neume_tui::event::InputEvent;
use neume_tui::keymap;

/// A parsed chord string: either an ex-command name or a key event.
enum Chord {
    Command(String),
    Key(InputEvent),
}

fn parse_chord(s: &str) -> Chord {
    // `:name` is an ex-command; a bare `:` is the command-bar key.
    if let Some(name) = s.strip_prefix(':') {
        if name.is_empty() {
            return Chord::Key(key(KeyCode::Char(':')));
        }
        return Chord::Command(name.to_owned());
    }
    // Function keys `F1`..`F12`.
    if let Some(n) = s.strip_prefix('F') {
        if let Ok(num) = n.parse::<u8>() {
            return Chord::Key(key(KeyCode::F(num)));
        }
    }
    match s {
        "Tab" => return Chord::Key(key(KeyCode::Tab)),
        "BackTab" => return Chord::Key(key(KeyCode::BackTab)),
        _ => {}
    }
    // Meta (`M-x`) and Meta-Shift (`M-S-p`) chords.
    if let Some(rest) = s.strip_prefix("M-") {
        if let Some(letter) = rest.strip_prefix("S-") {
            let ch = letter
                .chars()
                .next()
                .expect("M-S- chord needs a letter")
                .to_ascii_uppercase();
            return Chord::Key(key_mod(
                KeyCode::Char(ch),
                KeyModifiers::ALT | KeyModifiers::SHIFT,
            ));
        }
        let ch = rest.chars().next().expect("M- chord needs a letter");
        return Chord::Key(key_mod(KeyCode::Char(ch), KeyModifiers::ALT));
    }
    panic!("unrecognized chord form in KEYMAP: `{s}`");
}

/// Fingerprint of every observable global-dispatch effect. A live chord
/// changes at least one of these fields.
fn fingerprint(app: &App) -> String {
    format!(
        "{:?}",
        [
            app.show_help.to_string(),
            app.show_diagnostic.to_string(),
            app.show_plugin_pane.to_string(),
            app.show_spectrum.to_string(),
            app.show_lufs.to_string(),
            app.show_scope.to_string(),
            app.show_midi_monitor.to_string(),
            app.show_language_view.to_string(),
            app.show_log.to_string(),
            app.instrument_picker.open.to_string(),
            app.effect_picker.open.to_string(),
            app.preset_picker.is_some().to_string(),
            app.command_bar_open().to_string(),
            format!("{:?}", app.focus),
            format!("{:?}", app.snapshot.mode),
            app.snapshot.transport.playing.to_string(),
            app.snapshot.messages.len().to_string(),
        ]
    )
}

fn seeded_app() -> App {
    let mut a = app();
    // Pre-seed the picker cache so opening the instrument picker never
    // triggers a real background plugin scan during this unit test.
    a.instrument_picker.set_cache(Vec::new());
    a
}

#[test]
fn every_keymap_chord_is_live() {
    let registry = CommandRegistry::with_defaults();
    for binding in keymap::KEYMAP {
        assert!(
            !binding.chords.is_empty(),
            "KEYMAP entry `{}` has no chords",
            binding.label
        );
        for chord in binding.chords {
            match parse_chord(chord) {
                Chord::Command(name) => {
                    assert!(
                        registry.contains(&name),
                        "KEYMAP advertises `:{name}` ({}) but no command is registered for it",
                        binding.label
                    );
                }
                Chord::Key(ev) => {
                    let mut app = seeded_app();
                    let before = fingerprint(&app);
                    app.handle_event(&ev);
                    let after = fingerprint(&app);
                    assert_ne!(
                        before, after,
                        "KEYMAP advertises key chord `{chord}` ({}) but the dispatcher \
                         produced no observable effect",
                        binding.label
                    );
                }
            }
        }
    }
}
