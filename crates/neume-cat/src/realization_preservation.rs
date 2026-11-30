//! Capability-specific preservation laws for musical realizations.
//!
//! This module connects the existing categorical realization machinery to the
//! existing temporal-media and ensemble operads and to the operations of
//! [`crate::theories::signal`]. A preservation system is first an
//! [`crate::realization_lift::AdmissibleLiftSystem`]. The bounded checkers
//! verify its projection and chosen lifts before checking any additional
//! structure.
//!
//! The four capabilities are deliberately separate:
//!
//! - [`SequentialRealization`] preserves temporal-media `Seq`, including
//!   declared support and order observations;
//! - [`ParallelRealization`] preserves temporal-media `Par`, including
//!   commutativity of independent rendering and declared support;
//! - [`HierarchicalRealization`] preserves heterogeneous substitution in the
//!   existing [`crate::instances::ensemble_operad::EnsembleOperad`]; and
//! - [`SignalRealization`] preserves the zero, one, sum, product, and sampling
//!   operations named by the existing signal theory.
//!
//! There is no generic event-list fallback. A checker consults
//! [`RealizationPreservationSystem::capability`] before invoking the
//! capability interface and returns
//! [`PreservationLaw::UnsupportedCapability`] when the structure is absent.
//!
//! Support is an opaque associated observation. This is intentional:
//! `neume-structure` owns its validated `RegionSupport` carrier and lies above
//! this crate in the dependency graph. An integration layer can use that
//! carrier directly without this crate defining a competing region type or
//! reversing the dependency.
//!
//! An empty result proves only the named preservation equations over the
//! supplied finite semantic and category carriers. Sequential and parallel
//! checks are binary homomorphism checks, not a claim that the realized
//! carrier is a complete monoidal category. The hierarchy checker verifies
//! operadic substitution on the enumerated operations, but does not infer
//! symmetric-operad structure beyond what [`crate::traits::Operad`] supplies.

use std::fmt;

use crate::instances::ensemble_operad::{EnsembleOp, EnsembleOperad};
use crate::instances::temporal_media::{TemporalMedia, Tree};
use crate::projection::{BoundedCategoryCarrier, ProjectionAssignment, ProjectionCarrierScope};
use crate::realization_lift::{AdmissibleLiftSystem, LiftCheckLevel, check_admissible_lifts};
use crate::traits::Operad;

/// Independently declared realization structures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RealizationCapability {
    /// Ordered temporal composition.
    Sequential,
    /// Independent simultaneous composition.
    Parallel,
    /// Ensemble-operad substitution.
    HierarchicalSubstitution,
    /// Pointwise signal realization and sampling.
    Signal,
}

impl RealizationCapability {
    /// Stable adapter-facing capability name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sequential => "sequential",
            Self::Parallel => "parallel",
            Self::HierarchicalSubstitution => "hierarchical_substitution",
            Self::Signal => "signal",
        }
    }
}

/// Explicit capability declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityAvailability {
    /// The corresponding capability interface has semantic meaning.
    Supported,
    /// The structure is unavailable and must not be simulated by a fallback.
    Unsupported {
        /// Stable human-readable reason supplied by the realization.
        reason: &'static str,
    },
}

/// Categorical realization foundation plus explicit capability declarations.
pub trait RealizationPreservationSystem: AdmissibleLiftSystem {
    /// Declare whether one realization structure is supported.
    #[must_use]
    fn capability(&self, capability: RealizationCapability) -> CapabilityAvailability;
}

/// Shared temporal realization observations.
///
/// `Support` is suitable for an existing validated region-support carrier.
/// `Order` is a caller-defined observation of declared temporal precedence;
/// neither is interpreted as a list of rendered events by this module.
pub trait TemporalRealization: RealizationPreservationSystem {
    /// Concrete rendering compared by the preservation equations.
    type TemporalArtifact: Clone + PartialEq + Eq + fmt::Debug;
    /// Region/support observation.
    type Support: Clone + PartialEq + Eq + fmt::Debug;
    /// Declared temporal-order observation.
    type Order: Clone + PartialEq + Eq + fmt::Debug;

    /// Realize an operation of the existing temporal-media operad.
    #[must_use]
    fn realize_temporal(&self, operation: &Tree) -> Self::TemporalArtifact;

    /// Observe the realized artifact's support.
    #[must_use]
    fn support(&self, artifact: &Self::TemporalArtifact) -> Self::Support;

