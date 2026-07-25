//! Admissible realization lifts over a projection functor.
//!
//! Let `p : Concrete -> Abstract` be a [`crate::projection::ProjectionFunctor`],
//! let `f : a -> b` be abstract, and let `x` be concrete with `p(x) = a`.
//! A realization lift witness is a concrete arrow `u : x -> y` with
//! `p(u) = f`. [`AdmissibleLiftSystem::is_admissible`] may impose additional
//! hard, non-optimizing requirements.
//!
//! Merely constructing `y`, or even producing such a `u`, is **not** a
//! cartesian or cocartesian lift. [`LiftCheckLevel::Cocartesian`] verifies the
//! relevant universal property for a fixed concrete source: for every
//! `v : x -> z` above `f ; g`, there must be a unique `h : y -> z` above `g`
//! with `u ; h = v`. This is the opcartesian (cocartesian) orientation. Only
//! when complete carriers pass that check for every eligible `(f, x)` pair
//! does the bounded model witness an opfibration on that finite scope.
//!
//! [`LiftCheckLevel::Existence`] and [`LiftCheckLevel::Chosen`] make strictly
//! weaker claims. The latter verifies a deterministic declared choice but no
//! universal property. No score, cost comparison, optimizer, or search policy
//! appears in this module; selection by quality belongs to a separate layer.

use std::fmt;

use crate::Category;
use crate::projection::{
    BoundedCategoryCarrier, ProjectionAssignment, ProjectionCarrierScope, ProjectionFunctor,
    check_projection_functor,
};

/// Explicit abstract-arrow/concrete-source/concrete-arrow lift witness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizationLiftWitness<AM, CO, CM> {
    /// Abstract arrow being lifted.
    pub abstract_morphism: AM,
    /// Fixed concrete source object.
    pub concrete_source: CO,
    /// Concrete arrow claimed to lift the abstract arrow.
    pub concrete_morphism: CM,
}

impl<AM, CO, CM> RealizationLiftWitness<AM, CO, CM> {
    /// Construct a lift witness.
    #[must_use]
    pub const fn new(abstract_morphism: AM, concrete_source: CO, concrete_morphism: CM) -> Self {
        Self {
            abstract_morphism,
            concrete_source,
            concrete_morphism,
        }
    }
}

/// Lift witness specialized to one [`ProjectionFunctor`].
pub type LiftWitnessFor<F> = RealizationLiftWitness<
    <<F as ProjectionFunctor>::Abstract as Category>::Mor,
    <<F as ProjectionFunctor>::Concrete as Category>::Obj,
    <<F as ProjectionFunctor>::Concrete as Category>::Mor,
>;

/// Explicit mediator proposed for a cocartesian factorization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactorizationWitness<CM> {
    /// Concrete arrow `h` proposed to satisfy `u ; h = v`.
    pub mediator: CM,
}

impl<CM> FactorizationWitness<CM> {
    /// Construct an explicit mediator.
    #[must_use]
    pub const fn new(mediator: CM) -> Self {
        Self { mediator }
    }
}

/// Projection plus hard admissibility and declared lift witnesses.
///
/// `chosen_lift` is a deterministic declaration, not an optimization API.
/// Returning a value does not assert a universal property.
pub trait AdmissibleLiftSystem: ProjectionFunctor + Sized {
    /// Whether a well-typed lift is admitted by hard semantic constraints.
    #[must_use]
    fn is_admissible(&self, witness: &LiftWitnessFor<Self>) -> bool;

    /// Declared lift for one eligible `(abstract morphism, concrete source)`.
    ///
    /// `None` is permitted by the interface and is reported when checking
    /// [`LiftCheckLevel::Chosen`] or [`LiftCheckLevel::Cocartesian`].
    #[must_use]
    fn chosen_lift(
        &self,
        abstract_morphism: &<Self::Abstract as Category>::Mor,
        concrete_source: &<Self::Concrete as Category>::Obj,
    ) -> Option<<Self::Concrete as Category>::Mor>;

    /// Explicit mediator for a declared cocartesian factorization.
    ///
    /// The checker independently enumerates all mediators. It rejects a
    /// missing or wrong witness even when a valid mediator happens to exist.
    #[must_use]
    fn factorization_witness(
        &self,
        _lift: &LiftWitnessFor<Self>,
        _competing: &<Self::Concrete as Category>::Mor,
        _residual_abstract: &<Self::Abstract as Category>::Mor,
    ) -> Option<FactorizationWitness<<Self::Concrete as Category>::Mor>> {
        None
    }
}

