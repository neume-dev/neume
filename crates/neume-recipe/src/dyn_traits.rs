//! Object-safe adapter traits over `neume-cat`'s categorical primitives.
//!
//! `neume_cat::Gis` (and friends) have associated types that prevent direct
//! use as `dyn` trait objects. The adapters in this module erase the
//! associated types to [`panproto_gat::ModelValue`] so the per-axis bundle
//! fields of a bundle-section merge's total category (`Arc<dyn DynGis>` etc.) are
//! well-defined.
//!
//! Every adapter trait has a `Trait`-suffixed wrapper struct that pairs a
//! concrete generic impl with a name and a carrier enumeration; the wrapper
//! satisfies the object-safe adapter trait by delegating through the
//! [`neume_cat::laws::ValueRoundTrip`] pair (`to_modelvalue` / `from_modelvalue`).
//!
//! The adapter traits are object-safe (no `Self`-typed arguments, no
//! generic methods, no associated types). The wrapper structs are the
//! canonical bridge from the generic `neume-cat` surface to the
//! type-erased bundle-section merge bundle.

use std::marker::PhantomData;
use std::sync::Arc;

use neume_cat::instances::free_abelian::FreeAbelian;
use neume_cat::laws::{GroupoidValueRoundTrip, ValueRoundTrip};
use neume_cat::traits::{AbelianGroup, CyclicTower, Gis, Group, Groupoid, Operad};
use neume_synth::TuningTable;
use panproto_gat::ModelValue;

/// Object-safe view of a [`neume_cat::traits::Gis`] instance.
///
/// `name()` is the registered recipe name; `interval` and `translate` are
/// `Gis::interval` / `Gis::translate` erased to `ModelValue`. `carrier` and
/// `group_carrier` enumerate the finite carriers used by `check_model`
/// certifications and by neume's recipe-bridge synthesis.
pub trait DynGis: Send + Sync {
    /// Registered recipe name (e.g. `"12tet"`, `"n_shruti:22"`).
    fn name(&self) -> &str;

    /// The unique group element `g` such that `translate(a, g) = b`.
    /// Encoded as a [`panproto_gat::ModelValue`].
    fn interval(&self, a: &ModelValue, b: &ModelValue) -> Result<ModelValue, String>;

    /// Translate `a` by `g` (the group action).
    fn translate(&self, a: &ModelValue, g: &ModelValue) -> Result<ModelValue, String>;

    /// The finite carrier of the `X` (pitch / pitch-class) sort, as
    /// `ModelValue`s.
    fn carrier(&self) -> Vec<ModelValue>;

    /// The finite carrier of the `G` (interval group) sort.
    fn group_carrier(&self) -> Vec<ModelValue>;
}

/// Object-safe frequency interpretation attached to a [`DynGis`].
///
/// The GIS continues to define pitch-class identity and translation. This
/// companion supplies the concrete cents and frequency realization used by
/// playback, without creating a second recipe-name registry.
pub trait DynTuning: DynGis {
    /// Signed degree offset in cents from the tuning reference.
    fn cents(&self, degree: i32) -> Result<f64, String>;

    /// Reference frequency in Hz.
    fn reference_hz(&self) -> f32;

    /// Clone the resolved table for assignment to a synth channel.
    fn tuning_table(&self) -> Arc<TuningTable>;
}

/// A tuning interpretation that delegates its categorical operations to an
/// already-resolved [`DynGis`].
pub struct TuningAdapter {
    gis: Arc<dyn DynGis>,
    table: Arc<TuningTable>,
}

impl TuningAdapter {
    /// Pair a resolved GIS with a table carrying the same recipe name.
    #[must_use]
    pub fn new(gis: Arc<dyn DynGis>, table: TuningTable) -> Self {
        debug_assert_eq!(gis.name(), table.name);
        Self {
            gis,
            table: Arc::new(table),
        }
    }
}

impl DynGis for TuningAdapter {
    fn name(&self) -> &str {
        self.gis.name()
    }

    fn interval(&self, a: &ModelValue, b: &ModelValue) -> Result<ModelValue, String> {
        self.gis.interval(a, b)
    }

    fn translate(&self, a: &ModelValue, g: &ModelValue) -> Result<ModelValue, String> {
        self.gis.translate(a, g)
    }

