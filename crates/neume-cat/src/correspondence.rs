//! Finite typed correspondences and their pure-Rust law checker.
//!
//! # Representation decision: relations, not spans or cospans
//!
//! A correspondence from a finite entity set `S` to a finite entity set `T`
//! is a sparse, labelled relation `S × T`. This is an intentional quotient of
//! a span: two apex witnesses with the same endpoints and the same accumulated
//! evidence are not kept as distinct identity-bearing nodes.
//!
//! That choice is appropriate for this semantic layer because relational
//! composition is strictly associative and its diagonal identities are equal
//! in Rust, not merely isomorphic up to apex renaming. It represents all five
//! required shapes without special cases:
//!
//! - a continuation is a one-to-one related pair;
//! - a split is a source related to several targets;
//! - a merge is several sources related to one target;
//! - an entry is a target with no predecessor; and
//! - an exit is a source with no successor.
//!
//! Entry and exit are therefore typed endpoint facts, not edges to an opaque
//! sentinel entity. They cannot accidentally compose into a false continuation.
//! If a later layer needs distinct apex identities even after their evidence is
//! equal, it needs a span model and a quotient-by-isomorphism law; this module
//! deliberately makes no such claim.
//!
//! # Labels, decorations, and costs
//!
//! Matrix-style relational composition needs a lawful idempotent semiring of
//! branch labels: sequential multiplication combines adjacent evidence, and
//! alternative addition combines parallel middle paths. [`WitnessAlgebra`]
//! constructs one without conflating alternatives: a branch label is a finite
//! ordered set of [`Witness`] values. Decorations and costs each need only a
//! [`LawfulSequentialMonoid`]; witnesses combine them componentwise, while set
//! union supplies deterministic idempotent alternatives.
//!
//! [`WeightedCorrespondenceAlgebra`] delegates directly to an existing
//! [`crate::DistributiveWeightedPathAlgebra`]. The stronger bound is essential:
//! a generic [`crate::WeightedPathAlgebra`] need not distribute over
//! alternatives, so using one for matrix composition could break category
//! associativity.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;

use crate::{Category, DistributiveWeightedPathAlgebra};

/// A type with an associative sequential operation and a two-sided identity.
///
/// Implementing this trait is a mathematical assertion of the monoid laws.
/// [`WitnessAlgebra`] needs no commutativity: decoration traces may be
/// order-sensitive.
pub trait LawfulSequentialMonoid:
    Clone + PartialEq + Eq + PartialOrd + Ord + fmt::Debug + Send + Sync + 'static
{
    /// The empty decoration or zero-length finite cost.
    #[must_use]
    fn identity() -> Self;

    /// Associative left-to-right combination.
    #[must_use]
    fn combine(&self, later: &Self) -> Self;
}

impl LawfulSequentialMonoid for () {
    fn identity() -> Self {}

    fn combine(&self, _later: &Self) -> Self {}
}

impl LawfulSequentialMonoid for crate::instances::weighted_path::Natural {
    fn identity() -> Self {
        Self::zero()
    }

    fn combine(&self, later: &Self) -> Self {
        self.plus(later)
    }
}

impl<const N: usize> LawfulSequentialMonoid for crate::instances::weighted_path::CostVector<N> {
    fn identity() -> Self {
        Self::zero()
    }

    fn combine(&self, later: &Self) -> Self {
        self.plus(later)
    }
}

/// An ordered trace useful as a typed decoration monoid.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DecorationSequence<T>(Vec<T>);

impl<T> DecorationSequence<T> {
    /// Construct an ordered decoration trace.
    #[must_use]
    pub const fn new(items: Vec<T>) -> Self {
        Self(items)
    }

    /// Borrow the trace.
    #[must_use]
    pub fn items(&self) -> &[T] {
        &self.0
    }
}

impl<T> LawfulSequentialMonoid for DecorationSequence<T>
where
    T: Clone + PartialEq + Eq + PartialOrd + Ord + fmt::Debug + Send + Sync + 'static,
{
    fn identity() -> Self {
        Self(Vec::new())
    }

    fn combine(&self, later: &Self) -> Self {
        let mut items = Vec::with_capacity(self.0.len() + later.0.len());
        items.extend(self.0.iter().cloned());
        items.extend(later.0.iter().cloned());
        Self(items)
    }
}