/// Strength of lift property requested from [`check_admissible_lifts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LiftCheckLevel {
    /// Every eligible pair has at least one admissible lift.
    Existence,
    /// Existence plus a valid declared chosen lift for every eligible pair.
    Chosen,
    /// Chosen lifts plus the full bounded cocartesian universal property.
    Cocartesian,
}

/// Stable named lift checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LiftLaw {
    /// The underlying projection failed one of its functor/carrier checks.
    ProjectionFunctor,
    /// No admissible lift exists for an eligible pair.
    Existence,
    /// The system did not declare a chosen lift.
    ChosenMissing,
    /// The chosen concrete arrow is outside the declared carrier.
    ChosenCarrierClosure,
    /// The chosen concrete arrow does not start at the fixed source.
    ChosenSource,
    /// The chosen arrow does not project to the abstract arrow.
    ChosenProjection,
    /// The chosen arrow fails the hard admissibility predicate.
    ChosenAdmissibility,
    /// A required cocartesian mediator does not exist.
    FactorizationExistence,
    /// More than one cocartesian mediator satisfies the factorization.
    FactorizationUniqueness,
    /// The system omitted an explicit mediator witness.
    FactorizationWitnessMissing,
    /// The declared mediator is not the unique verified mediator.
    FactorizationWitnessWrong,
}

impl LiftLaw {
    /// Stable adapter-facing check name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ProjectionFunctor => "projection_functor",
            Self::Existence => "lift_existence",
            Self::ChosenMissing => "chosen_lift_missing",
            Self::ChosenCarrierClosure => "chosen_lift_carrier_closure",
            Self::ChosenSource => "chosen_lift_source",
            Self::ChosenProjection => "chosen_lift_projection",
            Self::ChosenAdmissibility => "chosen_lift_admissibility",
            Self::FactorizationExistence => "factorization_existence",
            Self::FactorizationUniqueness => "factorization_uniqueness",
            Self::FactorizationWitnessMissing => "factorization_witness_missing",
            Self::FactorizationWitnessWrong => "factorization_witness_wrong",
        }
    }
}

/// One bounded admissible-lift or cocartesian-property violation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftViolation {
    /// Declared property level being checked.
    pub level: LiftCheckLevel,
    /// Violated named check.
    pub law: LiftLaw,
    /// Complete abstract/concrete carrier scope.
    pub scope: ProjectionCarrierScope,
    /// Explicit indices into the declared carriers.
    pub assignment: ProjectionAssignment,
    /// Human-readable witness comparison.
    pub detail: String,
}

impl fmt::Display for LiftViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} ({:?}) in {} at {}: {}",
            self.law.name(),
            self.level,
            self.scope,
            self.assignment,
            self.detail
        )
    }
}