    fn carrier(&self) -> Vec<ModelValue> {
        self.gis.carrier()
    }

    fn group_carrier(&self) -> Vec<ModelValue> {
        self.gis.group_carrier()
    }
}

impl DynTuning for TuningAdapter {
    fn cents(&self, degree: i32) -> Result<f64, String> {
        Ok(self.table.degree_to_cents(degree))
    }

    fn reference_hz(&self) -> f32 {
        self.table.base_hz
    }

    fn tuning_table(&self) -> Arc<TuningTable> {
        Arc::clone(&self.table)
    }
}

/// Resolve the tuning interpretation registered under a GIS recipe name.
///
/// # Errors
///
/// Returns an error when the GIS has no frequency interpretation.
pub fn tuning_for_gis(gis: Arc<dyn DynGis>) -> Result<Arc<dyn DynTuning>, String> {
    let name = gis.name().to_owned();
    let table = tuning_table_for_name(&name)
        .ok_or_else(|| format!("pitch recipe `{name}` has no tuning interpretation"))?;
    Ok(Arc::new(TuningAdapter::new(gis, table)))
}

fn tuning_table_for_name(name: &str) -> Option<TuningTable> {
    match name {
        "ji_3_limit" => Some(
            TuningTable::from_ratios(&lattice_ratios::<2>(
                &[[0, 0], [-3, 2], [-6, 4], [2, -1], [-1, 1], [-4, 3], [-7, 5]],
                [2, 3],
            ))
            .with_name(name),
        ),
        "ji_5_limit" => Some(
            TuningTable::from_ratios(&lattice_ratios::<3>(
                &[
                    [0, 0, 0],
                    [-3, 2, 0],
                    [-2, 0, 1],
                    [2, -1, 0],
                    [-1, 1, 0],
                    [0, -1, 1],
                    [-3, 1, 1],
                ],
                [2, 3, 5],
            ))
            .with_name(name),
        ),
        _ => TuningTable::named(name),
    }
}

fn lattice_ratios<const RANK: usize>(
    coordinates: &[[i64; RANK]],
    primes: [u32; RANK],
) -> Vec<(u32, u32)> {
    coordinates
        .iter()
        .map(|coordinates| {
            let point = FreeAbelian::<RANK>::from_coords(*coordinates);
            let mut numerator = 1_u64;
            let mut denominator = 1_u64;
            for (&exponent, &prime) in point.coords().iter().zip(primes.iter()) {
                let factor = u64::from(prime).pow(exponent.unsigned_abs() as u32);
                if exponent >= 0 {
                    numerator = numerator
                        .checked_mul(factor)
                        .expect("built-in JI numerator fits u64");
                } else {
                    denominator = denominator
                        .checked_mul(factor)
                        .expect("built-in JI denominator fits u64");
                }
            }
            (
                u32::try_from(numerator).expect("built-in JI numerator fits u32"),
                u32::try_from(denominator).expect("built-in JI denominator fits u32"),
            )
        })
        .collect()
}

/// Wrapper bridging a generic [`Gis`] impl into the object-safe [`DynGis`].
///
/// The two function pointers (`xs` and `gs`) supply the carriers; this
/// keeps `GisAdapter` cheap to clone and avoids re-running the carrier
/// builders on every call.
pub struct GisAdapter<X, G>
where
    X: Gis<G = G> + ValueRoundTrip,
    G: Group + ValueRoundTrip,
{
    name: String,
    x_carrier: Arc<dyn Fn() -> Vec<X> + Send + Sync>,
    g_carrier: Arc<dyn Fn() -> Vec<G> + Send + Sync>,
    _phantom: PhantomData<fn() -> (X, G)>,
}

impl<X, G> GisAdapter<X, G>
where
    X: Gis<G = G> + ValueRoundTrip,
    G: Group + ValueRoundTrip,
{
    /// Build an adapter from explicit carrier producers.
    pub fn new<XF, GF>(name: impl Into<String>, xs: XF, gs: GF) -> Self
    where
        XF: Fn() -> Vec<X> + Send + Sync + 'static,
        GF: Fn() -> Vec<G> + Send + Sync + 'static,
    {
        Self {
            name: name.into(),
            x_carrier: Arc::new(xs),
            g_carrier: Arc::new(gs),
            _phantom: PhantomData,
        }
    }
}

