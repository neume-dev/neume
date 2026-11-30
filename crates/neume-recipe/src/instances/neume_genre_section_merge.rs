//! The multi-axis neume-Genre bundle-section merge.
//!
//! Three axes wired end-to-end:
//!
//! | Axis  | Bundle field type           | Registered recipes                                                        |
//! |-------|-----------------------------|---------------------------------------------------------------------------|
//! | pitch | `Arc<dyn DynGis>`           | `12tet`, `19edo`, `22edo`, `24edo`                                       |
//! | rhythm| `Arc<dyn DynCyclicTower>`   | `teental`, `jhaptaal`, `gamelan_kenong`, `common_4_4`                    |
//! | space | `Arc<dyn DynAbelianGroup>`  | `ji_3_limit`, `ji_5_limit`                                                |
//!
//! Genre is a triple of optional recipe names; `None` denotes an
//! unconstrained axis. The merge is componentwise lex-max with `None`
//! as the two-sided identity (`None ∨ x = x ∨ None = x`,
//! `Some(a) ∨ Some(b) = Some(max(a, b))`), which makes the per-axis
//! merge idempotent, identity-respecting, and commutative.
//!
//! The bundle is the componentwise lift: `lift(g).pitch = g.pitch.map(lift_pitch)`,
//! `lift(g).rhythm = g.rhythm.map(lift_rhythm)`, etc. Project is the
//! componentwise inverse. `merge_preservation` holds because lift
//! commutes with the per-axis merge (each axis is independently a
//! `StringModulusSectionMerge`-style instance), and the multi-axis Genre
//! merge is componentwise.
//!
//! Additional axes (form, motif, interaction, timbre, control, groove)
//! follow the same template once their bundled `neume-cat` instances
//! grow beyond a single recipe each.

use std::sync::Arc;

use crate::bridge::{BridgeRegistry, RecipeBridge};
use crate::dyn_traits::{
    AbelianGroupAdapter, CyclicTowerAdapter, DynAbelianGroup, DynCyclicTower, DynGis, DynTuning,
    GisAdapter, tuning_for_gis,
};
use crate::laws::BundleSectionMerge;
use neume_cat::instances::cyclic_tower2::CyclicTower2;
use neume_cat::instances::free_abelian::FreeAbelian;
use neume_cat::instances::n_edo::PitchClassN;
use neume_cat::instances::zn::Zn;

/// A multi-axis Genre: a triple of optional recipe names, one per axis.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct NeumeGenre {
    /// Pitch axis recipe name, or `None` for unconstrained.
    pub pitch: Option<String>,
    /// Rhythm axis recipe name.
    pub rhythm: Option<String>,
    /// Space axis recipe name (the just-intonation lattice rank).
    pub space: Option<String>,
}

/// A multi-axis Bundle: one resolved `Arc<dyn DynTrait>` per axis.
#[derive(Clone)]
pub struct NeumeBundle {
    /// Originating Genre (for `project`).
    pub genre: NeumeGenre,
    /// Resolved pitch instance.
    pub pitch: Option<Arc<dyn DynGis>>,
    /// Concrete cents/frequency interpretation of the pitch instance.
    pub tuning: Option<Arc<dyn DynTuning>>,
    /// Resolved rhythm instance.
    pub rhythm: Option<Arc<dyn DynCyclicTower>>,
    /// Resolved space instance.
    pub space: Option<Arc<dyn DynAbelianGroup>>,
}

impl std::fmt::Debug for NeumeBundle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NeumeBundle")
            .field("genre", &self.genre)
            .field("pitch", &self.pitch.as_ref().map(|p| p.name().to_owned()))
            .field("tuning", &self.tuning.as_ref().map(|t| t.name().to_owned()))
            .field("rhythm", &self.rhythm.as_ref().map(|r| r.name().to_owned()))
            .field("space", &self.space.as_ref().map(|s| s.name().to_owned()))
            .finish()
    }
}

