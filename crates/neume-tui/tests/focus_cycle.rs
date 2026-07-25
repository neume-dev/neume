//! Focus-cycle tests: Tab advances from non-source panes and
//! Shift-Tab retreats through every visible pane.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};

fn fresh() -> E2eApp {
    E2eApp::new(160, 50)
}

#[test]
fn tab_in_source_inserts_literal_character() {
    let mut h = fresh();
    h.press(&k(KeyCode::Tab));
    assert!(matches!(h.app_mut().focus, neume_tui::Focus::Source));
    assert_eq!(h.app_mut().source.lines()[0], "\t");
}

#[test]
fn shift_tab_changes_focus() {
    let mut h = fresh();
    let before = format!("{:?}", h.app_mut().focus);
    h.press(&k(KeyCode::BackTab));
    let after = format!("{:?}", h.app_mut().focus);
    assert_ne!(before, after, "Shift-Tab should retreat focus");
}

#[test]
fn tab_then_shift_tab_returns_to_start() {
    let mut h = fresh();
    h.app_mut().focus = neume_tui::Focus::Ast;
    let before = format!("{:?}", h.app_mut().focus);
    h.press(&k(KeyCode::Tab));
    h.press(&k(KeyCode::BackTab));
    let after = format!("{:?}", h.app_mut().focus);
    assert_eq!(before, after);
}

#[test]
fn tab_navigation_stops_at_source_and_inserts_text() {
    // Tab advances through non-source panes. Once it reaches Source,
    // subsequent presses are editor input; BackTab is the explicit
    // way to leave the source pane.
    let mut h = fresh();
    h.app_mut().focus = neume_tui::Focus::Ast;
    let mut reached_source = false;
    for _ in 0..16 {
        h.press(&k(KeyCode::Tab));
        if matches!(h.app_mut().focus, neume_tui::Focus::Source) {
            reached_source = true;
            break;
        }
    }
    assert!(reached_source, "Tab should reach Source within 16 presses");

    h.press(&k(KeyCode::Tab));
    assert!(matches!(h.app_mut().focus, neume_tui::Focus::Source));
    assert_eq!(h.app_mut().source.lines()[0], "\t");
}

#[test]
fn focus_change_does_not_modify_buffer() {
    let mut h = fresh();
    h.load_source("voice v on drums = \"60 62 64\"\n");
    h.app_mut().focus = neume_tui::Focus::Ast;
    let before = h.app_mut().source.lines().to_vec();
    h.press(&k(KeyCode::Tab));
    let after = h.app_mut().source.lines().to_vec();
    assert!(matches!(h.app_mut().focus, neume_tui::Focus::Timeline));
    assert_eq!(before, after);
}

#[test]
fn focus_change_does_not_modify_mode() {
    let mut h = fresh();
    h.app_mut().focus = neume_tui::Focus::Ast;
    let before = format!("{:?}", h.app_mut().snapshot.mode);
    for _ in 0..4 {
        h.press(&k(KeyCode::Tab));
    }
    let after = format!("{:?}", h.app_mut().snapshot.mode);
    assert_eq!(before, after);
}
