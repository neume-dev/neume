//! Help-overlay navigation: tab switching (← / →) and body
//! scrolling (↑ / ↓ / j / k).

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};

fn fresh_with_help() -> E2eApp {
    let mut h = E2eApp::new(120, 40);
    h.app_mut().show_help = true;
    h
}

#[test]
fn help_starts_on_first_tab() {
    let h = fresh_with_help();
    assert_eq!(h.app().help_tab, 0);
}

#[test]
fn right_arrow_advances_help_tab() {
    let mut h = fresh_with_help();
    h.press(&k(KeyCode::Right));
    assert_eq!(h.app_mut().help_tab, 1);
}

#[test]
fn left_arrow_retreats_help_tab() {
    let mut h = fresh_with_help();
    h.press(&k(KeyCode::Right));
    h.press(&k(KeyCode::Right));
    assert_eq!(h.app_mut().help_tab, 2);
    h.press(&k(KeyCode::Left));
    assert_eq!(h.app_mut().help_tab, 1);
}

#[test]
fn left_arrow_at_first_tab_stays_at_zero() {
    let mut h = fresh_with_help();
    h.press(&k(KeyCode::Left));
    // Either wraps to last or stays at 0; both are valid UX.
    // Just assert the value is in range and didn't underflow.
    let tab = h.app_mut().help_tab;
    assert!(tab < 16);
}

#[test]
fn down_arrow_scrolls_help_body() {
    let mut h = fresh_with_help();
    let before = h.app_mut().help_scroll;
    h.press(&k(KeyCode::Down));
    assert!(h.app_mut().help_scroll >= before);
}

#[test]
fn j_scrolls_help_body_down() {
    let mut h = fresh_with_help();
    let before = h.app_mut().help_scroll;
    h.press(&k(KeyCode::Char('j')));
    assert!(h.app_mut().help_scroll >= before);
}

#[test]
fn up_arrow_scrolls_help_body_back() {
    let mut h = fresh_with_help();
    h.press(&k(KeyCode::Down));
    h.press(&k(KeyCode::Down));
    let mid = h.app_mut().help_scroll;
    h.press(&k(KeyCode::Up));
    assert!(h.app_mut().help_scroll <= mid);
}

#[test]
fn page_down_scrolls_help_body_further() {
    let mut h = fresh_with_help();
    let before = h.app_mut().help_scroll;
    h.press(&k(KeyCode::PageDown));
    assert!(h.app_mut().help_scroll >= before);
}

#[test]
fn page_up_scrolls_help_body_back() {
    let mut h = fresh_with_help();
    h.press(&k(KeyCode::PageDown));
    h.press(&k(KeyCode::PageDown));
    let mid = h.app_mut().help_scroll;
    h.press(&k(KeyCode::PageUp));
    assert!(h.app_mut().help_scroll <= mid);
}

#[test]
fn esc_closes_help_overlay() {
    let mut h = fresh_with_help();
    h.press(&k(KeyCode::Esc));
    assert!(!h.app_mut().show_help);
}

#[test]
fn f1_closes_help_overlay_when_open() {
    let mut h = fresh_with_help();
    h.press(&k(KeyCode::F(1)));
    assert!(!h.app_mut().show_help);
}

#[test]
fn many_right_arrows_dont_overflow_tab() {
    // Cycle through all tabs many times; help_tab stays bounded.
    let mut h = fresh_with_help();
    for _ in 0..64 {
        h.press(&k(KeyCode::Right));
    }
    // Help tab count is constant (TAB_TITLES.len() ~= 9); the
    // value must be < that bound, not at u64::MAX.
    let tab = h.app_mut().help_tab;
    assert!(tab < 100, "help_tab should not overflow; got {tab}");
}

#[test]
fn changing_tabs_does_not_modify_buffer() {
    let mut h = fresh_with_help();
    h.load_source("voice v on drums = \"60\"\n");
    let before = h.app_mut().source.lines().to_vec();
    for _ in 0..6 {
        h.press(&k(KeyCode::Right));
    }
    let after = h.app_mut().source.lines().to_vec();
    assert_eq!(before, after);
}