impl PartialEq for NeumeBundle {
    fn eq(&self, other: &Self) -> bool {
        bundle_fingerprint(self) == bundle_fingerprint(other)
    }
}

impl Eq for NeumeBundle {}

fn bundle_fingerprint(bundle: &NeumeBundle) -> panproto_gat::ModelValue {
    use panproto_gat::ModelValue::{Int, List, Null, Str};

    let pitch = bundle.pitch.as_ref().map_or(Null, |value| {
        let tuning = bundle.tuning.as_ref().map_or(Null, |tuning| {
            let table = tuning.tuning_table();
            List(vec![
                Str(tuning.name().to_owned()),
                Int(i64::from(table.base_key)),
                Int(table.base_hz.to_bits().into()),
                Int(table.period_cents.to_bits() as i64),
                List(
                    table
                        .cents
                        .iter()
                        .map(|cents| Int(cents.to_bits() as i64))
                        .collect(),
                ),
            ])
        });
        List(vec![
            Str(value.name().to_owned()),
            List(value.carrier()),
            List(value.group_carrier()),
            tuning,
        ])
    });
    let rhythm = bundle.rhythm.as_ref().map_or(Null, |value| {
        let periods = (0..value.depth())
            .map(|level| Int(i64::from(value.period(level))))
            .collect();
        List(vec![Str(value.name().to_owned()), List(periods)])
    });
    let space = bundle.space.as_ref().map_or(Null, |value| {
        List(vec![Str(value.name().to_owned()), List(value.generators())])
    });

    List(vec![pitch, rhythm, space])
}

// -- Per-axis lift functions --------------------------------------------------

/// A named recipe could not be resolved on one of the bundle-section merge axes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownRecipe {
    /// Axis whose registry was consulted.
    pub axis: &'static str,
    /// Unrecognized recipe key.
    pub name: String,
}

impl std::fmt::Display for UnknownRecipe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unknown {} recipe `{}`", self.axis, self.name)
    }
}

impl std::error::Error for UnknownRecipe {}

fn unknown(axis: &'static str, name: &str) -> UnknownRecipe {
    UnknownRecipe {
        axis,
        name: name.to_owned(),
    }
}

fn lift_pitch(name: &str) -> Result<Arc<dyn DynGis>, UnknownRecipe> {
    let pitch: Arc<dyn DynGis> = match name {
        "12tet" => Arc::new(GisAdapter::<PitchClassN<12>, Zn<12>>::new(
            "12tet",
            PitchClassN::<12>::carrier,
            Zn::<12>::carrier,
        )),
        "19edo" => Arc::new(GisAdapter::<PitchClassN<19>, Zn<19>>::new(
            "19edo",
            PitchClassN::<19>::carrier,
            Zn::<19>::carrier,
        )),
        "22edo" => Arc::new(GisAdapter::<PitchClassN<22>, Zn<22>>::new(
            "22edo",
            PitchClassN::<22>::carrier,
            Zn::<22>::carrier,
        )),
        "24edo" => Arc::new(GisAdapter::<PitchClassN<24>, Zn<24>>::new(
            "24edo",
            PitchClassN::<24>::carrier,
            Zn::<24>::carrier,
        )),
        other => return Err(unknown("pitch", other)),
    };
    Ok(pitch)
}

fn lift_rhythm(name: &str) -> Result<Arc<dyn DynCyclicTower>, UnknownRecipe> {
    let rhythm: Arc<dyn DynCyclicTower> = match name {
        "teental" => Arc::new(CyclicTowerAdapter::new("teental", CyclicTower2::<16, 4>)),
        "jhaptaal" => Arc::new(CyclicTowerAdapter::new("jhaptaal", CyclicTower2::<10, 5>)),
        "gamelan_kenong" => Arc::new(CyclicTowerAdapter::new(
            "gamelan_kenong",
            CyclicTower2::<32, 8>,
        )),
        "common_4_4" => Arc::new(CyclicTowerAdapter::new("common_4_4", CyclicTower2::<48, 4>)),
        other => return Err(unknown("rhythm", other)),
    };
    Ok(rhythm)
}

