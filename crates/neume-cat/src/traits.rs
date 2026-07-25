//! Rust trait surface for the categorical primitives.
//!
//! These traits mirror the [`crate::theories`] theories one-for-one. Each trait
//! impl is expected to also register a [`panproto_gat::Model`] of the corresponding
//! theory and to pass [`panproto_gat::check_model`] for the bundled axiom set; the
//! `check_*_model` bridge functions in [`crate::laws`] run that check over a finite
//! carrier, and the crate's tests exercise it on both exhaustive finite carriers
//! and property-generated `Zn` sub-carriers.

use core::fmt::Debug;

/// A group.
///
/// Carries an identity, a binary operation, and an inverse. The three group axioms
/// (left identity, right identity, associativity, inverse) are stated in
/// [`crate::theories::group`] as equations and verified by `check_model`. The
/// `to_value` and `from_value` round-trip is the contract that lets a Rust impl
/// stand in as the carrier of a [`panproto_gat::Model`] sort.
pub trait Group: Sized + Clone + PartialEq + Eq + Debug + Send + Sync + 'static {
    /// The identity element.
    #[must_use]
    fn identity() -> Self;

    /// The binary operation. Associative; identity is two-sided; inverses are total.
    #[must_use]
    fn op(&self, other: &Self) -> Self;

    /// The (two-sided) inverse.
    #[must_use]
    fn inverse(&self) -> Self;

    /// Project to a [`panproto_gat::ModelValue`] for theory-model interop.
    fn to_value(&self) -> panproto_gat::ModelValue;

    /// Recover from a [`panproto_gat::ModelValue`] produced by [`Self::to_value`].
    ///
    /// # Errors
    ///
    /// Returns `Err` when `v` is not a valid encoding of `Self`.
    fn from_value(v: &panproto_gat::ModelValue) -> Result<Self, String>;
}

/// A right action of a group `G` on `Self`.
///
/// Compatibility law `x.act(g.op(h)) == x.act(g).act(h)` and identity law
/// `x.act(&G::identity()) == x` live in [`crate::theories::group_action`] and are
/// verified by `check_model`.
pub trait GroupAction<G: Group>: Sized + Clone + PartialEq + Debug + Send + Sync + 'static {
    /// Act on the right by `g`.
    #[must_use]
    fn act(&self, g: &G) -> Self;
}

/// A small category with explicitly typed partial composition.
///
/// Composition is defined exactly when `tgt(f) == src(g)`, follows the
/// left-to-right convention “first `f`, then `g`,” preserves the outer
/// endpoints, has two-sided identities, and is associative on composable
/// triples. [`crate::laws::check_category_model`] checks those laws
/// exhaustively for complete finite carriers.
pub trait Category: Sized + Send + Sync + 'static {
    /// Object type.
    type Obj: Clone + PartialEq + Eq + Debug + Send + Sync + 'static;

    /// Morphism type. Every value has one source and one target object.
    type Mor: Clone + PartialEq + Eq + Debug + Send + Sync + 'static;

    /// Return the source object of `f`.
    #[must_use]
    fn src(&self, f: &Self::Mor) -> Self::Obj;

    /// Return the target object of `f`.
    #[must_use]
    fn tgt(&self, f: &Self::Mor) -> Self::Obj;

    /// Construct the identity morphism at `object`.
    #[must_use]
    fn id(&self, object: &Self::Obj) -> Self::Mor;

    /// Compose `f : a -> b` with `g : b -> c`.
    ///
    /// Returns `None` exactly when the adjacent endpoints do not match.
    #[must_use]
    fn compose(&self, f: &Self::Mor, g: &Self::Mor) -> Option<Self::Mor>;
}