    /// Observe the realized artifact's declared temporal order.
    #[must_use]
    fn order(&self, artifact: &Self::TemporalArtifact) -> Self::Order;
}

/// Preservation interface for ordered temporal composition.
pub trait SequentialRealization: TemporalRealization {
    /// Compose two realized artifacts in declared temporal order.
    #[must_use]
    fn sequential(
        &self,
        earlier: &Self::TemporalArtifact,
        later: &Self::TemporalArtifact,
    ) -> Self::TemporalArtifact;

    /// Expected support of an ordered composition.
    #[must_use]
    fn sequential_support(&self, earlier: &Self::Support, later: &Self::Support) -> Self::Support;

    /// Expected order observation of an ordered composition.
    #[must_use]
    fn sequential_order(&self, earlier: &Self::Order, later: &Self::Order) -> Self::Order;
}

/// Preservation interface for independent parallel composition.
pub trait ParallelRealization: TemporalRealization {
    /// Combine two independently rendered artifacts.
    #[must_use]
    fn parallel(
        &self,
        left: &Self::TemporalArtifact,
        right: &Self::TemporalArtifact,
    ) -> Self::TemporalArtifact;

    /// Expected support of an independent parallel combination.
    #[must_use]
    fn parallel_support(&self, left: &Self::Support, right: &Self::Support) -> Self::Support;
}

/// Preservation interface for the existing ensemble operad.
pub trait HierarchicalRealization: RealizationPreservationSystem {
    /// Concrete hierarchical artifact.
    type HierarchicalArtifact: Clone + PartialEq + Eq + fmt::Debug;

    /// Realize an existing ensemble operation.
    #[must_use]
    fn realize_ensemble(&self, operation: &EnsembleOp) -> Self::HierarchicalArtifact;

    /// Substitute realized inner artifacts into a realized outer artifact.
    #[must_use]
    fn substitute_hierarchy(
        &self,
        outer: &Self::HierarchicalArtifact,
        inners: &[Self::HierarchicalArtifact],
    ) -> Self::HierarchicalArtifact;
}

/// Preservation interface for the operations of
/// [`crate::theories::signal`].
///
/// This is a homomorphism interface, not a second signal theory: the method
/// names correspond directly to the existing theory's zero, one, sum,
/// product, sample, value-sum, and value-product operations.
pub trait SignalRealization: RealizationPreservationSystem {
    /// Abstract signal carrier.
    type AbstractSignal: Clone + PartialEq + Eq + fmt::Debug;
    /// Concrete signal carrier.
    type ConcreteSignal: Clone + PartialEq + Eq + fmt::Debug;
    /// Shared query-tick carrier.
    type Tick: Clone + PartialEq + Eq + fmt::Debug;
    /// Abstract sampled-value carrier.
    type AbstractValue: Clone + PartialEq + Eq + fmt::Debug;
    /// Concrete sampled-value carrier.
    type ConcreteValue: Clone + PartialEq + Eq + fmt::Debug;

    /// Abstract `signal_zero`.
    #[must_use]
    fn abstract_zero(&self) -> Self::AbstractSignal;

    /// Abstract `signal_one`.
    #[must_use]
    fn abstract_one(&self) -> Self::AbstractSignal;

    /// Abstract `signal_sum`.
    #[must_use]
    fn abstract_sum(
        &self,
        left: &Self::AbstractSignal,
        right: &Self::AbstractSignal,
    ) -> Self::AbstractSignal;

    /// Abstract `signal_product`.
    #[must_use]
    fn abstract_product(
        &self,
        left: &Self::AbstractSignal,
        right: &Self::AbstractSignal,
    ) -> Self::AbstractSignal;

    /// Abstract `sample`.
    #[must_use]
    fn abstract_sample(
        &self,
        signal: &Self::AbstractSignal,
        tick: &Self::Tick,
    ) -> Self::AbstractValue;

    /// Concrete `signal_zero`.
    #[must_use]
    fn concrete_zero(&self) -> Self::ConcreteSignal;

    /// Concrete `signal_one`.
    #[must_use]
    fn concrete_one(&self) -> Self::ConcreteSignal;

    /// Concrete signal sum.
    #[must_use]
    fn concrete_sum(
        &self,
        left: &Self::ConcreteSignal,
        right: &Self::ConcreteSignal,
    ) -> Self::ConcreteSignal;

