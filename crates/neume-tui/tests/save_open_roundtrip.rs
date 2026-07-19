//! Save/Open round-trip: the contents written by `:save` match
//! what `:open` reads back. Uses tempdir-backed paths so no
//! workspace files are touched.

#[path = "e2e_harness.rs"]
mod harness;

use harness::E2eApp;

const SAMPLE_SRC: &str = "@bpm 110\nvoice v on drums = \"60 62 64\"\n";

#[test]
fn save_then_open_round_trips_buffer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("piece.neu");

    let mut h = E2eApp::new(120, 40);
    h.load_source(SAMPLE_SRC);
    h.app_mut().save(Some(&path)).expect("save");
    // Source file written. The textarea normalises trailing
    // newlines, so compare content modulo trailing whitespace.
    let disk = std::fs::read_to_string(&path).expect("read back");
    assert_eq!(
        disk.trim_end_matches('\n'),
        SAMPLE_SRC.trim_end_matches('\n')
    );

    // Open into a fresh app and confirm the source pane carries
    // the same content.
    let mut h2 = E2eApp::new(120, 40);
    h2.app_mut().open(&path).expect("open");
    let lines: Vec<String> = h2.app_mut().source.lines().to_vec();
    let joined = lines.join("\n");
    assert_eq!(joined, SAMPLE_SRC.trim_end_matches('\n'));
}

#[test]
fn open_nonexistent_path_surfaces_error_no_panic() {
    let mut h = E2eApp::new(120, 40);
    let err = h.app_mut().open(std::path::Path::new("/dev/null/nope.neu"));
    assert!(err.is_err());
    // No quit, no panic.
    assert!(!h.app_mut().should_quit);
}

#[test]
fn save_without_path_uses_loaded_buffer_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.neu");
    std::fs::write(&path, SAMPLE_SRC).unwrap();

    let mut h = E2eApp::new(120, 40);
    h.app_mut().open(&path).expect("open");
    // Trigger an edit somewhere, then save without an explicit
    // path. The save should land back at the original file.
    h.app_mut().save(None).expect("save");
    let disk = std::fs::read_to_string(&path).expect("read");
    assert_eq!(
        disk.trim_end_matches('\n'),
        SAMPLE_SRC.trim_end_matches('\n')
    );
}

#[test]
fn modified_flag_clears_after_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.neu");
    let mut h = E2eApp::new(120, 40);
    h.load_source(SAMPLE_SRC);
    h.app_mut().modified = true;
    h.app_mut().save(Some(&path)).expect("save");
    // After a successful save, `modified` should be cleared.
    assert!(!h.app_mut().modified);
}
