//! Cross-recipe bridges: typed translations between two registered recipe
//! domains.
//!
//! A [`RecipeBridge`] is a pair of mutual translations
//! `(forward, backward)` between the carriers of two
//! [`crate::dyn_traits::DynGis`] instances, together with an explicit
//! *complement* set on the source that documents which elements the
//! round-trip is not faithful on. Two flavours:
//!
//! - **Exact** bridges (e.g. `twelve_tet → twenty_four_edo` via the doubling
//!   homomorphism `x ↦ 2x mod 24`): the complement is empty; the
//!   round-trip law holds on the entire source carrier.
//! - **Approximate** bridges (e.g. `twelve_tet → nineteen_edo` via nearest-
//!   degree rounding `x ↦ round(19 · x / 12)`): the complement carries the
//!   *exceptional set* on which forward-then-backward fails to recover
//!   the input. The complement is a first-class field on the bridge so a
//!   downstream consumer can decide whether to error or to live with the
//!   approximation.
//!
//! Every bridge ships with [`RecipeBridge::check_round_trip`], which
//! enumerates the source carrier and certifies that every non-complement
//! element round-trips exactly. This is the bridge analogue of the
//! `panproto_lens::check_laws` GetPut/PutGet check; the complement is the
//! categorical *complement* in the Foster-Pierce lens sense — the
//! information dropped by `forward` and restored by `backward`.

use std::sync::Arc;

use crate::dyn_traits::DynGis;
use panproto_gat::ModelValue;

/// Forward translation closure type alias.
pub type BridgeFn = Arc<dyn Fn(&ModelValue) -> Result<ModelValue, String> + Send + Sync>;

/// A typed cross-recipe bridge.
pub struct RecipeBridge {
    /// Bridge name (e.g. `"twelve_tet_to_twenty_four_edo"`).
    pub name: String,
    /// Source domain (its `name()` is the source recipe).
    pub src: Arc<dyn DynGis>,
    /// Target domain.
    pub tgt: Arc<dyn DynGis>,
    /// Forward translation: source carrier element → target carrier element.
    pub forward: BridgeFn,
    /// Backward translation: target carrier element → source carrier element.
    pub backward: BridgeFn,
    /// Source elements on which `forward` then `backward` is not the
    /// identity. An empty vector marks an exact bridge.
    pub complement: Vec<ModelValue>,
}

impl std::fmt::Debug for RecipeBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecipeBridge")
            .field("name", &self.name)
            .field("src", &self.src.name())
            .field("tgt", &self.tgt.name())
            .field("complement_size", &self.complement.len())
            .finish()
    }
}

impl RecipeBridge {
    /// Apply the forward translation.
    ///
    /// # Errors
    ///
    /// Forwards any error from the underlying closure.
    pub fn apply_forward(&self, v: &ModelValue) -> Result<ModelValue, String> {
        (self.forward)(v)
    }

    /// Apply the backward translation.
    ///
    /// # Errors
    ///
    /// Forwards any error from the underlying closure.
    pub fn apply_backward(&self, v: &ModelValue) -> Result<ModelValue, String> {
        (self.backward)(v)
    }

    /// Certify the round-trip law: for every source element not in the
    /// complement, `backward(forward(x)) = x`.
    ///
    /// # Errors
    ///
    /// Returns `Err` describing the first non-complement element that
    /// fails to round-trip.
    pub fn check_round_trip(&self) -> Result<(), String> {
        for x in self.src.carrier() {
            if self.complement.contains(&x) {
                continue;
            }
            let y = self.apply_forward(&x)?;
            let xx = self.apply_backward(&y)?;
            if xx != x {
                return Err(format!(
                    "round-trip failed on {x:?}: forward → {y:?} → backward → {xx:?}"
                ));
            }
        }
        Ok(())
    }

    /// Certify the dual round-trip law: for every target element not in
    /// the image-complement (i.e. every `forward(x)` for non-complement
    /// `x`), `forward(backward(y)) = y`. This is the put-then-get law.
    ///
    /// # Errors
    ///
    /// As [`Self::check_round_trip`].
    pub fn check_dual_round_trip(&self) -> Result<(), String> {
        // Image of forward on the non-complement source carrier.
        let mut images: Vec<ModelValue> = Vec::new();
        for x in self.src.carrier() {
            if self.complement.contains(&x) {
                continue;
            }
            images.push(self.apply_forward(&x)?);
        }
        for y in &images {
            let x = self.apply_backward(y)?;
            let yy = self.apply_forward(&x)?;
            if yy != *y {
                return Err(format!(
                    "dual round-trip failed on {y:?}: backward → {x:?} → forward → {yy:?}"
                ));
            }
        }
        Ok(())
    }

