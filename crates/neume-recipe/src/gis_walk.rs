//! Recipe resolution for type-erased stochastic GIS walks.
//!
//! `neume-stoch` owns the walk engine and its minimal object-safe translation
//! interface. This module wires that interface to the existing recipe
//! bundle-section merge's [`DynGis`] objects without introducing a dependency from the
//! stochastic substrate back to the registry.

use std::sync::Arc;

use neume_cat::instances::plr_groupoid::{PlrGroupoid, PlrMor, Triad};
use neume_stoch::{DynBoundary, DynGisWalk, DynWalkGis, GroupoidWalk, WalkError};
use panproto_gat::ModelValue;

use crate::{DynAbelianGroup, DynGis, resolve_pitch_gis, resolve_space_group};

enum RecipeWalkSpace {
    Gis(Arc<dyn DynGis>),
    Abelian(Arc<dyn DynAbelianGroup>),
}

/// Adapter from the recipe layer's full [`DynGis`] surface to the dynamic walk
/// interface.
pub struct RecipeWalkGis {
    inner: RecipeWalkSpace,
}

impl RecipeWalkGis {
    /// Wrap an already-resolved pitch GIS.
    #[must_use]
    pub const fn from_gis(inner: Arc<dyn DynGis>) -> Self {
        Self {
            inner: RecipeWalkSpace::Gis(inner),
        }
    }

    /// Wrap an already-resolved free-abelian recipe space as its regular GIS.
    #[must_use]
    pub const fn from_abelian(inner: Arc<dyn DynAbelianGroup>) -> Self {
        Self {
            inner: RecipeWalkSpace::Abelian(inner),
        }
    }
}

impl DynWalkGis for RecipeWalkGis {
    fn name(&self) -> &str {
        match &self.inner {
            RecipeWalkSpace::Gis(gis) => gis.name(),
            RecipeWalkSpace::Abelian(group) => group.name(),
        }
    }

    fn translate(&self, state: &ModelValue, step: &ModelValue) -> Result<ModelValue, String> {
        match &self.inner {
            RecipeWalkSpace::Gis(gis) => gis.translate(state, step),
            RecipeWalkSpace::Abelian(group) => group.op(state, step),
        }
    }
}

/// Resolve a pitch recipe and construct a type-erased stochastic walk.
///
/// Both compact names such as `12tet` and descriptive names such as
/// `twelve_tet` are accepted by the shared pitch-axis resolver.
///
/// # Errors
///
/// Returns a recipe resolution error, rejects reflect and clamp in the
/// type-erased path, and propagates exact step-mass errors.
pub fn resolve_gis_walk(
    name: &str,
    start: ModelValue,
    steps: impl IntoIterator<Item = (u64, ModelValue)>,
    boundary: DynBoundary,
) -> Result<DynGisWalk, WalkError> {
    let space = if name.starts_with("ji_") {
        RecipeWalkGis::from_abelian(
            resolve_space_group(name).map_err(|error| WalkError::Dynamic(error.to_string()))?,
        )
    } else {
        RecipeWalkGis::from_gis(resolve_pitch_gis(name).map_err(WalkError::Dynamic)?)
    };
    DynGisWalk::new(Arc::new(space), start, steps, boundary)
}

/// Construct a PLR groupoid walk with `P`, `L`, and `R` weights.
///
/// Each label is rooted at every one of the 24 consonant triads. The generic
/// groupoid walker filters those 72 rows by source and renormalizes the three
/// compatible generators at each step.
///
/// # Errors
///
/// Returns a mass error when all three weights are zero.
pub fn plr_groupoid_walk(
    start: Triad,
    p_weight: u64,
    l_weight: u64,
    r_weight: u64,
) -> Result<GroupoidWalk<PlrGroupoid>, WalkError> {
    let entries = Triad::carrier().into_iter().flat_map(|source| {
        [
            (
                p_weight,
                format!("P:{}:{:?}", source.root, source.quality),
                PlrMor::p(source),
            ),
            (
                l_weight,
                format!("L:{}:{:?}", source.root, source.quality),
                PlrMor::l(source),
            ),
            (
                r_weight,
                format!("R:{}:{:?}", source.root, source.quality),
                PlrMor::r(source),
            ),
        ]
    });
    GroupoidWalk::weighted(PlrGroupoid, start, entries)
}