/// Exhaustively check a declared admissible-lift property on finite carriers.
///
/// Eligible pairs are every abstract morphism `f` and concrete object `x` for
/// which `p(x) = src(f)`. `Existence` enumerates every concrete morphism in the
/// supplied carrier. `Chosen` additionally validates the system's declared
/// choice. `Cocartesian` enumerates every competing `v`, residual abstract
/// arrow `g`, and possible concrete mediator `h`, checking factorization
/// existence, uniqueness, and the system's explicit mediator witness.
///
/// The projection functor checker runs first and its failures are preserved as
/// [`LiftLaw::ProjectionFunctor`]. An empty result proves only the requested
/// property over the supplied scope; it supports a global categorical claim
/// only when the carriers are complete.
#[must_use]
pub fn check_admissible_lifts<S>(
    system: &S,
    level: LiftCheckLevel,
    abstract_carrier: &BoundedCategoryCarrier<'_, S::Abstract>,
    concrete_carrier: &BoundedCategoryCarrier<'_, S::Concrete>,
) -> Vec<LiftViolation>
where
    S: AdmissibleLiftSystem,
{
    let abstract_category = system.abstract_category();
    let concrete_category = system.concrete_category();
    let scope = ProjectionCarrierScope {
        abstract_name: abstract_carrier.name().to_owned(),
        abstract_objects: abstract_carrier.objects().len(),
        abstract_morphisms: abstract_carrier.morphisms().len(),
        concrete_name: concrete_carrier.name().to_owned(),
        concrete_objects: concrete_carrier.objects().len(),
        concrete_morphisms: concrete_carrier.morphisms().len(),
    };
    let mut violations = check_projection_functor(system, abstract_carrier, concrete_carrier)
        .into_iter()
        .map(|violation| LiftViolation {
            level,
            law: LiftLaw::ProjectionFunctor,
            scope: violation.scope,
            assignment: violation.assignment,
            detail: format!("{}: {}", violation.law.name(), violation.detail),
        })
        .collect::<Vec<_>>();

    for (abstract_index, abstract_morphism) in abstract_carrier.morphisms().iter().enumerate() {
        let abstract_source = abstract_category.src(abstract_morphism);
        for (concrete_object_index, concrete_source) in
            concrete_carrier.objects().iter().enumerate()
        {
            if system.project_object(concrete_source) != abstract_source {
                continue;
            }
            let admissible = concrete_carrier
                .morphisms()
                .iter()
                .enumerate()
                .filter(|(_, concrete_morphism)| {
                    valid_lift(
                        system,
                        abstract_morphism,
                        concrete_source,
                        concrete_morphism,
                    )
                })
                .collect::<Vec<_>>();
            if admissible.is_empty() {
                violations.push(LiftViolation {
                    level,
                    law: LiftLaw::Existence,
                    scope: scope.clone(),
                    assignment: ProjectionAssignment {
                        abstract_morphisms: vec![abstract_index],
                        concrete_objects: vec![concrete_object_index],
                        ..ProjectionAssignment::default()
                    },
                    detail: "no admissible concrete lift in the declared carrier".to_owned(),
                });
            }
            if level == LiftCheckLevel::Existence {
                continue;
            }

            let Some(chosen) = system.chosen_lift(abstract_morphism, concrete_source) else {
                violations.push(LiftViolation {
                    level,
                    law: LiftLaw::ChosenMissing,
                    scope: scope.clone(),
                    assignment: ProjectionAssignment {
                        abstract_morphisms: vec![abstract_index],
                        concrete_objects: vec![concrete_object_index],
                        ..ProjectionAssignment::default()
                    },
                    detail: "system returned no chosen lift".to_owned(),
                });
                continue;
            };
            let chosen_index = index_of(concrete_carrier.morphisms(), &chosen);
            let assignment = ProjectionAssignment {
                abstract_morphisms: vec![abstract_index],
                concrete_objects: vec![concrete_object_index],
                concrete_morphisms: chosen_index.into_iter().collect(),
                ..ProjectionAssignment::default()
            };
            let mut chosen_valid = true;
            if chosen_index.is_none() {
                chosen_valid = false;
                violations.push(LiftViolation {
                    level,
                    law: LiftLaw::ChosenCarrierClosure,
                    scope: scope.clone(),
                    assignment: assignment.clone(),
                    detail: format!("chosen lift {chosen:?} is outside concrete scope"),
                });
            }
            if concrete_category.src(&chosen) != *concrete_source {
                chosen_valid = false;
                violations.push(LiftViolation {
                    level,
                    law: LiftLaw::ChosenSource,
                    scope: scope.clone(),
                    assignment: assignment.clone(),
                    detail: format!(
                        "chosen source {:?} != fixed source {concrete_source:?}",
                        concrete_category.src(&chosen)
                    ),
                });
            }
            if system.project_morphism(&chosen) != *abstract_morphism {
                chosen_valid = false;
                violations.push(LiftViolation {
                    level,
                    law: LiftLaw::ChosenProjection,
                    scope: scope.clone(),
                    assignment: assignment.clone(),
                    detail: format!(
                        "projected chosen lift {:?} != abstract morphism {abstract_morphism:?}",
                        system.project_morphism(&chosen)
                    ),
                });
            }
            let lift = RealizationLiftWitness::new(
                abstract_morphism.clone(),
                concrete_source.clone(),
                chosen.clone(),
            );
            if !system.is_admissible(&lift) {
                chosen_valid = false;
                violations.push(LiftViolation {
                    level,
                    law: LiftLaw::ChosenAdmissibility,
                    scope: scope.clone(),
                    assignment: assignment.clone(),
                    detail: "chosen lift fails the hard admissibility predicate".to_owned(),
                });
            }
            if level != LiftCheckLevel::Cocartesian || !chosen_valid {
                continue;
            }
            check_cocartesian(
                system,
                &lift,
                abstract_index,
                concrete_object_index,
                chosen_index.expect("validated chosen index"),
                abstract_carrier,
                concrete_carrier,
                &scope,
                &mut violations,
            );
        }
    }
    violations
}

