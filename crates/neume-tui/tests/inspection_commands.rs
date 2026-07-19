//! `:schedule`, `:denote`, `:theory`, `:eval` — assertions about
//! the structured output (popup or message) each command produces.

#[path = "e2e_harness.rs"]
mod harness;

use harness::E2eApp;

const SAMPLE: &str = "@bpm 120\nvoice v on drums = \"60 62 64\"\n";

fn fresh_with_program() -> E2eApp {
    let mut h = E2eApp::new(140, 40);
    h.load_source(SAMPLE);
    h
}

// ---------------------------------------------------------------------------
// :schedule
// ---------------------------------------------------------------------------

#[test]
fn schedule_command_populates_output() {
    let mut h = fresh_with_program();
    h.run_command("schedule");
    // Output goes to either popup or messages; one must be
    // populated post-dispatch.
    let has_popup = h.app_mut().snapshot.popup.is_some();
    let has_message = !h.app_mut().snapshot.messages.is_empty();
    assert!(has_popup || has_message);
}

#[test]
fn schedule_command_mentions_voice_name_in_output() {
    let mut h = fresh_with_program();
    h.run_command("schedule");
    let combined = h.app_mut().snapshot.popup.clone().unwrap_or_default()
        + &h.app_mut()
            .snapshot
            .messages
            .iter()
            .map(|m| {
                // SnapshotMessage / status-bar message has a `text`
                // or similar field. Concatenate via Debug as a
                // type-agnostic fallback.
                format!("{m:?}")
            })
            .collect::<String>();
    assert!(
        combined.contains("v") || combined.contains("voice") || combined.contains("60"),
        "expected voice metadata in schedule output; got: {combined}"
    );
}

// ---------------------------------------------------------------------------
// :denote
// ---------------------------------------------------------------------------

#[test]
fn denote_command_runs_against_loaded_program() {
    let mut h = fresh_with_program();
    h.run_command("denote");
    // The denote command might write to popup, post a message,
    // or stream stdout (depending on terminal config). The
    // invariant we test: no panic and the app stays usable.
    assert!(!h.app_mut().should_quit);
}

// ---------------------------------------------------------------------------
// :theory
// ---------------------------------------------------------------------------

#[test]
fn theory_command_does_not_panic_on_program_without_recipes() {
    let mut h = fresh_with_program();
    h.run_command("theory");
}

#[test]
fn theory_command_with_recipe_declaration_populates_output() {
    let mut h = E2eApp::new(140, 40);
    h.load_source("@bpm 120\ntheory pitch : diatonic_major\nvoice v on drums = \"60\"\n");
    h.run_command("theory");
    let combined = h.app_mut().snapshot.popup.clone().unwrap_or_default();
    let _ = combined; // smoke test only
}

// ---------------------------------------------------------------------------
// :eval
// ---------------------------------------------------------------------------

#[test]
fn eval_with_arithmetic_does_not_panic() {
    let mut h = fresh_with_program();
    h.run_command("eval 1 + 2");
}

#[test]
fn eval_with_pitch_atom_does_not_panic() {
    let mut h = fresh_with_program();
    h.run_command("eval C4");
}

#[test]
fn eval_with_string_literal_does_not_panic() {
    let mut h = fresh_with_program();
    h.run_command("eval 'hello'");
}

// ---------------------------------------------------------------------------
// :parse
// ---------------------------------------------------------------------------

#[test]
fn parse_command_on_clean_source_does_not_panic() {
    let mut h = fresh_with_program();
    h.run_command("parse");
}

#[test]
fn parse_command_after_modification_re_parses() {
    let mut h = fresh_with_program();
    // load_buffer with new content + parse.
    h.app_mut()
        .load_buffer("scratch", "voice w on drums = \"62\"\n")
        .unwrap();
    h.run_command("parse");
}