    /// Concrete signal product.
    #[must_use]
    fn concrete_product(
        &self,
        left: &Self::ConcreteSignal,
        right: &Self::ConcreteSignal,
    ) -> Self::ConcreteSignal;

    /// Concrete sample.
    #[must_use]
    fn concrete_sample(
        &self,
        signal: &Self::ConcreteSignal,
        tick: &Self::Tick,
    ) -> Self::ConcreteValue;

    /// Concrete sampled-value sum.
    #[must_use]
    fn concrete_value_sum(
        &self,
        left: &Self::ConcreteValue,
        right: &Self::ConcreteValue,
    ) -> Self::ConcreteValue;

    /// Concrete sampled-value product.
    #[must_use]
    fn concrete_value_product(
        &self,
        left: &Self::ConcreteValue,
        right: &Self::ConcreteValue,
    ) -> Self::ConcreteValue;

    /// Realize an abstract signal.
    #[must_use]
    fn realize_signal(&self, signal: &Self::AbstractSignal) -> Self::ConcreteSignal;

    /// Realize an abstract sampled value.
    #[must_use]
    fn realize_value(&self, value: &Self::AbstractValue) -> Self::ConcreteValue;
}

/// Stable preservation laws checked by this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreservationLaw {
    /// The projection or chosen-lift foundation failed.
    LiftFoundation,
    /// The requested capability was explicitly unavailable.
    UnsupportedCapability,
    /// Temporal sequential composition was not preserved.
    SequentialComposition,
    /// Declared sequential support was not preserved.
    SequentialSupport,
    /// Declared temporal order was not preserved.
    SequentialOrder,
    /// Independent parallel combination was not preserved.
    ParallelCombination,
    /// Concrete independent parallel combination was order-sensitive.
    ParallelIndependence,
    /// Declared parallel support was not preserved.
    ParallelSupport,
    /// Ensemble-operad substitution was not preserved.
    HierarchicalSubstitution,
    /// Signal zero was not preserved.
    SignalZero,
    /// Signal one was not preserved.
    SignalOne,
    /// Signal sum was not preserved.
    SignalSum,
    /// Signal product was not preserved.
    SignalProduct,
    /// Sampling did not commute with realization.
    SignalSampling,
    /// Sampling did not preserve signal/value addition.
    SignalSampleSum,
    /// Sampling did not preserve signal/value multiplication.
    SignalSampleProduct,
}

impl PreservationLaw {
    /// Stable adapter-facing law name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::LiftFoundation => "lift_foundation",
            Self::UnsupportedCapability => "unsupported_capability",
            Self::SequentialComposition => "sequential_composition",
            Self::SequentialSupport => "sequential_support",
            Self::SequentialOrder => "sequential_order",
            Self::ParallelCombination => "parallel_combination",
            Self::ParallelIndependence => "parallel_independence",
            Self::ParallelSupport => "parallel_support",
            Self::HierarchicalSubstitution => "hierarchical_substitution",
            Self::SignalZero => "signal_zero",
            Self::SignalOne => "signal_one",
            Self::SignalSum => "signal_sum",
            Self::SignalProduct => "signal_product",
            Self::SignalSampling => "signal_sampling",
            Self::SignalSampleSum => "signal_sample_sum",
            Self::SignalSampleProduct => "signal_sample_product",
        }
    }
}

/// Finite semantic and categorical scope attached to every violation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreservationScope {
    /// Reused abstract/concrete category scope.
    pub categories: ProjectionCarrierScope,
    /// Caller-supplied semantic carrier name.
    pub semantic_name: String,
    /// Number of values in the semantic carrier.
    pub semantic_values: usize,
    /// Optional caller-supplied tick-carrier name.
    pub tick_name: Option<String>,
    /// Number of ticks in the optional tick carrier.
    pub ticks: usize,
}

impl fmt::Display for PreservationScope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}; semantic `{}` (values={})",
            self.categories, self.semantic_name, self.semantic_values
        )?;
        if let Some(tick_name) = &self.tick_name {
            write!(formatter, "; ticks `{tick_name}` (values={})", self.ticks)?;
        }
        Ok(())
    }
}