/// One typed explanation and exact cost for a relation branch.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Witness<D, C> {
    /// Typed, order-sensitive branch decoration.
    pub decoration: D,
    /// Exact branch cost.
    pub cost: C,
}

impl<D, C> Witness<D, C> {
    /// Construct one witness.
    #[must_use]
    pub const fn new(decoration: D, cost: C) -> Self {
        Self { decoration, cost }
    }
}

/// A deterministic finite set of alternative branch witnesses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WitnessSet<D: Ord, C: Ord>(BTreeSet<Witness<D, C>>);

impl<D: Ord, C: Ord> WitnessSet<D, C> {
    /// No possible branch.
    #[must_use]
    pub const fn empty() -> Self {
        Self(BTreeSet::new())
    }

    /// A single possible branch.
    #[must_use]
    pub fn singleton(witness: Witness<D, C>) -> Self {
        Self(BTreeSet::from([witness]))
    }

    /// Number of distinct witnesses.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether no witness makes this branch possible.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Iterate in stable decoration/cost order.
    pub fn iter(&self) -> impl Iterator<Item = &Witness<D, C>> {
        self.0.iter()
    }
}

/// Label algebra required for associative correspondence composition.
///
/// `sequential`/`one` and `alternative`/`zero` must each be monoids;
/// `alternative` must additionally be commutative and idempotent; `zero` must
/// annihilate `sequential`; and `sequential` must distribute over
/// `alternative` on both sides. These are precisely the idempotent-semiring
/// laws used by sparse matrix multiplication.
pub trait CorrespondenceAlgebra: Clone + Send + Sync + 'static {
    /// Per-branch label.
    type Label: Clone + PartialEq + Eq + fmt::Debug + Send + Sync + 'static;

    /// Impossible branch.
    #[must_use]
    fn zero(&self) -> Self::Label;

    /// Identity branch.
    #[must_use]
    fn one(&self) -> Self::Label;

    /// Compose adjacent branch evidence.
    #[must_use]
    fn sequential(&self, earlier: &Self::Label, later: &Self::Label) -> Self::Label;

    /// Combine parallel middle paths.
    #[must_use]
    fn alternative(&self, left: &Self::Label, right: &Self::Label) -> Self::Label;

    /// Whether a label is the impossible branch.
    #[must_use]
    fn is_zero(&self, label: &Self::Label) -> bool {
        *label == self.zero()
    }
}

/// Idempotent-semiring law checked for a correspondence label algebra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CorrespondenceAlgebraLaw {
    /// A bounded check needs at least one caller-supplied label.
    NonEmptyCarrier,
    /// `is_zero` agrees exactly with equality to [`CorrespondenceAlgebra::zero`].
    ZeroRecognition,
    /// Alternative composition has a left zero identity.
    AlternativeLeftIdentity,
    /// Alternative composition has a right zero identity.
    AlternativeRightIdentity,
    /// Alternative composition is associative.
    AlternativeAssociativity,
    /// Alternative composition is commutative.
    AlternativeCommutativity,
    /// Alternative composition is idempotent.
    AlternativeIdempotence,
    /// Sequential composition has a left one identity.
    SequentialLeftIdentity,
    /// Sequential composition has a right one identity.
    SequentialRightIdentity,
    /// Sequential composition is associative.
    SequentialAssociativity,
    /// Zero annihilates sequential composition on the left.
    SequentialLeftAnnihilation,
    /// Zero annihilates sequential composition on the right.
    SequentialRightAnnihilation,
    /// Sequential composition distributes over alternatives on the left.
    LeftDistributivity,
    /// Sequential composition distributes over alternatives on the right.
    RightDistributivity,
}

