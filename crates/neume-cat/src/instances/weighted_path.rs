//! Exact vector weights for path composition and deterministic choice.
//!
//! [`PathWeight::Unreachable`] is hard infeasibility. It is not a large
//! numeric cost, and no finite cost, however large, compares equal to it.
//! Reachable paths carry an exact vector of arbitrary-size natural costs plus
//! an additive [`TieBreakKey`].
//!
//! Sequential composition adds corresponding cost components and tie keys.
//! Alternative selection compares the cost vectors with a caller-supplied
//! [`CostPolicy`], then compares tie keys, then uses the intrinsic
//! lexicographic cost order as a final canonical fallback. The fallback means
//! distinct weights never depend on argument order when the policy regards
//! their costs as equivalent.
//!
//! # Exact algebraic claims
//!
//! For every lawful [`CostPolicy`], `PathWeight` with
//! [`PathAlgebra::sequential`] is a commutative monoid whose identity is the
//! reachable zero-cost empty path; unreachable is absorbing. Alternative
//! selection is a commutative idempotent monoid whose identity is unreachable,
//! and it induces the total "no worse than" order used by
//! [`PathAlgebra::compare`].
//!
//! Those facts alone do not make a semiring. If the policy is also
//! [`TranslationInvariantCostPolicy`], sequential composition distributes
//! over alternative selection, and [`PathAlgebra`] implements
//! [`crate::traits::DistributiveWeightedPathAlgebra`]. The algebra may then be
//! used as a monoidal preorder for enrichment. A weighted graph becomes an
//! enriched category only after its hom-weights satisfy enriched identities
//! and the triangle inequality; this module does not claim that for arbitrary
//! graph data.

use std::cmp::Ordering;
use std::fmt;

use panproto_gat::ModelValue;

use crate::laws::WeightedPathValueRoundTrip;
use crate::traits::{DistributiveWeightedPathAlgebra, WeightedPathAlgebra};

/// An exact arbitrary-size natural number.
///
/// Limbs are stored little-endian. The representation is normalized, so zero
/// is the empty limb vector and equality is structural.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Natural(Vec<u64>);

impl Natural {
    /// Zero.
    #[must_use]
    pub const fn zero() -> Self {
        Self(Vec::new())
    }

    /// Whether this value is zero.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether this natural is odd.
    #[must_use]
    pub fn is_odd(&self) -> bool {
        self.0.first().is_some_and(|limb| limb & 1 == 1)
    }

    /// Exact addition.
    #[must_use]
    pub fn plus(&self, other: &Self) -> Self {
        let len = self.0.len().max(other.0.len());
        let mut limbs = Vec::with_capacity(len + 1);
        let mut carry = 0_u128;
        for index in 0..len {
            let left = self.0.get(index).copied().unwrap_or(0);
            let right = other.0.get(index).copied().unwrap_or(0);
            let sum = u128::from(left) + u128::from(right) + carry;
            limbs.push(sum as u64);
            carry = sum >> 64;
        }
        if carry != 0 {
            limbs.push(carry as u64);
        }
        Self(limbs)
    }

    /// Exact multiplication by a machine-sized natural.
    #[must_use]
    pub fn times_u64(&self, factor: u64) -> Self {
        if factor == 0 || self.is_zero() {
            return Self::zero();
        }
        let mut limbs = Vec::with_capacity(self.0.len() + 1);
        let mut carry = 0_u128;
        for limb in &self.0 {
            let product = u128::from(*limb) * u128::from(factor) + carry;
            limbs.push(product as u64);
            carry = product >> 64;
        }
        if carry != 0 {
            limbs.push(carry as u64);
        }
        Self(limbs)
    }

    pub(crate) fn limbs(&self) -> &[u64] {
        &self.0
    }

    pub(crate) fn from_limbs(mut limbs: Vec<u64>) -> Self {
        while limbs.last() == Some(&0) {
            limbs.pop();
        }
        Self(limbs)
    }
}