impl<X, G> DynGis for GisAdapter<X, G>
where
    X: Gis<G = G> + ValueRoundTrip,
    G: Group + ValueRoundTrip,
{
    fn name(&self) -> &str {
        &self.name
    }

    fn interval(&self, a: &ModelValue, b: &ModelValue) -> Result<ModelValue, String> {
        let av = X::from_modelvalue(a)?;
        let bv = X::from_modelvalue(b)?;
        Ok(<G as ValueRoundTrip>::to_modelvalue(&X::interval(&av, &bv)))
    }

    fn translate(&self, a: &ModelValue, g: &ModelValue) -> Result<ModelValue, String> {
        let av = X::from_modelvalue(a)?;
        let gv = G::from_modelvalue(g)?;
        Ok(X::to_modelvalue(&X::translate(&av, &gv)))
    }

    fn carrier(&self) -> Vec<ModelValue> {
        (self.x_carrier)().iter().map(X::to_modelvalue).collect()
    }

    fn group_carrier(&self) -> Vec<ModelValue> {
        (self.g_carrier)()
            .iter()
            .map(<G as ValueRoundTrip>::to_modelvalue)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_cat::instances::n_edo::PitchClassN;
    use neume_cat::instances::twelve_tet::Z12;

    #[test]
    fn twelve_tet_adapter_round_trips_interval_and_translate() {
        let adapter: Arc<dyn DynGis> = Arc::new(GisAdapter::<PitchClassN<12>, Z12>::new(
            "12tet",
            PitchClassN::<12>::carrier,
            Z12::carrier,
        ));

        assert_eq!(adapter.name(), "12tet");
        assert_eq!(adapter.carrier().len(), 12);
        assert_eq!(adapter.group_carrier().len(), 12);

        // interval round-trip: translate(a, interval(a, b)) == b, for every
        // (a, b) on the pitch-class carrier.
        for a in PitchClassN::<12>::carrier() {
            for b in PitchClassN::<12>::carrier() {
                let av = PitchClassN::<12>::to_modelvalue(&a);
                let bv = PitchClassN::<12>::to_modelvalue(&b);
                let g = adapter.interval(&av, &bv).unwrap();
                let translated = adapter.translate(&av, &g).unwrap();
                assert_eq!(translated, bv);
            }
        }
    }

    #[test]
    fn twelve_tet_adapter_translate_then_interval_round_trips() {
        let adapter: Arc<dyn DynGis> = Arc::new(GisAdapter::<PitchClassN<12>, Z12>::new(
            "12tet",
            PitchClassN::<12>::carrier,
            Z12::carrier,
        ));

        // interval(a, translate(a, g)) == g, for every (a, g).
        for a in PitchClassN::<12>::carrier() {
            for g in Z12::carrier() {
                let av = PitchClassN::<12>::to_modelvalue(&a);
                let gv = <Z12 as ValueRoundTrip>::to_modelvalue(&g);
                let b = adapter.translate(&av, &gv).unwrap();
                let recovered = adapter.interval(&av, &b).unwrap();
                assert_eq!(recovered, gv);
            }
        }
    }

    // (Additional DynGis tests above; the modules below define and test
    // DynCyclicTower / DynOperad / DynGroupoid / DynAbelianGroup.)

    #[test]
    fn sruti_22_adapter_works_with_arbitrary_n() {
        let adapter: Arc<dyn DynGis> = Arc::new(GisAdapter::<
            PitchClassN<22>,
            neume_cat::instances::zn::Zn<22>,
        >::new(
            "n_shruti:22",
            PitchClassN::<22>::carrier,
            neume_cat::instances::zn::Zn::<22>::carrier,
        ));
        assert_eq!(adapter.name(), "n_shruti:22");
        assert_eq!(adapter.carrier().len(), 22);
        // Quick spot-check of one (a, b) round trip.
        let av = PitchClassN::<22>::to_modelvalue(&PitchClassN::<22>::new(3));
        let bv = PitchClassN::<22>::to_modelvalue(&PitchClassN::<22>::new(17));
        let g = adapter.interval(&av, &bv).unwrap();
        let bv2 = adapter.translate(&av, &g).unwrap();
        assert_eq!(bv2, bv);
    }
}

// ============================================================================
// DynCyclicTower
// ============================================================================

/// Object-safe view of a [`neume_cat::traits::CyclicTower`] instance.
///
/// The `CyclicTower` trait is already object-safe (no associated types, no
/// `Self` arguments other than `&self`), so the adapter is mostly a pass-
/// through. We supply a name and a default-projection function.
pub trait DynCyclicTower: Send + Sync {
    /// Registered recipe name (e.g. `"teental_16"`, `"gamelan_128_32_8"`).
    fn name(&self) -> &str;
    /// Number of levels in the tower (>= 1).
    fn depth(&self) -> usize;
    /// The period `n_i` at level `i`.
    fn period(&self, level: usize) -> u32;
    /// Project a tick from the top level down to `level` (reduces mod
    /// `period(level)`).
    fn project(&self, top_tick: u64, level: usize) -> u32;
}

/// Wrapper bridging a generic [`CyclicTower`] impl into [`DynCyclicTower`].
pub struct CyclicTowerAdapter<T: CyclicTower> {
    name: String,
    inner: T,
}

impl<T: CyclicTower> CyclicTowerAdapter<T> {
    /// Build an adapter from an already-constructed tower.
    pub fn new(name: impl Into<String>, inner: T) -> Self {
        Self {
            name: name.into(),
            inner,
        }
    }
}

impl<T: CyclicTower> DynCyclicTower for CyclicTowerAdapter<T> {
    fn name(&self) -> &str {
        &self.name
    }
    fn depth(&self) -> usize {
        self.inner.depth()
    }
    fn period(&self, level: usize) -> u32 {
        self.inner.period(level)
    }
    fn project(&self, top_tick: u64, level: usize) -> u32 {
        self.inner.project(top_tick, level)
    }
}

// ============================================================================
// DynAbelianGroup (covers DynLattice: the JI lattice is a free abelian group)
// ============================================================================

/// Object-safe view of a [`neume_cat::traits::AbelianGroup`] instance.
pub trait DynAbelianGroup: Send + Sync {
    /// Registered recipe name.
    fn name(&self) -> &str;
    /// Identity element as a [`ModelValue`].
    fn identity(&self) -> ModelValue;
    /// Binary operation.
    fn op(&self, a: &ModelValue, b: &ModelValue) -> Result<ModelValue, String>;
    /// Inverse.
    fn inverse(&self, a: &ModelValue) -> Result<ModelValue, String>;
    /// Canonical generators as `ModelValue`s.
    fn generators(&self) -> Vec<ModelValue>;
}

/// Wrapper bridging a generic [`AbelianGroup`] impl into [`DynAbelianGroup`].
pub struct AbelianGroupAdapter<G: AbelianGroup + ValueRoundTrip> {
    name: String,
    _phantom: PhantomData<fn() -> G>,
}

impl<G: AbelianGroup + ValueRoundTrip> AbelianGroupAdapter<G> {
    /// Build an adapter.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            _phantom: PhantomData,
        }
    }
}

