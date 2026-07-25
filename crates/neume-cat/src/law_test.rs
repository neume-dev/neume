//! Unified package-author harness for existing mathematical checkers.
//!
//! This module does not evaluate category, projection, lift, preservation, or
//! algebra laws itself. [`LawTestPlan`] invokes the existing checker supplied
//! by the caller, adapts its native violations through [`LawTestViolation`],
//! verifies the expected positive or deliberate-negative outcome, and emits
//! the exact [`crate::registration::CheckRequirement`] and
//! [`crate::registration::ScopedCheckerResult`] pair required by model
//! certification.
//!
//! Scopes distinguish complete finite enumeration from bounded checks,
//! deterministic samples, and explicitly infinite carriers. Empty carriers,
//! zero-assignment scopes, empty plans, and negative tests that discover no
//! violation are rejected rather than treated as vacuous success.

use std::convert::Infallible;
use std::error::Error;
use std::fmt;

use crate::Category;
use crate::correspondence::{FiniteCategoryViolation, check_finite_category_laws};
use crate::projection::{
    BoundedCategoryCarrier, ProjectionAssignment, ProjectionFunctor, ProjectionViolation,
    check_projection_functor,
};
use crate::realization_lift::{
    AdmissibleLiftSystem, LiftCheckLevel, LiftViolation, check_admissible_lifts,
};
use crate::realization_preservation::{
    PreservationAssignment, PreservationViolation, RealizationCapability,
};
use crate::registration::{
    CarrierStrategy, CheckRequirement, CheckTarget, CheckerFailure, CheckerOutcome, CheckerScope,
    ScopedCheckerResult, StableKey, realization_capability_key,
};

/// One named component of a native checker witness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WitnessBinding {
    /// Stable component name.
    pub name: String,
    /// Exact printable value or index list.
    pub value: String,
}

impl WitnessBinding {
    /// Construct a witness component.
    #[must_use]
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Adapter contract implemented for native checker violations.
///
/// The checker remains the sole owner of law evaluation. This trait only
/// exposes its stable name, exact witness, flattened CAT-007 indices, and
/// detail.
pub trait LawTestViolation {
    /// Stable violated-law name.
    fn law_name(&self) -> &str;

    /// Exact named native witness components.
    fn witness(&self) -> Vec<WitnessBinding>;

    /// Stable flattened carrier indices for CAT-007.
    fn assignment_indices(&self) -> Vec<usize>;

    /// Human-readable comparison detail.
    fn detail(&self) -> String;
}

/// Pure harness representation retaining a native violation's exact witness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedLawViolation {
    /// Stable law key.
    pub law: StableKey,
    /// Exact named witness components.
    pub witness: Vec<WitnessBinding>,
    /// Flattened carrier indices used by CAT-007.
    pub assignment: Vec<usize>,
    /// Human-readable comparison detail.
    pub detail: String,
}

impl NamedLawViolation {
    fn from_native<V: LawTestViolation>(violation: &V) -> Result<Self, String> {
        let name = violation.law_name();
        let law = StableKey::new(name).map_err(|error| format!("`{name}`: {error}"))?;
        Ok(Self {
            law,
            witness: violation.witness(),
            assignment: violation.assignment_indices(),
            detail: violation.detail(),
        })
    }

    fn checker_failure(&self) -> CheckerFailure {
        let witness = self
            .witness
            .iter()
            .map(|binding| format!("{}={}", binding.name, binding.value))
            .collect::<Vec<_>>()
            .join(", ");
        CheckerFailure::new(
            self.law.clone(),
            self.assignment.clone(),
            if witness.is_empty() {
                self.detail.clone()
            } else {
                format!("{witness}: {}", self.detail)
            },
        )
    }
}

/// Exhaustive status of a harness scope or completed report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LawTestCoverage {
    /// Every scope declares a complete finite carrier.
    ExhaustiveCompleteFinite,
    /// At least one scope is bounded, sampled, or infinite.
    NonExhaustive,
}