impl From<u64> for Natural {
    fn from(value: u64) -> Self {
        if value == 0 {
            Self::zero()
        } else {
            Self(vec![value])
        }
    }
}

impl fmt::Debug for Natural {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.len() <= 1 {
            return formatter
                .debug_tuple("Natural")
                .field(&self.0.first().copied().unwrap_or(0))
                .finish();
        }
        formatter
            .debug_tuple("NaturalLimbs")
            .field(&self.0)
            .finish()
    }
}

impl PartialOrd for Natural {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Natural {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }
}

/// An exact `N`-component cost vector.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct CostVector<const N: usize>([Natural; N]);

impl<const N: usize> CostVector<N> {
    /// Construct a vector from machine-sized components.
    #[must_use]
    pub fn new(components: [u64; N]) -> Self {
        Self(components.map(Natural::from))
    }

    /// Construct a vector from exact natural components.
    #[must_use]
    pub const fn from_naturals(components: [Natural; N]) -> Self {
        Self(components)
    }

    /// The all-zero vector.
    #[must_use]
    pub fn zero() -> Self {
        Self(std::array::from_fn(|_| Natural::zero()))
    }

    /// Read the exact components.
    #[must_use]
    pub const fn components(&self) -> &[Natural; N] {
        &self.0
    }

    /// Exact componentwise addition.
    #[must_use]
    pub fn plus(&self, other: &Self) -> Self {
        Self(std::array::from_fn(|index| {
            self.0[index].plus(&other.0[index])
        }))
    }
}

impl<const N: usize> fmt::Debug for CostVector<N> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("CostVector").field(&self.0).finish()
    }
}

impl<const N: usize> PartialOrd for CostVector<N> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<const N: usize> Ord for CostVector<N> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.iter().cmp(other.0.iter())
    }
}

/// Stable additive key used after policy cost comparison.
///
/// Lower keys win. Sequential composition adds keys exactly, so a policy can
/// assign stable edge priorities and obtain a stable path priority.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TieBreakKey(Natural);

impl TieBreakKey {
    /// The empty path's key.
    #[must_use]
    pub const fn zero() -> Self {
        Self(Natural::zero())
    }

    /// Construct a key from a machine-sized rank.
    #[must_use]
    pub fn new(rank: u64) -> Self {
        Self(Natural::from(rank))
    }

    /// Construct a key from an exact natural rank.
    #[must_use]
    pub const fn from_natural(rank: Natural) -> Self {
        Self(rank)
    }

    /// Read the exact rank.
    #[must_use]
    pub const fn rank(&self) -> &Natural {
        &self.0
    }

    fn plus(&self, other: &Self) -> Self {
        Self(self.0.plus(&other.0))
    }
}

/// A reachable finite path weight or hard infeasibility.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PathWeight<const N: usize> {
    /// No path exists or a hard constraint rejected it.
    Unreachable,
    /// A reachable path with finite exact costs and a deterministic tie key.
    Reachable {
        /// Policy-ranked vector cost.
        cost: CostVector<N>,
        /// Stable secondary priority.
        tie_break: TieBreakKey,
    },
}

impl<const N: usize> PathWeight<N> {
    /// Hard infeasibility.
    #[must_use]
    pub const fn unreachable() -> Self {
        Self::Unreachable
    }

    /// A finite reachable path.
    #[must_use]
    pub const fn reachable(cost: CostVector<N>, tie_break: TieBreakKey) -> Self {
        Self::Reachable { cost, tie_break }
    }

    /// Whether this value denotes hard infeasibility.
    #[must_use]
    pub const fn is_unreachable(&self) -> bool {
        matches!(self, Self::Unreachable)
    }

    /// The finite cost, or `None` for hard infeasibility.
    #[must_use]
    pub const fn cost(&self) -> Option<&CostVector<N>> {
        match self {
            Self::Unreachable => None,
            Self::Reachable { cost, .. } => Some(cost),
        }
    }

