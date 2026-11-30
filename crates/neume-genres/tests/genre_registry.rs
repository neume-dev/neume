//! Integration coverage for layered genre-pack loading.

use std::path::PathBuf;

use neume_genres::{ComposeError, GenreRegistry, PackError, PolicyError, genre, register_policy};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[allow(clippy::unnecessary_wraps)]
fn test_take_right(_left: &Value, right: &Value) -> Result<Value, PolicyError> {
    Ok(right.clone())
}

fn test_reject(left: &Value, right: &Value) -> Result<Value, PolicyError> {
    Err(PolicyError::Refused {
        left: left.clone(),
        right: right.clone(),
    })
}

#[test]
fn genre_registry_builtin_is_static_registry_identity() {
    let registry = GenreRegistry::builtin();
    assert_eq!(
        registry.resolve("western_12tet").as_ref(),
        genre("western_12tet")
    );
}

#[test]
fn genre_registry_loads_scoped_pack_and_reports_digest() {
    let mut registry = GenreRegistry::builtin();
    let report = registry.load_pack(&fixture("house.toml"), None).unwrap();

    assert!(registry.resolve("microhouse_local").is_some());
    assert!(genre("microhouse_local").is_none());
    assert_eq!(report.added, ["microhouse_local"]);
    assert_eq!(report.merged, ["western_12tet"]);
    let expected_digest: [u8; 32] =
        Sha256::digest(std::fs::read(fixture("house.toml")).unwrap()).into();
    assert_eq!(report.digest, expected_digest);
    assert_eq!(registry.layers().last().unwrap().digest, report.digest);
}

#[test]
fn pack_merge_policy_selects_expected_scalar() {
    let builtin_description = genre("western_12tet").unwrap().description.clone();

    let mut take_right = GenreRegistry::builtin();
    take_right
        .load_pack(&fixture("house.toml"), Some("take_right"))
        .unwrap();
    assert_eq!(
        take_right.resolve("western_12tet").unwrap().description,
        "Local twelve-tone house policy."
    );

    let mut take_left = GenreRegistry::builtin();
    take_left
        .load_pack(&fixture("house.toml"), Some("take_left"))
        .unwrap();
    assert_eq!(
        take_left.resolve("western_12tet").unwrap().description,
        builtin_description
    );
}

#[test]
fn pack_refines_closure_crosses_builtin_layer() {
    let mut registry = GenreRegistry::builtin();
    registry.load_pack(&fixture("house.toml"), None).unwrap();

    let raw = registry.resolve("microhouse_local").unwrap();
    assert_eq!(raw.refines, ["house"]);

    let composed = registry.compose(&["microhouse_local"], None, None).unwrap();
    assert!(composed.rhythm.is_some());
    assert!(composed.groove.is_some());
    assert!(composed.refines.is_empty());
}

#[test]
fn pack_refines_closure_rejects_unknown_target_and_cycle() {
    let temporary =
        std::env::temp_dir().join(format!("neume-genres-invalid-pack-{}", std::process::id()));
    std::fs::create_dir_all(&temporary).unwrap();

    let unknown = temporary.join("unknown.toml");
    std::fs::write(
        &unknown,
        "[[genre]]\nname = \"local\"\nrefines = [\"missing_parent\"]\n",
    )
    .unwrap();
    let mut registry = GenreRegistry::builtin();
    let error = registry.load_pack(&unknown, None).unwrap_err();
    assert!(matches!(
        error,
        PackError::UnresolvedRefines { target, .. } if target == "missing_parent"
    ));

    let cycle = temporary.join("cycle.toml");
    std::fs::write(
        &cycle,
        concat!(
            "[[genre]]\nname = \"cycle_a\"\nrefines = [\"cycle_b\"]\n",
            "[[genre]]\nname = \"cycle_b\"\nrefines = [\"cycle_a\"]\n",
        ),
    )
    .unwrap();
    let error = registry.load_pack(&cycle, None).unwrap_err();
    assert!(matches!(
        error,
        PackError::Compose(ComposeError::RefinesCycle(_))
    ));

    let _ = std::fs::remove_file(unknown);
    let _ = std::fs::remove_file(cycle);
    let _ = std::fs::remove_dir(temporary);
}

#[test]
fn policy_errors_propagate_through_load_and_try_resolve() {
    let temporary =
        std::env::temp_dir().join(format!("neume-genres-policy-pack-{}", std::process::id()));
    std::fs::create_dir_all(&temporary).unwrap();
    let conflict = temporary.join("conflict.toml");
    std::fs::write(
        &conflict,
        concat!(
            "[[genre]]\n",
            "name = \"western_12tet\"\n",
            "description = \"conflicting description\"\n",
        ),
    )
    .unwrap();

    let mut registry = GenreRegistry::builtin();
    let error = registry.load_pack(&conflict, Some("error")).unwrap_err();
    assert!(matches!(error, PackError::Compose(ComposeError::Policy(_))));
    assert_eq!(
        registry.try_resolve("western_12tet").unwrap().as_ref(),
        genre("western_12tet")
    );
    assert_eq!(registry.layers().len(), 1);

    register_policy(
        "genre_registry_test_policy",
        "test resolver",
        "\\a -> \\b -> b",
        test_take_right,
    );
    registry
        .load_pack(&conflict, Some("genre_registry_test_policy"))
        .unwrap();
    register_policy(
        "genre_registry_test_policy",
        "test rejection",
        "\\a -> \\b -> error \"conflict\"",
        test_reject,
    );
    assert!(matches!(
        registry.try_resolve("western_12tet"),
        Err(ComposeError::Policy(_))
    ));
    assert!(matches!(
        registry.compose(&["western_12tet"], None, None),
        Err(ComposeError::Policy(_))
    ));

    let _ = std::fs::remove_file(conflict);
    let _ = std::fs::remove_dir(temporary);
}

#[test]
fn pack_local_recipes_load_and_fold_by_layer_policy() {
    let mut registry = GenreRegistry::builtin();
    registry
        .load_pack(&fixture("recipes-base.toml"), None)
        .unwrap();
    let base = registry.groove_recipe("local_shuffle").unwrap().unwrap();
    assert_eq!(base.swing_ratio, Some(0.6));
    assert_eq!(base.notes, "base recipe");

    registry
        .load_pack(&fixture("recipes-overlay.toml"), None)
        .unwrap();
    let merged = registry.groove_recipe("local_shuffle").unwrap().unwrap();
    assert_eq!(merged.swing_ratio, Some(0.75));
    assert_eq!(merged.notes, "overlay recipe");
}