/// Standard package-author checker scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LawTestScope {
    checker: CheckerScope,
    deterministic_seed: Option<u64>,
}

impl LawTestScope {
    /// Declare complete finite enumeration.
    ///
    /// # Errors
    ///
    /// Returns a stable scope error when `values` or `checked_assignments` is
    /// zero.
    pub fn complete_finite(
        key: StableKey,
        values: usize,
        checked_assignments: usize,
    ) -> Result<Self, LawTestScopeError> {
        Self::new(
            key,
            CarrierStrategy::CompleteFinite { values },
            checked_assignments,
            None,
        )
    }

    /// Declare a finite bound within a larger carrier.
    ///
    /// # Errors
    ///
    /// Returns a stable scope error for empty descriptions, zero values, or
    /// zero checked assignments.
    pub fn bounded(
        key: StableKey,
        description: impl Into<String>,
        values: usize,
        checked_assignments: usize,
    ) -> Result<Self, LawTestScopeError> {
        Self::new(
            key,
            CarrierStrategy::Bounded {
                description: description.into(),
                values,
            },
            checked_assignments,
            None,
        )
    }

    /// Declare a deterministic finite sample.
    ///
    /// The seed is embedded in the CAT-007 scope description as well as
    /// retained structurally by this harness.
    ///
    /// # Errors
    ///
    /// Returns a stable scope error for empty descriptions, zero samples, or
    /// zero checked assignments.
    pub fn deterministic_sampled(
        key: StableKey,
        description: impl Into<String>,
        samples: usize,
        seed: u64,
        checked_assignments: usize,
    ) -> Result<Self, LawTestScopeError> {
        let description = description.into();
        let description = format!("{description}; deterministic_seed={seed}");
        Self::new(
            key,
            CarrierStrategy::Sampled {
                description,
                samples,
            },
            checked_assignments,
            Some(seed),
        )
    }

    /// Declare checks over selected values from an infinite carrier.
    ///
    /// # Errors
    ///
    /// Returns a stable scope error for an empty description or zero checked
    /// assignments.
    pub fn infinite(
        key: StableKey,
        description: impl Into<String>,
        checked_assignments: usize,
    ) -> Result<Self, LawTestScopeError> {
        Self::new(
            key,
            CarrierStrategy::Infinite {
                description: description.into(),
            },
            checked_assignments,
            None,
        )
    }

    fn new(
        key: StableKey,
        carrier: CarrierStrategy,
        checked_assignments: usize,
        deterministic_seed: Option<u64>,
    ) -> Result<Self, LawTestScopeError> {
        if checked_assignments == 0 {
            return Err(LawTestScopeError::ZeroAssignments);
        }
        match &carrier {
            CarrierStrategy::CompleteFinite { values }
            | CarrierStrategy::Bounded { values, .. }
                if *values == 0 =>
            {
                return Err(LawTestScopeError::EmptyCarrier);
            }
            CarrierStrategy::Sampled { samples, .. } if *samples == 0 => {
                return Err(LawTestScopeError::EmptyCarrier);
            }
            CarrierStrategy::Bounded { description, .. }
            | CarrierStrategy::Sampled { description, .. }
            | CarrierStrategy::Infinite { description }
                if description
                    .split(';')
                    .next()
                    .is_none_or(|text| text.trim().is_empty()) =>
            {
                return Err(LawTestScopeError::EmptyDescription);
            }
            _ => {}
        }
        Ok(Self {
            checker: CheckerScope::new(key, carrier, checked_assignments),
            deterministic_seed,
        })
    }

    /// Stable scope key.
    #[must_use]
    pub const fn key(&self) -> &StableKey {
        &self.checker.key
    }

    /// CAT-007 carrier strategy.
    #[must_use]
    pub const fn carrier(&self) -> &CarrierStrategy {
        &self.checker.carrier
    }

    /// Number of declared checked assignments.
    #[must_use]
    pub const fn checked_assignments(&self) -> usize {
        self.checker.checked_assignments
    }