/// Stable finite-carrier indices involved in one preservation check.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreservationAssignment {
    /// Reused category/lift assignment.
    pub categories: ProjectionAssignment,
    /// Indices in the declared semantic carrier.
    pub semantic_values: Vec<usize>,
    /// Indices in the declared tick carrier.
    pub ticks: Vec<usize>,
}

impl fmt::Display for PreservationAssignment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}; semantic values {:?}; ticks {:?}",
            self.categories, self.semantic_values, self.ticks
        )
    }
}

/// One bounded realization-preservation violation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreservationViolation {
    /// Capability being checked.
    pub capability: RealizationCapability,
    /// Stable named law.
    pub law: PreservationLaw,
    /// Complete declared finite scope.
    pub scope: PreservationScope,
    /// Explicit carrier indices.
    pub assignment: PreservationAssignment,
    /// Human-readable witness comparison.
    pub detail: String,
}

impl fmt::Display for PreservationViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}::{} in {} at {}: {}",
            self.capability.name(),
            self.law.name(),
            self.scope,
            self.assignment,
            self.detail
        )
    }
}

/// Exhaustively check sequential realization on all pairs in `operations`.
///
/// This constructs abstract composition through [`TemporalMedia::substitute`]
/// with the binary `Seq(Hole, Hole)` operation, then compares concrete
/// composition, support, and order observations. The chosen-lift foundation
/// must pass before capability methods are invoked.
#[must_use]
pub fn check_sequential_preservation<S>(
    system: &S,
    abstract_carrier: &BoundedCategoryCarrier<'_, S::Abstract>,
    concrete_carrier: &BoundedCategoryCarrier<'_, S::Concrete>,
    semantic_name: &str,
    operations: &[Tree],
) -> Vec<PreservationViolation>
where
    S: SequentialRealization,
{
    let (scope, mut violations, ready) = begin_check(
        system,
        RealizationCapability::Sequential,
        abstract_carrier,
        concrete_carrier,
        semantic_name,
        operations.len(),
        None,
    );
    if !ready {
        return violations;
    }

    for (left_index, left) in operations.iter().enumerate() {
        for (right_index, right) in operations.iter().enumerate() {
            let abstract_composite = TemporalMedia::substitute(
                &Tree::Seq(Box::new(Tree::Hole), Box::new(Tree::Hole)),
                &[left.clone(), right.clone()],
            )
            .expect("binary sequential tree has two holes");
            let left_artifact = system.realize_temporal(left);
            let right_artifact = system.realize_temporal(right);
            let actual = system.realize_temporal(&abstract_composite);
            let expected = system.sequential(&left_artifact, &right_artifact);
            let assignment = semantic_assignment(&[left_index, right_index], &[]);
            if actual != expected {
                violations.push(violation(
                    RealizationCapability::Sequential,
                    PreservationLaw::SequentialComposition,
                    &scope,
                    &assignment,
                    format!("realized abstract composition {actual:?} != concrete composition {expected:?}"),
                ));
            }

            let actual_support = system.support(&actual);
            let expected_support = system.sequential_support(
                &system.support(&left_artifact),
                &system.support(&right_artifact),
            );
            if actual_support != expected_support {
                violations.push(violation(
                    RealizationCapability::Sequential,
                    PreservationLaw::SequentialSupport,
                    &scope,
                    &assignment,
                    format!("composite support {actual_support:?} != declared sequential support {expected_support:?}"),
                ));
            }

            let actual_order = system.order(&actual);
            let expected_order = system.sequential_order(
                &system.order(&left_artifact),
                &system.order(&right_artifact),
            );
            if actual_order != expected_order {
                violations.push(violation(
                    RealizationCapability::Sequential,
                    PreservationLaw::SequentialOrder,
                    &scope,
                    &assignment,
                    format!("composite order {actual_order:?} != declared sequential order {expected_order:?}"),
                ));
            }
        }
    }
    violations
}

