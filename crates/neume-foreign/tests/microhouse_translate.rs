//! Regression test for the honest boundary of the executable Tidal view.

use std::path::PathBuf;

use neume_foreign::views::{emit_view, parse_view};
use neume_foreign::{Language, LanguageError};

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap().parent().unwrap().to_path_buf()
}

#[test]
fn full_microhouse_requires_semantics_beyond_the_executable_tidal_view() {
    let src = std::fs::read_to_string(
        workspace_root().join("examples/compositions/microhouse_d_dorian.neu"),
    )
    .unwrap();
    let pv = parse_view(Language::Neume, &src).expect("parse microhouse fixture");
    assert!(pv.voices.len() >= 10);
    assert!(!pv.complement.is_empty());

    let error = emit_view(Language::Tidal, &pv).expect_err(
        "the view must reject declarations and expressions it cannot execute in stock Tidal",
    );
    assert!(matches!(
        error,
        LanguageError::UnencodableComplement {
            language: Language::Tidal,
            ..
        }
    ));
}