impl CorrespondenceAlgebraLaw {
    /// Stable registration-facing law name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NonEmptyCarrier => "correspondence_non_empty_carrier",
            Self::ZeroRecognition => "correspondence_zero_recognition",
            Self::AlternativeLeftIdentity => "correspondence_alternative_left_identity",
            Self::AlternativeRightIdentity => "correspondence_alternative_right_identity",
            Self::AlternativeAssociativity => "correspondence_alternative_associativity",
            Self::AlternativeCommutativity => "correspondence_alternative_commutativity",
            Self::AlternativeIdempotence => "correspondence_alternative_idempotence",
            Self::SequentialLeftIdentity => "correspondence_sequential_left_identity",
            Self::SequentialRightIdentity => "correspondence_sequential_right_identity",
            Self::SequentialAssociativity => "correspondence_sequential_associativity",
            Self::SequentialLeftAnnihilation => "correspondence_sequential_left_annihilation",
            Self::SequentialRightAnnihilation => "correspondence_sequential_right_annihilation",
            Self::LeftDistributivity => "correspondence_left_distributivity",
            Self::RightDistributivity => "correspondence_right_distributivity",
        }
    }
}

/// One reproducible bounded correspondence-algebra law violation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrespondenceAlgebraViolation {
    /// Violated named law.
    pub law: CorrespondenceAlgebraLaw,
    /// Indices into the checked carrier, in variable order.
    pub assignment: Vec<usize>,
    /// Exact failed comparison.
    pub detail: String,
}

/// Exhaustively check the idempotent-semiring laws used by sparse
/// correspondence composition.
///
/// The checker adds `zero` and `one` to the caller's samples, then checks every
/// unary, binary, and ternary assignment from that bounded carrier. Derived
/// values need not occur in the input slice. An empty violation list is a
/// global proof only when the supplied samples exhaust the claimed finite
/// label carrier.
#[must_use]
pub fn check_correspondence_algebra_laws<A>(
    algebra: &A,
    samples: &[A::Label],
) -> Vec<CorrespondenceAlgebraViolation>
where
    A: CorrespondenceAlgebra,
{
    let mut violations = Vec::new();
    if samples.is_empty() {
        violations.push(CorrespondenceAlgebraViolation {
            law: CorrespondenceAlgebraLaw::NonEmptyCarrier,
            assignment: Vec::new(),
            detail: "no caller-supplied correspondence labels".to_owned(),
        });
        return violations;
    }

    let zero = algebra.zero();
    let one = algebra.one();
    let mut carrier = samples.to_vec();
    if !carrier.contains(&zero) {
        carrier.push(zero.clone());
    }
    if !carrier.contains(&one) {
        carrier.push(one.clone());
    }
    for (x_index, x) in carrier.iter().enumerate() {
        if algebra.is_zero(x) != (*x == zero) {
            violations.push(CorrespondenceAlgebraViolation {
                law: CorrespondenceAlgebraLaw::ZeroRecognition,
                assignment: vec![x_index],
                detail: format!(
                    "is_zero({x:?})={} but equality to zero is {}",
                    algebra.is_zero(x),
                    *x == zero
                ),
            });
        }
    }

    let mut record = |law, assignment, left: &A::Label, right: &A::Label| {
        if left != right {
            violations.push(CorrespondenceAlgebraViolation {
                law,
                assignment,
                detail: format!("{left:?} != {right:?}"),
            });
        }
    };

    for (x_index, x) in carrier.iter().enumerate() {
        record(
            CorrespondenceAlgebraLaw::AlternativeLeftIdentity,
            vec![x_index],
            &algebra.alternative(&zero, x),
            x,
        );
        record(
            CorrespondenceAlgebraLaw::AlternativeRightIdentity,
            vec![x_index],
            &algebra.alternative(x, &zero),
            x,
        );
        record(
            CorrespondenceAlgebraLaw::AlternativeIdempotence,
            vec![x_index],
            &algebra.alternative(x, x),
            x,
        );
        record(
            CorrespondenceAlgebraLaw::SequentialLeftIdentity,
            vec![x_index],
            &algebra.sequential(&one, x),
            x,
        );
        record(
            CorrespondenceAlgebraLaw::SequentialRightIdentity,
            vec![x_index],
            &algebra.sequential(x, &one),
            x,
        );
        record(
            CorrespondenceAlgebraLaw::SequentialLeftAnnihilation,
            vec![x_index],
            &algebra.sequential(&zero, x),
            &zero,
        );
        record(
            CorrespondenceAlgebraLaw::SequentialRightAnnihilation,
            vec![x_index],
            &algebra.sequential(x, &zero),
            &zero,
        );

        for (y_index, y) in carrier.iter().enumerate() {
            record(
                CorrespondenceAlgebraLaw::AlternativeCommutativity,
                vec![x_index, y_index],
                &algebra.alternative(x, y),
                &algebra.alternative(y, x),
            );
            for (z_index, z) in carrier.iter().enumerate() {
                record(
                    CorrespondenceAlgebraLaw::AlternativeAssociativity,
                    vec![x_index, y_index, z_index],
                    &algebra.alternative(&algebra.alternative(x, y), z),
                    &algebra.alternative(x, &algebra.alternative(y, z)),
                );
                record(
                    CorrespondenceAlgebraLaw::SequentialAssociativity,
                    vec![x_index, y_index, z_index],
                    &algebra.sequential(&algebra.sequential(x, y), z),
                    &algebra.sequential(x, &algebra.sequential(y, z)),
                );
                record(
                    CorrespondenceAlgebraLaw::LeftDistributivity,
                    vec![x_index, y_index, z_index],
                    &algebra.sequential(x, &algebra.alternative(y, z)),
                    &algebra.alternative(&algebra.sequential(x, y), &algebra.sequential(x, z)),
                );
                record(
                    CorrespondenceAlgebraLaw::RightDistributivity,
                    vec![x_index, y_index, z_index],
                    &algebra.sequential(&algebra.alternative(x, y), z),
                    &algebra.alternative(&algebra.sequential(x, z), &algebra.sequential(y, z)),
                );
            }
        }
    }
    violations
}