/// Exhaustively check independent parallel realization on all operation pairs.
///
/// Abstract parallel combination is built through
/// [`TemporalMedia::substitute`].
/// The checker verifies the homomorphism equation, concrete commutativity on
/// the declared carrier, and the declared support equation. It does not claim
/// an interchange law with sequential composition.
#[must_use]
pub fn check_parallel_preservation<S>(
    system: &S,
    abstract_carrier: &BoundedCategoryCarrier<'_, S::Abstract>,
    concrete_carrier: &BoundedCategoryCarrier<'_, S::Concrete>,
    semantic_name: &str,
    operations: &[Tree],
) -> Vec<PreservationViolation>
where
    S: ParallelRealization,
{
    let (scope, mut violations, ready) = begin_check(
        system,
        RealizationCapability::Parallel,
        abstract_carrier,
        concrete_carrier,
        semantic_name,
        operations.len(),
        None,
    );
    if !ready {
        return violations;
    }

    for (left_index, left) in operations.iter().enumerate() {
        for (right_index, right) in operations.iter().enumerate() {
            let abstract_composite = TemporalMedia::substitute(
                &Tree::Par(Box::new(Tree::Hole), Box::new(Tree::Hole)),
                &[left.clone(), right.clone()],
            )
            .expect("binary parallel tree has two holes");
            let left_artifact = system.realize_temporal(left);
            let right_artifact = system.realize_temporal(right);
            let actual = system.realize_temporal(&abstract_composite);
            let expected = system.parallel(&left_artifact, &right_artifact);
            let reversed = system.parallel(&right_artifact, &left_artifact);
            let assignment = semantic_assignment(&[left_index, right_index], &[]);
            if actual != expected {
                violations.push(violation(
                    RealizationCapability::Parallel,
                    PreservationLaw::ParallelCombination,
                    &scope,
                    &assignment,
                    format!(
                        "realized abstract parallel {actual:?} != concrete parallel {expected:?}"
                    ),
                ));
            }
            if expected != reversed {
                violations.push(violation(
                    RealizationCapability::Parallel,
                    PreservationLaw::ParallelIndependence,
                    &scope,
                    &assignment,
                    format!("left/right concrete parallel {expected:?} != reversed parallel {reversed:?}"),
                ));
            }

            let actual_support = system.support(&actual);
            let expected_support = system.parallel_support(
                &system.support(&left_artifact),
                &system.support(&right_artifact),
            );
            if actual_support != expected_support {
                violations.push(violation(
                    RealizationCapability::Parallel,
                    PreservationLaw::ParallelSupport,
                    &scope,
                    &assignment,
                    format!("parallel support {actual_support:?} != declared combined support {expected_support:?}"),
                ));
            }
        }
    }
    violations
}

/// Exhaustively check ensemble-operad substitution over a finite carrier.
///
/// For each outer operation, every tuple of `arity(outer)` inner operations
/// from the same carrier is checked. The comparison uses
/// [`EnsembleOperad::compose`] rather than reimplementing substitution.
#[must_use]
pub fn check_hierarchical_preservation<S>(
    system: &S,
    abstract_carrier: &BoundedCategoryCarrier<'_, S::Abstract>,
    concrete_carrier: &BoundedCategoryCarrier<'_, S::Concrete>,
    semantic_name: &str,
    operations: &[EnsembleOp],
) -> Vec<PreservationViolation>
where
    S: HierarchicalRealization,
{
    let (scope, mut violations, ready) = begin_check(
        system,
        RealizationCapability::HierarchicalSubstitution,
        abstract_carrier,
        concrete_carrier,
        semantic_name,
        operations.len(),
        None,
    );
    if !ready {
        return violations;
    }

    for (outer_index, outer) in operations.iter().enumerate() {
        let arity = EnsembleOperad::arity(outer);
        for_each_tuple(operations, arity, &mut |inner_indices, inners| {
            let abstract_composite = EnsembleOperad::compose(outer, inners);
            let outer_artifact = system.realize_ensemble(outer);
            let inner_artifacts = inners
                .iter()
                .map(|inner| system.realize_ensemble(inner))
                .collect::<Vec<_>>();
            let actual = system.realize_ensemble(&abstract_composite);
            let expected = system.substitute_hierarchy(&outer_artifact, &inner_artifacts);
            if actual != expected {
                let mut indices = Vec::with_capacity(inner_indices.len() + 1);
                indices.push(outer_index);
                indices.extend_from_slice(inner_indices);
                violations.push(violation(
                    RealizationCapability::HierarchicalSubstitution,
                    PreservationLaw::HierarchicalSubstitution,
                    &scope,
                    &semantic_assignment(&indices, &[]),
                    format!("realized operadic substitution {actual:?} != concrete hierarchical substitution {expected:?}"),
                ));
            }
        });
    }
    violations
}