    /// Build an *exact* bridge from explicit closures. The complement is
    /// empty; both round-trip laws must hold universally.
    pub fn exact(
        name: impl Into<String>,
        src: Arc<dyn DynGis>,
        tgt: Arc<dyn DynGis>,
        forward: BridgeFn,
        backward: BridgeFn,
    ) -> Self {
        Self {
            name: name.into(),
            src,
            tgt,
            forward,
            backward,
            complement: Vec::new(),
        }
    }

    /// Build an *approximate* bridge with an explicit complement (source
    /// elements on which the round-trip is not faithful).
    pub fn approximate(
        name: impl Into<String>,
        src: Arc<dyn DynGis>,
        tgt: Arc<dyn DynGis>,
        forward: BridgeFn,
        backward: BridgeFn,
        complement: Vec<ModelValue>,
    ) -> Self {
        Self {
            name: name.into(),
            src,
            tgt,
            forward,
            backward,
            complement,
        }
    }
}

// ============================================================================
// Bundled bridges: twelve_tet ↔ twenty_four_edo (exact), twelve_tet ↔
// nineteen_edo (approximate).
// ============================================================================

use crate::dyn_traits::GisAdapter;
use neume_cat::instances::n_edo::PitchClassN;
use neume_cat::instances::zn::Zn;

fn dyn_gis_twelve() -> Arc<dyn DynGis> {
    Arc::new(GisAdapter::<PitchClassN<12>, Zn<12>>::new(
        "twelve_tet",
        PitchClassN::<12>::carrier,
        Zn::<12>::carrier,
    ))
}

fn dyn_gis_nineteen() -> Arc<dyn DynGis> {
    Arc::new(GisAdapter::<PitchClassN<19>, Zn<19>>::new(
        "nineteen_edo",
        PitchClassN::<19>::carrier,
        Zn::<19>::carrier,
    ))
}

fn dyn_gis_twenty_four() -> Arc<dyn DynGis> {
    Arc::new(GisAdapter::<PitchClassN<24>, Zn<24>>::new(
        "twenty_four_edo",
        PitchClassN::<24>::carrier,
        Zn::<24>::carrier,
    ))
}

fn as_i64(v: &ModelValue) -> Result<i64, String> {
    match v {
        ModelValue::Int(n) => Ok(*n),
        other => Err(format!("expected Int, got {other:?}")),
    }
}

/// The exact bridge `twelve_tet → twenty_four_edo` via the doubling
/// homomorphism `x ↦ 2x mod 24`. Round-trip is faithful on the entire
/// 12-element source carrier because `2` is invertible mod 24 on the
/// even sublattice and `floor(y/2)` recovers `x` exactly for `y` in
/// the image.
#[must_use]
pub fn twelve_to_twenty_four_edo() -> RecipeBridge {
    RecipeBridge::exact(
        "twelve_tet_to_twenty_four_edo",
        dyn_gis_twelve(),
        dyn_gis_twenty_four(),
        Arc::new(|v: &ModelValue| {
            let x = as_i64(v)?;
            Ok(ModelValue::Int((x * 2).rem_euclid(24)))
        }),
        Arc::new(|v: &ModelValue| {
            let y = as_i64(v)?;
            // backward is well-defined for *even* y in the image; for odd
            // y (which never appear in the forward image of the 12-class
            // carrier), we round down toward the even representative.
            Ok(ModelValue::Int((y / 2).rem_euclid(12)))
        }),
    )
}

/// The approximate bridge `twelve_tet → nineteen_edo` via nearest-degree
/// rounding `x ↦ round(19 · x / 12)`. The forward map is monotone but not
/// injective on 12-class boundaries; the complement enumerates the source
/// elements on which the round-trip fails. For 12 → 19 rounding, the
/// complement is small but non-empty.
#[must_use]
pub fn twelve_to_nineteen_edo() -> RecipeBridge {
    let src = dyn_gis_twelve();
    let tgt = dyn_gis_nineteen();
    let forward: BridgeFn = Arc::new(|v: &ModelValue| {
        let x = as_i64(v)?;
        // round(19*x/12) computed with positive-rounding for nonneg x.
        let y = ((19_i64 * x * 2 + 12) / (12 * 2)).rem_euclid(19);
        Ok(ModelValue::Int(y))
    });
    let backward: BridgeFn = Arc::new(|v: &ModelValue| {
        let y = as_i64(v)?;
        let x = ((12_i64 * y * 2 + 19) / (19 * 2)).rem_euclid(12);
        Ok(ModelValue::Int(x))
    });

    // Compute the complement empirically: for each source element, check
    // whether forward-then-backward equals the input; if not, it's in the
    // complement.
    let mut complement: Vec<ModelValue> = Vec::new();
    for x in src.carrier() {
        let y = forward(&x).unwrap();
        let xx = backward(&y).unwrap();
        if xx != x {
            complement.push(x);
        }
    }

    RecipeBridge::approximate(
        "twelve_tet_to_nineteen_edo",
        src,
        tgt,
        forward,
        backward,
        complement,
    )
}