/// Free deterministic witness-set algebra derived from two monoids.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct WitnessAlgebra<D, C>(PhantomData<fn() -> (D, C)>);

impl<D, C> Copy for WitnessAlgebra<D, C> {}

impl<D, C> Clone for WitnessAlgebra<D, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D, C> WitnessAlgebra<D, C> {
    /// Construct the stateless algebra.
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<D, C> CorrespondenceAlgebra for WitnessAlgebra<D, C>
where
    D: LawfulSequentialMonoid,
    C: LawfulSequentialMonoid,
{
    type Label = WitnessSet<D, C>;

    fn zero(&self) -> Self::Label {
        WitnessSet::empty()
    }

    fn one(&self) -> Self::Label {
        WitnessSet::singleton(Witness::new(D::identity(), C::identity()))
    }

    fn sequential(&self, earlier: &Self::Label, later: &Self::Label) -> Self::Label {
        let mut witnesses = BTreeSet::new();
        for left in earlier.iter() {
            for right in later.iter() {
                witnesses.insert(Witness::new(
                    left.decoration.combine(&right.decoration),
                    left.cost.combine(&right.cost),
                ));
            }
        }
        WitnessSet(witnesses)
    }

    fn alternative(&self, left: &Self::Label, right: &Self::Label) -> Self::Label {
        WitnessSet(left.0.union(&right.0).cloned().collect())
    }
}

/// Correspondence-label adapter for a distributive weighted-path algebra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedCorrespondenceAlgebra<A>(A);

impl<A> WeightedCorrespondenceAlgebra<A> {
    /// Wrap a weighted-path algebra whose distributivity is established.
    #[must_use]
    pub const fn new(algebra: A) -> Self {
        Self(algebra)
    }

    /// Borrow the weighted-path algebra.
    #[must_use]
    pub const fn inner(&self) -> &A {
        &self.0
    }
}

impl<A> CorrespondenceAlgebra for WeightedCorrespondenceAlgebra<A>
where
    A: DistributiveWeightedPathAlgebra,
{
    type Label = A::Weight;

    fn zero(&self) -> Self::Label {
        self.0.zero()
    }

    fn one(&self) -> Self::Label {
        self.0.one()
    }

    fn sequential(&self, earlier: &Self::Label, later: &Self::Label) -> Self::Label {
        self.0.sequential(earlier, later)
    }

    fn alternative(&self, left: &Self::Label, right: &Self::Label) -> Self::Label {
        self.0.alternative(left, right)
    }
}

/// A finite, deterministically ordered set of caller-owned entity IDs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntitySet<I>(BTreeSet<I>);

impl<I> EntitySet<I>
where
    I: Clone + Ord,
{
    /// Construct a finite entity set without silently removing duplicates.
    ///
    /// # Errors
    ///
    /// Returns [`EntitySetError::DuplicateEntity`] for the first repeated ID.
    pub fn new(entities: impl IntoIterator<Item = I>) -> Result<Self, EntitySetError<I>> {
        let mut set = BTreeSet::new();
        for entity in entities {
            if !set.insert(entity.clone()) {
                return Err(EntitySetError::DuplicateEntity(entity));
            }
        }
        Ok(Self(set))
    }

    /// Number of entities.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the set is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether this set contains `entity`.
    #[must_use]
    pub fn contains(&self, entity: &I) -> bool {
        self.0.contains(entity)
    }

    /// Iterate in stable identifier order.
    pub fn iter(&self) -> impl Iterator<Item = &I> {
        self.0.iter()
    }
}

/// Invalid finite entity-set construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntitySetError<I> {
    /// An identifier occurred more than once.
    DuplicateEntity(I),
}

