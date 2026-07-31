//! Public-API acceptance for the maintained `.neu` module scaffolds.

use std::path::{Path, PathBuf};

#[test]
fn source_module_scaffolds_parse_resolve_and_schedule_through_public_owners() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root exists");
    let module_root = workspace.join("examples/modules");
    let cases = [
        ("genres/dub", "dub_skank"),
        ("genres/techno", "techno_pulse"),
        ("tradition/carnatic", "carnatic_theka"),
    ];
    let composition = neume_standard::standard().expect("standard application assembles");

    for (module, voice) in cases {
        let program =
            neume_dsl::parse(&format!("import '{module}'\n")).expect("scaffold host source parses");
        let resolved = neume_dsl::resolver::resolve_imports_with_roots(
            &program,
            &workspace,
            &[PathBuf::from(&module_root)],
        )
        .unwrap_or_else(|error| panic!("module scaffold `{module}` resolves: {error}"));
        let schedule = composition
            .schedule(&resolved)
            .unwrap_or_else(|error| panic!("module scaffold `{module}` schedules: {error}"));
        assert!(
            schedule.voices.contains_key(voice),
            "module scaffold `{module}` publishes `{voice}`"
        );
    }
}