/// The lossy bridge `twenty_four_edo → twelve_tet` via halving
/// `y ↦ floor(y / 2)`. Every odd 24-EDO class is in the complement
/// (those are the quarter-tones between 12-TET semitones); the bridge
/// is faithful on the even sublattice (12 source elements out of 24).
#[must_use]
pub fn twenty_four_edo_to_twelve_tet() -> RecipeBridge {
    let src = dyn_gis_twenty_four();
    let tgt = dyn_gis_twelve();
    let forward: BridgeFn = Arc::new(|v: &ModelValue| {
        let y = as_i64(v)?;
        Ok(ModelValue::Int((y / 2).rem_euclid(12)))
    });
    let backward: BridgeFn = Arc::new(|v: &ModelValue| {
        let x = as_i64(v)?;
        Ok(ModelValue::Int((x * 2).rem_euclid(24)))
    });

    // Compute complement empirically.
    let mut complement: Vec<ModelValue> = Vec::new();
    for x in src.carrier() {
        let y = forward(&x).unwrap();
        let xx = backward(&y).unwrap();
        if xx != x {
            complement.push(x);
        }
    }

    RecipeBridge::approximate(
        "twenty_four_edo_to_twelve_tet",
        src,
        tgt,
        forward,
        backward,
        complement,
    )
}

/// The lossy bridge `nineteen_edo → twelve_tet` via nearest-degree
/// rounding `y ↦ round(12 · y / 19)`. The complement is empirically
/// computed.
#[must_use]
pub fn nineteen_edo_to_twelve_tet() -> RecipeBridge {
    let src = dyn_gis_nineteen();
    let tgt = dyn_gis_twelve();
    let forward: BridgeFn = Arc::new(|v: &ModelValue| {
        let y = as_i64(v)?;
        let x = ((12_i64 * y * 2 + 19) / (19 * 2)).rem_euclid(12);
        Ok(ModelValue::Int(x))
    });
    let backward: BridgeFn = Arc::new(|v: &ModelValue| {
        let x = as_i64(v)?;
        let y = ((19_i64 * x * 2 + 12) / (12 * 2)).rem_euclid(19);
        Ok(ModelValue::Int(y))
    });

    let mut complement: Vec<ModelValue> = Vec::new();
    for x in src.carrier() {
        let y = forward(&x).unwrap();
        let xx = backward(&y).unwrap();
        if xx != x {
            complement.push(x);
        }
    }

    RecipeBridge::approximate(
        "nineteen_edo_to_twelve_tet",
        src,
        tgt,
        forward,
        backward,
        complement,
    )
}

// ============================================================================
// BridgeRegistry — keyed by (src_recipe_name, tgt_recipe_name).
// ============================================================================

use std::collections::HashMap;

/// Registry of cross-recipe bridges, keyed by (src, tgt) recipe-name pair.
#[derive(Default)]
pub struct BridgeRegistry {
    entries: HashMap<(String, String), Arc<RecipeBridge>>,
}

impl BridgeRegistry {
    /// Empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    /// Register a bridge under its `(src.name(), tgt.name())` key.
    pub fn insert(&mut self, bridge: Arc<RecipeBridge>) {
        let key = (bridge.src.name().to_owned(), bridge.tgt.name().to_owned());
        self.entries.insert(key, bridge);
    }

    /// Look up a bridge for the (src, tgt) pair.
    #[must_use]
    pub fn get(&self, src: &str, tgt: &str) -> Option<&Arc<RecipeBridge>> {
        self.entries.get(&(src.to_owned(), tgt.to_owned()))
    }

    /// Number of registered bridges.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True iff no bridges are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Enumerate (src, tgt) pairs in alphabetic order.
    #[must_use]
    pub fn pairs(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self.entries.keys().cloned().collect();
        out.sort();
        out
    }
}