    /// The stable tie key, or `None` for hard infeasibility.
    #[must_use]
    pub const fn tie_break(&self) -> Option<&TieBreakKey> {
        match self {
            Self::Unreachable => None,
            Self::Reachable { tie_break, .. } => Some(tie_break),
        }
    }
}

/// Caller-supplied ordering for finite vector costs.
///
/// Implementations must be deterministic and define a total preorder:
/// comparison is reflexive and transitive, reversing arguments reverses
/// `Less`/`Greater`, and `Equal` is an equivalence relation. The path algebra
/// refines policy equivalence with its tie key and intrinsic vector order.
pub trait CostPolicy<const N: usize>: Clone + Send + Sync + 'static {
    /// Compare finite costs. `Less` means the left cost is preferred.
    fn compare(&self, left: &CostVector<N>, right: &CostVector<N>) -> Ordering;
}

/// A policy whose ordering is invariant under componentwise cost addition.
///
/// For all `a`, `b`, and `c`, implementations promise:
///
/// `compare(a + c, b + c) == compare(a, b)`.
///
/// This stronger contract is what makes deterministic minimum distribute over
/// sequential addition.
pub trait TranslationInvariantCostPolicy<const N: usize>: CostPolicy<N> {}

/// Error returned when a lexicographic priority is not a permutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidPriorityOrder {
    priority: Vec<usize>,
    dimensions: usize,
}

impl fmt::Display for InvalidPriorityOrder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "priority {:?} is not a permutation of 0..{}",
            self.priority, self.dimensions
        )
    }
}

impl std::error::Error for InvalidPriorityOrder {}

/// Lexicographic vector ordering with caller-selected component priority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexicographicPolicy<const N: usize> {
    priority: [usize; N],
}

impl<const N: usize> LexicographicPolicy<N> {
    /// Construct and validate a component-priority permutation.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidPriorityOrder`] when an index is missing, repeated, or
    /// outside `0..N`.
    pub fn new(priority: [usize; N]) -> Result<Self, InvalidPriorityOrder> {
        let mut seen = vec![false; N];
        for index in priority {
            if index >= N || seen[index] {
                return Err(InvalidPriorityOrder {
                    priority: priority.to_vec(),
                    dimensions: N,
                });
            }
            seen[index] = true;
        }
        Ok(Self { priority })
    }

    /// Natural component order, `0` first through `N - 1` last.
    #[must_use]
    pub fn standard() -> Self {
        Self {
            priority: std::array::from_fn(|index| index),
        }
    }

    /// The selected component priority.
    #[must_use]
    pub const fn priority(&self) -> &[usize; N] {
        &self.priority
    }
}

impl<const N: usize> Default for LexicographicPolicy<N> {
    fn default() -> Self {
        Self::standard()
    }
}

impl<const N: usize> CostPolicy<N> for LexicographicPolicy<N> {
    fn compare(&self, left: &CostVector<N>, right: &CostVector<N>) -> Ordering {
        self.priority
            .iter()
            .map(|index| left.0[*index].cmp(&right.0[*index]))
            .find(|ordering| *ordering != Ordering::Equal)
            .unwrap_or(Ordering::Equal)
    }
}

impl<const N: usize> TranslationInvariantCostPolicy<N> for LexicographicPolicy<N> {}

/// Exact nonnegative weighted-sum policy.
///
/// Component weights are caller supplied. Zero coefficients intentionally
/// ignore a component at the policy layer; tie keys and the canonical vector
/// fallback still make selection deterministic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedSumPolicy<const N: usize> {
    coefficients: [u64; N],
}

impl<const N: usize> WeightedSumPolicy<N> {
    /// Construct from nonnegative component coefficients.
    #[must_use]
    pub const fn new(coefficients: [u64; N]) -> Self {
        Self { coefficients }
    }