fn valid_lift<S>(
    system: &S,
    abstract_morphism: &<S::Abstract as Category>::Mor,
    concrete_source: &<S::Concrete as Category>::Obj,
    concrete_morphism: &<S::Concrete as Category>::Mor,
) -> bool
where
    S: AdmissibleLiftSystem,
{
    system.concrete_category().src(concrete_morphism) == *concrete_source
        && system.project_morphism(concrete_morphism) == *abstract_morphism
        && system.is_admissible(&RealizationLiftWitness::new(
            abstract_morphism.clone(),
            concrete_source.clone(),
            concrete_morphism.clone(),
        ))
}

#[allow(clippy::too_many_arguments)]
fn check_cocartesian<S>(
    system: &S,
    lift: &LiftWitnessFor<S>,
    abstract_index: usize,
    concrete_object_index: usize,
    chosen_index: usize,
    abstract_carrier: &BoundedCategoryCarrier<'_, S::Abstract>,
    concrete_carrier: &BoundedCategoryCarrier<'_, S::Concrete>,
    scope: &ProjectionCarrierScope,
    violations: &mut Vec<LiftViolation>,
) where
    S: AdmissibleLiftSystem,
{
    let abstract_category = system.abstract_category();
    let concrete_category = system.concrete_category();
    let abstract_target = abstract_category.tgt(&lift.abstract_morphism);
    let concrete_target = concrete_category.tgt(&lift.concrete_morphism);

    for (competing_index, competing) in concrete_carrier.morphisms().iter().enumerate() {
        if concrete_category.src(competing) != lift.concrete_source {
            continue;
        }
        let competing_target = concrete_category.tgt(competing);
        for (residual_index, residual) in abstract_carrier.morphisms().iter().enumerate() {
            if abstract_category.src(residual) != abstract_target
                || abstract_category.tgt(residual) != system.project_object(&competing_target)
                || abstract_category.compose(&lift.abstract_morphism, residual)
                    != Some(system.project_morphism(competing))
            {
                continue;
            }
            let mediators = concrete_carrier
                .morphisms()
                .iter()
                .enumerate()
                .filter(|(_, candidate)| {
                    concrete_category.src(candidate) == concrete_target
                        && concrete_category.tgt(candidate) == competing_target
                        && system.project_morphism(candidate) == *residual
                        && concrete_category.compose(&lift.concrete_morphism, candidate)
                            == Some(competing.clone())
                })
                .collect::<Vec<_>>();
            let assignment = ProjectionAssignment {
                abstract_morphisms: vec![abstract_index, residual_index],
                concrete_objects: vec![concrete_object_index],
                concrete_morphisms: vec![chosen_index, competing_index],
                ..ProjectionAssignment::default()
            };
            if mediators.is_empty() {
                violations.push(LiftViolation {
                    level: LiftCheckLevel::Cocartesian,
                    law: LiftLaw::FactorizationExistence,
                    scope: scope.clone(),
                    assignment,
                    detail: "no concrete mediator satisfies the factorization".to_owned(),
                });
                continue;
            }
            if mediators.len() > 1 {
                violations.push(LiftViolation {
                    level: LiftCheckLevel::Cocartesian,
                    law: LiftLaw::FactorizationUniqueness,
                    scope: scope.clone(),
                    assignment: assignment.clone(),
                    detail: format!(
                        "{} mediators satisfy the factorization at concrete indices {:?}",
                        mediators.len(),
                        mediators
                            .iter()
                            .map(|(index, _)| *index)
                            .collect::<Vec<_>>()
                    ),
                });
            }
            let explicit = system.factorization_witness(lift, competing, residual);
            let Some(explicit) = explicit else {
                violations.push(LiftViolation {
                    level: LiftCheckLevel::Cocartesian,
                    law: LiftLaw::FactorizationWitnessMissing,
                    scope: scope.clone(),
                    assignment,
                    detail: "system returned no explicit mediator witness".to_owned(),
                });
                continue;
            };
            if mediators.len() != 1 || explicit.mediator != *mediators[0].1 {
                violations.push(LiftViolation {
                    level: LiftCheckLevel::Cocartesian,
                    law: LiftLaw::FactorizationWitnessWrong,
                    scope: scope.clone(),
                    assignment,
                    detail: format!(
                        "declared mediator {:?} is not the unique verified mediator",
                        explicit.mediator
                    ),
                });
            }
        }
    }
}

fn index_of<T: PartialEq>(carrier: &[T], value: &T) -> Option<usize> {
    carrier.iter().position(|candidate| candidate == value)
}
