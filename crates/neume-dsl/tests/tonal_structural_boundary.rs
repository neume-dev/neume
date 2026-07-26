//! End-to-end proof that typed tonal structure reaches generic scheduling.

use std::collections::BTreeSet;
use std::path::PathBuf;

use neume_dsl::{ScheduleError, compile, parse, schedule};
use neume_package::{PackageRegistry, RegistryId};
use neume_tonal::{VoicingTexture, decode_keyboard_voicing_plan, tonal_package_definition};

#[path = "support/tonal_boundary.rs"]
mod tonal_boundary;

fn source() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/gis_walk.neu");
    std::fs::read_to_string(path).expect("GIS example is readable")
}

#[test]
fn typed_plr_path_uses_global_voicing_and_retains_every_plan() {
    let program = parse(&source()).expect("GIS example parses");
    let schedule = tonal_boundary::schedule(&program).expect("typed tonal boundary schedules");
    let materialization = schedule
        .materializations
        .get("keyboard_plan")
        .expect("typed PLR binding is retained");

    assert_eq!(materialization.segments().len(), 4);
    assert_eq!(
        materialization
            .segments()
            .iter()
            .map(|segment| segment.offset_ticks())
            .collect::<Vec<_>>(),
        [0, 1_920, 3_840, 5_760]
    );
    assert!(
        materialization
            .segments()
            .iter()
            .all(|segment| segment.plan().provenance().len() == 4)
    );

    let pads = &schedule.voices["pads"];
    assert_eq!(pads.len(), 16);
    assert_eq!(
        pads.events()
            .iter()
            .map(neume_core::MidiEvent::channel)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([0])
    );
    assert_eq!(pads.duration_ticks(), 7_680);
}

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

#[test]
fn one_plr_structure_targets_another_voicing_policy_without_scheduler_changes() {
    let program = parse(
        "@bars 4\n\
         use org.neume.tonal.western exposing [chord_symbol, plr, keyboard_voicing_plan]\n\
         bus synth : synth 'default'\n\
         keyboard_plan = keyboard_voicing_plan([chord_symbol('C'), chord_symbol('C') |> plr(generator=:parallel, spelling=:flats), chord_symbol('C') |> plr(generator=:parallel, spelling=:flats) |> plr(generator=:leading_tone_exchange, spelling=:flats), chord_symbol('C') |> plr(generator=:parallel, spelling=:flats) |> plr(generator=:leading_tone_exchange, spelling=:flats) |> plr(generator=:relative, spelling=:flats)], texture=:shell, low=40, high=76, voices=3, doubling=:none, maximum_candidates=16)\n\
         voice pads on synth = keyboard_plan\n",
    )
    .expect("alternate typed PLR policy parses");
    let schedule =
        tonal_boundary::schedule(&program).expect("alternate registered voicing policy schedules");

    assert_eq!(
        schedule.materializations["keyboard_plan"].segments().len(),
        4
    );
    assert_eq!(schedule.voices["pads"].len(), 12);
    assert_eq!(schedule.voices["pads"].duration_ticks(), 7_680);
}