impl<I: fmt::Debug> fmt::Display for EntitySetError<I> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateEntity(entity) => {
                write!(formatter, "duplicate entity identifier {entity:?}")
            }
        }
    }
}

impl<I: fmt::Debug> std::error::Error for EntitySetError<I> {}

/// One sparse branch in a correspondence constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch<I, L> {
    /// Source entity.
    pub source: I,
    /// Target entity.
    pub target: I,
    /// Typed evidence/cost label.
    pub label: L,
}

impl<I, L> Branch<I, L> {
    /// Construct a branch.
    #[must_use]
    pub const fn new(source: I, target: I, label: L) -> Self {
        Self {
            source,
            target,
            label,
        }
    }
}

/// A finite typed, labelled relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiniteCorrespondence<I: Ord, L> {
    source: EntitySet<I>,
    target: EntitySet<I>,
    branches: BTreeMap<(I, I), L>,
}

impl<I, L> FiniteCorrespondence<I, L>
where
    I: Clone + Ord,
{
    /// Source entity set.
    #[must_use]
    pub const fn source(&self) -> &EntitySet<I> {
        &self.source
    }

    /// Target entity set.
    #[must_use]
    pub const fn target(&self) -> &EntitySet<I> {
        &self.target
    }

    /// Number of related pairs.
    #[must_use]
    pub fn branch_count(&self) -> usize {
        self.branches.len()
    }

    /// Iterate branches in stable `(source, target)` order.
    pub fn branches(&self) -> impl Iterator<Item = (&I, &I, &L)> {
        self.branches
            .iter()
            .map(|((source, target), label)| (source, target, label))
    }

    /// Label for one related pair.
    #[must_use]
    pub fn label(&self, source: &I, target: &I) -> Option<&L> {
        self.branches.get(&(source.clone(), target.clone()))
    }

    /// Derive continuations, splits, merges, entries, and exits from relation
    /// degree, without domain-specific entity cases.
    #[must_use]
    pub fn shape(&self) -> CorrespondenceShape<I> {
        let mut successors: BTreeMap<I, Vec<I>> = self
            .source
            .iter()
            .cloned()
            .map(|entity| (entity, Vec::new()))
            .collect();
        let mut predecessors: BTreeMap<I, Vec<I>> = self
            .target
            .iter()
            .cloned()
            .map(|entity| (entity, Vec::new()))
            .collect();
        for (source, target, _) in self.branches() {
            successors
                .get_mut(source)
                .expect("validated source endpoint")
                .push(target.clone());
            predecessors
                .get_mut(target)
                .expect("validated target endpoint")
                .push(source.clone());
        }

        let continuations = self
            .branches()
            .filter(|(source, target, _)| {
                successors[*source].len() == 1 && predecessors[*target].len() == 1
            })
            .map(|(source, target, _)| (source.clone(), target.clone()))
            .collect();
        let splits = successors
            .iter()
            .filter(|(_, targets)| targets.len() > 1)
            .map(|(source, targets)| (source.clone(), targets.clone()))
            .collect();
        let merges = predecessors
            .iter()
            .filter(|(_, sources)| sources.len() > 1)
            .map(|(target, sources)| (target.clone(), sources.clone()))
            .collect();
        let entries = predecessors
            .iter()
            .filter(|(_, sources)| sources.is_empty())
            .map(|(target, _)| target.clone())
            .collect();
        let exits = successors
            .iter()
            .filter(|(_, targets)| targets.is_empty())
            .map(|(source, _)| source.clone())
            .collect();
        CorrespondenceShape {
            continuations,
            splits,
            merges,
            entries,
            exits,
        }
    }
}