/// Exhaustively check signal realization over finite signal and tick carriers.
///
/// Besides zero, one, sum, and product homomorphism equations, this verifies
/// that sampling commutes with realization and that sampling a sum/product
/// agrees with the corresponding concrete sampled-value operation. These are
/// precisely the realization counterparts of the existing signal theory's
/// `sample_sum` and `sample_product` equations.
#[must_use]
pub fn check_signal_preservation<S>(
    system: &S,
    abstract_carrier: &BoundedCategoryCarrier<'_, S::Abstract>,
    concrete_carrier: &BoundedCategoryCarrier<'_, S::Concrete>,
    signal_name: &str,
    signals: &[S::AbstractSignal],
    tick_name: &str,
    ticks: &[S::Tick],
) -> Vec<PreservationViolation>
where
    S: SignalRealization,
{
    let (scope, mut violations, ready) = begin_check(
        system,
        RealizationCapability::Signal,
        abstract_carrier,
        concrete_carrier,
        signal_name,
        signals.len(),
        Some((tick_name, ticks.len())),
    );
    if !ready {
        return violations;
    }

    let abstract_zero = system.abstract_zero();
    let concrete_zero = system.realize_signal(&abstract_zero);
    if concrete_zero != system.concrete_zero() {
        violations.push(violation(
            RealizationCapability::Signal,
            PreservationLaw::SignalZero,
            &scope,
            &PreservationAssignment::default(),
            format!(
                "realized abstract zero {concrete_zero:?} != concrete zero {:?}",
                system.concrete_zero()
            ),
        ));
    }
    let abstract_one = system.abstract_one();
    let concrete_one = system.realize_signal(&abstract_one);
    if concrete_one != system.concrete_one() {
        violations.push(violation(
            RealizationCapability::Signal,
            PreservationLaw::SignalOne,
            &scope,
            &PreservationAssignment::default(),
            format!(
                "realized abstract one {concrete_one:?} != concrete one {:?}",
                system.concrete_one()
            ),
        ));
    }

    for (left_index, left) in signals.iter().enumerate() {
        let concrete_left = system.realize_signal(left);
        for (tick_index, tick) in ticks.iter().enumerate() {
            let realized_sample = system.realize_value(&system.abstract_sample(left, tick));
            let concrete_sample = system.concrete_sample(&concrete_left, tick);
            if realized_sample != concrete_sample {
                violations.push(violation(
                    RealizationCapability::Signal,
                    PreservationLaw::SignalSampling,
                    &scope,
                    &semantic_assignment(&[left_index], &[tick_index]),
                    format!("realized abstract sample {realized_sample:?} != concrete sample {concrete_sample:?}"),
                ));
            }
        }

        for (right_index, right) in signals.iter().enumerate() {
            let concrete_right = system.realize_signal(right);
            let abstract_sum = system.abstract_sum(left, right);
            let realized_sum = system.realize_signal(&abstract_sum);
            let concrete_sum = system.concrete_sum(&concrete_left, &concrete_right);
            let assignment = semantic_assignment(&[left_index, right_index], &[]);
            if realized_sum != concrete_sum {
                violations.push(violation(
                    RealizationCapability::Signal,
                    PreservationLaw::SignalSum,
                    &scope,
                    &assignment,
                    format!("realized abstract sum {realized_sum:?} != concrete signal sum {concrete_sum:?}"),
                ));
            }

            let abstract_product = system.abstract_product(left, right);
            let realized_product = system.realize_signal(&abstract_product);
            let concrete_product = system.concrete_product(&concrete_left, &concrete_right);
            if realized_product != concrete_product {
                violations.push(violation(
                    RealizationCapability::Signal,
                    PreservationLaw::SignalProduct,
                    &scope,
                    &assignment,
                    format!("realized abstract product {realized_product:?} != concrete signal product {concrete_product:?}"),
                ));
            }

            for (tick_index, tick) in ticks.iter().enumerate() {
                let left_sample = system.realize_value(&system.abstract_sample(left, tick));
                let right_sample = system.realize_value(&system.abstract_sample(right, tick));
                let sampled_sum =
                    system.realize_value(&system.abstract_sample(&abstract_sum, tick));
                let expected_sum = system.concrete_value_sum(&left_sample, &right_sample);
                let sampled_assignment =
                    semantic_assignment(&[left_index, right_index], &[tick_index]);
                if sampled_sum != expected_sum {
                    violations.push(violation(
                        RealizationCapability::Signal,
                        PreservationLaw::SignalSampleSum,
                        &scope,
                        &sampled_assignment,
                        format!("sampled realized sum {sampled_sum:?} != concrete sampled-value sum {expected_sum:?}"),
                    ));
                }

                let sampled_product =
                    system.realize_value(&system.abstract_sample(&abstract_product, tick));
                let expected_product = system.concrete_value_product(&left_sample, &right_sample);
                if sampled_product != expected_product {
                    violations.push(violation(
                        RealizationCapability::Signal,
                        PreservationLaw::SignalSampleProduct,
                        &scope,
                        &sampled_assignment,
                        format!("sampled realized product {sampled_product:?} != concrete sampled-value product {expected_product:?}"),
                    ));
                }
            }
        }
    }
    violations
}