impl<G: AbelianGroup + ValueRoundTrip> DynAbelianGroup for AbelianGroupAdapter<G> {
    fn name(&self) -> &str {
        &self.name
    }
    fn identity(&self) -> ModelValue {
        <G as Group>::to_value(&G::identity())
    }
    fn op(&self, a: &ModelValue, b: &ModelValue) -> Result<ModelValue, String> {
        let av = <G as Group>::from_value(a)?;
        let bv = <G as Group>::from_value(b)?;
        Ok(<G as Group>::to_value(&av.op(&bv)))
    }
    fn inverse(&self, a: &ModelValue) -> Result<ModelValue, String> {
        let av = <G as Group>::from_value(a)?;
        Ok(<G as Group>::to_value(&av.inverse()))
    }
    fn generators(&self) -> Vec<ModelValue> {
        G::generators().iter().map(<G as Group>::to_value).collect()
    }
}

// ============================================================================
// DynOperad
// ============================================================================

/// Object-safe view of a [`neume_cat::traits::Operad`] instance.
///
/// The associated `Op` type is erased to [`ModelValue`]. Erasure requires
/// that the operad's `Op` carrier implement [`ValueRoundTrip`] (see the
/// generic `OperadAdapter`); without it we couldn't shuttle ops through the
/// `&ModelValue` boundary.
pub trait DynOperad: Send + Sync {
    /// Registered operad name.
    fn name(&self) -> &str;
    /// Arity of an operation.
    fn arity(&self, op: &ModelValue) -> Result<usize, String>;
    /// The identity operation (arity 1).
    fn id(&self) -> ModelValue;
    /// Parallel substitution.
    fn compose(&self, outer: &ModelValue, inners: &[ModelValue]) -> Result<ModelValue, String>;
}