/// Algebra of sequential path composition and deterministic alternative
/// selection.
///
/// Implementations are expected to satisfy the base equations in
/// [`crate::theories::weighted_path::theory`]:
///
/// - [`Self::sequential`] and [`Self::one`] form a monoid;
/// - [`Self::alternative`] and [`Self::zero`] form a commutative idempotent
///   monoid; and
/// - [`Self::zero`] annihilates [`Self::sequential`] on both sides.
///
/// Those laws do **not** imply distributivity. Consequently this trait alone
/// does not claim a semiring. Use [`DistributiveWeightedPathAlgebra`] only
/// when the two distributive laws have also been established.
pub trait WeightedPathAlgebra: Clone + Send + Sync + 'static {
    /// Weight carrier, including a distinct hard-infeasibility value.
    type Weight: Clone + PartialEq + Eq + Debug + Send + Sync + 'static;

    /// Hard infeasibility, also the identity for alternative selection.
    #[must_use]
    fn zero(&self) -> Self::Weight;

    /// The reachable empty path, also the identity for sequential composition.
    #[must_use]
    fn one(&self) -> Self::Weight;

    /// Combine two consecutive path segments.
    #[must_use]
    fn sequential(&self, left: &Self::Weight, right: &Self::Weight) -> Self::Weight;

    /// Deterministically retain the no-worse path weight.
    #[must_use]
    fn alternative(&self, left: &Self::Weight, right: &Self::Weight) -> Self::Weight;

    /// The canonical preorder induced by idempotent alternative selection.
    ///
    /// `left` is no worse than `right` exactly when choosing between them
    /// yields `left`. On a lawful commutative idempotent alternative monoid
    /// this relation is a partial order on the weight values. Implementations
    /// with observationally equivalent but unequal values should call it only
    /// a preorder.
    #[must_use]
    fn no_worse_than(&self, left: &Self::Weight, right: &Self::Weight) -> bool {
        self.alternative(left, right) == *left
    }
}

/// Witness that a [`WeightedPathAlgebra`] is an idempotent semiring.
///
/// Implementing this marker is a mathematical assertion that sequential
/// composition distributes over alternative selection on both sides. The
/// Panproto bridge [`crate::laws::check_weighted_path_semiring_model`] checks
/// that assertion on a supplied bounded carrier.
///
/// This semiring is not automatically a category. It can serve as the monoidal
/// preorder enriching a category only after hom-weights and monotone, unital
/// composition satisfying the enriched identity and triangle laws have also
/// been supplied.
pub trait DistributiveWeightedPathAlgebra: WeightedPathAlgebra {}

/// A small groupoid: a category in which every morphism is invertible.
///
/// Each morphism has a designated source and target object; composition is
/// defined when the target of the first equals the source of the second. The
/// inverse is two-sided. Axioms live in [`crate::theories::groupoid`] and are
/// verified by `check_model` on a finite carrier of objects and morphisms.
pub trait Groupoid: Sized + Send + Sync + 'static {
    /// Object type.
    type Obj: Clone + PartialEq + Eq + Debug + Send + Sync + 'static;

    /// Morphism type. Every morphism implicitly carries its source and target.
    type Mor: Clone + PartialEq + Eq + Debug + Send + Sync + 'static;

    /// The source object of a morphism.
    #[must_use]
    fn src(&self, f: &Self::Mor) -> Self::Obj;

    /// The target object of a morphism.
    #[must_use]
    fn tgt(&self, f: &Self::Mor) -> Self::Obj;

    /// The identity morphism at an object.
    #[must_use]
    fn id(&self, a: &Self::Obj) -> Self::Mor;

    /// Composition of two morphisms.
    ///
    /// Returns `None` exactly when `tgt(f) != src(g)`.
    #[must_use]
    fn compose(&self, f: &Self::Mor, g: &Self::Mor) -> Option<Self::Mor>;

    /// The (two-sided) inverse.
    #[must_use]
    fn inverse(&self, f: &Self::Mor) -> Self::Mor;
}

/// Forgetful embedding of a [`Groupoid`] into its underlying [`Category`].
///
/// The wrapper deliberately exposes no inverse operation. It lets invertible
/// models such as the PLR groupoid satisfy ordinary category consumers
/// without weakening the existing groupoid abstraction or duplicating its
/// composition implementation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UnderlyingCategory<G>(pub G);

impl<G: Groupoid> Category for UnderlyingCategory<G> {
    type Obj = G::Obj;
    type Mor = G::Mor;

    fn src(&self, f: &Self::Mor) -> Self::Obj {
        self.0.src(f)
    }

    fn tgt(&self, f: &Self::Mor) -> Self::Obj {
        self.0.tgt(f)
    }

    fn id(&self, object: &Self::Obj) -> Self::Mor {
        self.0.id(object)
    }

    fn compose(&self, f: &Self::Mor, g: &Self::Mor) -> Option<Self::Mor> {
        self.0.compose(f, g)
    }
}

