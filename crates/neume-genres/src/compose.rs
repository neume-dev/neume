//! Genre composition by a default-mediated merge algebra.
//!
//! [`compose_genres`] takes a list of genre names and returns their
//! merged genre. The transitive `refines`-closure of every input is
//! flattened, deduplicated in encounter order, and merged left to
//! right; the result's per-axis features combine every contributor,
//! parameter-binding conflicts go through the registered policies,
//! and preferences and references concatenate with
//! order-preserving deduplication.
//!
//! Per-axis `Features` values are serialized with their
//! `Default::default()` value and merged recursively. On a
//! declared bounded fixed-shape feature carrier, the default
//! `take_right` policy is checked by
//! `neume_cat::laws::check_monoid_model`: the default value is a
//! two-sided identity and the merge is associative.
//! Equal operands are also idempotent. It is intentionally not
//! commutative because later refinements win scalar conflicts and
//! array order is retained. The check is limited to these
//! algebraic laws and does not cover arbitrary JSON values whose
//! types change at the same path.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use crate::conflict_policies::{PolicyError, apply_policy};
use crate::genre::{Genre, genre};

/// Errors raised during genre composition.
#[derive(Debug, thiserror::Error)]
pub enum ComposeError {
    /// `compose_genres` was called with no genre names.
    #[error("compose_genres requires at least one genre name")]
    Empty,
    /// A genre name (or one in a `refines` chain) is not registered.
    #[error("unknown genre `{0}`")]
    Unknown(String),
    /// A `refines` cycle was detected.
    #[error("genre refines-cycle including `{0}`")]
    RefinesCycle(String),
    /// A conflict policy refused to resolve, was unknown, or saw
    /// non-numeric inputs.
    #[error(transparent)]
    Policy(#[from] PolicyError),
    /// JSON serialisation around the merge machinery failed.
    #[error("genre merge serde error: {0}")]
    Serde(#[from] serde_json::Error),
}

/// Default-mediated merge over `(left, right, default)` JSON values.
///
/// - Equal sides keep that value.
/// - If `left` matches `default`, the result is `right` (and vice versa).
/// - Object-vs-object recurses key-by-key against the nested default.
/// - Array-vs-array concatenates with order-preserving dedup.
/// - Anything else is a scalar conflict; routed through `apply_policy`
///   (default `take_right`).
pub fn merge_value(
    left: &Value,
    right: &Value,
    default: &Value,
    policy: Option<&str>,
) -> Result<Value, ComposeError> {
    if left == right {
        return Ok(left.clone());
    }
    if left == default {
        return Ok(right.clone());
    }
    if right == default {
        return Ok(left.clone());
    }
    match (left, right) {
        (Value::Null, _) => Ok(right.clone()),
        (_, Value::Null) => Ok(left.clone()),
        (Value::Object(l), Value::Object(r)) => {
            let empty = Map::new();
            let d = if let Value::Object(dm) = default {
                dm
            } else {
                &empty
            };
            let mut merged = Map::new();
            let keys: BTreeSet<&String> = l.keys().chain(r.keys()).collect();
            for k in keys {
                let lv = l.get(k).cloned().unwrap_or(Value::Null);
                let rv = r.get(k).cloned().unwrap_or(Value::Null);
                let dv = d.get(k).cloned().unwrap_or(Value::Null);
                merged.insert(k.clone(), merge_value(&lv, &rv, &dv, policy)?);
            }
            Ok(Value::Object(merged))
        }
        (Value::Array(l), Value::Array(r)) => {
            let mut seen: Vec<Value> = Vec::with_capacity(l.len() + r.len());
            for v in l.iter().chain(r.iter()) {
                if !seen.contains(v) {
                    seen.push(v.clone());
                }
            }
            Ok(Value::Array(seen))
        }
        _ => match policy {
            None => Ok(right.clone()),
            Some(name) => Ok(apply_policy(name, left, right)?),
        },
    }
}

/// Merge two values of any `Default + serde`-derived type.
pub fn merge<T>(left: &T, right: &T, policy: Option<&str>) -> Result<T, ComposeError>
where
    T: Default + Serialize + DeserializeOwned,
{
    let l = serde_json::to_value(left)?;
    let r = serde_json::to_value(right)?;
    let d = serde_json::to_value(T::default())?;
    let merged = merge_value(&l, &r, &d, policy)?;
    Ok(serde_json::from_value(merged)?)
}

fn merge_optional<T>(
    left: Option<&T>,
    right: Option<&T>,
    policy: Option<&str>,
) -> Result<Option<T>, ComposeError>
where
    T: Clone + Default + Serialize + DeserializeOwned,
{
    match (left, right) {
        (None, None) => Ok(None),
        (Some(l), None) => Ok(Some(l.clone())),
        (None, Some(r)) => Ok(Some(r.clone())),
        (Some(l), Some(r)) => Ok(Some(merge(l, r, policy)?)),
    }
}

fn dedup_concat(left: &[String], right: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(left.len() + right.len());
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for v in left.iter().chain(right.iter()) {
        if seen.insert(v.as_str()) {
            out.push(v.clone());
        }
    }
    out
}

fn merge_bindings(
    left: &BTreeMap<String, Value>,
    right: &BTreeMap<String, Value>,
    policy: Option<&str>,
) -> Result<BTreeMap<String, Value>, ComposeError> {
    let mut out = left.clone();
    for (k, v) in right {
        match out.get(k) {
            Some(existing) if existing != v => {
                let resolved = match policy {
                    None => v.clone(),
                    Some(name) => apply_policy(name, existing, v)?,
                };
                out.insert(k.clone(), resolved);
            }
            _ => {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    Ok(out)
}

fn merge_generator_prefs(
    left: &HashMap<String, Vec<String>>,
    right: &HashMap<String, Vec<String>>,
) -> HashMap<String, Vec<String>> {
    let mut out = left.clone();
    for (role, gens) in right {
        let entry = out.entry(role.clone()).or_default();
        *entry = dedup_concat(entry, gens);
    }
    out
}

/// Merge two genres into one named result.
pub fn merge_genres(
    left: &Genre,
    right: &Genre,
    name: &str,
    policy: Option<&str>,
) -> Result<Genre, ComposeError> {
    Ok(Genre {
        name: name.to_owned(),
        description: merge(&left.description, &right.description, policy)?,
        pitch: merge_optional(left.pitch.as_ref(), right.pitch.as_ref(), policy)?,
        rhythm: merge_optional(left.rhythm.as_ref(), right.rhythm.as_ref(), policy)?,
        form: merge_optional(left.form.as_ref(), right.form.as_ref(), policy)?,
        motif: merge_optional(left.motif.as_ref(), right.motif.as_ref(), policy)?,
        interaction: merge_optional(
            left.interaction.as_ref(),
            right.interaction.as_ref(),
            policy,
        )?,
        timbre: merge_optional(left.timbre.as_ref(), right.timbre.as_ref(), policy)?,
        space: merge_optional(left.space.as_ref(), right.space.as_ref(), policy)?,
        control: merge_optional(left.control.as_ref(), right.control.as_ref(), policy)?,
        groove: merge_optional(left.groove.as_ref(), right.groove.as_ref(), policy)?,
        parameter_bindings: merge_bindings(
            &left.parameter_bindings,
            &right.parameter_bindings,
            policy,
        )?,
        pattern_preferences: dedup_concat(&left.pattern_preferences, &right.pattern_preferences),
        interaction_recipes: dedup_concat(&left.interaction_recipes, &right.interaction_recipes),
        generator_preferences: merge_generator_prefs(
            &left.generator_preferences,
            &right.generator_preferences,
        ),
        refines: dedup_concat(&left.refines, &right.refines),
        references: dedup_concat(&left.references, &right.references),
    })
}

fn flatten_refines_with<R>(
    name: &str,
    out: &mut Vec<String>,
    seen: &mut HashSet<String>,
    resolve: &R,
) -> Result<(), ComposeError>
where
    R: Fn(&str) -> Result<Option<Genre>, ComposeError>,
{
    if seen.contains(name) {
        return Err(ComposeError::RefinesCycle(name.to_owned()));
    }
    seen.insert(name.to_owned());
    let g = resolve(name)?.ok_or_else(|| ComposeError::Unknown(name.to_owned()))?;
    for parent in &g.refines {
        flatten_refines_with(parent, out, seen, resolve)?;
    }
    seen.remove(name);
    if !out.iter().any(|n| n == name) {
        out.push(name.to_owned());
    }
    Ok(())
}

/// Compose a chain of registered genres with the merge algebra.
///
/// `result_name = None` defaults the resulting genre's name to
/// `names.join(" + ")`. `policy = None` resolves scalar conflicts
/// by `take_right` (refinement-order semantics).
pub fn compose_genres(
    names: &[&str],
    result_name: Option<&str>,
    policy: Option<&str>,
) -> Result<Genre, ComposeError> {
    compose_genres_with_resolver(names, result_name, policy, |name| genre(name).cloned())
}

/// Compose genres through an owned lookup function.
///
/// This is the resolver-aware form of [`compose_genres`]. It keeps
/// refinement traversal independent of the built-in static registry,
/// allowing layered registries to participate without removing or
/// changing the stable static API.
pub fn compose_genres_with_resolver<R>(
    names: &[&str],
    result_name: Option<&str>,
    policy: Option<&str>,
    resolve: R,
) -> Result<Genre, ComposeError>
where
    R: Fn(&str) -> Option<Genre>,
{
    compose_genres_with_fallible_resolver(names, result_name, policy, |name| Ok(resolve(name)))
}

/// Compose genres through a fallible owned lookup function.
///
/// Unlike [`compose_genres_with_resolver`], this form preserves
/// errors raised while constructing a layered genre value.
pub fn compose_genres_with_fallible_resolver<R>(
    names: &[&str],
    result_name: Option<&str>,
    policy: Option<&str>,
    resolve: R,
) -> Result<Genre, ComposeError>
where
    R: Fn(&str) -> Result<Option<Genre>, ComposeError>,
{
    if names.is_empty() {
        return Err(ComposeError::Empty);
    }
    let mut chain: Vec<String> = Vec::new();
    for n in names {
        flatten_refines_with(n, &mut chain, &mut HashSet::new(), &resolve)?;
    }

    let composed_name = result_name.map_or_else(|| names.join(" + "), str::to_owned);

    let mut composed =
        resolve(&chain[0])?.ok_or_else(|| ComposeError::Unknown(chain[0].clone()))?;

    for n in chain.iter().skip(1) {
        let g = resolve(n)?.ok_or_else(|| ComposeError::Unknown(n.clone()))?;
        composed = merge_genres(&composed, &g, &composed_name, policy)?;
    }

    composed.name = composed_name;
    composed.refines = Vec::new();
    Ok(composed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genre::genre;
    use neume_cat::law_test::{ExpectedOutcome, LawTestCoverage, LawTestPlan, LawTestScope};
    use neume_cat::laws::check_monoid_model;
    use neume_cat::registration::StableKey;
    use neume_cat::theories::section_metadata;
    use neume_features::PitchFeatures;

    fn finite_pitch_feature_carrier() -> Vec<PitchFeatures> {
        let names = ["", "alpha", "beta"];
        let tag_lists: [Option<&[&str]>; 6] = [
            None,
            Some(&[]),
            Some(&["a"]),
            Some(&["b"]),
            Some(&["a", "b"]),
            Some(&["b", "a"]),
        ];
        let mut carrier = Vec::with_capacity(names.len() * tag_lists.len());
        for name in names {
            for tags in tag_lists {
                let mut feature = PitchFeatures {
                    name: name.to_owned(),
                    ..PitchFeatures::default()
                };
                if let Some(tags) = tags {
                    feature
                        .parameters
                        .insert("tags".to_owned(), serde_json::json!(tags));
                }
                carrier.push(feature);
            }
        }
        carrier
    }

    #[test]
    fn fixed_shape_merge_satisfies_monoid_laws_on_declared_bounded_carrier() {
        let carrier = finite_pitch_feature_carrier();
        let assignments = 2 * carrier.len() + carrier.len().pow(3);
        // SectionMetadata is the workspace's existing
        // noncommutative-monoid theory: its sort and operation names
        // are domain labels, while its equations are exactly the
        // two identity laws plus associativity required here.
        let mut plan = LawTestPlan::new();
        plan.check_algebraic_fallible(
            StableKey::new("genre_feature_merge").unwrap(),
            LawTestScope::bounded(
                StableKey::new("fixed_shape_pitch_features").unwrap(),
                "all 18 declared name/tag combinations; bounded relative to all PitchFeatures",
                carrier.len(),
                assignments,
            )
            .unwrap(),
            ExpectedOutcome::Pass,
            || {
                check_monoid_model(
                    "GenreFeatureMerge-finite",
                    &section_metadata::theory(),
                    section_metadata::METADATA,
                    section_metadata::EMPTY_OP,
                    section_metadata::MERGE_OP,
                    &carrier,
                    PitchFeatures::default(),
                    |left, right| {
                        merge(left, right, Some("take_right"))
                            .expect("take_right is total on the fixed-shape carrier")
                    },
                )
            },
        )
        .expect("check bounded feature model");
        let report = plan.finish().expect("nonempty law-test plan");

        assert_eq!(report.coverage(), LawTestCoverage::NonExhaustive);
        assert!(report.entries()[0].violations.is_empty());
        for feature in &carrier {
            assert_eq!(
                merge(feature, feature, Some("take_right")).unwrap(),
                *feature,
                "merge must be idempotent"
            );
        }
    }

    #[test]
    fn law_harness_rejects_a_deliberately_nonassociative_merge() {
        let carrier = [0_i64, 1, 2];
        let broken_merge = |left: &i64, right: &i64| {
            if *left == 0 {
                *right
            } else if *right == 0 {
                *left
            } else {
                match (*left, *right) {
                    (1, 1) | (1, 2) => 0,
                    (2, 1) => 2,
                    (2, 2) => 1,
                    _ => unreachable!("carrier contains only 0, 1, and 2"),
                }
            }
        };
        let mut plan = LawTestPlan::new();
        plan.check_algebraic_fallible(
            StableKey::new("deliberately_broken_merge").unwrap(),
            LawTestScope::complete_finite(
                StableKey::new("three_element_carrier").unwrap(),
                carrier.len(),
                2 * carrier.len() + carrier.len().pow(3),
            )
            .unwrap(),
            ExpectedOutcome::Violation,
            || {
                check_monoid_model(
                    "DeliberatelyBrokenMerge",
                    &section_metadata::theory(),
                    section_metadata::METADATA,
                    section_metadata::EMPTY_OP,
                    section_metadata::MERGE_OP,
                    &carrier,
                    0,
                    broken_merge,
                )
            },
        )
        .expect("the harness must observe the deliberate violation");
        let report = plan.finish().expect("nonempty law-test plan");
        let violations = &report.entries()[0].violations;

        assert_eq!(report.coverage(), LawTestCoverage::ExhaustiveCompleteFinite);
        assert!(
            violations
                .iter()
                .any(|violation| violation.law.as_str() == "associativity"),
            "expected an associativity witness, got {violations:#?}"
        );
    }

    #[test]
    fn merge_value_takes_non_default_side() {
        let l = serde_json::json!(0);
        let r = serde_json::json!(7);
        let d = serde_json::json!(0);
        assert_eq!(merge_value(&l, &r, &d, None).unwrap(), r);
    }

    #[test]
    fn merge_value_dedup_concats_arrays() {
        let l = serde_json::json!(["a", "b"]);
        let r = serde_json::json!(["b", "c"]);
        let d = serde_json::json!([]);
        assert_eq!(
            merge_value(&l, &r, &d, None).unwrap(),
            serde_json::json!(["a", "b", "c"])
        );
    }

    #[test]
    fn merge_value_take_right_on_scalar_conflict() {
        let l = serde_json::json!(1);
        let r = serde_json::json!(2);
        let d = serde_json::json!(0);
        assert_eq!(merge_value(&l, &r, &d, None).unwrap(), r);
    }

    #[test]
    fn compose_single_genre_returns_clone_renamed() {
        let g = compose_genres(&["western_12tet"], None, None).unwrap();
        assert_eq!(g.name, "western_12tet");
        assert_eq!(g.pitch.as_ref().unwrap().name, "12tet");
    }

    #[test]
    fn compose_unknown_genre_errors() {
        let err = compose_genres(&["does-not-exist"], None, None).unwrap_err();
        assert!(matches!(err, ComposeError::Unknown(_)));
    }

    #[test]
    fn ambient_techno_merge_inherits_both_parents() {
        let g = compose_genres(&["ambient_techno"], None, None).unwrap();
        // From `ambient`:
        assert_eq!(g.form.as_ref().unwrap().name, "sectional_ambient");
        assert!(g.groove.is_some());
        // From `techno`:
        assert_eq!(g.rhythm.as_ref().unwrap().name, "western_44");
        assert!(
            g.interaction_recipes
                .iter()
                .any(|s| s == "kick_bass_pocket")
        );
        // The synthetic refines list is flattened.
        assert!(g.refines.is_empty());
    }

    #[test]
    fn compose_with_explicit_name_uses_it() {
        let g = compose_genres(
            &["western_12tet", "ambient"],
            Some("western_12tet_ambient"),
            None,
        )
        .unwrap();
        assert_eq!(g.name, "western_12tet_ambient");
        assert_eq!(g.pitch.as_ref().unwrap().name, "12tet");
        assert_eq!(g.form.as_ref().unwrap().name, "sectional_ambient");
    }

    #[test]
    fn refines_cycle_detection_does_not_trip_on_normal_chain() {
        // Built-in registry has no cycles; ambient_techno is the
        // canonical multi-parent case.
        let g = genre("ambient_techno").unwrap();
        assert_eq!(g.refines, vec!["ambient".to_string(), "techno".to_string()]);
    }

    #[test]
    fn parameter_bindings_merge_with_take_right_default() {
        let g = compose_genres(&["coleman_axis", "techno"], None, None).unwrap();
        // coleman_axis sets project.coleman_axis_enabled: true; techno
        // doesn't touch it.
        assert_eq!(
            g.parameter_bindings
                .get("project.coleman_axis_enabled")
                .and_then(serde_json::Value::as_bool),
            Some(true)
        );
    }
}