/// Resolve a free-abelian recipe space by name.
///
/// # Errors
///
/// Returns [`UnknownRecipe`] when `name` is not a registered space recipe.
pub fn resolve_space_group(name: &str) -> Result<Arc<dyn DynAbelianGroup>, UnknownRecipe> {
    let space: Arc<dyn DynAbelianGroup> = match name {
        "ji_3_limit" => Arc::new(AbelianGroupAdapter::<FreeAbelian<2>>::new("ji_3_limit")),
        "ji_5_limit" => Arc::new(AbelianGroupAdapter::<FreeAbelian<3>>::new("ji_5_limit")),
        other => return Err(unknown("space", other)),
    };
    Ok(space)
}

// -- Per-axis merge with None as identity -----------------------------------

fn merge_option<T: Ord + Clone>(a: Option<&T>, b: Option<&T>) -> Option<T> {
    match (a, b) {
        (None, x) | (x, None) => x.cloned(),
        (Some(x), Some(y)) => Some(if x >= y { x.clone() } else { y.clone() }),
    }
}

// -- Registered carriers -----------------------------------------------------

/// All registered pitch recipe names plus `None`.
fn pitch_options() -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = vec![None];
    for name in ["12tet", "19edo", "22edo", "24edo"] {
        out.push(Some(name.into()));
    }
    out
}

fn rhythm_options() -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = vec![None];
    for name in ["teental", "jhaptaal", "gamelan_kenong", "common_4_4"] {
        out.push(Some(name.into()));
    }
    out
}

fn space_options() -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = vec![None];
    for name in ["ji_3_limit", "ji_5_limit"] {
        out.push(Some(name.into()));
    }
    out
}

/// All combinations of registered recipes across the three wired axes.
/// 5 * 5 * 3 = 75 Genres.
#[must_use]
pub fn registered_genres() -> Vec<NeumeGenre> {
    let mut out = Vec::new();
    for p in pitch_options() {
        for r in rhythm_options() {
            for s in space_options() {
                out.push(NeumeGenre {
                    pitch: p.clone(),
                    rhythm: r.clone(),
                    space: s.clone(),
                });
            }
        }
    }
    out
}

/// All corresponding bundles.
#[must_use]
pub fn registered_bundles() -> Vec<NeumeBundle> {
    registered_genres()
        .into_iter()
        .map(|g| NeumeGenreSectionMerge::lift(&g).expect("registered genre"))
        .collect()
}

/// Marker for the multi-axis neume Genre bundle-section merge.
#[derive(Debug, Default, Clone, Copy)]
pub struct NeumeGenreSectionMerge;

impl BundleSectionMerge for NeumeGenreSectionMerge {
    type Genre = NeumeGenre;
    type Bundle = NeumeBundle;
    type LiftError = UnknownRecipe;

    fn genre_to_value(g: &Self::Genre) -> panproto_gat::ModelValue {
        fn opt_to_value(opt: Option<&String>) -> panproto_gat::ModelValue {
            match opt {
                None => panproto_gat::ModelValue::Null,
                Some(s) => panproto_gat::ModelValue::Str(s.clone()),
            }
        }
        panproto_gat::ModelValue::List(vec![
            opt_to_value(g.pitch.as_ref()),
            opt_to_value(g.rhythm.as_ref()),
            opt_to_value(g.space.as_ref()),
        ])
    }

