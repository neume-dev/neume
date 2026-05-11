//! Integration tests: load real legacy TOML profile fixtures.

use neume_devices::{
    clear_registry, compose_profile, compose_profiles, list_devices, profile_from_toml,
    register_device, resolve_capabilities, test_lock,
};

const GENERIC: &str = include_str!("data/generic.toml");
const DIGITAKT: &str = include_str!("data/digitakt_ii.toml");
const MODERN: &str = include_str!("data/_modern_workflow.toml");
const LAUNCHPAD: &str = include_str!("data/launchpad_pro_mk3.toml");
const NOVATION_BASE: &str = include_str!("data/_base.toml");
const ELEKTRON_BASE: &str = include_str!("data/elektron_base.toml");

#[test]
fn generic_profile_round_trips_through_serde() {
    let p = profile_from_toml("generic", GENERIC).unwrap();
    assert_eq!(p.name, "generic");
    assert_eq!(p.identity.vendor_name, "Generic");
}

#[test]
fn digitakt_profile_carries_full_cc_table() {
    let p = profile_from_toml("elektron/digitakt_ii", DIGITAKT).unwrap();
    assert_eq!(p.identity.vendor_name, "Elektron");
    assert_eq!(p.identity.model_name, "Digitakt II");
    assert_eq!(p.identity.vendor_id, 0x1935);
    assert!(p.identity.product_ids.contains(&0x2f));
    assert_eq!(p.refines, vec!["elektron/_modern_workflow".to_string()]);
    let caps = &p.capabilities[0];
    assert!(caps.cc.iter().any(|m| m.param == "trig_trig_note"));
}

#[test]
fn modern_workflow_base_has_channel_layout() {
    let p = profile_from_toml("elektron/_modern_workflow", MODERN).unwrap();
    assert!(p.channel_layout.is_some());
}

#[test]
fn compose_digitakt_with_modern_workflow_inherits_layout() {
    let leaf = profile_from_toml("elektron/digitakt_ii", DIGITAKT).unwrap();
    let base = profile_from_toml("elektron/_modern_workflow", MODERN).unwrap();
    let composed = compose_profiles(&base, &leaf, "digitakt_ii_resolved", None).unwrap();
    assert_eq!(composed.name, "digitakt_ii_resolved");
    // Refines list is flattened on compose.
    assert!(composed.refines.is_empty());
    // Identity from the leaf survives.
    assert_eq!(composed.identity.model_name, "Digitakt II");
    // The base's channel_layout survives (leaf doesn't override).
    assert!(composed.channel_layout.is_some());
}

#[test]
fn launchpad_pro_carries_led_palette() {
    let p = profile_from_toml("novation/launchpad_pro_mk3", LAUNCHPAD).unwrap();
    let palette = p
        .led_palette
        .expect("launchpad pro mk3 must have led palette");
    assert_eq!(palette.grid_width, 8);
    assert_eq!(palette.grid_height, 8);
    assert!(!palette.sysex_header.is_empty());
}

#[test]
fn novation_base_loads_cleanly() {
    let p = profile_from_toml("novation/_base", NOVATION_BASE).unwrap();
    assert_eq!(p.identity.vendor_name, "Novation");
}

#[test]
fn registry_compose_walks_real_legacy_refines_chain() {
    let _g = test_lock();
    clear_registry();
    register_device(profile_from_toml("elektron/_base", ELEKTRON_BASE).unwrap());
    register_device(profile_from_toml("elektron/_modern_workflow", MODERN).unwrap());
    register_device(profile_from_toml("elektron/digitakt_ii", DIGITAKT).unwrap());

    let listed = list_devices();
    assert!(listed.contains(&"elektron/_modern_workflow".to_string()));
    assert!(listed.contains(&"elektron/digitakt_ii".to_string()));

    let composed = compose_profile("elektron/digitakt_ii").unwrap();
    assert_eq!(composed.name, "elektron/digitakt_ii");
    assert!(composed.refines.is_empty());
    assert_eq!(composed.identity.model_name, "Digitakt II");
    // channel_layout flowed in from elektron/_modern_workflow.
    assert!(composed.channel_layout.is_some());
}

#[test]
fn resolve_capabilities_picks_unbounded_band_for_any_firmware() {
    let p = profile_from_toml("elektron/digitakt_ii", DIGITAKT).unwrap();
    let resolved = resolve_capabilities(&p.capabilities, [9, 9, 9, 9])
        .expect("digitakt_ii must resolve at any firmware");
    assert!(!resolved.cc.is_empty());
}