#[allow(clippy::too_many_arguments)]
fn begin_check<S>(
    system: &S,
    capability: RealizationCapability,
    abstract_carrier: &BoundedCategoryCarrier<'_, S::Abstract>,
    concrete_carrier: &BoundedCategoryCarrier<'_, S::Concrete>,
    semantic_name: &str,
    semantic_values: usize,
    tick_scope: Option<(&str, usize)>,
) -> (PreservationScope, Vec<PreservationViolation>, bool)
where
    S: RealizationPreservationSystem,
{
    let categories = ProjectionCarrierScope {
        abstract_name: abstract_carrier.name().to_owned(),
        abstract_objects: abstract_carrier.objects().len(),
        abstract_morphisms: abstract_carrier.morphisms().len(),
        concrete_name: concrete_carrier.name().to_owned(),
        concrete_objects: concrete_carrier.objects().len(),
        concrete_morphisms: concrete_carrier.morphisms().len(),
    };
    let scope = PreservationScope {
        categories,
        semantic_name: semantic_name.to_owned(),
        semantic_values,
        tick_name: tick_scope.map(|(name, _)| name.to_owned()),
        ticks: tick_scope.map_or(0, |(_, size)| size),
    };
    let mut violations = check_admissible_lifts(
        system,
        LiftCheckLevel::Chosen,
        abstract_carrier,
        concrete_carrier,
    )
    .into_iter()
    .map(|lift| PreservationViolation {
        capability,
        law: PreservationLaw::LiftFoundation,
        scope: scope.clone(),
        assignment: PreservationAssignment {
            categories: lift.assignment,
            ..PreservationAssignment::default()
        },
        detail: format!("{}: {}", lift.law.name(), lift.detail),
    })
    .collect::<Vec<_>>();
    if !violations.is_empty() {
        return (scope, violations, false);
    }

    if let CapabilityAvailability::Unsupported { reason } = system.capability(capability) {
        violations.push(violation(
            capability,
            PreservationLaw::UnsupportedCapability,
            &scope,
            &PreservationAssignment::default(),
            reason.to_owned(),
        ));
        return (scope, violations, false);
    }
    (scope, violations, true)
}

fn semantic_assignment(semantic_values: &[usize], ticks: &[usize]) -> PreservationAssignment {
    PreservationAssignment {
        semantic_values: semantic_values.to_vec(),
        ticks: ticks.to_vec(),
        ..PreservationAssignment::default()
    }
}

fn violation(
    capability: RealizationCapability,
    law: PreservationLaw,
    scope: &PreservationScope,
    assignment: &PreservationAssignment,
    detail: String,
) -> PreservationViolation {
    PreservationViolation {
        capability,
        law,
        scope: scope.clone(),
        assignment: assignment.clone(),
        detail,
    }
}

fn for_each_tuple<T: Clone>(carrier: &[T], arity: usize, visit: &mut impl FnMut(&[usize], &[T])) {
    fn enumerate<T: Clone>(
        carrier: &[T],
        remaining: usize,
        indices: &mut Vec<usize>,
        values: &mut Vec<T>,
        visit: &mut impl FnMut(&[usize], &[T]),
    ) {
        if remaining == 0 {
            visit(indices, values);
            return;
        }
        for (index, value) in carrier.iter().enumerate() {
            indices.push(index);
            values.push(value.clone());
            enumerate(carrier, remaining - 1, indices, values, visit);
            indices.pop();
            values.pop();
        }
    }

    enumerate(
        carrier,
        arity,
        &mut Vec::with_capacity(arity),
        &mut Vec::with_capacity(arity),
        visit,
    );
}