    fn genre_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Genre, String> {
        fn opt_from_value(v: &panproto_gat::ModelValue) -> Result<Option<String>, String> {
            match v {
                panproto_gat::ModelValue::Null => Ok(None),
                panproto_gat::ModelValue::Str(s) => Ok(Some(s.clone())),
                other => Err(format!("expected Str or Null, got {other:?}")),
            }
        }
        match v {
            panproto_gat::ModelValue::List(items) if items.len() == 3 => Ok(NeumeGenre {
                pitch: opt_from_value(&items[0])?,
                rhythm: opt_from_value(&items[1])?,
                space: opt_from_value(&items[2])?,
            }),
            other => Err(format!("NeumeGenre: expected List of 3, got {other:?}")),
        }
    }

    fn bundle_to_value(b: &Self::Bundle) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::List(vec![Self::genre_to_value(&b.genre), bundle_fingerprint(b)])
    }

    fn bundle_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Bundle, String> {
        let panproto_gat::ModelValue::List(items) = v else {
            return Err(format!("NeumeBundle: expected List, got {v:?}"));
        };
        if items.len() != 2 {
            return Err(format!(
                "NeumeBundle: expected genre and carrier fingerprint, got {} fields",
                items.len()
            ));
        }
        let genre = Self::genre_from_value(&items[0])?;
        let bundle = Self::lift(&genre).map_err(|error| error.to_string())?;
        if bundle_fingerprint(&bundle) != items[1] {
            return Err("NeumeBundle carrier fingerprint does not match its genre".into());
        }
        Ok(bundle)
    }

    fn lift(g: &Self::Genre) -> Result<Self::Bundle, Self::LiftError> {
        let pitch = g.pitch.as_deref().map(lift_pitch).transpose()?;
        let tuning = pitch
            .as_ref()
            .map(|pitch| {
                tuning_for_gis(Arc::clone(pitch)).map_err(|_| unknown("pitch tuning", pitch.name()))
            })
            .transpose()?;
        Ok(NeumeBundle {
            genre: g.clone(),
            pitch,
            tuning,
            rhythm: g.rhythm.as_deref().map(lift_rhythm).transpose()?,
            space: g.space.as_deref().map(resolve_space_group).transpose()?,
        })
    }

    fn project(b: &Self::Bundle) -> Self::Genre {
        b.genre.clone()
    }

    fn merge_genre(a: &Self::Genre, b: &Self::Genre) -> Self::Genre {
        NeumeGenre {
            pitch: merge_option(a.pitch.as_ref(), b.pitch.as_ref()),
            rhythm: merge_option(a.rhythm.as_ref(), b.rhythm.as_ref()),
            space: merge_option(a.space.as_ref(), b.space.as_ref()),
        }
    }

    fn merge_bundle(a: &Self::Bundle, b: &Self::Bundle) -> Self::Bundle {
        Self::lift(&Self::merge_genre(&a.genre, &b.genre))
            .expect("merge of registered bundles remains registered")
    }
}

// ============================================================================
// Bridge integration: surface the cross-recipe translations the merge
// implicitly chooses.
// ============================================================================

/// One axis's worth of cross-recipe translation information.
///
/// `Identity` denotes no translation needed (the two recipes agree, or one
/// is unconstrained); `Bridge` carries the registered translation along with
/// the explicit state complement.
#[derive(Clone)]
pub enum AxisBridge {
    /// No translation needed: the two recipes are equal or one is `None`.
    Identity {
        /// Axis name (`"pitch"` / `"rhythm"` / `"space"`).
        axis: &'static str,
    },
    /// A registered translation from `src_recipe` to `dst_recipe`.
    Bridge {
        /// Axis name.
        axis: &'static str,
        /// Source recipe name (the one being translated).
        src_recipe: String,
        /// Destination recipe name (the merge winner).
        dst_recipe: String,
        /// The registered bridge.
        bridge: Arc<RecipeBridge>,
    },
    /// The two recipes differ but no bridge is registered between them;
    /// the caller must either install a bridge or accept the translation
    /// gap explicitly.
    Missing {
        /// Axis name.
        axis: &'static str,
        /// Source recipe name.
        src_recipe: String,
        /// Destination recipe name.
        dst_recipe: String,
    },
}