    /// Deterministic sample seed, if this is a sampled scope.
    #[must_use]
    pub const fn deterministic_seed(&self) -> Option<u64> {
        self.deterministic_seed
    }

    /// Exhaustive or explicitly non-exhaustive.
    #[must_use]
    pub const fn coverage(&self) -> LawTestCoverage {
        if self.checker.carrier.is_exhaustive() {
            LawTestCoverage::ExhaustiveCompleteFinite
        } else {
            LawTestCoverage::NonExhaustive
        }
    }

    /// Convert to the exact CAT-007 checker scope.
    #[must_use]
    pub fn checker_scope(&self) -> CheckerScope {
        self.checker.clone()
    }
}

/// Invalid non-vacuous harness scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LawTestScopeError {
    /// Complete, bounded, or sampled carrier is empty.
    EmptyCarrier,
    /// No checker assignments would run.
    ZeroAssignments,
    /// Bounded, sampled, or infinite scope has no description.
    EmptyDescription,
}

impl LawTestScopeError {
    /// Stable error name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::EmptyCarrier => "empty_carrier",
            Self::ZeroAssignments => "zero_assignments",
            Self::EmptyDescription => "empty_description",
        }
    }
}

impl fmt::Display for LawTestScopeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl Error for LawTestScopeError {}

/// Expected outcome of one package-author law test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpectedOutcome {
    /// A positive model must have no violations.
    Pass,
    /// A deliberate negative model must expose at least one violation.
    Violation,
}

/// One successfully expectation-checked harness entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LawTestEntry {
    /// Expected positive or deliberate-negative outcome.
    pub expected: ExpectedOutcome,
    /// Original standardized scope.
    pub scope: LawTestScope,
    /// CAT-007 requirement.
    pub requirement: CheckRequirement,
    /// CAT-007 result.
    pub result: ScopedCheckerResult,
    /// Exact named native violations.
    pub violations: Vec<NamedLawViolation>,
}

/// Completed nonempty package-author law-test report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LawTestReport {
    entries: Vec<LawTestEntry>,
    coverage: LawTestCoverage,
}

impl LawTestReport {
    /// All expectation-checked entries.
    #[must_use]
    pub fn entries(&self) -> &[LawTestEntry] {
        &self.entries
    }

    /// Exhaustive only when every entry is complete finite.
    #[must_use]
    pub const fn coverage(&self) -> LawTestCoverage {
        self.coverage
    }

    /// Clone the exact CAT-007 validation requirements.
    #[must_use]
    pub fn requirements(&self) -> Vec<CheckRequirement> {
        self.entries
            .iter()
            .map(|entry| entry.requirement.clone())
            .collect()
    }

    /// Clone the exact CAT-007 scoped checker results.
    #[must_use]
    pub fn results(&self) -> Vec<ScopedCheckerResult> {
        self.entries
            .iter()
            .map(|entry| entry.result.clone())
            .collect()
    }

    /// Consume the report into CAT-007 plan and result vectors.
    #[must_use]
    pub fn into_registration_parts(self) -> (Vec<CheckRequirement>, Vec<ScopedCheckerResult>) {
        let mut requirements = Vec::with_capacity(self.entries.len());
        let mut results = Vec::with_capacity(self.entries.len());
        for entry in self.entries {
            requirements.push(entry.requirement);
            results.push(entry.result);
        }
        (requirements, results)
    }
}

/// Stable harness planning/execution failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LawTestPlanLaw {
    /// A plan contained no checks.
    EmptyPlan,
    /// Positive model produced violations.
    UnexpectedViolation,
    /// Deliberately negative model produced no violation.
    MissingExpectedViolation,
    /// Underlying checker returned an execution error.
    CheckerError,
    /// Native checker exposed a non-stable law name.
    InvalidViolationLaw,
}

