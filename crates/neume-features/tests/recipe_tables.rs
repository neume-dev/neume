//! Table-driven coverage for every axis's recipe registry.
//!
//! For each of the nine axes (pitch, rhythm, form, motif, interaction,
//! timbre, space, control, groove) we verify:
//!
//! 1. The registry is non-empty and every registered key is unique.
//! 2. Every registered key resolves via the axis lookup function and
//!    the resolved features carry a `name` field matching the key.
//! 3. One representative recipe per axis has its documented dimension
//!    values asserted to lock in the numerical contract.
//!
//! The recipe data lives in `neume-genres`, which depends on
//! `neume-features` for the feature struct definitions. This file
//! sits in `neume-features/tests/` and reaches across via a
//! dev-dependency on `neume-genres`; Cargo permits this because
//! `dev-dependencies` are not part of the normal dependency graph.

use std::collections::HashSet;

use neume_features::{IntervalGroupKind, RoleAsymmetry, SynthesisMethod};
use neume_genres::{
    CONTROL_RECIPES, FORM_RECIPES, GROOVE_RECIPES, INTERACTION_RECIPES, MOTIF_RECIPES,
    PITCH_RECIPES, RHYTHM_RECIPES, SPACE_RECIPES, TIMBRE_RECIPES, control_recipe, form_recipe,
    groove_recipe, interaction_recipe, motif_recipe, pitch_recipe, rhythm_recipe, space_recipe,
    timbre_recipe,
};

/// Each tuple is (axis_label, keys_iter, name_field_lookup).
///
/// Returning a closure for the per-axis lookup keeps the rest of the
/// driver generic over the nine different feature types.
fn check_axis_enumeration_and_lookup<'a, I, F>(
    axis: &str,
    keys: I,
    has_recipe_with_matching_name: F,
) where
    I: IntoIterator<Item = &'a &'static str>,
    F: Fn(&str) -> Option<String>,
{
    let collected: Vec<&str> = keys.into_iter().copied().collect();
    assert!(
        !collected.is_empty(),
        "{axis} registry must contain at least one recipe"
    );

    let unique: HashSet<&str> = collected.iter().copied().collect();
    assert_eq!(
        unique.len(),
        collected.len(),
        "{axis} registry contains a duplicate key"
    );

    for k in &collected {
        let resolved_name = has_recipe_with_matching_name(k)
            .unwrap_or_else(|| panic!("{axis}::recipe({k:?}) returned None"));
        assert_eq!(
            resolved_name, *k,
            "{axis}::recipe({k:?}).name should match the registry key"
        );
    }
}

#[test]
fn pitch_axis_enumeration_and_lookup_round_trip() {
    check_axis_enumeration_and_lookup("pitch", PITCH_RECIPES.keys(), |n| {
        pitch_recipe(n).map(|r| r.name.clone())
    });
}

#[test]
fn rhythm_axis_enumeration_and_lookup_round_trip() {
    check_axis_enumeration_and_lookup("rhythm", RHYTHM_RECIPES.keys(), |n| {
        rhythm_recipe(n).map(|r| r.name.clone())
    });
}

#[test]
fn form_axis_enumeration_and_lookup_round_trip() {
    check_axis_enumeration_and_lookup("form", FORM_RECIPES.keys(), |n| {
        form_recipe(n).map(|r| r.name.clone())
    });
}

#[test]
fn motif_axis_enumeration_and_lookup_round_trip() {
    check_axis_enumeration_and_lookup("motif", MOTIF_RECIPES.keys(), |n| {
        motif_recipe(n).map(|r| r.name.clone())
    });
}

#[test]
fn interaction_axis_enumeration_and_lookup_round_trip() {
    check_axis_enumeration_and_lookup("interaction", INTERACTION_RECIPES.keys(), |n| {
        interaction_recipe(n).map(|r| r.name.clone())
    });
}

#[test]
fn timbre_axis_enumeration_and_lookup_round_trip() {
    check_axis_enumeration_and_lookup("timbre", TIMBRE_RECIPES.keys(), |n| {
        timbre_recipe(n).map(|r| r.name.clone())
    });
}

#[test]
fn space_axis_enumeration_and_lookup_round_trip() {
    check_axis_enumeration_and_lookup("space", SPACE_RECIPES.keys(), |n| {
        space_recipe(n).map(|r| r.name.clone())
    });
}

#[test]
fn control_axis_enumeration_and_lookup_round_trip() {
    check_axis_enumeration_and_lookup("control", CONTROL_RECIPES.keys(), |n| {
        control_recipe(n).map(|r| r.name.clone())
    });
}