/// Degree-derived structural summary of a correspondence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrespondenceShape<I> {
    /// One-to-one related pairs.
    pub continuations: Vec<(I, I)>,
    /// Sources with more than one target.
    pub splits: Vec<(I, Vec<I>)>,
    /// Targets with more than one source.
    pub merges: Vec<(I, Vec<I>)>,
    /// Targets with no predecessor.
    pub entries: Vec<I>,
    /// Sources with no successor.
    pub exits: Vec<I>,
}

/// Invalid correspondence construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorrespondenceError<I> {
    /// Branch source is absent from the declared source object.
    UnknownSource(I),
    /// Branch target is absent from the declared target object.
    UnknownTarget(I),
    /// The same ordered endpoint pair was supplied twice.
    DuplicateBranch {
        /// Repeated source.
        source: I,
        /// Repeated target.
        target: I,
    },
    /// An impossible/zero label was supplied as a sparse branch.
    ZeroBranch {
        /// Branch source.
        source: I,
        /// Branch target.
        target: I,
    },
}

impl<I: fmt::Debug> fmt::Display for CorrespondenceError<I> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownSource(source) => write!(formatter, "unknown source endpoint {source:?}"),
            Self::UnknownTarget(target) => write!(formatter, "unknown target endpoint {target:?}"),
            Self::DuplicateBranch { source, target } => {
                write!(formatter, "duplicate branch {source:?} -> {target:?}")
            }
            Self::ZeroBranch { source, target } => {
                write!(formatter, "zero-labelled branch {source:?} -> {target:?}")
            }
        }
    }
}

impl<I: fmt::Debug> std::error::Error for CorrespondenceError<I> {}

/// Category of finite correspondences over one entity-ID type and label
/// algebra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiniteCorrespondenceCategory<I, A> {
    algebra: A,
    entity: PhantomData<fn() -> I>,
}

impl<I, A> FiniteCorrespondenceCategory<I, A> {
    /// Construct from a lawful correspondence-label algebra.
    #[must_use]
    pub const fn new(algebra: A) -> Self {
        Self {
            algebra,
            entity: PhantomData,
        }
    }

    /// Borrow the label algebra.
    #[must_use]
    pub const fn algebra(&self) -> &A {
        &self.algebra
    }
}

impl<I, A> FiniteCorrespondenceCategory<I, A>
where
    A: CorrespondenceAlgebra,
{
    /// Validate and construct one sparse correspondence.
    ///
    /// # Errors
    ///
    /// Returns a typed error for an undeclared endpoint, duplicate ordered
    /// pair, or explicitly stored zero label.
    pub fn correspondence(
        &self,
        source: EntitySet<I>,
        target: EntitySet<I>,
        branches: impl IntoIterator<Item = Branch<I, A::Label>>,
    ) -> Result<FiniteCorrespondence<I, A::Label>, CorrespondenceError<I>>
    where
        I: Clone + Ord,
    {
        let mut relation = BTreeMap::new();
        for branch in branches {
            if !source.contains(&branch.source) {
                return Err(CorrespondenceError::UnknownSource(branch.source));
            }
            if !target.contains(&branch.target) {
                return Err(CorrespondenceError::UnknownTarget(branch.target));
            }
            if self.algebra.is_zero(&branch.label) {
                return Err(CorrespondenceError::ZeroBranch {
                    source: branch.source,
                    target: branch.target,
                });
            }
            let endpoints = (branch.source, branch.target);
            if relation.insert(endpoints.clone(), branch.label).is_some() {
                return Err(CorrespondenceError::DuplicateBranch {
                    source: endpoints.0,
                    target: endpoints.1,
                });
            }
        }
        Ok(FiniteCorrespondence {
            source,
            target,
            branches: relation,
        })
    }

    fn identity(&self, object: &EntitySet<I>) -> FiniteCorrespondence<I, A::Label>
    where
        I: Clone + Ord,
    {
        FiniteCorrespondence {
            source: object.clone(),
            target: object.clone(),
            branches: object
                .iter()
                .cloned()
                .map(|entity| ((entity.clone(), entity), self.algebra.one()))
                .collect(),
        }
    }

    fn compose_correspondences(
        &self,
        earlier: &FiniteCorrespondence<I, A::Label>,
        later: &FiniteCorrespondence<I, A::Label>,
    ) -> Option<FiniteCorrespondence<I, A::Label>>
    where
        I: Clone + Ord,
    {
        if earlier.target != later.source {
            return None;
        }
        let mut branches: BTreeMap<(I, I), A::Label> = BTreeMap::new();
        for (source, middle, left_label) in earlier.branches() {
            for (right_middle, target, right_label) in later.branches() {
                if middle != right_middle {
                    continue;
                }
                let composed = self.algebra.sequential(left_label, right_label);
                if self.algebra.is_zero(&composed) {
                    continue;
                }
                let endpoints = (source.clone(), target.clone());
                if let Some(existing) = branches.get_mut(&endpoints) {
                    *existing = self.algebra.alternative(existing, &composed);
                    if self.algebra.is_zero(existing) {
                        branches.remove(&endpoints);
                    }
                } else {
                    branches.insert(endpoints, composed);
                }
            }
        }
        Some(FiniteCorrespondence {
            source: earlier.source.clone(),
            target: later.target.clone(),
            branches,
        })
    }
}

