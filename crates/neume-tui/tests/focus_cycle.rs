//! Focus-cycle tests: Tab and Shift-Tab move focus through the
//! visible panels. Each cycle ends at the starting focus after
//! N presses where N is the panel count.

#[path = "e2e_harness.rs"]
mod harness;

use crossterm::event::KeyCode;
use harness::{E2eApp, k};

fn fresh() -> E2eApp {
    E2eApp::new(160, 50)
}

#[test]
fn tab_changes_focus() {
    let mut h = fresh();
    let before = format!("{:?}", h.app_mut().focus);
    h.press(&k(KeyCode::Tab));
    let after = format!("{:?}", h.app_mut().focus);
    assert_ne!(before, after, "Tab should advance focus");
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
    let before = format!("{:?}", h.app_mut().focus);
    h.press(&k(KeyCode::Tab));
    h.press(&k(KeyCode::BackTab));
    let after = format!("{:?}", h.app_mut().focus);
    assert_eq!(before, after);
}

#[test]
fn multiple_tabs_eventually_cycle() {
    // After enough Tab presses, focus returns to the starting
    // panel. The exact panel count is mode-dependent but small
    // (≤ 8), so 16 presses cover any panel layout.
    let mut h = fresh();
    let start = format!("{:?}", h.app_mut().focus);
    let mut seen_start_again = false;
    for _ in 0..16 {
        h.press(&k(KeyCode::Tab));
        if format!("{:?}", h.app_mut().focus) == start {
            seen_start_again = true;
            break;
        }
    }
    assert!(
        seen_start_again,
        "Tab cycling should return to start within 16 presses"
    );
}

#[test]
fn focus_change_does_not_modify_buffer() {
    let mut h = fresh();
    h.load_source("voice v on drums = \"60 62 64\"\n");
    let before = h.app_mut().source.lines().to_vec();
    for _ in 0..4 {
        h.press(&k(KeyCode::Tab));
    }
    let after = h.app_mut().source.lines().to_vec();
    assert_eq!(before, after);
}

#[test]
fn focus_change_does_not_modify_mode() {
    let mut h = fresh();
    let before = format!("{:?}", h.app_mut().snapshot.mode);
    for _ in 0..4 {
        h.press(&k(KeyCode::Tab));
    }
    let after = format!("{:?}", h.app_mut().snapshot.mode);
    assert_eq!(before, after);
}
