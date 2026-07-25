//! The single-axis (pitch) fibration over neume recipe names.
//!
//! This is the *first concrete* fibration where the bundle field is a real
//! `Arc<dyn DynGis>` resolved against the bundled `neume-cat` instances.
//! It supports equal-divided and just-intonation recipe names:
//!
//! | Recipe name        | `DynGis` instance               | Modulus |
//! |--------------------|---------------------------------|---------|
//! | `12tet`            | `PitchClassN<12>` over `Z12`    | 12      |
//! | `19edo`            | `PitchClassN<19>` over `Z19`    | 19      |
//! | `22edo`            | `PitchClassN<22>` over `Z22`    | 22      |
//! | `24edo`            | `PitchClassN<24>` over `Z24`    | 24      |
//! | `ji_3_limit`       | `PitchClassN<7>` over `Z7`      | 7       |
//! | `ji_5_limit`       | `PitchClassN<7>` over `Z7`      | 7       |
//!
//! The pushout on Genre is lexicographic max on names (associative,
//! commutative, idempotent: the smallest set of properties the
//! `Pushout3` axioms require implicitly). The pushout on Bundle is
//! `lift ∘ pushout_genre`, the unique definition `colimit_preservation`
//! admits.
//!
//! `Bundle` carries the pitch-axis dynamic traits resolved by the
//! registry; lift, project, and pushout operate on that structure.

use std::sync::Arc;

use crate::dyn_traits::{DynGis, DynTuning, GisAdapter, tuning_for_gis};
use crate::laws::FibrationValueRoundTrip;
use neume_cat::instances::n_edo::PitchClassN;
use neume_cat::instances::zn::Zn;

/// Recipe name (the `Genre` carrier for this fibration).
pub type RecipeName = String;

/// Pitch-axis bundle containing one resolved [`DynGis`] instance.
#[derive(Clone)]
pub struct PitchAxisBundle {
    /// Recipe name (so `project` is well-defined).
    pub name: String,
    /// Resolved pitch-axis `DynGis` instance.
    pub pitch: Arc<dyn DynGis>,
    /// Frequency interpretation registered under the same recipe name.
    pub tuning: Arc<dyn DynTuning>,
}

impl std::fmt::Debug for PitchAxisBundle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PitchAxisBundle")
            .field("name", &self.name)
            .field("pitch", &self.pitch.name())
            .field("tuning", &self.tuning.name())
            .finish()
    }
}

impl PartialEq for PitchAxisBundle {
    /// Two bundles are equal when their underlying recipe names agree.
    /// (The `Arc<dyn DynGis>` fields cannot be compared structurally, but
    /// the lift is a pure function of `name`, so equality of names is
    /// equivalent to equality of bundles.)
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for PitchAxisBundle {}

/// Resolve a pitch recipe name to its type-erased GIS.
///
/// Both the compact registry names (`12tet`, `19edo`, `22edo`, `24edo`) and
/// their descriptive DSL aliases (`twelve_tet`, `nineteen_edo`,
/// `twenty_two_edo`, `twenty_four_edo`) select the same certified carriers.
///
/// # Errors
///
/// Returns an error naming the unknown recipe and the supported equal-division
/// spaces.
pub fn resolve_pitch_gis(name: &str) -> Result<Arc<dyn DynGis>, String> {
    let pitch: Arc<dyn DynGis> = match name {
        "12tet" | "twelve_tet" => Arc::new(GisAdapter::<PitchClassN<12>, Zn<12>>::new(
            name,
            PitchClassN::<12>::carrier,
            Zn::<12>::carrier,
        )),
        "19edo" | "nineteen_edo" => Arc::new(GisAdapter::<PitchClassN<19>, Zn<19>>::new(
            name,
            PitchClassN::<19>::carrier,
            Zn::<19>::carrier,
        )),
        "22edo" | "twenty_two_edo" => Arc::new(GisAdapter::<PitchClassN<22>, Zn<22>>::new(
            name,
            PitchClassN::<22>::carrier,
            Zn::<22>::carrier,
        )),
        "24edo" | "twenty_four_edo" => Arc::new(GisAdapter::<PitchClassN<24>, Zn<24>>::new(
            name,
            PitchClassN::<24>::carrier,
            Zn::<24>::carrier,
        )),
        "ji_3_limit" => Arc::new(GisAdapter::<PitchClassN<7>, Zn<7>>::new(
            "ji_3_limit",
            PitchClassN::<7>::carrier,
            Zn::<7>::carrier,
        )),
        "ji_5_limit" => Arc::new(GisAdapter::<PitchClassN<7>, Zn<7>>::new(
            "ji_5_limit",
            PitchClassN::<7>::carrier,
            Zn::<7>::carrier,
        )),
        other => {
            return Err(format!(
                "unknown pitch recipe `{other}`; expected one of twelve_tet, \
                 nineteen_edo, twenty_two_edo, or twenty_four_edo"
            ));
        }
    };
    Ok(pitch)
}

fn lift_bundle(name: &str) -> Result<PitchAxisBundle, String> {
    let pitch = resolve_pitch_gis(name)?;
    let tuning = tuning_for_gis(Arc::clone(&pitch))?;
    Ok(PitchAxisBundle {
        name: name.to_owned(),
        pitch,
        tuning,
    })
}

/// All registered pitch recipes: the closed Genre carrier.
#[must_use]
pub fn registered_recipes() -> Vec<RecipeName> {
    vec![
        "12tet".into(),
        "19edo".into(),
        "22edo".into(),
        "24edo".into(),
        "ji_3_limit".into(),
        "ji_5_limit".into(),
    ]
}

/// All registered bundles: the closed Bundle carrier (one per recipe).
#[must_use]
pub fn registered_bundles() -> Vec<PitchAxisBundle> {
    registered_recipes()
        .into_iter()
        .map(|name| lift_bundle(&name).expect("registered recipe"))
        .collect()
}

/// Marker for the pitch-axis fibration.
#[derive(Debug, Default, Clone, Copy)]
pub struct PitchAxisFibration;

impl FibrationValueRoundTrip for PitchAxisFibration {
    type Genre = RecipeName;
    type Bundle = PitchAxisBundle;
    type LiftError = String;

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
        // We encode a bundle by its recipe name; the lift is total, so
        // two bundles with the same name are by construction identical.
        panproto_gat::ModelValue::Str(b.name.clone())
    }

