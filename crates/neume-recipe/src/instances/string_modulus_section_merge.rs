//! A non-trivial string-modulus bundle-section merge.
//! `Bundle = (RecipeName, Modulus)`.
//!
//! Models the simplest real bundle-section merge over neume Genre: a pitch recipe is
//! a string name (`"12tet"`, `"sruti_22"`, etc.); the bundle is the
//! name plus the resolved cyclic-group modulus (`12`, `22`, ...). The lift
//! is a pure function on names; the projection is the first projection; the
//! merge on Genres is lex-max on names; the merge on Bundles must be
//! consistent with the Genre merge under `lift`.
//!
//! For `check_model` to certify `merge_preservation` universally, the
//! bundle merge *must* be defined as
//!
//! ```text
//! merge_bundle((n1, _), (n2, _)) = lift(merge_genre(n1, n2))
//! ```
//!
//! In this instance, bundle identity is determined by the projected recipe
//! name and its registered modulus. The complete registered carriers are
//! closed under both merges because lexicographic maximum selects an existing
//! recipe name.

use crate::laws::BundleSectionMerge;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The registry of recipe-name → modulus. In the real bundle-section merge this
/// comes from `neume-cat::instances::{TwelveTet, ...}`; here we hard-code
/// a small table for `check_model` purposes.
fn registry() -> &'static HashMap<&'static str, u32> {
    static REG: OnceLock<HashMap<&'static str, u32>> = OnceLock::new();
    REG.get_or_init(|| {
        let mut m = HashMap::new();
        m.insert("12tet", 12);
        m.insert("19edo", 19);
        m.insert("22edo", 22);
        m.insert("24edo", 24);
        m
    })
}

/// Recipe name (the `Genre` carrier).
pub type RecipeName = String;

/// (name, modulus) pair (the `Bundle` carrier).
pub type ResolvedRecipe = (String, u32);

/// Marker type for the string-modulus bundle-section merge.
#[derive(Debug, Default, Clone, Copy)]
pub struct StringModulusSectionMerge;

impl BundleSectionMerge for StringModulusSectionMerge {
    type Genre = RecipeName;
    type Bundle = ResolvedRecipe;
    type LiftError = std::convert::Infallible;

    fn genre_to_value(g: &Self::Genre) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Str(g.clone())
    }

    fn genre_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Genre, String> {
        match v {
            panproto_gat::ModelValue::Str(s) => Ok(s.clone()),
            other => Err(format!("RecipeName: expected Str, got {other:?}")),
        }
    }

    fn bundle_to_value(b: &Self::Bundle) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::List(vec![
            panproto_gat::ModelValue::Str(b.0.clone()),
            panproto_gat::ModelValue::Int(i64::from(b.1)),
        ])
    }

    fn bundle_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Bundle, String> {
        match v {
            panproto_gat::ModelValue::List(items) if items.len() == 2 => {
                let name = match &items[0] {
                    panproto_gat::ModelValue::Str(s) => s.clone(),
                    other => {
                        return Err(format!("ResolvedRecipe.name: expected Str, got {other:?}"));
                    }
                };
                let modulus = match &items[1] {
                    panproto_gat::ModelValue::Int(n) => u32::try_from(*n)
                        .map_err(|_| format!("ResolvedRecipe.modulus: {n} negative"))?,
                    other => {
                        return Err(format!(
                            "ResolvedRecipe.modulus: expected Int, got {other:?}"
                        ));
                    }
                };
                Ok((name, modulus))
            }
            other => Err(format!(
                "ResolvedRecipe: expected List of length 2, got {other:?}"
            )),
        }
    }

    /// Lift looks up the modulus in the registry. Names absent from the
    /// registry get modulus 0 (a sentinel that the carrier guards against
    /// by only including registered names).
    fn lift(g: &Self::Genre) -> Result<Self::Bundle, Self::LiftError> {
        let modulus = registry().get(g.as_str()).copied().unwrap_or(0);
        Ok((g.clone(), modulus))
    }

    fn project(b: &Self::Bundle) -> Self::Genre {
        b.0.clone()
    }

    /// Genre merge: lexicographic maximum on recipe names.
    fn merge_genre(a: &Self::Genre, b: &Self::Genre) -> Self::Genre {
        if a >= b { a.clone() } else { b.clone() }
    }

    /// Bundle merge: re-lift after Genre merge. This is the unique
    /// definition that satisfies `merge_preservation`; any other choice
    /// (e.g. componentwise max on the i64 modulus) violates the axiom
    /// whenever the picked Genre's registered modulus differs from
    /// `max(m1, m2)`.
    fn merge_bundle(a: &Self::Bundle, b: &Self::Bundle) -> Self::Bundle {
        Self::lift(&Self::merge_genre(&a.0, &b.0)).unwrap()
    }
}

/// All registered recipe names: the closed Genre carrier for `check_model`.
#[must_use]
pub fn registered_names() -> Vec<RecipeName> {
    let mut names: Vec<String> = registry().keys().map(|s| (*s).to_owned()).collect();
    names.sort();
    names
}

/// The corresponding `Bundle` carrier: every registered name's lift.
#[must_use]
pub fn registered_bundles() -> Vec<ResolvedRecipe> {
    registered_names()
        .into_iter()
        .map(|n| {
            let m = registry().get(n.as_str()).copied().unwrap_or(0);
            (n, m)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lift_returns_known_modulus() {
        assert_eq!(
            StringModulusSectionMerge::lift(&"12tet".into()).unwrap().1,
            12
        );
        assert_eq!(
            StringModulusSectionMerge::lift(&"sruti_22".into())
                .unwrap()
                .1,
            0
        ); // unregistered
        assert_eq!(
            StringModulusSectionMerge::lift(&"22edo".into()).unwrap().1,
            22
        );
    }

    #[test]
    fn section_retraction_holds_on_registered_names() {
        for name in registered_names() {
            let bundle = StringModulusSectionMerge::lift(&name).unwrap();
            assert_eq!(StringModulusSectionMerge::project(&bundle), name);
        }
    }

    #[test]
    fn merge_bundle_is_lift_of_merged_genre() {
        for n1 in registered_names() {
            for n2 in registered_names() {
                let b1 = StringModulusSectionMerge::lift(&n1).unwrap();
                let b2 = StringModulusSectionMerge::lift(&n2).unwrap();
                let lhs = StringModulusSectionMerge::merge_bundle(&b1, &b2);
                let rhs = StringModulusSectionMerge::lift(&StringModulusSectionMerge::merge_genre(
                    &n1, &n2,
                ))
                .unwrap();
                assert_eq!(lhs, rhs);
            }
        }
    }
}