#[cfg(test)]
mod tests {
    use neume_cat::instances::plr_groupoid::Quality;
    use neume_stoch::{SeedPath, WalkError};

    use super::*;

    #[test]
    fn every_equal_division_alias_resolves_and_walks() {
        for (name, modulus) in [
            ("twelve_tet", 12_i64),
            ("nineteen_edo", 19),
            ("twenty_two_edo", 22),
            ("twenty_four_edo", 24),
        ] {
            let walk = resolve_gis_walk(
                name,
                ModelValue::Int(0),
                [(1, ModelValue::Int(-2)), (1, ModelValue::Int(2))],
                DynBoundary::Wrap,
            )
            .unwrap();
            assert_eq!(walk.gis_name(), name);
            let trajectory = walk.trajectory(32, &SeedPath::root(3)).unwrap();
            assert!(
                trajectory
                    .iter()
                    .all(|value| matches!(value, ModelValue::Int(n) if (0..modulus).contains(n)))
            );
        }
    }

    #[test]
    fn dynamic_recipe_walk_rejects_reflect_and_clamp() {
        let error = resolve_gis_walk(
            "twelve_tet",
            ModelValue::Int(0),
            [(1, ModelValue::Int(1))],
            DynBoundary::Reflect {
                lo: ModelValue::Int(0),
                hi: ModelValue::Int(11),
            },
        )
        .err()
        .expect("reflect is rejected");
        assert_eq!(error, WalkError::UnsupportedDynamicBoundary("reflect"));
    }

    #[test]
    fn compact_registry_names_still_resolve() {
        for name in ["12tet", "19edo", "22edo", "24edo"] {
            let walk = resolve_gis_walk(
                name,
                ModelValue::Int(0),
                [(1, ModelValue::Int(1))],
                DynBoundary::Wrap,
            )
            .unwrap();
            assert_eq!(walk.gis_name(), name);
        }
    }

    #[test]
    fn free_abelian_ji_spaces_walk_by_basis_coordinates() {
        let walk = resolve_gis_walk(
            "ji_5_limit",
            ModelValue::List(vec![
                ModelValue::Int(0),
                ModelValue::Int(0),
                ModelValue::Int(0),
            ]),
            [
                (
                    1,
                    ModelValue::List(vec![
                        ModelValue::Int(1),
                        ModelValue::Int(0),
                        ModelValue::Int(0),
                    ]),
                ),
                (
                    1,
                    ModelValue::List(vec![
                        ModelValue::Int(0),
                        ModelValue::Int(1),
                        ModelValue::Int(0),
                    ]),
                ),
            ],
            DynBoundary::Free,
        )
        .unwrap();
        let trajectory = walk.trajectory(16, &SeedPath::root(7)).unwrap();
        assert!(
            trajectory.iter().all(
                |point| matches!(point, ModelValue::List(coordinates) if coordinates.len() == 3)
            )
        );
        assert_ne!(trajectory.first(), trajectory.last());
    }

    #[test]
    fn plr_resolver_builds_all_rooted_generators() {
        let start = Triad::new(0, Quality::Major);
        let walk = plr_groupoid_walk(start, 1, 2, 2).unwrap();
        let outgoing = walk.outgoing(&start).unwrap().unwrap();
        assert_eq!(outgoing.support().count(), 3);
        let p = outgoing
            .support()
            .find(|step| step.label().starts_with('P'))
            .unwrap();
        let p_weight = outgoing.weight_of(p);
        assert_eq!((*p_weight.numer(), *p_weight.denom()), (1, 5));
        assert_eq!(walk.trajectory(64, &SeedPath::root(11)).unwrap().len(), 65);
    }
}