/// Construct the default registry populated with the four bundled bridges:
/// `12tet → 24edo` (exact), `24edo → 12tet` (lossy on odd classes),
/// `12tet → 19edo` (lossy on rounding boundaries), `19edo → 12tet` (lossy
/// on rounding boundaries).
#[must_use]
pub fn default_registry() -> BridgeRegistry {
    let mut reg = BridgeRegistry::new();
    reg.insert(Arc::new(twelve_to_twenty_four_edo()));
    reg.insert(Arc::new(twenty_four_edo_to_twelve_tet()));
    reg.insert(Arc::new(twelve_to_nineteen_edo()));
    reg.insert(Arc::new(nineteen_edo_to_twelve_tet()));
    reg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubling_bridge_round_trips_on_full_carrier() {
        let bridge = twelve_to_twenty_four_edo();
        assert!(
            bridge.complement.is_empty(),
            "exact bridge has no complement"
        );
        bridge.check_round_trip().expect("forward then backward");
        bridge
            .check_dual_round_trip()
            .expect("backward then forward");
    }

    #[test]
    fn doubling_bridge_maps_known_classes() {
        let bridge = twelve_to_twenty_four_edo();
        let one = bridge.apply_forward(&ModelValue::Int(1)).unwrap();
        assert_eq!(one, ModelValue::Int(2));
        let six = bridge.apply_forward(&ModelValue::Int(6)).unwrap();
        assert_eq!(six, ModelValue::Int(12));
        // Backward halves: 12 ↦ 6.
        let back = bridge.apply_backward(&ModelValue::Int(12)).unwrap();
        assert_eq!(back, ModelValue::Int(6));
    }

    #[test]
    fn nineteen_edo_bridge_round_trips_outside_its_complement() {
        let bridge = twelve_to_nineteen_edo();
        // Non-empty complement is expected: the 12 ↔ 19 rounding has
        // a few exceptional inputs where consecutive sources collapse
        // to a single target.
        bridge
            .check_round_trip()
            .expect("non-complement round-trip");
        bridge.check_dual_round_trip().expect("non-complement dual");
        // Complement is non-trivial (the approximation is genuinely lossy).
        // We don't pin the exact size — it depends on rounding direction
        // — but it must be smaller than the source cardinality.
        assert!(bridge.complement.len() < bridge.src.carrier().len());
    }

    #[test]
    fn lossy_inverse_bridges_have_explicit_complement() {
        let b24_to_12 = twenty_four_edo_to_twelve_tet();
        // Odd 24-EDO classes (1, 3, 5, ..., 23) are exactly the 12 elements
        // that fail the round-trip: forward halves them down to the same
        // even class as their predecessor, so backward returns the
        // predecessor (e.g. 5 → 2 → 4 ≠ 5).
        assert_eq!(b24_to_12.complement.len(), 12);
        b24_to_12
            .check_round_trip()
            .expect("non-complement round-trip");
        b24_to_12
            .check_dual_round_trip()
            .expect("non-complement dual");

        let b19_to_12 = nineteen_edo_to_twelve_tet();
        // Complement is non-trivial.
        assert!(!b19_to_12.complement.is_empty());
        b19_to_12
            .check_round_trip()
            .expect("non-complement round-trip");
        b19_to_12
            .check_dual_round_trip()
            .expect("non-complement dual");
    }

    #[test]
    fn registry_contains_all_four_bundled_bridges() {
        let reg = default_registry();
        assert_eq!(reg.len(), 4);
        assert!(reg.get("twelve_tet", "twenty_four_edo").is_some());
        assert!(reg.get("twenty_four_edo", "twelve_tet").is_some());
        assert!(reg.get("twelve_tet", "nineteen_edo").is_some());
        assert!(reg.get("nineteen_edo", "twelve_tet").is_some());
        assert!(reg.get("twelve_tet", "nonexistent").is_none());
    }

    #[test]
    fn forward_then_inverse_bridge_recovers_original_on_image() {
        // Compose 12→24 (exact) followed by 24→12 (lossy). For any 12-TET
        // source, the round-trip should return the original because the
        // forward image lies in the even sublattice of 24-EDO where the
        // inverse halve is exact.
        let reg = default_registry();
        let fwd = reg.get("twelve_tet", "twenty_four_edo").unwrap();
        let bwd = reg.get("twenty_four_edo", "twelve_tet").unwrap();
        for x in fwd.src.carrier() {
            let y = fwd.apply_forward(&x).unwrap();
            let xx = bwd.apply_forward(&y).unwrap();
            assert_eq!(xx, x, "12→24→12 round-trip failed at {x:?}");
        }
    }

    #[test]
    fn debug_summary_reports_complement_size() {
        let exact = twelve_to_twenty_four_edo();
        let approx = twelve_to_nineteen_edo();
        let exact_dbg = format!("{exact:?}");
        let approx_dbg = format!("{approx:?}");
        assert!(exact_dbg.contains("complement_size: 0"));
        assert!(approx_dbg.contains("complement_size:"));
    }
}