/// Wrapper bridging a generic [`Operad`] impl into [`DynOperad`], requiring
/// the `Op` carrier to round-trip through `ModelValue`.
pub struct OperadAdapter<O: Operad>
where
    O::Op: ValueRoundTrip,
{
    name: String,
    _phantom: PhantomData<fn() -> O>,
}

impl<O: Operad> OperadAdapter<O>
where
    O::Op: ValueRoundTrip,
{
    /// Build an adapter.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            _phantom: PhantomData,
        }
    }
}

impl<O: Operad> DynOperad for OperadAdapter<O>
where
    O::Op: ValueRoundTrip,
{
    fn name(&self) -> &str {
        &self.name
    }
    fn arity(&self, op: &ModelValue) -> Result<usize, String> {
        let v = O::Op::from_modelvalue(op)?;
        Ok(O::arity(&v))
    }
    fn id(&self) -> ModelValue {
        O::Op::to_modelvalue(&O::id())
    }
    fn compose(&self, outer: &ModelValue, inners: &[ModelValue]) -> Result<ModelValue, String> {
        let outer_v = O::Op::from_modelvalue(outer)?;
        let mut inner_vs: Vec<O::Op> = Vec::with_capacity(inners.len());
        for v in inners {
            inner_vs.push(O::Op::from_modelvalue(v)?);
        }
        Ok(O::Op::to_modelvalue(&O::compose(&outer_v, &inner_vs)))
    }
}

// ============================================================================
// DynSubstitutionAlgebra
// ============================================================================

/// Object-safe view of temporal-media ordered-hole substitution.
///
/// This interface preserves the useful substitution carrier without claiming
/// heterogeneous operad associativity.
pub trait DynSubstitutionAlgebra: Send + Sync {
    /// Registered substitution-algebra name.
    fn name(&self) -> &str;
    /// Number of ordered holes in an encoded operation.
    fn arity(&self, operation: &ModelValue) -> Result<usize, String>;
    /// Unary substitution identity.
    fn identity(&self) -> ModelValue;
    /// Substitute one encoded value into every ordered hole.
    fn substitute(&self, outer: &ModelValue, inners: &[ModelValue]) -> Result<ModelValue, String>;
}

/// Object-safe adapter for [`neume_cat::instances::temporal_media::TemporalMedia`].
pub struct TemporalMediaSubstitutionAdapter {
    name: String,
}

impl TemporalMediaSubstitutionAdapter {
    /// Construct a named temporal-media substitution adapter.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

impl DynSubstitutionAlgebra for TemporalMediaSubstitutionAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    fn arity(&self, operation: &ModelValue) -> Result<usize, String> {
        use neume_cat::instances::temporal_media::{TemporalMedia, Tree};

        Ok(TemporalMedia::arity(&Tree::from_modelvalue(operation)?))
    }

    fn identity(&self) -> ModelValue {
        use neume_cat::instances::temporal_media::{TemporalMedia, Tree};

        Tree::to_modelvalue(&TemporalMedia::identity())
    }

    fn substitute(&self, outer: &ModelValue, inners: &[ModelValue]) -> Result<ModelValue, String> {
        use neume_cat::instances::temporal_media::{TemporalMedia, Tree};

        let outer = Tree::from_modelvalue(outer)?;
        let inners = inners
            .iter()
            .map(Tree::from_modelvalue)
            .collect::<Result<Vec<_>, _>>()?;
        let expected = TemporalMedia::arity(&outer);
        let actual = inners.len();
        let result = TemporalMedia::substitute(&outer, &inners).ok_or_else(|| {
            format!("substitution arity mismatch: expected {expected}, got {actual}")
        })?;
        Ok(Tree::to_modelvalue(&result))
    }
}