#[test]
fn groove_axis_enumeration_and_lookup_round_trip() {
    check_axis_enumeration_and_lookup("groove", GROOVE_RECIPES.keys(), |n| {
        groove_recipe(n).map(|r| r.name.clone())
    });
}

// Lookup of an unregistered key returns `None` for every axis. ------

#[test]
fn unknown_keys_return_none_for_every_axis() {
    assert!(pitch_recipe("__no_such_recipe__").is_none());
    assert!(rhythm_recipe("__no_such_recipe__").is_none());
    assert!(form_recipe("__no_such_recipe__").is_none());
    assert!(motif_recipe("__no_such_recipe__").is_none());
    assert!(interaction_recipe("__no_such_recipe__").is_none());
    assert!(timbre_recipe("__no_such_recipe__").is_none());
    assert!(space_recipe("__no_such_recipe__").is_none());
    assert!(control_recipe("__no_such_recipe__").is_none());
    assert!(groove_recipe("__no_such_recipe__").is_none());
}

// Locked dimension contracts for one representative recipe per axis. -

#[test]
fn pitch_dimensions_locked_for_12tet() {
    let p = pitch_recipe("12tet").expect("12tet must be registered");
    assert_eq!(p.name, "12tet");
    assert!(p.octave_equivalence);
    assert_eq!(p.cents_per_step, Some(100.0));
    assert_eq!(p.pc_modulus, Some(12));
    assert!(p.has_pitch_content);
    assert!(!p.is_microtonal);
    assert!(!p.is_just);
}

#[test]
fn rhythm_dimensions_locked_for_son_clave_3_2() {
    let r = rhythm_recipe("son_clave_3_2").expect("son_clave_3_2 must be registered");
    assert_eq!(r.name, "son_clave_3_2");
    assert_eq!(r.accent_pattern.len(), 5);
    assert_eq!(r.cycle_length, Some(16));
}

#[test]
fn form_dimensions_locked_for_sonata() {
    let f = form_recipe("sonata").expect("sonata must be registered");
    assert_eq!(f.name, "sonata");
    assert!(f.has_explicit_introduction);
    assert!(f.has_explicit_coda);
    assert!(f.is_hierarchical);
}

#[test]
fn motif_dimensions_locked_for_atonal_set_class() {
    let m = motif_recipe("atonal_set_class").expect("atonal_set_class must be registered");
    assert_eq!(m.name, "atonal_set_class");
    assert_eq!(
        m.transformation_algebra.generators,
        vec!["T".to_string(), "I".to_string(), "M5".to_string()]
    );
    assert_eq!(
        m.parameters
            .get("modulus")
            .and_then(serde_json::Value::as_i64),
        Some(12)
    );
}

#[test]
fn interaction_dimensions_locked_for_call_response() {
    let i = interaction_recipe("call_response").expect("call_response must be registered");
    assert_eq!(i.name, "call_response");
    assert_eq!(i.role_asymmetry, RoleAsymmetry::LeadFollow);
}

#[test]
fn timbre_dimensions_locked_for_tb_303_acid() {
    let t = timbre_recipe("tb_303_acid").expect("tb_303_acid must be registered");
    assert_eq!(t.name, "tb_303_acid");
    assert_eq!(t.synthesis_method, SynthesisMethod::Subtractive);
    assert!(t.is_pitched);
}

#[test]
fn space_dimensions_locked_for_ambisonic_third_order() {
    let s =
        space_recipe("ambisonic_third_order").expect("ambisonic_third_order must be registered");
    assert_eq!(s.name, "ambisonic_third_order");
    assert_eq!(s.channel_count, Some(16));
    assert!(s.has_height);
    assert_eq!(
        s.parameters
            .get("order")
            .and_then(serde_json::Value::as_i64),
        Some(3)
    );
}

#[test]
fn control_dimensions_locked_for_lfo_sine() {
    let c = control_recipe("lfo_sine").expect("lfo_sine must be registered");
    assert_eq!(c.name, "lfo_sine");
    assert!(c.is_periodic);
    assert_eq!(c.period_seconds, Some(1.0));
}

#[test]
fn groove_dimensions_locked_for_swing() {
    let g = groove_recipe("swing").expect("swing must be registered");
    assert_eq!(g.name, "swing");
    assert_eq!(g.swing_ratio, Some(0.67));
    assert!(g.has_swing);
}

// Silence the unused-import warning if a re-export becomes a no-op. -

#[allow(dead_code)]
const _UNUSED_INTERVAL_GROUP_KIND: Option<IntervalGroupKind> = None;