impl std::fmt::Debug for AxisBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Identity { axis } => f
                .debug_struct("AxisBridge::Identity")
                .field("axis", axis)
                .finish(),
            Self::Bridge {
                axis,
                src_recipe,
                dst_recipe,
                bridge,
            } => f
                .debug_struct("AxisBridge::Bridge")
                .field("axis", axis)
                .field("src_recipe", src_recipe)
                .field("dst_recipe", dst_recipe)
                .field("bridge", &bridge.name())
                .field("complement_cardinality", &bridge.complement_cardinality())
                .field("total", &bridge.is_total())
                .finish(),
            Self::Missing {
                axis,
                src_recipe,
                dst_recipe,
            } => f
                .debug_struct("AxisBridge::Missing")
                .field("axis", axis)
                .field("src_recipe", src_recipe)
                .field("dst_recipe", dst_recipe)
                .finish(),
        }
    }
}

impl AxisBridge {
    /// True if no translation is required.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        matches!(self, Self::Identity { .. })
    }

    /// True if the translation needs no hidden state.
    #[must_use]
    pub fn is_exact(&self) -> bool {
        match self {
            Self::Identity { .. } => true,
            Self::Bridge { bridge, .. } => bridge.complement_cardinality() == 1,
            Self::Missing { .. } => false,
        }
    }

    /// Number of independent hidden branches beyond the canonical branch.
    ///
    /// Identity and information-preserving bridges return zero. `Missing`
    /// returns `usize::MAX`.
    #[must_use]
    pub fn complement_rank(&self) -> usize {
        match self {
            Self::Identity { .. } => 0,
            Self::Bridge { bridge, .. } => bridge.complement_cardinality().saturating_sub(1),
            Self::Missing { .. } => usize::MAX,
        }
    }
}

/// The full per-axis cross-recipe translation set for a merge.
#[derive(Debug, Clone)]
pub struct NeumeAxisBridges {
    /// Pitch-axis bridge.
    pub pitch: AxisBridge,
    /// Rhythm-axis bridge.
    pub rhythm: AxisBridge,
    /// Space-axis bridge.
    pub space: AxisBridge,
}

impl NeumeAxisBridges {
    /// True if every axis bridge is identity.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        self.pitch.is_identity() && self.rhythm.is_identity() && self.space.is_identity()
    }

    /// True if every axis translation is exact (no complement loss).
    #[must_use]
    pub fn is_exact(&self) -> bool {
        self.pitch.is_exact() && self.rhythm.is_exact() && self.space.is_exact()
    }

    /// Total hidden branch rank across all axes.
    ///
    /// Returns `usize::MAX` if any axis is `Missing`.
    #[must_use]
    pub fn total_complement_rank(&self) -> usize {
        let bridges = [&self.pitch, &self.rhythm, &self.space];
        let mut total: usize = 0;
        for b in bridges {
            let c = b.complement_rank();
            if c == usize::MAX {
                return usize::MAX;
            }
            total = total.saturating_add(c);
        }
        total
    }
}

fn axis_bridge(
    axis: &'static str,
    src_opt: Option<&str>,
    dst_opt: Option<&str>,
    registry: &BridgeRegistry,
) -> AxisBridge {
    match (src_opt, dst_opt) {
        (None, _) | (_, None) => AxisBridge::Identity { axis },
        (Some(s), Some(d)) if s == d => AxisBridge::Identity { axis },
        (Some(s), Some(d)) => match registry.get(s, d) {
            Some(b) => AxisBridge::Bridge {
                axis,
                src_recipe: s.to_owned(),
                dst_recipe: d.to_owned(),
                bridge: b.clone(),
            },
            None => AxisBridge::Missing {
                axis,
                src_recipe: s.to_owned(),
                dst_recipe: d.to_owned(),
            },
        },
    }
}