impl<I, A> Category for FiniteCorrespondenceCategory<I, A>
where
    I: Clone + Ord + fmt::Debug + Send + Sync + 'static,
    A: CorrespondenceAlgebra,
{
    type Obj = EntitySet<I>;
    type Mor = FiniteCorrespondence<I, A::Label>;

    fn src(&self, morphism: &Self::Mor) -> Self::Obj {
        morphism.source.clone()
    }

    fn tgt(&self, morphism: &Self::Mor) -> Self::Obj {
        morphism.target.clone()
    }

    fn id(&self, object: &Self::Obj) -> Self::Mor {
        self.identity(object)
    }

    fn compose(&self, first: &Self::Mor, second: &Self::Mor) -> Option<Self::Mor> {
        self.compose_correspondences(first, second)
    }
}

/// Named laws checked by [`check_finite_category_laws`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiniteCategoryLaw {
    /// An identity's source must be its object.
    IdentitySource,
    /// An identity's target must be its object.
    IdentityTarget,
    /// Identity must occur in a declared complete morphism carrier.
    IdentityClosure,
    /// Every morphism source must occur in the object carrier.
    SourceClosure,
    /// Every morphism target must occur in the object carrier.
    TargetClosure,
    /// Left identity.
    LeftIdentity,
    /// Right identity.
    RightIdentity,
    /// Composition is defined exactly when adjacent objects match.
    CompositionDefined,
    /// Composite source is the first source.
    CompositionSource,
    /// Composite target is the second target.
    CompositionTarget,
    /// Composite occurs in a declared complete morphism carrier.
    CompositionClosure,
    /// Associativity on composable triples.
    Associativity,
}

impl FiniteCategoryLaw {
    /// Stable adapter-facing name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::IdentitySource => "identity_source",
            Self::IdentityTarget => "identity_target",
            Self::IdentityClosure => "identity_closure",
            Self::SourceClosure => "source_closure",
            Self::TargetClosure => "target_closure",
            Self::LeftIdentity => "left_identity",
            Self::RightIdentity => "right_identity",
            Self::CompositionDefined => "composition_defined",
            Self::CompositionSource => "composition_source",
            Self::CompositionTarget => "composition_target",
            Self::CompositionClosure => "composition_closure",
            Self::Associativity => "associativity",
        }
    }
}

/// One pure-Rust bounded finite-category law violation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiniteCategoryViolation {
    /// Violated named law.
    pub law: FiniteCategoryLaw,
    /// Object or morphism indices in the supplied carriers.
    pub assignment: Vec<usize>,
    /// Human-readable comparison detail.
    pub detail: String,
}