impl LawTestPlanLaw {
    /// Stable failure name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::EmptyPlan => "empty_plan",
            Self::UnexpectedViolation => "unexpected_violation",
            Self::MissingExpectedViolation => "missing_expected_violation",
            Self::CheckerError => "checker_error",
            Self::InvalidViolationLaw => "invalid_violation_law",
        }
    }
}

/// Failed plan construction or expectation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LawTestPlanFailure {
    /// Stable failed harness law.
    pub law: LawTestPlanLaw,
    /// Related checker target.
    pub target: Option<CheckTarget>,
    /// Related scope.
    pub scope: Option<StableKey>,
    /// Violations retained for an unexpected positive-model failure.
    pub violations: Vec<NamedLawViolation>,
    /// Human-readable detail.
    pub detail: String,
}

impl fmt::Display for LawTestPlanFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.law.name(), self.detail)
    }
}

impl Error for LawTestPlanFailure {}

/// Nonempty package-author plan that invokes existing law checkers.
#[derive(Debug, Default)]
pub struct LawTestPlan {
    entries: Vec<LawTestEntry>,
}

impl LawTestPlan {
    /// Construct an empty plan. [`Self::finish`] rejects it unless checks are
    /// added.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Run the existing pure finite-category checker.
    pub fn check_category<C>(
        &mut self,
        algebraic_key: StableKey,
        scope: LawTestScope,
        expected: ExpectedOutcome,
        category: &C,
        objects: &[C::Obj],
        morphisms: &[C::Mor],
    ) -> Result<(), LawTestPlanFailure>
    where
        C: Category,
    {
        self.record(
            CheckTarget::Algebraic(algebraic_key),
            scope,
            expected,
            check_finite_category_laws(category, objects, morphisms),
        )
    }

    /// Run the existing projection-functor checker.
    pub fn check_projection<F>(
        &mut self,
        scope: LawTestScope,
        expected: ExpectedOutcome,
        functor: &F,
        abstract_carrier: &BoundedCategoryCarrier<'_, F::Abstract>,
        concrete_carrier: &BoundedCategoryCarrier<'_, F::Concrete>,
    ) -> Result<(), LawTestPlanFailure>
    where
        F: ProjectionFunctor,
    {
        self.record(
            CheckTarget::ProjectionFunctor,
            scope,
            expected,
            check_projection_functor(functor, abstract_carrier, concrete_carrier),
        )
    }

    /// Run the existing admissible-lift checker.
    pub fn check_lifts<S>(
        &mut self,
        scope: LawTestScope,
        expected: ExpectedOutcome,
        system: &S,
        level: LiftCheckLevel,
        abstract_carrier: &BoundedCategoryCarrier<'_, S::Abstract>,
        concrete_carrier: &BoundedCategoryCarrier<'_, S::Concrete>,
    ) -> Result<(), LawTestPlanFailure>
    where
        S: AdmissibleLiftSystem,
    {
        self.record(
            CheckTarget::Lift(level),
            scope,
            expected,
            check_admissible_lifts(system, level, abstract_carrier, concrete_carrier),
        )
    }

    /// Run any existing capability-specific preservation checker.
    pub fn check_preservation<V>(
        &mut self,
        capability: RealizationCapability,
        scope: LawTestScope,
        expected: ExpectedOutcome,
        checker: impl FnOnce() -> Vec<V>,
    ) -> Result<(), LawTestPlanFailure>
    where
        V: LawTestViolation,
    {
        self.record(
            CheckTarget::Preservation(realization_capability_key(capability)),
            scope,
            expected,
            checker(),
        )
    }

    /// Run any existing infallible algebra checker.
    pub fn check_algebraic<V>(
        &mut self,
        algebraic_key: StableKey,
        scope: LawTestScope,
        expected: ExpectedOutcome,
        checker: impl FnOnce() -> Vec<V>,
    ) -> Result<(), LawTestPlanFailure>
    where
        V: LawTestViolation,
    {
        self.record(
            CheckTarget::Algebraic(algebraic_key),
            scope,
            expected,
            checker(),
        )
    }