impl NeumeGenreSectionMerge {
    /// Return the per-axis cross-recipe bridges needed to translate `src`'s
    /// content into the recipe that wins the merge with `dst`. Calls
    /// `axis_bridge` per axis; each entry is `Identity`, `Bridge`, or
    /// `Missing`.
    ///
    /// `Missing` indicates the caller composes two Genres with different
    /// recipes on an axis but has not registered a bridge; consumers should
    /// either install a bridge or accept the gap.
    #[must_use]
    pub fn axis_bridges(
        src: &NeumeGenre,
        dst: &NeumeGenre,
        registry: &BridgeRegistry,
    ) -> NeumeAxisBridges {
        // The merge winner per axis dictates the dst we bridge to.
        let merge = Self::merge_genre(src, dst);
        NeumeAxisBridges {
            pitch: axis_bridge(
                "pitch",
                src.pitch.as_deref(),
                merge.pitch.as_deref(),
                registry,
            ),
            rhythm: axis_bridge(
                "rhythm",
                src.rhythm.as_deref(),
                merge.rhythm.as_deref(),
                registry,
            ),
            space: axis_bridge(
                "space",
                src.space.as_deref(),
                merge.space.as_deref(),
                registry,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_genres_has_expected_cardinality() {
        // 5 pitch options × 5 rhythm options × 3 space options.
        assert_eq!(registered_genres().len(), 75);
    }

    #[test]
    fn lift_then_project_is_identity_for_every_registered_genre() {
        for g in registered_genres() {
            let bundle = NeumeGenreSectionMerge::lift(&g).unwrap();
            assert_eq!(NeumeGenreSectionMerge::project(&bundle), g);
        }
    }

    #[test]
    fn lift_unknown_recipe_is_err() {
        let genre = NeumeGenre {
            pitch: Some("not_registered".into()),
            rhythm: None,
            space: None,
        };
        assert_eq!(
            NeumeGenreSectionMerge::lift(&genre),
            Err(UnknownRecipe {
                axis: "pitch",
                name: "not_registered".into(),
            })
        );
    }

    #[test]
    fn bundle_encoding_detects_broken_carrier_resolution() {
        let genre = NeumeGenre {
            pitch: Some("12tet".into()),
            rhythm: None,
            space: None,
        };
        let expected = NeumeGenreSectionMerge::lift(&genre).unwrap();
        let mut broken = expected.clone();
        broken.pitch = Some(lift_pitch("24edo").unwrap());

        assert_ne!(broken, expected);
        let encoded = NeumeGenreSectionMerge::bundle_to_value(&broken);
        assert!(
            NeumeGenreSectionMerge::bundle_from_value(&encoded).is_err(),
            "carrier mutation must not certify through genre-only encoding"
        );
    }

    #[test]
    fn merge_is_componentwise_and_axis_independent() {
        let g_pitch_only = NeumeGenre {
            pitch: Some("12tet".into()),
            rhythm: None,
            space: None,
        };
        let g_rhythm_only = NeumeGenre {
            pitch: None,
            rhythm: Some("teental".into()),
            space: None,
        };
        let g_space_only = NeumeGenre {
            pitch: None,
            rhythm: None,
            space: Some("ji_5_limit".into()),
        };
        let combined = NeumeGenreSectionMerge::merge_genre(
            &NeumeGenreSectionMerge::merge_genre(&g_pitch_only, &g_rhythm_only),
            &g_space_only,
        );
        assert_eq!(combined.pitch.as_deref(), Some("12tet"));
        assert_eq!(combined.rhythm.as_deref(), Some("teental"));
        assert_eq!(combined.space.as_deref(), Some("ji_5_limit"));
    }

    #[test]
    fn merge_bundle_is_lift_of_merged_genre() {
        let genres = registered_genres();
        // Spot-check a representative sample (full carrier is 75 × 75 = 5625
        // pairs; check_model_with_options handles the full enumeration in the
        // integration test).
        let sample = [
            &genres[0],
            &genres[1],
            &genres[10],
            &genres[37],
            &genres[74],
        ];
        for a in sample {
            for b in sample {
                let merged_bundle = NeumeGenreSectionMerge::merge_bundle(
                    &NeumeGenreSectionMerge::lift(a).unwrap(),
                    &NeumeGenreSectionMerge::lift(b).unwrap(),
                );
                let merged_genre =
                    NeumeGenreSectionMerge::lift(&NeumeGenreSectionMerge::merge_genre(a, b))
                        .unwrap();
                assert_eq!(merged_bundle, merged_genre);
            }
        }
    }

    #[test]
    fn resolved_pitch_dyn_gis_works_per_recipe() {
        for name in ["12tet", "19edo", "22edo", "24edo"] {
            let g = NeumeGenre {
                pitch: Some(name.into()),
                rhythm: None,
                space: None,
            };
            let b = NeumeGenreSectionMerge::lift(&g).unwrap();
            let pitch = b.pitch.as_ref().expect("pitch resolved");
            assert_eq!(pitch.name(), name);
            // Round-trip on a sample pair.
            let carrier = pitch.carrier();
            let a = &carrier[0];
            let bp = &carrier[carrier.len() / 2];
            let g_val = pitch.interval(a, bp).unwrap();
            assert_eq!(pitch.translate(a, &g_val).unwrap(), *bp);
        }
    }

    #[test]
    fn resolved_rhythm_dyn_cyclic_tower_works_per_recipe() {
        let expected: &[(&str, u32, u32)] = &[
            ("teental", 16, 4),
            ("jhaptaal", 10, 5),
            ("gamelan_kenong", 32, 8),
            ("common_4_4", 48, 4),
        ];
        for (name, top, bot) in expected {
            let g = NeumeGenre {
                pitch: None,
                rhythm: Some((*name).into()),
                space: None,
            };
            let b = NeumeGenreSectionMerge::lift(&g).unwrap();
            let rhythm = b.rhythm.as_ref().expect("rhythm resolved");
            assert_eq!(rhythm.name(), *name);
            assert_eq!(rhythm.depth(), 2);
            assert_eq!(rhythm.period(0), *top);
            assert_eq!(rhythm.period(1), *bot);
        }
    }

    #[test]
    fn axis_bridges_identify_no_translation_when_recipes_agree() {
        let registry = crate::bridge::default_registry();
        let g = NeumeGenre {
            pitch: Some("12tet".into()),
            rhythm: Some("teental".into()),
            space: None,
        };
        let bridges = NeumeGenreSectionMerge::axis_bridges(&g, &g, &registry);
        assert!(bridges.is_identity());
        assert!(bridges.is_exact());
        assert_eq!(bridges.total_complement_rank(), 0);
    }

    #[test]
    fn axis_bridges_invoke_exact_bridge_when_winner_differs_with_no_loss() {
        let registry = crate::bridge::default_registry();
        // src is twelve_tet on pitch; dst is twenty_four_edo. lex-max picks
        // "24edo" (since "tw...y" > "tw...e"). The bridge from
        // src "12tet" to dst "24edo" is exact (doubling).
        let src = NeumeGenre {
            pitch: Some("12tet".into()),
            rhythm: None,
            space: None,
        };
        let dst = NeumeGenre {
            pitch: Some("24edo".into()),
            rhythm: None,
            space: None,
        };
        let bridges = NeumeGenreSectionMerge::axis_bridges(&src, &dst, &registry);
        match &bridges.pitch {
            AxisBridge::Bridge {
                src_recipe,
                dst_recipe,
                bridge,
                ..
            } => {
                assert_eq!(src_recipe, "12tet");
                assert_eq!(dst_recipe, "24edo");
                assert_eq!(bridge.complement_cardinality(), 1, "exact bridge");
            }
            other => panic!("expected exact Bridge, got {other:?}"),
        }
        assert!(bridges.is_exact());
        assert_eq!(bridges.total_complement_rank(), 0);
    }

    #[test]
    fn axis_bridges_invoke_approximate_bridge_when_winner_differs() {
        let registry = crate::bridge::default_registry();
        // Lex-max chooses 19edo over 12tet, so the 12 -> 19 approximate
        // bridge is required. It is approximate even though this direction is
        // injective on the 12-element source carrier.
        let src = NeumeGenre {
            pitch: Some("12tet".into()),
            rhythm: None,
            space: None,
        };
        let dst = NeumeGenre {
            pitch: Some("19edo".into()),
            rhythm: None,
            space: None,
        };
        let bridges = NeumeGenreSectionMerge::axis_bridges(&src, &dst, &registry);
        match &bridges.pitch {
            AxisBridge::Bridge {
                src_recipe,
                dst_recipe,
                bridge,
                ..
            } => {
                assert_eq!(src_recipe, "12tet");
                assert_eq!(dst_recipe, "19edo");
                assert_eq!(bridge.name(), "12tet_to_19edo");
            }
            other => panic!("expected lossy Bridge, got {other:?}"),
        }
        assert!(bridges.is_exact());
        assert_eq!(bridges.total_complement_rank(), 0);
    }

    #[test]
    fn axis_bridges_report_missing_when_no_bridge_is_registered() {
        let registry = crate::bridge::default_registry();
        // No bridge registered between 19-edo and 24-edo directly.
        let src = NeumeGenre {
            pitch: Some("19edo".into()),
            rhythm: None,
            space: None,
        };
        let dst = NeumeGenre {
            pitch: Some("24edo".into()),
            rhythm: None,
            space: None,
        };
        let bridges = NeumeGenreSectionMerge::axis_bridges(&src, &dst, &registry);
        // Winner is "24edo" (lex). src "19edo" needs to
        // bridge to "24edo", and no such bridge is registered.
        assert!(matches!(bridges.pitch, AxisBridge::Missing { .. }));
        assert!(!bridges.is_exact());
        assert_eq!(bridges.total_complement_rank(), usize::MAX);
    }

    #[test]
    fn axis_bridges_handle_unconstrained_axes_as_identity() {
        let registry = crate::bridge::default_registry();
        let src = NeumeGenre {
            pitch: Some("12tet".into()),
            rhythm: None,
            space: None,
        };
        let dst = NeumeGenre {
            pitch: None,
            rhythm: Some("teental".into()),
            space: None,
        };
        let bridges = NeumeGenreSectionMerge::axis_bridges(&src, &dst, &registry);
        // Merge: pitch="12tet", rhythm="teental", space=None.
        // src.pitch matches winner ⇒ Identity. src.rhythm None ⇒ Identity.
        // src.space None ⇒ Identity.
        assert!(bridges.is_identity());
    }

    #[test]
    fn resolved_space_dyn_abelian_group_works_per_recipe() {
        // JI 3-limit: rank 2 (primes 2 and 3) ⇒ 2 generators.
        let g = NeumeGenre {
            pitch: None,
            rhythm: None,
            space: Some("ji_3_limit".into()),
        };
        let b = NeumeGenreSectionMerge::lift(&g).unwrap();
        let space = b.space.as_ref().expect("space resolved");
        assert_eq!(space.name(), "ji_3_limit");
        assert_eq!(space.generators().len(), 2);

        // JI 5-limit: rank 3.
        let g = NeumeGenre {
            pitch: None,
            rhythm: None,
            space: Some("ji_5_limit".into()),
        };
        let b = NeumeGenreSectionMerge::lift(&g).unwrap();
        let space = b.space.as_ref().expect("space resolved");
        assert_eq!(space.generators().len(), 3);

        // op(g, inverse(g)) = identity for each generator.
        let id = space.identity();
        for generator in space.generators() {
            let inv = space.inverse(&generator).unwrap();
            let sum = space.op(&generator, &inv).unwrap();
            assert_eq!(sum, id);
        }
    }
}
