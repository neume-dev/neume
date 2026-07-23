//! Composition-mode `:` commands that don't require the audio
//! runtime: `:click`, `:count-in`, `:eval`, `:goto`,
//! `:save-project`, `:load-project`.

#[path = "e2e_harness.rs"]
mod harness;

use harness::E2eApp;

const SAMPLE_SRC: &str = "@bpm 120\nvoice v on drums = \"60 62 64\"\n";

fn fresh() -> E2eApp {
    let mut h = E2eApp::new(140, 40);
    h.load_source(SAMPLE_SRC);
    h
}

// ---------------------------------------------------------------------------
// :goto
// ---------------------------------------------------------------------------

#[test]
fn goto_with_bar_number_sets_current_bar() {
    let mut h = fresh();
    h.run_command("goto 3");
    assert_eq!(h.app_mut().composition.current_bar, 3);
}

#[test]
fn goto_with_voice_name_surfaces_an_honest_error() {
    let mut h = fresh();
    h.run_command("goto kick");
    h.assert_status(
        true,
        "goto by voice name is not supported; pass a bar number",
    );
}

#[test]
fn goto_without_arg_surfaces_error() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("goto");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

// ---------------------------------------------------------------------------
// :eval
// ---------------------------------------------------------------------------

#[test]
fn eval_command_with_expression_renders_value() {
    let mut h = fresh();
    h.run_command("eval 1 + 2");
    h.assert_status(false, "3");
}

#[test]
fn eval_command_persists_bindings() {
    let mut h = fresh();
    h.run_command("eval let d = 60")
        .assert_status(false, "d = 60");
    h.run_command("eval d + 7").assert_status(false, "67");
}

#[test]
fn eval_command_schedules_mini_notation() {
    let mut h = fresh();
    h.run_command("eval \"60 ~ 64 ~\"")
        .assert_status(false, "scheduled 2 events");
    let session = h
        .app()
        .snapshot
        .session
        .as_ref()
        .expect("eval session snapshot");
    let track = session
        .tracks
        .iter()
        .position(|track| track.name == "__eval__")
        .expect("eval track");
    let scene = session
        .scenes
        .iter()
        .position(|scene| scene.name == "__eval__")
        .expect("eval scene");
    let neume_live::Clip::Midi { pattern, .. } = session.clip(track, scene).expect("eval clip")
    else {
        panic!("expected MIDI eval clip");
    };
    assert_eq!(pattern.len(), 2);
}

#[test]
fn eval_binding_commits_loaded_program_history_once_per_state() {
    let directory = tempfile::tempdir().expect("tempdir");
    let source_path = directory.path().join("piece.neu");
    std::fs::write(&source_path, SAMPLE_SRC).expect("write source");
    let mut h = E2eApp::new(140, 40);
    h.app_mut().open(&source_path).expect("open source");
    assert_eq!(
        h.app()
            .session_history
            .as_ref()
            .expect("session history")
            .history()
            .revisions()
            .unwrap()
            .len(),
        1
    );

    h.run_command("eval let d = 60");
    assert_eq!(
        h.app()
            .session_history
            .as_ref()
            .unwrap()
            .history()
            .revisions()
            .unwrap()
            .len(),
        2
    );
    h.run_command("eval let d = 60");
    assert_eq!(
        h.app()
            .session_history
            .as_ref()
            .unwrap()
            .history()
            .revisions()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn eval_command_with_empty_arg_surfaces_error() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("eval");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

// ---------------------------------------------------------------------------
// :click
// ---------------------------------------------------------------------------

#[test]
fn click_command_does_not_panic_on_off() {
    let mut h = fresh();
    h.run_command("click off");
}

#[test]
fn click_command_does_not_panic_on_on() {
    let mut h = fresh();
    h.run_command("click on");
}

// ---------------------------------------------------------------------------
// :count-in
// ---------------------------------------------------------------------------

#[test]
fn count_in_command_does_not_panic() {
    let mut h = fresh();
    h.run_command("count-in 1");
}

#[test]
fn count_in_command_with_two_bars_does_not_panic() {
    let mut h = fresh();
    h.run_command("count-in 2");
}

// ---------------------------------------------------------------------------
// :save-project / :load-project
// ---------------------------------------------------------------------------

#[test]
fn save_project_command_requires_path() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("save-project");
    // Without an argument, the command should surface an error.
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn load_project_command_requires_path() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("load-project");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

// ---------------------------------------------------------------------------
// :open / :save (without paths)
// ---------------------------------------------------------------------------

#[test]
fn open_without_arg_surfaces_error() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("open");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn e_alias_without_arg_surfaces_error() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("e");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

// ---------------------------------------------------------------------------
// :export
// ---------------------------------------------------------------------------

#[test]
fn export_command_does_not_panic() {
    let mut h = fresh();
    let _ = h.app_mut().snapshot.messages.len();
    h.run_command("export /tmp/neume_export_test.mid");
    // Either succeeds or posts a message; either way: no panic.
}