// ============================================================================
// DynGroupoid
// ============================================================================

/// Object-safe view of a [`neume_cat::traits::Groupoid`] instance.
///
/// Both `Obj` and `Mor` associated types are erased to `ModelValue` via the
/// neume-cat `GroupoidValueRoundTrip` helper trait.
pub trait DynGroupoid: Send + Sync {
    /// Registered groupoid name (e.g. `"plr"`, `"indiscrete:24"`).
    fn name(&self) -> &str;
    /// Source object of a morphism.
    fn src(&self, f: &ModelValue) -> Result<ModelValue, String>;
    /// Target object of a morphism.
    fn tgt(&self, f: &ModelValue) -> Result<ModelValue, String>;
    /// Identity morphism at an object.
    fn id(&self, a: &ModelValue) -> Result<ModelValue, String>;
    /// Composition of two morphisms.
    ///
    /// Returns an error when the target of `f` does not match the source of `g`.
    fn compose(&self, f: &ModelValue, g: &ModelValue) -> Result<ModelValue, String>;
    /// Inverse of a morphism.
    fn inverse(&self, f: &ModelValue) -> Result<ModelValue, String>;
}

/// Wrapper bridging a generic [`Groupoid`] impl into [`DynGroupoid`],
/// requiring [`GroupoidValueRoundTrip`].
pub struct GroupoidAdapter<G: Groupoid + GroupoidValueRoundTrip + Default> {
    name: String,
    inner: G,
}

impl<G: Groupoid + GroupoidValueRoundTrip + Default> GroupoidAdapter<G> {
    /// Build an adapter.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            inner: G::default(),
        }
    }
}

impl<G: Groupoid + GroupoidValueRoundTrip + Default> DynGroupoid for GroupoidAdapter<G> {
    fn name(&self) -> &str {
        &self.name
    }
    fn src(&self, f: &ModelValue) -> Result<ModelValue, String> {
        let fv = G::mor_from_value(f)?;
        Ok(G::obj_to_value(&self.inner.src(&fv)))
    }
    fn tgt(&self, f: &ModelValue) -> Result<ModelValue, String> {
        let fv = G::mor_from_value(f)?;
        Ok(G::obj_to_value(&self.inner.tgt(&fv)))
    }
    fn id(&self, a: &ModelValue) -> Result<ModelValue, String> {
        let av = G::obj_from_value(a)?;
        Ok(G::mor_to_value(&self.inner.id(&av)))
    }
    fn compose(&self, f: &ModelValue, g: &ModelValue) -> Result<ModelValue, String> {
        let fv = G::mor_from_value(f)?;
        let gv = G::mor_from_value(g)?;
        let composed = self
            .inner
            .compose(&fv, &gv)
            .ok_or_else(|| "morphisms are not composable".to_owned())?;
        Ok(G::mor_to_value(&composed))
    }
    fn inverse(&self, f: &ModelValue) -> Result<ModelValue, String> {
        let fv = G::mor_from_value(f)?;
        Ok(G::mor_to_value(&self.inner.inverse(&fv)))
    }
}

#[cfg(test)]
mod dyn_others_tests {
    use super::*;
    use neume_cat::instances::cyclic_tower2::CyclicTower2;
    use neume_cat::instances::ensemble_operad::{EnsembleOp, EnsembleOperad};
    use neume_cat::instances::free_abelian::FreeAbelian;
    use neume_cat::instances::indiscrete_groupoid::{
        IndiscreteGroupoid, Mor as IndMor, Obj as IndObj,
    };
    use neume_cat::instances::temporal_media::Tree;
    use neume_cat::laws::ValueRoundTrip;

    #[test]
    fn cyclic_tower_adapter_exposes_depth_and_periods() {
        let adapter: Arc<dyn DynCyclicTower> =
            Arc::new(CyclicTowerAdapter::new("z24_to_z8", CyclicTower2::<24, 8>));
        assert_eq!(adapter.name(), "z24_to_z8");
        assert_eq!(adapter.depth(), 2);
        assert_eq!(adapter.period(0), 24);
        assert_eq!(adapter.period(1), 8);
        assert_eq!(adapter.project(25, 0), 1);
        assert_eq!(adapter.project(25, 1), 1);
    }