    /// Run an existing algebra checker that can fail to execute.
    pub fn check_algebraic_fallible<V, E>(
        &mut self,
        algebraic_key: StableKey,
        scope: LawTestScope,
        expected: ExpectedOutcome,
        checker: impl FnOnce() -> Result<Vec<V>, E>,
    ) -> Result<(), LawTestPlanFailure>
    where
        V: LawTestViolation,
        E: fmt::Display,
    {
        let target = CheckTarget::Algebraic(algebraic_key);
        let violations = checker().map_err(|error| LawTestPlanFailure {
            law: LawTestPlanLaw::CheckerError,
            target: Some(target.clone()),
            scope: Some(scope.key().clone()),
            violations: Vec::new(),
            detail: error.to_string(),
        })?;
        self.record(target, scope, expected, violations)
    }

    /// Finish a nonempty plan.
    ///
    /// # Errors
    ///
    /// Returns [`LawTestPlanLaw::EmptyPlan`] when no checker ran.
    pub fn finish(self) -> Result<LawTestReport, LawTestPlanFailure> {
        if self.entries.is_empty() {
            return Err(LawTestPlanFailure {
                law: LawTestPlanLaw::EmptyPlan,
                target: None,
                scope: None,
                violations: Vec::new(),
                detail: "law-test plan contains no checks".to_owned(),
            });
        }
        let coverage = if self
            .entries
            .iter()
            .all(|entry| entry.scope.coverage() == LawTestCoverage::ExhaustiveCompleteFinite)
        {
            LawTestCoverage::ExhaustiveCompleteFinite
        } else {
            LawTestCoverage::NonExhaustive
        };
        Ok(LawTestReport {
            entries: self.entries,
            coverage,
        })
    }

    fn record<V, I>(
        &mut self,
        target: CheckTarget,
        scope: LawTestScope,
        expected: ExpectedOutcome,
        native: I,
    ) -> Result<(), LawTestPlanFailure>
    where
        V: LawTestViolation,
        I: IntoIterator<Item = V>,
    {
        let violations = native
            .into_iter()
            .map(|violation| NamedLawViolation::from_native(&violation))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|invalid| LawTestPlanFailure {
                law: LawTestPlanLaw::InvalidViolationLaw,
                target: Some(target.clone()),
                scope: Some(scope.key().clone()),
                violations: Vec::new(),
                detail: format!("checker exposed invalid law key {invalid}"),
            })?;
        match (expected, violations.is_empty()) {
            (ExpectedOutcome::Pass, false) => {
                return Err(LawTestPlanFailure {
                    law: LawTestPlanLaw::UnexpectedViolation,
                    target: Some(target),
                    scope: Some(scope.key().clone()),
                    violations,
                    detail: "positive model produced one or more violations".to_owned(),
                });
            }
            (ExpectedOutcome::Violation, true) => {
                return Err(LawTestPlanFailure {
                    law: LawTestPlanLaw::MissingExpectedViolation,
                    target: Some(target),
                    scope: Some(scope.key().clone()),
                    violations,
                    detail: "deliberately negative model produced no violation".to_owned(),
                });
            }
            _ => {}
        }
        let checker_scope = scope.checker_scope();
        let requirement = CheckRequirement::new(target.clone(), checker_scope.clone());
        let result = if violations.is_empty() {
            ScopedCheckerResult::passed(target, checker_scope)
        } else {
            ScopedCheckerResult {
                target,
                scope: checker_scope,
                outcome: CheckerOutcome::Failed(
                    violations
                        .iter()
                        .map(NamedLawViolation::checker_failure)
                        .collect(),
                ),
            }
        };
        self.entries.push(LawTestEntry {
            expected,
            scope,
            requirement,
            result,
            violations,
        });
        Ok(())
    }
}

impl LawTestViolation for FiniteCategoryViolation {
    fn law_name(&self) -> &str {
        self.law.name()
    }

