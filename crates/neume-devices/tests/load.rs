//! Integration tests: load real TOML profile fixtures.

use neume_devices::{
    DeviceDescriptors, DeviceRegistry, compose_profiles, profile_from_toml, resolve_capabilities,
    resolve_profile,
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
fn registry_compose_walks_three_level_refines_chain() {
    let mut registry = DeviceRegistry::new();
    registry.register(profile_from_toml("elektron/_base", ELEKTRON_BASE).unwrap());
    registry.register(profile_from_toml("elektron/_modern_workflow", MODERN).unwrap());
    registry.register(profile_from_toml("elektron/digitakt_ii", DIGITAKT).unwrap());

    let listed = registry.names();
    assert!(listed.contains(&"elektron/_modern_workflow".to_string()));
    assert!(listed.contains(&"elektron/digitakt_ii".to_string()));

    let composed = registry.compose("elektron/digitakt_ii").unwrap();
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

#[test]
fn embedded_reference_profiles_resolve_their_midi_ports_and_control_numbers() {
    let fixtures = [
        (
            "arduino/leonardo",
            include_str!("../../../examples/integrations/arduino/devices/arduino/leonardo.toml"),
            "Arduino Leonardo MIDI",
            "duplex",
            &[74, 71, 80][..],
        ),
        (
            "electrosmith/seed_midi",
            include_str!(
                "../../../examples/integrations/daisy/devices/electrosmith/seed_midi.toml"
            ),
            "Daisy Seed MIDI 1",
            "out",
            &[74][..],
        ),
    ];
    let mut registry = DeviceRegistry::new();
    for (name, toml, _, _, _) in fixtures {
        registry.register(profile_from_toml(name, toml).unwrap());
    }
    for (name, _, port_name, direction, controllers) in fixtures {
        let profile = resolve_profile(
            &registry,
            &DeviceDescriptors {
                port_name: Some(port_name),
                udi_reply: None,
                vid_pid: None,
            },
        );
        assert_eq!(profile.name, name);
        assert_eq!(profile.ports.role[0].direction, direction);
        let capabilities = resolve_capabilities(&profile.capabilities, [0, 1, 0, 0]).unwrap();
        assert!(
            capabilities
                .cc
                .iter()
                .map(|entry| entry.cc)
                .eq(controllers.iter().copied().map(Some))
        );
    }
}
