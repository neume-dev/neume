//! Package-boundary checks that remain independent of an application root.

use neume_dsl::{ScheduleError, compile, parse, schedule};
use neume_package::{PackageRegistry, RegistryId};
use neume_tonal::{VoicingTexture, decode_keyboard_voicing_plan, tonal_package_definition};

#[test]
fn legacy_plr_walk_is_rejected_instead_of_materialized_as_fixed_midi() {
    let program = parse(
        "bus synth : synth 'default'\n\
         voice pads on synth = walk pads over :plr from 'C' step { P:1 } every 1 bar\n",
    )
    .expect("legacy source still parses for a clean scheduling diagnostic");
    assert!(matches!(
        schedule(&program),
        Err(ScheduleError::UnschedulableVoiceBody { voice, .. }) if voice == "pads"
    ));
}

#[test]
fn real_package_constructor_elaborates_a_typed_keyboard_plan() {
    let mut packages = PackageRegistry::new(
        RegistryId::new("test.dsl.keyboard-plan").expect("registry id is valid"),
    );
    let snapshot = packages
        .register(tonal_package_definition().expect("tonal package builds"))
        .expect("tonal package registers");
    let expanded = compile(
        "use org.neume.tonal.western exposing [chord_symbol, keyboard_voicing_plan]\n\
         plan = keyboard_voicing_plan([chord_symbol('Dm7'), chord_symbol('G7'), chord_symbol('Cmaj7')], texture=:drop2, low=48, high=84, maximum_candidates=24)\n",
        &snapshot,
    )
    .expect("package-owned keyboard plan elaborates");
    let encoded = expanded
        .definitions
        .iter()
        .find_map(|(name, expression)| (name == "plan").then_some(expression.value.as_ref()))
        .flatten()
        .expect("constructor produces a structural package value");
    let plan = decode_keyboard_voicing_plan(encoded).expect("elaborated plan decodes");

    assert_eq!(plan.progression().len(), 3);
    assert_eq!(plan.spec().texture, VoicingTexture::Drop2);
    assert_eq!(plan.maximum_candidates(), 24);
}

#[test]
fn inapplicable_structural_plr_fails_during_typed_elaboration() {
    let mut packages = PackageRegistry::new(
        RegistryId::new("test.dsl.partial-plr").expect("registry id is valid"),
    );
    let snapshot = packages
        .register(tonal_package_definition().expect("tonal package builds"))
        .expect("tonal package registers");
    let diagnostics = compile(
        "use org.neume.tonal.western exposing [chord_symbol, plr, keyboard_voicing_plan]\n\
         plan = keyboard_voicing_plan([chord_symbol('C7') |> plr(generator=:parallel, spelling=:flats)])\n",
        &snapshot,
    )
    .expect_err("PLR must not silently discard the seventh");

    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code.as_ref() == "dsl.package-transform-rejected"),
        "diagnostics were {diagnostics:#?}"
    );
}