/// A free abelian group: a Group that is also commutative.
///
/// The Group trait already supplies identity, op, and inverse. This trait is a
/// marker plus a witness method [`Self::generators`] used by tests and by
/// neume's recipe registry to enumerate the canonical generators of the
/// lattice (e.g. the rank-many basis vectors).
pub trait AbelianGroup: Group {
    /// The canonical generators of the group, one per rank.
    #[must_use]
    fn generators() -> Vec<Self>;
}

/// A `k`-level cyclic tower: a finite chain of cyclic groups linked by quotient
/// maps. Each `level(i)` is `Z/n_i Z` with `n_{i+1} | n_i`; the quotient
/// `quotient(i): Z/n_i Z -> Z/n_{i+1} Z` is the canonical surjective group
/// homomorphism `x ↦ x mod n_{i+1}`.
///
/// Models nested cyclic metric structures: gamelan gong/kenong/kethuk, tala
/// anga, usul vurus, the western bar/beat/division metric tower. Two-level
/// axioms (the homomorphism laws) are stated in [`crate::theories::cyclic_tower`]
/// and certified by `check_model`; the `k`-level case factors as a sequence of
/// two-level certifications.
pub trait CyclicTower: Sized + Send + Sync + 'static {
    /// Number of levels in the tower (must be >= 1).
    fn depth(&self) -> usize;

    /// The period `n_i` at level `i`. Must satisfy `period(i+1) | period(i)` for
    /// all `i < depth - 1`.
    #[must_use]
    fn period(&self, level: usize) -> u32;

    /// Project a tick count at the top level down to the given level.
    /// Equivalent to repeated application of the canonical quotient maps.
    /// Returns the tick reduced mod `period(level)`.
    #[must_use]
    fn project(&self, top_tick: u64, level: usize) -> u32 {
        let p = u64::from(self.period(level));
        (top_tick % p) as u32
    }
}

/// A one-color, non-symmetric set-based operad in the sense of May (1972).
///
/// `Self::Op` is the disjoint union of operation sets at every arity; the
/// arity of a concrete operation is recovered by [`Self::arity`]. The operad
/// laws (left unit, right unit, arity preservation, and heterogeneous
/// parallel-substitution associativity) can be checked on a bounded carrier
/// with [`crate::operad::check_bounded_operad_laws`].
///
/// Use [`crate::ColoredOperad`] when operations have typed input and output
/// colors. A colored identity exists at every color and ill-typed
/// substitution is outside the composition domain; choosing one arbitrary
/// identity does not make a typed substitution system an operad.
pub trait Operad: Send + Sync + 'static {
    /// The underlying operation set (a disjoint union over arities).
    type Op: Clone + PartialEq + Eq + Debug + Send + Sync + 'static;

    /// The arity of an operation.
    #[must_use]
    fn arity(op: &Self::Op) -> usize;

    /// The identity operation. Has arity 1; satisfies the unit laws
    /// `compose(id, [x]) = x` and `compose(x, [id; arity(x)]) = x`.
    #[must_use]
    fn id() -> Self::Op;

    /// Parallel substitution: substitute `inners[i]` at the `i`-th input
    /// position of `outer`. Requires `inners.len() == arity(outer)`. The
    /// arity of the result is `sum(arity(g) for g in inners)`.
    #[must_use]
    fn compose(outer: &Self::Op, inners: &[Self::Op]) -> Self::Op;
}

/// An endofunctor `F : Set → Set` in the GAT-based HKT encoding.
///
/// The associated type `Wrapped<T>` is `F(T)`. Implementations must satisfy
/// the functor laws (identity and composition preservation); the
/// [`crate::theories::functor`] theory states them as equations and
/// [`crate::laws`] provides a `check_functor_model` bridge that certifies
/// them on a finite carrier.
pub trait Functor: Send + Sync + 'static {
    /// The functor's action on objects.
    type Wrapped<T>;

    /// The functor's action on morphisms.
    #[must_use]
    fn fmap<A, B, F: Fn(&A) -> B>(fa: &Self::Wrapped<A>, f: F) -> Self::Wrapped<B>;
}

/// An applicative functor (McBride & Paterson 2008): a functor with `pure`
/// and `<*>` ("ap") that lets us lift `n`-ary pure functions into `F`.
/// Applicative laws (identity, composition, homomorphism, interchange) are
/// stated in [`crate::theories::applicative`] and certified by
/// `check_applicative_model`.
pub trait Applicative: Functor {
    /// `pure : A → F(A)`.
    #[must_use]
    fn pure<A>(a: A) -> Self::Wrapped<A>;