    fn bundle_from_value(v: &panproto_gat::ModelValue) -> Result<Self::Bundle, String> {
        match v {
            panproto_gat::ModelValue::Str(s) => lift_bundle(s),
            other => Err(format!("PitchAxisBundle: expected Str, got {other:?}")),
        }
    }

    fn lift(g: &Self::Genre) -> Result<Self::Bundle, Self::LiftError> {
        lift_bundle(g)
    }

    fn project(b: &Self::Bundle) -> Self::Genre {
        b.name.clone()
    }

    /// Lex-max on names. Associative, commutative, idempotent.
    fn pushout_genre(a: &Self::Genre, b: &Self::Genre) -> Self::Genre {
        if a >= b { a.clone() } else { b.clone() }
    }

    /// `lift ∘ pushout_genre`, the unique definition that satisfies
    /// `colimit_preservation`.
    fn pushout_bundle(a: &Self::Bundle, b: &Self::Bundle) -> Self::Bundle {
        Self::lift(&Self::pushout_genre(&a.name, &b.name)).expect("registered recipe")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_bundles_each_resolve_to_their_name() {
        for b in registered_bundles() {
            assert_eq!(b.pitch.name(), b.name);
            assert_eq!(b.tuning.name(), b.name);
        }
    }

    #[test]
    fn lifted_tuning_produces_the_synth_table() {
        let twelve = PitchAxisFibration::lift(&"12tet".to_owned()).unwrap();
        assert!((twelve.tuning.cents(1).unwrap() - 100.0).abs() < f64::EPSILON);

        let twenty_four = PitchAxisFibration::lift(&"24edo".to_owned()).unwrap();
        assert!((twenty_four.tuning.cents(1).unwrap() - 50.0).abs() < f64::EPSILON);
        assert_eq!(twenty_four.tuning.reference_hz(), 440.0);
        let table = twenty_four.tuning.tuning_table();
        assert_eq!(table.name, "24edo");
        assert!((table.key_to_hz(70) - 440.0 * 2.0_f32.powf(50.0 / 1200.0)).abs() < 0.000_1);

        let just = PitchAxisFibration::lift(&"ji_5_limit".to_owned()).unwrap();
        assert!((just.tuning.cents(4).unwrap() - 701.955).abs() < 0.001);
    }

    #[test]
    fn lift_then_project_is_identity_on_registered_recipes() {
        for name in registered_recipes() {
            let bundle = PitchAxisFibration::lift(&name).unwrap();
            assert_eq!(PitchAxisFibration::project(&bundle), name);
        }
    }

    #[test]
    fn pushout_bundle_is_lift_of_genre_pushout() {
        for a in registered_recipes() {
            for b in registered_recipes() {
                let lhs = PitchAxisFibration::pushout_bundle(
                    &PitchAxisFibration::lift(&a).unwrap(),
                    &PitchAxisFibration::lift(&b).unwrap(),
                );
                let rhs =
                    PitchAxisFibration::lift(&PitchAxisFibration::pushout_genre(&a, &b)).unwrap();
                assert_eq!(lhs, rhs);
            }
        }
    }

    #[test]
    fn pitch_dyn_gis_round_trips_on_each_recipe() {
        // For each recipe, exercise its `DynGis` interval/translate
        // round-trip on a few sample pitch classes. This certifies that
        // the lift actually produces a working `Arc<dyn DynGis>` rather
        // than a degenerate one.
        for bundle in registered_bundles() {
            let carrier = bundle.pitch.carrier();
            assert!(!carrier.is_empty());
            let a = &carrier[0];
            let b = &carrier[carrier.len() / 2];
            let g = bundle.pitch.interval(a, b).unwrap();
            let bb = bundle.pitch.translate(a, &g).unwrap();
            assert_eq!(bb, *b);
        }
    }
}