    /// Read the coefficients.
    #[must_use]
    pub const fn coefficients(&self) -> &[u64; N] {
        &self.coefficients
    }

    fn score(&self, cost: &CostVector<N>) -> Natural {
        self.coefficients
            .iter()
            .zip(cost.0.iter())
            .fold(Natural::zero(), |total, (coefficient, component)| {
                total.plus(&component.times_u64(*coefficient))
            })
    }
}

impl<const N: usize> CostPolicy<N> for WeightedSumPolicy<N> {
    fn compare(&self, left: &CostVector<N>, right: &CostVector<N>) -> Ordering {
        self.score(left).cmp(&self.score(right))
    }
}

impl<const N: usize> TranslationInvariantCostPolicy<N> for WeightedSumPolicy<N> {}

/// Concrete weighted-path algebra using a caller-supplied cost policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathAlgebra<P, const N: usize> {
    policy: P,
}

impl<P, const N: usize> PathAlgebra<P, N> {
    /// Construct with the selected policy.
    #[must_use]
    pub const fn new(policy: P) -> Self {
        Self { policy }
    }

    /// Borrow the policy.
    #[must_use]
    pub const fn policy(&self) -> &P {
        &self.policy
    }
}

impl<P, const N: usize> PathAlgebra<P, N>
where
    P: CostPolicy<N>,
{
    /// Compare complete path weights. `Less` means the left path is preferred.
    ///
    /// Every reachable value is preferred to unreachable. Reachable values
    /// use policy cost, then tie key, then intrinsic vector order.
    #[must_use]
    pub fn compare(&self, left: &PathWeight<N>, right: &PathWeight<N>) -> Ordering {
        match (left, right) {
            (PathWeight::Unreachable, PathWeight::Unreachable) => Ordering::Equal,
            (PathWeight::Unreachable, PathWeight::Reachable { .. }) => Ordering::Greater,
            (PathWeight::Reachable { .. }, PathWeight::Unreachable) => Ordering::Less,
            (
                PathWeight::Reachable {
                    cost: left_cost,
                    tie_break: left_tie,
                },
                PathWeight::Reachable {
                    cost: right_cost,
                    tie_break: right_tie,
                },
            ) => self
                .policy
                .compare(left_cost, right_cost)
                .then_with(|| left_tie.cmp(right_tie))
                .then_with(|| left_cost.cmp(right_cost)),
        }
    }
}

impl<P, const N: usize> WeightedPathAlgebra for PathAlgebra<P, N>
where
    P: CostPolicy<N>,
{
    type Weight = PathWeight<N>;

    fn zero(&self) -> Self::Weight {
        PathWeight::Unreachable
    }

    fn one(&self) -> Self::Weight {
        PathWeight::reachable(CostVector::zero(), TieBreakKey::zero())
    }

    fn sequential(&self, left: &Self::Weight, right: &Self::Weight) -> Self::Weight {
        match (left, right) {
            (
                PathWeight::Reachable {
                    cost: left_cost,
                    tie_break: left_tie,
                },
                PathWeight::Reachable {
                    cost: right_cost,
                    tie_break: right_tie,
                },
            ) => PathWeight::reachable(left_cost.plus(right_cost), left_tie.plus(right_tie)),
            _ => PathWeight::Unreachable,
        }
    }

    fn alternative(&self, left: &Self::Weight, right: &Self::Weight) -> Self::Weight {
        if self.compare(left, right) == Ordering::Greater {
            right.clone()
        } else {
            left.clone()
        }
    }
}

impl<P, const N: usize> DistributiveWeightedPathAlgebra for PathAlgebra<P, N> where
    P: TranslationInvariantCostPolicy<N>
{
}

