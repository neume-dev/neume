//! Regression coverage for PKG-011's structural microhouse harmony.

use std::path::PathBuf;

use neume_dsl::compile;
use neume_package::{PackageRegistry, RegistryId};
use neume_tonal::{VoicingTexture, decode_keyboard_voicing_plan, tonal_package_definition};

fn source() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/compositions/microhouse_d_dorian.neu");
    std::fs::read_to_string(path).expect("microhouse composition is readable")
}

#[test]
fn microhouse_harmony_elaborates_as_four_structural_realization_plans() {
    let mut packages = PackageRegistry::new(
        RegistryId::new("test.dsl.microhouse.tonal").expect("registry identity is valid"),
    );
    let snapshot = packages
        .register(tonal_package_definition().expect("tonal package builds"))
        .expect("tonal package registers");
    let expanded = compile(&source(), &snapshot).expect("microhouse package expressions elaborate");

    let plans = [
        ("pad_harmony", 16, VoicingTexture::Drop2),
        ("air_harmony", 16, VoicingTexture::Open),
        ("stab_harmony", 16, VoicingTexture::Shell),
        ("stab_half_harmony", 8, VoicingTexture::Shell),
    ];
    for (name, chord_count, texture) in plans {
        let encoded = expanded
            .definitions
            .iter()
            .find_map(|(binding, expression)| {
                (binding == name)
                    .then_some(expression.value.as_ref())
                    .flatten()
            })
            .unwrap_or_else(|| panic!("expanded score has no structural `{name}` value"));
        let plan = decode_keyboard_voicing_plan(encoded)
            .unwrap_or_else(|error| panic!("decode `{name}`: {error}"));
        assert_eq!(plan.progression().len(), chord_count);
        assert_eq!(plan.spec().texture, texture);
        assert!(
            plan.candidates(0).is_ok(),
            "{name} has no bounded first-chord candidates"
        );
    }
}

#[test]
fn microhouse_source_does_not_encode_harmony_as_parallel_midi_numbers() {
    let source = source();
    for obsolete in [
        "let dm7   = (",
        "let cmaj9 = (",
        "let gmaj  = (",
        "let dm_air = (",
        "let dm_stab = (",
    ] {
        assert!(
            !source.contains(obsolete),
            "manual harmonic stack survived: {obsolete}"
        );
    }
    for meaning in [
        "chord_symbol('Dm7')",
        "chord_symbol('Cmaj9')",
        "chord_symbol('G')",
        "keyboard_voicing_plan(harmonic_cycle",
    ] {
        assert!(
            source.contains(meaning),
            "missing structural harmonic meaning: {meaning}"
        );
    }
}