    #[test]
    fn abelian_group_adapter_obeys_op_and_inverse() {
        let adapter: Arc<dyn DynAbelianGroup> =
            Arc::new(AbelianGroupAdapter::<FreeAbelian<3>>::new("z3_lattice"));
        let id = adapter.identity();
        let basis: Vec<ModelValue> = adapter.generators();
        assert_eq!(basis.len(), 3);
        // op(id, gen[0]) == gen[0]
        let lhs = adapter.op(&id, &basis[0]).unwrap();
        assert_eq!(lhs, basis[0]);
        // op(gen[0], inverse(gen[0])) == id
        let inv = adapter.inverse(&basis[0]).unwrap();
        let lhs = adapter.op(&basis[0], &inv).unwrap();
        assert_eq!(lhs, id);
    }

    #[test]
    fn temporal_media_adapter_exposes_only_ordered_substitution() {
        let adapter: Arc<dyn DynSubstitutionAlgebra> =
            Arc::new(TemporalMediaSubstitutionAdapter::new("temporal_media"));
        assert_eq!(adapter.name(), "temporal_media");

        let id = adapter.identity();
        assert_eq!(adapter.arity(&id).unwrap(), 1);

        let outer = Tree::Seq(Box::new(Tree::Hole), Box::new(Tree::Hole));
        let inners = vec![
            Tree::to_modelvalue(&Tree::LeafA),
            Tree::to_modelvalue(&Tree::LeafB),
        ];
        let composed = adapter
            .substitute(&Tree::to_modelvalue(&outer), &inners)
            .unwrap();
        let expected =
            Tree::to_modelvalue(&Tree::Seq(Box::new(Tree::LeafA), Box::new(Tree::LeafB)));
        assert_eq!(composed, expected);
        assert_eq!(adapter.arity(&composed).unwrap(), 0);
        assert!(
            adapter
                .substitute(&Tree::to_modelvalue(&outer), &inners[..1])
                .is_err()
        );
    }

    #[test]
    fn operad_adapter_is_retained_for_lawful_ensemble_operad() {
        let adapter: Arc<dyn DynOperad> =
            Arc::new(OperadAdapter::<EnsembleOperad>::new("ensemble_roles"));
        let pair = EnsembleOp::scheme("pair", ["left", "right"]).unwrap();
        let solo = EnsembleOp::scheme("solo", ["voice"]).unwrap();
        assert_eq!(adapter.arity(&pair.to_modelvalue()).unwrap(), 2);
        let composed = adapter
            .compose(
                &pair.to_modelvalue(),
                &[solo.to_modelvalue(), solo.to_modelvalue()],
            )
            .unwrap();
        assert_eq!(adapter.arity(&composed).unwrap(), 2);
    }

    #[test]
    fn groupoid_adapter_round_trips_source_and_target() {
        let adapter: Arc<dyn DynGroupoid> = Arc::new(
            GroupoidAdapter::<IndiscreteGroupoid<4>>::new("indiscrete_4"),
        );
        let f = IndMor::<4>::new(1, 3);
        let fv = IndiscreteGroupoid::<4>::mor_to_value(&f);
        let src = adapter.src(&fv).unwrap();
        let tgt = adapter.tgt(&fv).unwrap();
        assert_eq!(
            src,
            IndiscreteGroupoid::<4>::obj_to_value(&IndObj::<4>::new(1))
        );
        assert_eq!(
            tgt,
            IndiscreteGroupoid::<4>::obj_to_value(&IndObj::<4>::new(3))
        );

        // inverse(f) has swapped endpoints.
        let inv = adapter.inverse(&fv).unwrap();
        assert_eq!(adapter.src(&inv).unwrap(), tgt);
        assert_eq!(adapter.tgt(&inv).unwrap(), src);

        // compose(f, inverse(f)) is the identity at src(f).
        let composed = adapter.compose(&fv, &inv).unwrap();
        let expected = adapter.id(&src).unwrap();
        assert_eq!(composed, expected);

        let unrelated = IndMor::<4>::new(0, 2);
        let unrelated_value = IndiscreteGroupoid::<4>::mor_to_value(&unrelated);
        assert!(adapter.compose(&fv, &unrelated_value).is_err());
    }
}