    /// `<*> : F(A → B) × F(A) → F(B)`. Encoded with a function-value form;
    /// the wrapped continuation is supplied as a `Fn` closure.
    #[must_use]
    fn ap<A, B, F: Fn(&A) -> B>(ff: &Self::Wrapped<F>, fa: &Self::Wrapped<A>) -> Self::Wrapped<B>;
}

/// An `F`-coalgebra `(X, c : X → F(X))` for a chosen endofunctor `F`. The
/// `step` method evaluates one transition through the structure map; iterating
/// `step` simulates the coinductive unfold. Axioms (`head ∘ c = id`,
/// `step = tail ∘ c`) live in [`crate::theories::coalgebra`] and are
/// certified by `check_coalgebra_model`.
pub trait Coalgebra: Send + Sync + 'static {
    /// The coalgebra carrier.
    type X: Clone + PartialEq + Debug + Send + Sync + 'static;
    /// The functor-applied carrier.
    type FX: Clone + PartialEq + Debug + Send + Sync + 'static;

    /// The structure map.
    #[must_use]
    fn c(x: &Self::X) -> Self::FX;

    /// The functorial "head".
    #[must_use]
    fn head(fx: &Self::FX) -> Self::X;

    /// The functorial "tail".
    #[must_use]
    fn tail(fx: &Self::FX) -> Self::X;

    /// One step: `step(x) = tail(c(x))`.
    #[must_use]
    fn step(x: &Self::X) -> Self::X {
        Self::tail(&Self::c(x))
    }
}

/// A monad on Set in the Kleisli presentation.
///
/// `pure` is the unit `η : Id ⇒ T`; `bind` is the Kleisli `>>=`. Monad laws
/// (left identity, right identity, associativity) live in
/// [`crate::theories::monad`] and are verified by `check_monad_model`.
pub trait Monad: Functor {
    /// Monad unit `pure : A → T(A)`.
    #[must_use]
    fn pure<A>(a: A) -> Self::Wrapped<A>;

    /// Monad bind `bind : T(A) × (A → T(B)) → T(B)`.
    #[must_use]
    fn bind<A, B, K: Fn(&A) -> Self::Wrapped<B>>(m: &Self::Wrapped<A>, k: K) -> Self::Wrapped<B>;
}

/// A comonad on Set: the categorical dual of [`Monad`].
///
/// `extract : W(A) → A` is the counit; `extend : W(A) × (W(A) → B) → W(B)` is
/// dual to bind. Comonad laws (left identity, right identity, associativity)
/// live in [`crate::theories::comonad`] and are verified by
/// `check_comonad_model`.
///
/// `extend` requires `A: Clone` so the wrapped input can be split into the
/// sub-views needed by the supplied continuation. This matches Haskell's
/// implicit value semantics for `extend :: w a -> (w a -> b) -> w b` when
/// rendered into Rust's explicit ownership model.
pub trait Comonad: Functor {
    /// Comonad counit `extract : W(A) → A`.
    #[must_use]
    fn extract<A: Clone>(wa: &Self::Wrapped<A>) -> A;

    /// Comonad extend `extend : W(A) × (W(A) → B) → W(B)`. Requires `A: Clone`
    /// because typical comonadic functors must reconstruct sub-views of the
    /// input wrapped value to feed the continuation.
    #[must_use]
    fn extend<A: Clone, B, K: Fn(&Self::Wrapped<A>) -> B>(
        wa: &Self::Wrapped<A>,
        k: K,
    ) -> Self::Wrapped<B>;
}

/// A Generalized Interval System (Lewin): a simply transitive right action of a group.
///
/// `interval(a, b)` returns the unique `g` such that `translate(a, &g) == b`. The
/// round-trip axiom `translate(a, &interval(a, b)) == b` lives in
/// [`crate::theories::gis`] and is verified by `check_model`.
pub trait Gis: GroupAction<<Self as Gis>::G> + Sized + Eq {
    /// The interval group acting simply transitively.
    type G: Group;

    /// The unique group element carrying `a` to `b`.
    #[must_use]
    fn interval(a: &Self, b: &Self) -> Self::G;

    /// Translate `a` by `g`. Equivalent to `a.act(g)`; provided for callers who
    /// want the GIS surface rather than the underlying [`GroupAction`].
    #[inline]
    #[must_use]
    fn translate(a: &Self, g: &Self::G) -> Self {
        a.act(g)
    }
}