    fn witness(&self) -> Vec<WitnessBinding> {
        vec![indices_binding("carrier_indices", &self.assignment)]
    }

    fn assignment_indices(&self) -> Vec<usize> {
        self.assignment.clone()
    }

    fn detail(&self) -> String {
        self.detail.clone()
    }
}

impl LawTestViolation for ProjectionViolation {
    fn law_name(&self) -> &str {
        self.law.name()
    }

    fn witness(&self) -> Vec<WitnessBinding> {
        projection_witness(&self.assignment)
    }

    fn assignment_indices(&self) -> Vec<usize> {
        flatten_projection(&self.assignment)
    }

    fn detail(&self) -> String {
        self.detail.clone()
    }
}

impl LawTestViolation for LiftViolation {
    fn law_name(&self) -> &str {
        self.law.name()
    }

    fn witness(&self) -> Vec<WitnessBinding> {
        let mut witness = vec![WitnessBinding::new("level", format!("{:?}", self.level))];
        witness.extend(projection_witness(&self.assignment));
        witness
    }

    fn assignment_indices(&self) -> Vec<usize> {
        flatten_projection(&self.assignment)
    }

    fn detail(&self) -> String {
        self.detail.clone()
    }
}

impl LawTestViolation for PreservationViolation {
    fn law_name(&self) -> &str {
        self.law.name()
    }

    fn witness(&self) -> Vec<WitnessBinding> {
        let mut witness = vec![WitnessBinding::new("capability", self.capability.name())];
        witness.extend(preservation_witness(&self.assignment));
        witness
    }

    fn assignment_indices(&self) -> Vec<usize> {
        let mut indices = flatten_projection(&self.assignment.categories);
        indices.extend_from_slice(&self.assignment.semantic_values);
        indices.extend_from_slice(&self.assignment.ticks);
        indices
    }

    fn detail(&self) -> String {
        self.detail.clone()
    }
}

impl LawTestViolation for CheckerFailure {
    fn law_name(&self) -> &str {
        self.law.as_str()
    }

    fn witness(&self) -> Vec<WitnessBinding> {
        vec![indices_binding("assignment", &self.assignment)]
    }

    fn assignment_indices(&self) -> Vec<usize> {
        self.assignment.clone()
    }

    fn detail(&self) -> String {
        self.detail.clone()
    }
}

impl LawTestViolation for Infallible {
    fn law_name(&self) -> &str {
        match *self {}
    }

    fn witness(&self) -> Vec<WitnessBinding> {
        match *self {}
    }

    fn assignment_indices(&self) -> Vec<usize> {
        match *self {}
    }

    fn detail(&self) -> String {
        match *self {}
    }
}

fn projection_witness(assignment: &ProjectionAssignment) -> Vec<WitnessBinding> {
    vec![
        indices_binding("abstract_objects", &assignment.abstract_objects),
        indices_binding("abstract_morphisms", &assignment.abstract_morphisms),
        indices_binding("concrete_objects", &assignment.concrete_objects),
        indices_binding("concrete_morphisms", &assignment.concrete_morphisms),
    ]
}

fn preservation_witness(assignment: &PreservationAssignment) -> Vec<WitnessBinding> {
    let mut witness = projection_witness(&assignment.categories);
    witness.push(indices_binding(
        "semantic_values",
        &assignment.semantic_values,
    ));
    witness.push(indices_binding("ticks", &assignment.ticks));
    witness
}

fn flatten_projection(assignment: &ProjectionAssignment) -> Vec<usize> {
    let mut indices = assignment.abstract_objects.clone();
    indices.extend_from_slice(&assignment.abstract_morphisms);
    indices.extend_from_slice(&assignment.concrete_objects);
    indices.extend_from_slice(&assignment.concrete_morphisms);
    indices
}

fn indices_binding(name: &str, indices: &[usize]) -> WitnessBinding {
    WitnessBinding::new(name, format!("{indices:?}"))
}