impl<P, const N: usize> WeightedPathValueRoundTrip for PathAlgebra<P, N>
where
    P: CostPolicy<N>,
{
    fn weight_to_value(weight: &Self::Weight) -> ModelValue {
        match weight {
            PathWeight::Unreachable => ModelValue::Str("unreachable".to_owned()),
            PathWeight::Reachable { cost, tie_break } => ModelValue::List(vec![
                ModelValue::Str("reachable".to_owned()),
                ModelValue::List(cost.components().iter().map(natural_to_value).collect()),
                natural_to_value(tie_break.rank()),
            ]),
        }
    }

    fn weight_from_value(value: &ModelValue) -> Result<Self::Weight, String> {
        match value {
            ModelValue::Str(tag) if tag == "unreachable" => Ok(PathWeight::Unreachable),
            ModelValue::List(fields) => {
                let [ModelValue::Str(tag), ModelValue::List(costs), tie] = fields.as_slice() else {
                    return Err(format!("expected reachable weight triple, got {value:?}"));
                };
                if tag != "reachable" || costs.len() != N {
                    return Err(format!(
                        "expected reachable weight with {N} cost components, got {value:?}"
                    ));
                }
                let mut decoded = Vec::with_capacity(N);
                for cost in costs {
                    decoded.push(natural_from_value(cost)?);
                }
                let components: [Natural; N] = decoded
                    .try_into()
                    .map_err(|_| format!("expected reachable weight with {N} cost components"))?;
                Ok(PathWeight::reachable(
                    CostVector::from_naturals(components),
                    TieBreakKey::from_natural(natural_from_value(tie)?),
                ))
            }
            other => Err(format!("expected weighted-path value, got {other:?}")),
        }
    }
}

fn natural_to_value(natural: &Natural) -> ModelValue {
    ModelValue::List(
        natural
            .limbs()
            .iter()
            .map(|limb| {
                ModelValue::List(vec![
                    ModelValue::Int(i64::from(*limb as u32)),
                    ModelValue::Int(i64::from((*limb >> 32) as u32)),
                ])
            })
            .collect(),
    )
}

fn natural_from_value(value: &ModelValue) -> Result<Natural, String> {
    let ModelValue::List(encoded_limbs) = value else {
        return Err(format!("expected natural limb list, got {value:?}"));
    };
    let mut limbs = Vec::with_capacity(encoded_limbs.len());
    for encoded in encoded_limbs {
        let ModelValue::List(parts) = encoded else {
            return Err(format!("expected natural limb pair, got {encoded:?}"));
        };
        let [ModelValue::Int(low), ModelValue::Int(high)] = parts.as_slice() else {
            return Err(format!(
                "expected integer natural limb pair, got {encoded:?}"
            ));
        };
        let low =
            u32::try_from(*low).map_err(|_| format!("natural low limb outside u32: {low}"))?;
        let high =
            u32::try_from(*high).map_err(|_| format!("natural high limb outside u32: {high}"))?;
        limbs.push(u64::from(low) | (u64::from(high) << 32));
    }
    Ok(Natural::from_limbs(limbs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_natural_addition_crosses_machine_boundary() {
        let large = Natural::from(u64::MAX);
        let sum = large.plus(&Natural::from(1));
        assert!(sum > large);
        assert_eq!(sum.limbs(), &[0, 1]);
    }

    #[test]
    fn invalid_priority_is_rejected() {
        assert!(LexicographicPolicy::<2>::new([0, 0]).is_err());
        assert!(LexicographicPolicy::<2>::new([0, 2]).is_err());
    }

    #[test]
    fn model_value_round_trip_preserves_large_finite_cost() {
        type Algebra = PathAlgebra<LexicographicPolicy<1>, 1>;
        let weight = PathWeight::reachable(
            CostVector::from_naturals([Natural::from(u64::MAX).plus(&Natural::from(1))]),
            TieBreakKey::new(3),
        );
        let encoded = Algebra::weight_to_value(&weight);
        assert_eq!(Algebra::weight_from_value(&encoded), Ok(weight));
    }
}
