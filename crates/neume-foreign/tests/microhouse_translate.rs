//! Diagnostic: parse microhouse and report which voices the Schema-
//! based parser recognises vs which lines drop into the complement.

use std::path::PathBuf;

use neume_foreign::Language;
use neume_foreign::views::{emit_view, parse_view};

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap().parent().unwrap().to_path_buf()
}

#[test]
fn dump_microhouse_translation() {
    let src = std::fs::read_to_string(
        workspace_root().join("examples/compositions/microhouse_d_dorian.neu"),
    )
    .unwrap();
    let pv = parse_view(Language::Neume, &src).expect("parse microhouse fixture");
    eprintln!("== ProgramView ==");
    eprintln!("bpm: {:?}", pv.bpm);
    eprintln!("voices recognised: {}", pv.voices.len());
    for v in &pv.voices {
        eprintln!("  {} on {} = {}", v.name, v.bus, v.body);
    }
    eprintln!("complement entries: {}", pv.complement.len());
    for (i, line) in pv.complement.iter().enumerate().take(20) {
        eprintln!("  [{i:2}] {line}");
    }

    // Snapshot in Tidal too, which proves cross-view translation works.
    let tidal = emit_view(Language::Tidal, &pv).expect("emit tidal");
    eprintln!("\n== Tidal (first 30 lines) ==");
    for line in tidal.lines().take(30) {
        eprintln!("{line}");
    }
}