/// Exhaustively check category laws on supplied bounded carriers.
///
/// Every object, morphism, pair, and composable triple in the slices is
/// checked. When those slices are complete finite carriers, an empty result is
/// a complete finite proof. For sampled infinite carriers, violations remain
/// sound but absence of violations is not a global proof.
///
/// This declaration surface contains no Panproto values. A later adapter can
/// map [`FiniteCategoryLaw::name`] and the stable carrier indices into its own
/// model/diagnostic representation.
#[must_use]
pub fn check_finite_category_laws<C>(
    category: &C,
    objects: &[C::Obj],
    morphisms: &[C::Mor],
) -> Vec<FiniteCategoryViolation>
where
    C: Category,
{
    let mut violations = Vec::new();
    let mut record = |law, assignment, detail| {
        violations.push(FiniteCategoryViolation {
            law,
            assignment,
            detail,
        });
    };

    for (object_index, object) in objects.iter().enumerate() {
        let identity = category.id(object);
        if category.src(&identity) != *object {
            record(
                FiniteCategoryLaw::IdentitySource,
                vec![object_index],
                format!("{:?} != {object:?}", category.src(&identity)),
            );
        }
        if category.tgt(&identity) != *object {
            record(
                FiniteCategoryLaw::IdentityTarget,
                vec![object_index],
                format!("{:?} != {object:?}", category.tgt(&identity)),
            );
        }
        if !morphisms.contains(&identity) {
            record(
                FiniteCategoryLaw::IdentityClosure,
                vec![object_index],
                format!("identity {identity:?} missing from morphism carrier"),
            );
        }
    }

    for (morphism_index, morphism) in morphisms.iter().enumerate() {
        let source = category.src(morphism);
        let target = category.tgt(morphism);
        if !objects.contains(&source) {
            record(
                FiniteCategoryLaw::SourceClosure,
                vec![morphism_index],
                format!("source {source:?} missing from object carrier"),
            );
        }
        if !objects.contains(&target) {
            record(
                FiniteCategoryLaw::TargetClosure,
                vec![morphism_index],
                format!("target {target:?} missing from object carrier"),
            );
        }
        if category.compose(&category.id(&source), morphism) != Some(morphism.clone()) {
            record(
                FiniteCategoryLaw::LeftIdentity,
                vec![morphism_index],
                "left identity changed the morphism".to_owned(),
            );
        }
        if category.compose(morphism, &category.id(&target)) != Some(morphism.clone()) {
            record(
                FiniteCategoryLaw::RightIdentity,
                vec![morphism_index],
                "right identity changed the morphism".to_owned(),
            );
        }
    }

    for (first_index, first) in morphisms.iter().enumerate() {
        for (second_index, second) in morphisms.iter().enumerate() {
            let composable = category.tgt(first) == category.src(second);
            let composite = category.compose(first, second);
            if composite.is_some() != composable {
                record(
                    FiniteCategoryLaw::CompositionDefined,
                    vec![first_index, second_index],
                    format!("expected composable={composable}, got {composite:?}"),
                );
            }
            let Some(composite) = composite else {
                continue;
            };
            if category.src(&composite) != category.src(first) {
                record(
                    FiniteCategoryLaw::CompositionSource,
                    vec![first_index, second_index],
                    "composite source differs from first source".to_owned(),
                );
            }
            if category.tgt(&composite) != category.tgt(second) {
                record(
                    FiniteCategoryLaw::CompositionTarget,
                    vec![first_index, second_index],
                    "composite target differs from second target".to_owned(),
                );
            }
            if !morphisms.contains(&composite) {
                record(
                    FiniteCategoryLaw::CompositionClosure,
                    vec![first_index, second_index],
                    format!("composite {composite:?} missing from morphism carrier"),
                );
            }

            for (third_index, third) in morphisms.iter().enumerate() {
                if category.tgt(second) != category.src(third) {
                    continue;
                }
                let left = category
                    .compose(first, second)
                    .and_then(|prefix| category.compose(&prefix, third));
                let right = category
                    .compose(second, third)
                    .and_then(|suffix| category.compose(first, &suffix));
                if left != right {
                    record(
                        FiniteCategoryLaw::Associativity,
                        vec![first_index, second_index, third_index],
                        format!("{left:?} != {right:?}"),
                    );
                }
            }
        }
    }
    violations
}
