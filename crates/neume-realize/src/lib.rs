//! Typed realization requests, deterministic search, correspondences, and derivations.
//!
//! The structural carriers in this crate remain theory-neutral: candidate
//! generators and policy evaluators are registered by stable package names,
//! while the engine enforces hard feasibility before it evaluates soft cost.
//! Exact global path search retains enough evidence to explain both the chosen
//! path and every hard-rejected candidate.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::{BTreeMap, BTreeSet};

use neume_cat::correspondence::{
    Branch, CorrespondenceAlgebra, EntitySet, FiniteCorrespondence, FiniteCorrespondenceCategory,
};
use neume_cat::realization_lift::AdmissibleLiftSystem;
use neume_core::CanonicalBytes;
use neume_structure::{
    AnalysisRealizationRequest, CapabilityRange, CorrespondenceId, DerivationNodeId,
    DeterministicSeedPath, DiagramId, DiagramScope, EnsembleCapabilities, EntityId,
    ExtensionPayload, InstrumentCapabilities, ModelRef, MusicalDiagram, OutputCapability,
    PackageRef, ProvenanceSource, RealizationId, SeedPathSegment, TransformStepId, TuningControl,
};
use neume_transform::{TransformExpression, TransformTerm, TransformTraceStep};
use serde::{Deserialize, Serialize};

mod engine;
mod inspection;
mod inspection_projection;
mod live;
mod materialization_persistence;
mod materialize;

pub use engine::{
    AdmissibleLiftConstraintAdapter, BoundedCandidateGenerator, CandidateGenerator,
    CandidateGeneratorRegistry, CandidateInstrumentDemand, CandidateLiftProjection,
    CandidateTransition, ConstraintPatternProjection, ExactPathAlgebra, ExactPathWeight,
    GeneratedCandidate, GeneratedLayer, HardConstraintEvaluator, HardConstraintRegistry, NamedCost,
    ProjectedConstraintPatterns, ProjectedLift, RankedCandidateEvidence, RealizationEngine,
    RealizationSearchResult, RuleSetConstraintAdapter, SearchSummary, SelectedCandidate,
    SelectionDerivation, SoftPolicyEvaluator, SoftPolicyRegistry,
};
pub use inspection::{
    FrozenRealizationRevision, InspectionPlanBinding, ManualAnchorEvidence, RealizationInspection,
    RealizationInspectionError,
};
pub use inspection_projection::{
    DerivationInspectionProjection, RealizationResultInspectionProjection, project_derivation,
};
pub use live::{
    CommittedSelection, LiveRealizationError, LiveRealizationHandle, LiveRealizationSnapshot,
    LiveRealizer,
};
pub use materialization_persistence::{
    MaterializationPlanCodec, MaterializationPlanCodecError, SharedMaterializationPlan,
    materialization_plan_schema,
};
pub use materialize::{
    ControlPoint, ControlSignal, MaterializationDraft, MaterializationError, MaterializationPlan,
    MaterializationRegistry, MaterializationUse, Materializer, OutputProvenance, OutputReference,
};

macro_rules! stable_name {
    ($(#[$meta:meta])* $name:ident, $kind:literal) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Construct validated stable text.
            pub fn new(value: impl Into<String>) -> Result<Self, RealizationError> {
                validate_name($kind, value.into()).map(Self)
            }

            /// Return stable text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = RealizationError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

stable_name!(
    /// Stable package-defined hard-constraint kind.
    HardConstraintKind,
    "hard constraint kind"
);
stable_name!(
    /// Stable package-defined soft-policy kind.
    SoftPolicyKind,
    "soft policy kind"
);
stable_name!(
    /// Stable assignment role.
    AssignmentRole,
    "assignment role"
);
stable_name!(
    /// Stable structural operation recorded by provenance.
    StructuralOperation,
    "structural operation"
);
stable_name!(
    /// Stable registered candidate-generator name.
    CandidateGeneratorName,
    "candidate generator name"
);
stable_name!(
    /// Stable registered materializer name.
    MaterializerName,
    "materializer name"
);

fn validate_name(kind: &'static str, value: String) -> Result<String, RealizationError> {
    if value.is_empty() {
        return Err(RealizationError::InvalidName {
            kind,
            reason: "must not be empty".to_owned(),
        });
    }
    if let Some((index, character)) = value
        .char_indices()
        .find(|(_, character)| character.is_control() || character.is_whitespace())
    {
        return Err(RealizationError::InvalidName {
            kind,
            reason: format!("contains {character:?} at byte index {index}"),
        });
    }
    Ok(value)
}

/// Reduced non-negative rational quantity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "ExactQuantityWire", into = "ExactQuantityWire")]
pub struct ExactQuantity {
    numerator: u64,
    denominator: u64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct ExactQuantityWire {
    numerator: u64,
    denominator: u64,
}

impl ExactQuantity {
    /// Construct a reduced rational.
    pub fn new(numerator: u64, denominator: u64) -> Result<Self, RealizationError> {
        if denominator == 0 {
            return Err(RealizationError::ZeroDenominator);
        }
        if numerator == 0 {
            return Ok(Self {
                numerator: 0,
                denominator: 1,
            });
        }
        let divisor = gcd(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    /// Return the reduced numerator.
    #[must_use]
    pub const fn numerator(self) -> u64 {
        self.numerator
    }

    /// Return the positive denominator.
    #[must_use]
    pub const fn denominator(self) -> u64 {
        self.denominator
    }

    /// Add two exact quantities without silently overflowing the carrier.
    pub fn checked_add(self, other: Self) -> Result<Self, RealizationError> {
        let numerator = u128::from(self.numerator)
            .checked_mul(u128::from(other.denominator))
            .and_then(|left| {
                u128::from(other.numerator)
                    .checked_mul(u128::from(self.denominator))
                    .and_then(|right| left.checked_add(right))
            })
            .ok_or(RealizationError::ExactArithmeticOverflow)?;
        let denominator = u128::from(self.denominator)
            .checked_mul(u128::from(other.denominator))
            .ok_or(RealizationError::ExactArithmeticOverflow)?;
        exact_quantity_from_u128(numerator, denominator)
    }

    /// Multiply two exact quantities without silently overflowing the carrier.
    pub fn checked_mul(self, other: Self) -> Result<Self, RealizationError> {
        let numerator = u128::from(self.numerator)
            .checked_mul(u128::from(other.numerator))
            .ok_or(RealizationError::ExactArithmeticOverflow)?;
        let denominator = u128::from(self.denominator)
            .checked_mul(u128::from(other.denominator))
            .ok_or(RealizationError::ExactArithmeticOverflow)?;
        exact_quantity_from_u128(numerator, denominator)
    }
}

impl From<ExactQuantity> for ExactQuantityWire {
    fn from(value: ExactQuantity) -> Self {
        Self {
            numerator: value.numerator,
            denominator: value.denominator,
        }
    }
}

impl TryFrom<ExactQuantityWire> for ExactQuantity {
    type Error = RealizationError;

    fn try_from(value: ExactQuantityWire) -> Result<Self, Self::Error> {
        Self::new(value.numerator, value.denominator)
    }
}

impl PartialOrd for ExactQuantity {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ExactQuantity {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (u128::from(self.numerator) * u128::from(other.denominator))
            .cmp(&(u128::from(other.numerator) * u128::from(self.denominator)))
    }
}

const fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

fn exact_quantity_from_u128(
    numerator: u128,
    denominator: u128,
) -> Result<ExactQuantity, RealizationError> {
    let divisor = gcd_u128(numerator, denominator);
    let numerator = numerator / divisor;
    let denominator = denominator / divisor;
    ExactQuantity::new(
        u64::try_from(numerator).map_err(|_| RealizationError::ExactArithmeticOverflow)?,
        u64::try_from(denominator).map_err(|_| RealizationError::ExactArithmeticOverflow)?,
    )
}

const fn gcd_u128(mut left: u128, mut right: u128) -> u128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

/// Always-finite exact soft cost of an admissible candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ExactCost(ExactQuantity);

impl ExactCost {
    /// Construct a finite soft cost.
    #[must_use]
    pub const fn new(value: ExactQuantity) -> Self {
        Self(value)
    }

    /// Return the exact quantity.
    #[must_use]
    pub const fn quantity(self) -> ExactQuantity {
        self.0
    }

    /// The additive identity used for an empty path or absent policy term.
    #[must_use]
    pub fn zero() -> Self {
        Self(ExactQuantity::new(0, 1).expect("one is a positive denominator"))
    }

    /// Add two exact finite costs.
    pub fn checked_add(self, other: Self) -> Result<Self, RealizationError> {
        Ok(Self(self.0.checked_add(other.0)?))
    }

    /// Apply an exact non-negative policy weight.
    pub fn checked_weight(self, weight: ExactQuantity) -> Result<Self, RealizationError> {
        Ok(Self(self.0.checked_mul(weight)?))
    }
}

/// One hard rule violated by a rejected candidate.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConstraintViolation {
    constraint: HardConstraintKind,
    entities: Vec<EntityId>,
    evidence: ExtensionPayload,
}

impl ConstraintViolation {
    /// Construct rejected-rule evidence.
    pub fn new(
        constraint: HardConstraintKind,
        entities: impl Into<Vec<EntityId>>,
        evidence: ExtensionPayload,
    ) -> Result<Self, RealizationError> {
        Ok(Self {
            constraint,
            entities: canonical_ids(entities.into(), "constraint entity")?,
            evidence,
        })
    }

    /// Return violated rule.
    #[must_use]
    pub const fn constraint(&self) -> &HardConstraintKind {
        &self.constraint
    }

    /// Return the exact structural entities involved in the failure.
    #[must_use]
    pub fn entities(&self) -> &[EntityId] {
        &self.entities
    }

    /// Return typed failure evidence.
    #[must_use]
    pub const fn evidence(&self) -> &ExtensionPayload {
        &self.evidence
    }
}

/// Deterministic tie-break diagnostic recorded independently of soft cost.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TieBreakDiagnostic {
    rule: SoftPolicyKind,
    compared_candidate: ExtensionPayload,
    outcome: ExtensionPayload,
}

impl TieBreakDiagnostic {
    /// Construct a tie-break record.
    #[must_use]
    pub const fn new(
        rule: SoftPolicyKind,
        compared_candidate: ExtensionPayload,
        outcome: ExtensionPayload,
    ) -> Self {
        Self {
            rule,
            compared_candidate,
            outcome,
        }
    }

    /// Return the deterministic policy rule that broke the tie.
    #[must_use]
    pub const fn rule(&self) -> &SoftPolicyKind {
        &self.rule
    }

    /// Return the structurally described candidate used for comparison.
    #[must_use]
    pub const fn compared_candidate(&self) -> &ExtensionPayload {
        &self.compared_candidate
    }

    /// Return the typed comparison outcome.
    #[must_use]
    pub const fn outcome(&self) -> &ExtensionPayload {
        &self.outcome
    }
}

/// Evidence for a candidate excluded by hard constraints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RejectedCandidateWire", into = "RejectedCandidateWire")]
pub struct RejectedCandidate {
    request_id: RealizationId,
    candidate: ExtensionPayload,
    violations: Vec<ConstraintViolation>,
    tie_break_diagnostics: Vec<TieBreakDiagnostic>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RejectedCandidateWire {
    request_id: RealizationId,
    candidate: ExtensionPayload,
    violations: Vec<ConstraintViolation>,
    tie_break_diagnostics: Vec<TieBreakDiagnostic>,
}

impl RejectedCandidate {
    /// Construct evidence for a rejected candidate.
    pub fn new(
        request_id: RealizationId,
        candidate: ExtensionPayload,
        mut violations: Vec<ConstraintViolation>,
        tie_break_diagnostics: Vec<TieBreakDiagnostic>,
    ) -> Result<Self, RealizationError> {
        if violations.is_empty() {
            return Err(RealizationError::RejectedCandidateWithoutViolation);
        }
        violations.sort_by(|left, right| {
            (&left.constraint, &left.entities)
                .cmp(&(&right.constraint, &right.entities))
                .then_with(|| {
                    left.evidence
                        .canonical_bytes()
                        .cmp(&right.evidence.canonical_bytes())
                })
        });
        if violations.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(RealizationError::DuplicateConstraintViolation);
        }
        Ok(Self {
            request_id,
            candidate,
            violations,
            tie_break_diagnostics,
        })
    }

    /// Return request whose candidate was rejected.
    #[must_use]
    pub const fn request_id(&self) -> RealizationId {
        self.request_id
    }

    /// Return candidate description.
    #[must_use]
    pub const fn candidate(&self) -> &ExtensionPayload {
        &self.candidate
    }

    /// Return hard-rule failures.
    #[must_use]
    pub fn violations(&self) -> &[ConstraintViolation] {
        &self.violations
    }

    /// Return deterministic tie-break diagnostics, when candidate comparison reached them.
    #[must_use]
    pub fn tie_break_diagnostics(&self) -> &[TieBreakDiagnostic] {
        &self.tie_break_diagnostics
    }
}

impl From<RejectedCandidate> for RejectedCandidateWire {
    fn from(value: RejectedCandidate) -> Self {
        Self {
            request_id: value.request_id,
            candidate: value.candidate,
            violations: value.violations,
            tie_break_diagnostics: value.tie_break_diagnostics,
        }
    }
}

impl TryFrom<RejectedCandidateWire> for RejectedCandidate {
    type Error = RealizationError;

    fn try_from(value: RejectedCandidateWire) -> Result<Self, Self::Error> {
        Self::new(
            value.request_id,
            value.candidate,
            value.violations,
            value.tie_break_diagnostics,
        )
    }
}

/// Search backend whose concrete choices use the canonical admissible-lift interface.
pub trait RealizationLiftBackend: AdmissibleLiftSystem {}

impl<T> RealizationLiftBackend for T where T: AdmissibleLiftSystem {}

/// One mandatory predicate. Violating it makes a candidate unreachable.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HardConstraint {
    kind: HardConstraintKind,
    parameters: ExtensionPayload,
}

impl HardConstraint {
    /// Construct a hard constraint.
    #[must_use]
    pub const fn new(kind: HardConstraintKind, parameters: ExtensionPayload) -> Self {
        Self { kind, parameters }
    }

    /// Return constraint kind.
    #[must_use]
    pub const fn kind(&self) -> &HardConstraintKind {
        &self.kind
    }

    /// Return typed parameters.
    #[must_use]
    pub const fn parameters(&self) -> &ExtensionPayload {
        &self.parameters
    }
}

/// One weighted preference. It never turns a candidate into infeasibility.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SoftPolicyTerm {
    kind: SoftPolicyKind,
    weight: ExactQuantity,
    parameters: ExtensionPayload,
}

impl SoftPolicyTerm {
    /// Construct a soft policy term.
    #[must_use]
    pub const fn new(
        kind: SoftPolicyKind,
        weight: ExactQuantity,
        parameters: ExtensionPayload,
    ) -> Self {
        Self {
            kind,
            weight,
            parameters,
        }
    }

    /// Return preference kind.
    #[must_use]
    pub const fn kind(&self) -> &SoftPolicyKind {
        &self.kind
    }

    /// Return exact weight.
    #[must_use]
    pub const fn weight(&self) -> ExactQuantity {
        self.weight
    }

    /// Return typed parameters.
    #[must_use]
    pub const fn parameters(&self) -> &ExtensionPayload {
        &self.parameters
    }
}

/// Canonical hard constraints and independently weighted soft policies.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "PolicyWire", into = "PolicyWire")]
pub struct RealizationPolicy {
    hard_constraints: Vec<HardConstraint>,
    soft_terms: Vec<SoftPolicyTerm>,
    tie_break_order: Vec<SoftPolicyKind>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PolicyWire {
    hard_constraints: Vec<HardConstraint>,
    soft_terms: Vec<SoftPolicyTerm>,
    tie_break_order: Vec<SoftPolicyKind>,
}

impl RealizationPolicy {
    /// Construct, sort, and reject duplicate policy keys.
    pub fn new(
        hard_constraints: impl Into<Vec<HardConstraint>>,
        soft_terms: impl Into<Vec<SoftPolicyTerm>>,
    ) -> Result<Self, RealizationError> {
        let mut hard_constraints = hard_constraints.into();
        let mut soft_terms = soft_terms.into();
        hard_constraints.sort_by(|left, right| left.kind.cmp(&right.kind));
        soft_terms.sort_by(|left, right| left.kind.cmp(&right.kind));
        reject_duplicate_names(
            hard_constraints.iter().map(|term| term.kind.as_str()),
            "hard constraint",
        )?;
        reject_duplicate_names(
            soft_terms.iter().map(|term| term.kind.as_str()),
            "soft policy",
        )?;
        Ok(Self {
            hard_constraints,
            soft_terms,
            tie_break_order: Vec::new(),
        })
    }

    /// Declare deterministic preference keys used, in order, to break equal costs.
    pub fn with_tie_break_order(
        mut self,
        order: impl Into<Vec<SoftPolicyKind>>,
    ) -> Result<Self, RealizationError> {
        let order = order.into();
        reject_duplicate_names(order.iter().map(SoftPolicyKind::as_str), "tie-break")?;
        if let Some(kind) = order
            .iter()
            .find(|kind| !self.soft_terms.iter().any(|term| term.kind == **kind))
        {
            return Err(RealizationError::UnknownTieBreakPolicy { kind: kind.clone() });
        }
        self.tie_break_order = order;
        Ok(self)
    }

    /// Return mandatory constraints.
    #[must_use]
    pub fn hard_constraints(&self) -> &[HardConstraint] {
        &self.hard_constraints
    }

    /// Return weighted preferences.
    #[must_use]
    pub fn soft_terms(&self) -> &[SoftPolicyTerm] {
        &self.soft_terms
    }

    /// Return deterministic tie-break precedence.
    #[must_use]
    pub fn tie_break_order(&self) -> &[SoftPolicyKind] {
        &self.tie_break_order
    }

    fn canonical_bytes(&self) -> Vec<u8> {
        let mut canonical = CanonicalBytes::new();
        for term in &self.hard_constraints {
            canonical.push_str("hard_kind", term.kind.as_str());
            canonical.push_bytes("hard_parameters", &term.parameters.canonical_bytes());
        }
        for term in &self.soft_terms {
            canonical.push_str("soft_kind", term.kind.as_str());
            canonical.push_u64("weight_numerator", term.weight.numerator);
            canonical.push_u64("weight_denominator", term.weight.denominator);
            canonical.push_bytes("soft_parameters", &term.parameters.canonical_bytes());
        }
        for kind in &self.tie_break_order {
            canonical.push_str("tie_break", kind.as_str());
        }
        canonical.into_vec()
    }
}

impl From<RealizationPolicy> for PolicyWire {
    fn from(value: RealizationPolicy) -> Self {
        Self {
            hard_constraints: value.hard_constraints,
            soft_terms: value.soft_terms,
            tie_break_order: value.tie_break_order,
        }
    }
}

impl TryFrom<PolicyWire> for RealizationPolicy {
    type Error = RealizationError;

    fn try_from(value: PolicyWire) -> Result<Self, Self::Error> {
        Self::new(value.hard_constraints, value.soft_terms)?
            .with_tie_break_order(value.tie_break_order)
    }
}

fn reject_duplicate_names<'a>(
    names: impl Iterator<Item = &'a str>,
    kind: &'static str,
) -> Result<(), RealizationError> {
    let mut previous = None;
    for name in names {
        if previous == Some(name) {
            return Err(RealizationError::DuplicatePolicyKey {
                kind,
                name: name.to_owned(),
            });
        }
        previous = Some(name);
    }
    Ok(())
}

/// Immutable provenance for a structural operation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ProvenanceWire", into = "ProvenanceWire")]
pub struct StructuralProvenance {
    package: PackageRef,
    operation: StructuralOperation,
    sources: Vec<ProvenanceSource>,
    details: ExtensionPayload,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ProvenanceWire {
    package: PackageRef,
    operation: StructuralOperation,
    sources: Vec<ProvenanceSource>,
    details: ExtensionPayload,
}

impl StructuralProvenance {
    /// Construct canonical provenance.
    pub fn new(
        package: PackageRef,
        operation: StructuralOperation,
        sources: impl Into<Vec<ProvenanceSource>>,
        details: ExtensionPayload,
    ) -> Result<Self, RealizationError> {
        let mut sources = sources.into();
        sources.sort_by(|left, right| provenance_key(left).cmp(&provenance_key(right)));
        if sources.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(RealizationError::DuplicateProvenanceSource);
        }
        Ok(Self {
            package,
            operation,
            sources,
            details,
        })
    }

    /// Return responsible package.
    #[must_use]
    pub const fn package(&self) -> &PackageRef {
        &self.package
    }

    /// Return stable operation name.
    #[must_use]
    pub const fn operation(&self) -> &StructuralOperation {
        &self.operation
    }

    /// Return canonical source evidence.
    #[must_use]
    pub fn sources(&self) -> &[ProvenanceSource] {
        &self.sources
    }

    /// Return typed operation details.
    #[must_use]
    pub const fn details(&self) -> &ExtensionPayload {
        &self.details
    }

    fn canonical_bytes(&self) -> Vec<u8> {
        let mut canonical = CanonicalBytes::new();
        canonical.push_str("package", self.package.key());
        canonical.push_str("package_version", self.package.version());
        canonical.push_str("operation", self.operation.as_str());
        for source in &self.sources {
            canonical.push_str("source", source.reference().as_str());
            if let Some(span) = source.span() {
                canonical.push_u64("span_start", u64::from(span.byte_start));
                canonical.push_u64("span_end", u64::from(span.byte_end));
            }
        }
        canonical.push_bytes("details", &self.details.canonical_bytes());
        canonical.into_vec()
    }
}

fn provenance_key(source: &ProvenanceSource) -> (&str, Option<(u32, u32)>) {
    (
        source.reference().as_str(),
        source.span().map(|span| (span.byte_start, span.byte_end)),
    )
}

impl From<StructuralProvenance> for ProvenanceWire {
    fn from(value: StructuralProvenance) -> Self {
        Self {
            package: value.package,
            operation: value.operation,
            sources: value.sources,
            details: value.details,
        }
    }
}

impl TryFrom<ProvenanceWire> for StructuralProvenance {
    type Error = RealizationError;

    fn try_from(value: ProvenanceWire) -> Result<Self, Self::Error> {
        Self::new(value.package, value.operation, value.sources, value.details)
    }
}

/// One labelled branch in the canonical finite relation.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CorrespondenceBranch {
    source: EntityId,
    target: EntityId,
    evidence: ExtensionPayload,
}

impl CorrespondenceBranch {
    /// Construct a labelled source-target relation branch.
    #[must_use]
    pub const fn new(source: EntityId, target: EntityId, evidence: ExtensionPayload) -> Self {
        Self {
            source,
            target,
            evidence,
        }
    }

    /// Return source endpoint.
    #[must_use]
    pub const fn source(&self) -> EntityId {
        self.source
    }

    /// Return target endpoint.
    #[must_use]
    pub const fn target(&self) -> EntityId {
        self.target
    }

    /// Return typed evidence.
    #[must_use]
    pub const fn evidence(&self) -> &ExtensionPayload {
        &self.evidence
    }

    fn canonical_bytes(&self) -> Vec<u8> {
        let mut canonical = CanonicalBytes::new();
        canonical.push_id("source", self.source.semantic_id());
        canonical.push_id("target", self.target.semantic_id());
        canonical.push_bytes("evidence", &self.evidence.canonical_bytes());
        canonical.into_vec()
    }
}

/// Validated correspondence between two diagrams.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "CorrespondenceWire", into = "CorrespondenceWire")]
pub struct CorrespondenceRecord {
    id: CorrespondenceId,
    source_scope: DiagramScope,
    source_diagram_id: DiagramId,
    source_entities: Vec<EntityId>,
    target_scope: DiagramScope,
    target_diagram_id: DiagramId,
    target_entities: Vec<EntityId>,
    branches: Vec<CorrespondenceBranch>,
    provenance: StructuralProvenance,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CorrespondenceWire {
    id: CorrespondenceId,
    source_scope: DiagramScope,
    source_diagram_id: DiagramId,
    source_entities: Vec<EntityId>,
    target_scope: DiagramScope,
    target_diagram_id: DiagramId,
    target_entities: Vec<EntityId>,
    branches: Vec<CorrespondenceBranch>,
    provenance: StructuralProvenance,
}

impl CorrespondenceRecord {
    /// Construct and validate a correspondence against its diagrams.
    pub fn new(
        source: &MusicalDiagram,
        target: &MusicalDiagram,
        branches: impl Into<Vec<CorrespondenceBranch>>,
        provenance: StructuralProvenance,
    ) -> Result<Self, RealizationError> {
        let source_entities = source
            .entities()
            .map(neume_structure::Entity::id)
            .collect::<Vec<_>>();
        let target_entities = target
            .entities()
            .map(neume_structure::Entity::id)
            .collect::<Vec<_>>();
        let branches = canonical_branches(branches.into())?;
        validate_branch_references(source, target, &branches)?;
        let id = derive_correspondence_id(&CorrespondenceIdentityFields {
            source_scope: source.scope(),
            source: source.id(),
            target_scope: target.scope(),
            target: target.id(),
            source_entities: &source_entities,
            target_entities: &target_entities,
            branches: &branches,
            provenance: &provenance,
        });
        Ok(Self {
            id,
            source_scope: source.scope(),
            source_diagram_id: source.id(),
            source_entities,
            target_scope: target.scope(),
            target_diagram_id: target.id(),
            target_entities,
            branches,
            provenance,
        })
    }

    /// Return correspondence identity.
    #[must_use]
    pub const fn id(&self) -> CorrespondenceId {
        self.id
    }

    /// Return source diagram identity.
    #[must_use]
    pub const fn source_diagram_id(&self) -> DiagramId {
        self.source_diagram_id
    }

    /// Return target diagram identity.
    #[must_use]
    pub const fn target_diagram_id(&self) -> DiagramId {
        self.target_diagram_id
    }

    /// Return the complete canonical source entity set.
    #[must_use]
    pub fn source_entities(&self) -> &[EntityId] {
        &self.source_entities
    }

    /// Return the complete canonical target entity set.
    #[must_use]
    pub fn target_entities(&self) -> &[EntityId] {
        &self.target_entities
    }

    /// Return sparse labelled relation branches.
    #[must_use]
    pub fn branches(&self) -> &[CorrespondenceBranch] {
        &self.branches
    }

    /// Return provenance.
    #[must_use]
    pub const fn provenance(&self) -> &StructuralProvenance {
        &self.provenance
    }

    /// Adapt this serialized carrier to `neume-cat`'s lawful finite relation.
    ///
    /// The supplied label function retains this crate's typed evidence in
    /// whatever correspondence algebra the caller has registered.
    pub fn to_finite_correspondence<A, F>(
        &self,
        source: &MusicalDiagram,
        target: &MusicalDiagram,
        category: &FiniteCorrespondenceCategory<EntityId, A>,
        mut label: F,
    ) -> Result<FiniteCorrespondence<EntityId, A::Label>, RealizationError>
    where
        A: CorrespondenceAlgebra,
        F: FnMut(&CorrespondenceBranch) -> A::Label,
    {
        if source.id() != self.source_diagram_id || target.id() != self.target_diagram_id {
            return Err(RealizationError::CorrespondenceDiagramMismatch);
        }
        let source_set = EntitySet::new(self.source_entities.clone())
            .map_err(|error| RealizationError::CategoryCorrespondence(error.to_string()))?;
        let target_set = EntitySet::new(self.target_entities.clone())
            .map_err(|error| RealizationError::CategoryCorrespondence(error.to_string()))?;
        let mut branches = Vec::new();
        for branch in &self.branches {
            branches.push(Branch::new(branch.source, branch.target, label(branch)));
        }
        category
            .correspondence(source_set, target_set, branches)
            .map_err(|error| RealizationError::CategoryCorrespondence(error.to_string()))
    }

    fn from_wire(value: CorrespondenceWire) -> Result<Self, RealizationError> {
        let source_entities = canonical_ids(value.source_entities, "correspondence source")?;
        let target_entities = canonical_ids(value.target_entities, "correspondence target")?;
        let branches = canonical_branches(value.branches)?;
        if branches.iter().any(|branch| {
            !source_entities.contains(&branch.source) || !target_entities.contains(&branch.target)
        }) {
            return Err(RealizationError::CorrespondenceEndpointOutsideCarrier);
        }
        let id = derive_correspondence_id(&CorrespondenceIdentityFields {
            source_scope: value.source_scope,
            source: value.source_diagram_id,
            target_scope: value.target_scope,
            target: value.target_diagram_id,
            source_entities: &source_entities,
            target_entities: &target_entities,
            branches: &branches,
            provenance: &value.provenance,
        });
        if id != value.id {
            return Err(RealizationError::StoredIdentityMismatch {
                kind: "correspondence",
            });
        }
        Ok(Self {
            id,
            source_scope: value.source_scope,
            source_diagram_id: value.source_diagram_id,
            source_entities,
            target_scope: value.target_scope,
            target_diagram_id: value.target_diagram_id,
            target_entities,
            branches,
            provenance: value.provenance,
        })
    }
}

impl From<CorrespondenceRecord> for CorrespondenceWire {
    fn from(value: CorrespondenceRecord) -> Self {
        Self {
            id: value.id,
            source_scope: value.source_scope,
            source_diagram_id: value.source_diagram_id,
            source_entities: value.source_entities,
            target_scope: value.target_scope,
            target_diagram_id: value.target_diagram_id,
            target_entities: value.target_entities,
            branches: value.branches,
            provenance: value.provenance,
        }
    }
}

impl TryFrom<CorrespondenceWire> for CorrespondenceRecord {
    type Error = RealizationError;

    fn try_from(value: CorrespondenceWire) -> Result<Self, Self::Error> {
        Self::from_wire(value)
    }
}

fn canonical_branches(
    mut branches: Vec<CorrespondenceBranch>,
) -> Result<Vec<CorrespondenceBranch>, RealizationError> {
    branches.sort_by_key(CorrespondenceBranch::canonical_bytes);
    if branches
        .windows(2)
        .any(|pair| pair[0].source == pair[1].source && pair[0].target == pair[1].target)
    {
        return Err(RealizationError::DuplicateCorrespondenceEntry);
    }
    Ok(branches)
}

fn validate_branch_references(
    source: &MusicalDiagram,
    target: &MusicalDiagram,
    branches: &[CorrespondenceBranch],
) -> Result<(), RealizationError> {
    for branch in branches {
        if source.entity(branch.source).is_none() {
            return Err(RealizationError::MissingEntity {
                side: "source",
                entity_id: branch.source,
            });
        }
        if target.entity(branch.target).is_none() {
            return Err(RealizationError::MissingEntity {
                side: "target",
                entity_id: branch.target,
            });
        }
    }
    Ok(())
}

struct CorrespondenceIdentityFields<'a> {
    source_scope: DiagramScope,
    source: DiagramId,
    target_scope: DiagramScope,
    target: DiagramId,
    source_entities: &'a [EntityId],
    target_entities: &'a [EntityId],
    branches: &'a [CorrespondenceBranch],
    provenance: &'a StructuralProvenance,
}

fn derive_correspondence_id(fields: &CorrespondenceIdentityFields<'_>) -> CorrespondenceId {
    let mut canonical = CanonicalBytes::new();
    push_scope(&mut canonical, "source", fields.source_scope);
    canonical.push_id("target_diagram", fields.target.semantic_id());
    push_scope(&mut canonical, "target", fields.target_scope);
    for entity in fields.source_entities {
        canonical.push_id("source_entity", entity.semantic_id());
    }
    for entity in fields.target_entities {
        canonical.push_id("target_entity", entity.semantic_id());
    }
    for branch in fields.branches {
        canonical.push_bytes("branch", &branch.canonical_bytes());
    }
    canonical.push_bytes("provenance", &fields.provenance.canonical_bytes());
    CorrespondenceId::from_parent(fields.source, &canonical)
}

fn push_scope(canonical: &mut CanonicalBytes, label: &str, scope: DiagramScope) {
    canonical.push_str("scope_side", label);
    canonical.push_id("scope_theory", scope.theory_id().semantic_id());
    canonical.push_id("scope_model", scope.model_id().semantic_id());
    canonical.push_id("scope_context", scope.context_id().semantic_id());
}

/// A required stable abstract-to-concrete identity relation.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RealizationAnchor {
    abstract_entity: EntityId,
    concrete_entity: EntityId,
}

impl RealizationAnchor {
    /// Require `abstract_entity` to remain related to `concrete_entity`.
    #[must_use]
    pub const fn new(abstract_entity: EntityId, concrete_entity: EntityId) -> Self {
        Self {
            abstract_entity,
            concrete_entity,
        }
    }

    /// Return the abstract endpoint.
    #[must_use]
    pub const fn abstract_entity(&self) -> EntityId {
        self.abstract_entity
    }

    /// Return the required concrete endpoint.
    #[must_use]
    pub const fn concrete_entity(&self) -> EntityId {
        self.concrete_entity
    }
}

/// Explicit cardinality/identity operation represented by a correspondence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardinalityOperation {
    /// One entity continues as the same stable entity.
    Continuation,
    /// A target enters without a predecessor.
    Entry,
    /// A source exits the active texture.
    Exit,
    /// One source becomes several independently tracked targets.
    Split,
    /// Several sources become one target.
    Merge,
    /// A source is intentionally absent from the target.
    Omission,
    /// One source is assigned to several simultaneous targets.
    Doubling,
}

/// One explicit changing-cardinality event over stable entity identities.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "CardinalityEventWire", into = "CardinalityEventWire")]
pub struct CardinalityEvent {
    operation: CardinalityOperation,
    sources: Vec<EntityId>,
    targets: Vec<EntityId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CardinalityEventWire {
    operation: CardinalityOperation,
    sources: Vec<EntityId>,
    targets: Vec<EntityId>,
}

impl CardinalityEvent {
    /// Construct and validate one cardinality event shape.
    pub fn new(
        operation: CardinalityOperation,
        sources: impl Into<Vec<EntityId>>,
        targets: impl Into<Vec<EntityId>>,
    ) -> Result<Self, RealizationError> {
        let sources = canonical_ids(sources.into(), "cardinality source")?;
        let targets = canonical_ids(targets.into(), "cardinality target")?;
        let shape_is_valid = match operation {
            CardinalityOperation::Continuation => sources.len() == 1 && targets.len() == 1,
            CardinalityOperation::Entry => sources.is_empty() && targets.len() == 1,
            CardinalityOperation::Exit | CardinalityOperation::Omission => {
                sources.len() == 1 && targets.is_empty()
            }
            CardinalityOperation::Split | CardinalityOperation::Doubling => {
                sources.len() == 1 && targets.len() >= 2
            }
            CardinalityOperation::Merge => sources.len() >= 2 && targets.len() == 1,
        };
        if !shape_is_valid {
            return Err(RealizationError::InvalidCardinalityShape { operation });
        }
        Ok(Self {
            operation,
            sources,
            targets,
        })
    }

    /// Return the structural operation.
    #[must_use]
    pub const fn operation(&self) -> CardinalityOperation {
        self.operation
    }

    /// Return canonical source identities.
    #[must_use]
    pub fn sources(&self) -> &[EntityId] {
        &self.sources
    }

    /// Return canonical target identities.
    #[must_use]
    pub fn targets(&self) -> &[EntityId] {
        &self.targets
    }
}

impl From<CardinalityEvent> for CardinalityEventWire {
    fn from(value: CardinalityEvent) -> Self {
        Self {
            operation: value.operation,
            sources: value.sources,
            targets: value.targets,
        }
    }
}

impl TryFrom<CardinalityEventWire> for CardinalityEvent {
    type Error = RealizationError;

    fn try_from(value: CardinalityEventWire) -> Result<Self, Self::Error> {
        Self::new(value.operation, value.sources, value.targets)
    }
}

/// Explicit realization inputs paired with a selected prescriptive analysis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealizationRequestSpec {
    abstract_material: MusicalDiagram,
    target_model: ModelRef,
    capabilities: EnsembleCapabilities,
    transform: TransformTerm,
    policy: RealizationPolicy,
    seed_path: DeterministicSeedPath,
    anchors: Vec<RealizationAnchor>,
    provenance: StructuralProvenance,
}

impl RealizationRequestSpec {
    /// Construct complete non-anchor request material.
    #[must_use]
    pub const fn new(
        abstract_material: MusicalDiagram,
        target_model: ModelRef,
        capabilities: EnsembleCapabilities,
        transform: TransformTerm,
        policy: RealizationPolicy,
        seed_path: DeterministicSeedPath,
        provenance: StructuralProvenance,
    ) -> Self {
        Self {
            abstract_material,
            target_model,
            capabilities,
            transform,
            policy,
            seed_path,
            anchors: Vec::new(),
            provenance,
        }
    }

    /// Add explicit stable identity anchors.
    #[must_use]
    pub fn with_anchors(mut self, anchors: impl Into<Vec<RealizationAnchor>>) -> Self {
        self.anchors = anchors.into();
        self
    }
}

/// Fully specified, immutable realization request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RequestWire", into = "RequestWire")]
pub struct RealizationRequest {
    id: RealizationId,
    analysis_request: AnalysisRealizationRequest,
    abstract_material: MusicalDiagram,
    target_model: ModelRef,
    capabilities: EnsembleCapabilities,
    transform: TransformTerm,
    policy: RealizationPolicy,
    seed_path: DeterministicSeedPath,
    anchors: Vec<RealizationAnchor>,
    provenance: StructuralProvenance,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RequestWire {
    id: RealizationId,
    analysis_request: AnalysisRealizationRequest,
    abstract_material: MusicalDiagram,
    target_model: ModelRef,
    capabilities: EnsembleCapabilities,
    transform: TransformTerm,
    policy: RealizationPolicy,
    seed_path: DeterministicSeedPath,
    anchors: Vec<RealizationAnchor>,
    provenance: StructuralProvenance,
}

impl RealizationRequest {
    /// Construct a complete request selected from an analysis.
    pub fn new(
        analysis_request: AnalysisRealizationRequest,
        mut spec: RealizationRequestSpec,
    ) -> Result<Self, RealizationError> {
        if analysis_request.diagram_id() != spec.abstract_material.id() {
            return Err(RealizationError::AbstractMaterialMismatch);
        }
        let mut anchors = std::mem::take(&mut spec.anchors);
        anchors.sort();
        if anchors.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(RealizationError::DuplicateIdentity {
                kind: "realization anchor",
            });
        }
        if let Some(anchor) = anchors.iter().find(|anchor| {
            spec.abstract_material
                .entity(anchor.abstract_entity)
                .is_none()
        }) {
            return Err(RealizationError::MissingEntity {
                side: "anchor source",
                entity_id: anchor.abstract_entity,
            });
        }
        let id = derive_request_id(&analysis_request, &spec, &anchors);
        Ok(Self {
            id,
            analysis_request,
            abstract_material: spec.abstract_material,
            target_model: spec.target_model,
            capabilities: spec.capabilities,
            transform: spec.transform,
            policy: spec.policy,
            seed_path: spec.seed_path,
            anchors,
            provenance: spec.provenance,
        })
    }

    /// Return request identity.
    #[must_use]
    pub const fn id(&self) -> RealizationId {
        self.id
    }

    /// Return selected analysis request.
    #[must_use]
    pub const fn analysis_request(&self) -> &AnalysisRealizationRequest {
        &self.analysis_request
    }

    /// Return the explicit abstract material.
    #[must_use]
    pub const fn abstract_material(&self) -> &MusicalDiagram {
        &self.abstract_material
    }

    /// Return the requested concrete target model.
    #[must_use]
    pub const fn target_model(&self) -> &ModelRef {
        &self.target_model
    }

    /// Return the explicitly available realization capabilities.
    #[must_use]
    pub const fn capabilities(&self) -> &EnsembleCapabilities {
        &self.capabilities
    }

    /// Return explicit transform.
    #[must_use]
    pub const fn transform(&self) -> &TransformTerm {
        &self.transform
    }

    /// Return hard and soft policy.
    #[must_use]
    pub const fn policy(&self) -> &RealizationPolicy {
        &self.policy
    }

    /// Return deterministic seed path.
    #[must_use]
    pub const fn seed_path(&self) -> &DeterministicSeedPath {
        &self.seed_path
    }

    /// Return required stable abstract-to-concrete identities.
    #[must_use]
    pub fn anchors(&self) -> &[RealizationAnchor] {
        &self.anchors
    }

    /// Rebuild this immutable request with one additional structural anchor.
    ///
    /// Every other request field and its provenance are preserved exactly.
    /// The regular constructor revalidates the new anchor against the
    /// abstract material and derives a new request identity, so editor code
    /// never needs to mutate or partially reconstruct a request.
    pub fn with_additional_anchor(
        &self,
        anchor: RealizationAnchor,
    ) -> Result<Self, RealizationError> {
        let mut anchors = self.anchors.clone();
        anchors.push(anchor);
        Self::new(
            self.analysis_request.clone(),
            RealizationRequestSpec::new(
                self.abstract_material.clone(),
                self.target_model.clone(),
                self.capabilities.clone(),
                self.transform.clone(),
                self.policy.clone(),
                self.seed_path.clone(),
                self.provenance.clone(),
            )
            .with_anchors(anchors),
        )
    }

    /// Return immutable request provenance.
    #[must_use]
    pub const fn provenance(&self) -> &StructuralProvenance {
        &self.provenance
    }

    /// Report semantic edits between requests.
    #[must_use]
    pub fn structural_diff(&self, other: &Self) -> Vec<StructuralChange> {
        let mut changes = Vec::new();
        diff_transform("transform", &self.transform, &other.transform, &mut changes);
        diff_policy(&self.policy, &other.policy, &mut changes);
        if self.seed_path != other.seed_path {
            changes.push(StructuralChange::SeedPathChanged);
        }
        if self.abstract_material != other.abstract_material {
            changes.push(StructuralChange::AbstractMaterialChanged);
        }
        if self.target_model != other.target_model {
            changes.push(StructuralChange::TargetModelChanged);
        }
        if self.capabilities != other.capabilities {
            changes.push(StructuralChange::CapabilitiesChanged);
        }
        if self.anchors != other.anchors {
            changes.push(StructuralChange::AnchorsChanged);
        }
        changes
    }
}

impl From<RealizationRequest> for RequestWire {
    fn from(value: RealizationRequest) -> Self {
        Self {
            id: value.id,
            analysis_request: value.analysis_request,
            abstract_material: value.abstract_material,
            target_model: value.target_model,
            capabilities: value.capabilities,
            transform: value.transform,
            policy: value.policy,
            seed_path: value.seed_path,
            anchors: value.anchors,
            provenance: value.provenance,
        }
    }
}

impl TryFrom<RequestWire> for RealizationRequest {
    type Error = RealizationError;

    fn try_from(value: RequestWire) -> Result<Self, Self::Error> {
        let id = value.id;
        let request = Self::new(
            value.analysis_request,
            RealizationRequestSpec::new(
                value.abstract_material,
                value.target_model,
                value.capabilities,
                value.transform,
                value.policy,
                value.seed_path,
                value.provenance,
            )
            .with_anchors(value.anchors),
        )?;
        if request.id != id {
            return Err(RealizationError::StoredIdentityMismatch { kind: "request" });
        }
        Ok(request)
    }
}

fn derive_request_id(
    analysis: &AnalysisRealizationRequest,
    spec: &RealizationRequestSpec,
    anchors: &[RealizationAnchor],
) -> RealizationId {
    let mut canonical = CanonicalBytes::new();
    canonical.push_id("analysis_request", analysis.id().semantic_id());
    canonical.push_id(
        "abstract_material",
        spec.abstract_material.id().semantic_id(),
    );
    canonical.push_id("target_model", spec.target_model.id().semantic_id());
    for capability in spec.capabilities.iter() {
        canonical.push_str("capability", capability.as_str());
    }
    if let Some(maximum) = spec.capabilities.max_simultaneous_entities() {
        canonical.push_u64("maximum_entities", u64::from(maximum));
    }
    for (name, profile) in spec.capabilities.instrument_profiles() {
        canonical.push_str("instrument_profile", name.as_str());
        push_instrument_profile(&mut canonical, profile);
    }
    canonical.push_bytes("transform", &spec.transform.canonical_bytes());
    canonical.push_bytes("policy", &spec.policy.canonical_bytes());
    push_seed(&mut canonical, &spec.seed_path);
    for anchor in anchors {
        canonical.push_id("anchor_abstract", anchor.abstract_entity.semantic_id());
        canonical.push_id("anchor_concrete", anchor.concrete_entity.semantic_id());
    }
    canonical.push_bytes("provenance", &spec.provenance.canonical_bytes());
    RealizationId::from_parent(analysis.id(), &canonical)
}

fn push_instrument_profile(canonical: &mut CanonicalBytes, profile: &InstrumentCapabilities) {
    for range in profile.sounding_ranges().values() {
        push_capability_range(canonical, "sounding_range", range);
    }
    for range in profile.physical_positions().values() {
        push_capability_range(canonical, "physical_position", range);
    }
    canonical.push_u64(
        "instrument_maximum_entities",
        u64::from(profile.max_simultaneous_entities()),
    );
    canonical.push_u64(
        "instrument_tuning_control",
        tuning_control_code(profile.tuning_control()),
    );
    if let Some(range) = profile.bend_range() {
        push_capability_range(canonical, "bend_range", range);
    }
    canonical.push_u64(
        "instrument_maximum_divisi",
        u64::from(profile.max_divisi_parts()),
    );
    for output in profile.outputs() {
        canonical.push_u64("instrument_output", output_capability_code(*output));
    }
}

fn push_capability_range(canonical: &mut CanonicalBytes, kind: &str, range: &CapabilityRange) {
    canonical.push_str("capability_range_kind", kind);
    canonical.push_str("capability_dimension", range.dimension().as_str());
    canonical.push_str("capability_unit", range.unit().as_str());
    canonical.push_i64("capability_minimum", range.minimum());
    canonical.push_i64("capability_maximum", range.maximum());
}

const fn tuning_control_code(control: TuningControl) -> u64 {
    match control {
        TuningControl::Fixed => 0,
        TuningControl::SharedStepwise => 1,
        TuningControl::PerEntityStepwise => 2,
        TuningControl::SharedContinuous => 3,
        TuningControl::PerEntityContinuous => 4,
    }
}

const fn output_capability_code(output: OutputCapability) -> u64 {
    match output {
        OutputCapability::DiscreteEvents => 0,
        OutputCapability::ContinuousSignals => 1,
        OutputCapability::PerEntityControls => 2,
    }
}

fn push_seed(canonical: &mut CanonicalBytes, seed: &DeterministicSeedPath) {
    canonical.push_u64("seed_root", seed.root_seed());
    for segment in seed.segments() {
        match segment {
            SeedPathSegment::Name(name) => {
                canonical.push_str("seed_segment_kind", "name");
                canonical.push_str("seed_segment", name);
            }
            SeedPathSegment::SemanticId(id) => {
                canonical.push_str("seed_segment_kind", "semantic_id");
                canonical.push_id("seed_segment", *id);
            }
            SeedPathSegment::Iteration(iteration) => {
                canonical.push_str("seed_segment_kind", "iteration");
                canonical.push_u64("seed_segment", *iteration);
            }
        }
    }
}

/// One immutable derivation node linking a transform trace to prior nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "DerivationWire", into = "DerivationWire")]
pub struct DerivationStep {
    id: DerivationNodeId,
    request_id: RealizationId,
    inputs: Vec<DerivationNodeId>,
    trace: TransformTraceStep,
    decisions: ExtensionPayload,
    provenance: StructuralProvenance,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct DerivationWire {
    id: DerivationNodeId,
    request_id: RealizationId,
    inputs: Vec<DerivationNodeId>,
    trace: TransformTraceStep,
    decisions: ExtensionPayload,
    provenance: StructuralProvenance,
}

impl DerivationStep {
    /// Construct a canonical derivation node.
    pub fn new(
        request_id: RealizationId,
        inputs: impl Into<Vec<DerivationNodeId>>,
        trace: TransformTraceStep,
        decisions: ExtensionPayload,
        provenance: StructuralProvenance,
    ) -> Result<Self, RealizationError> {
        if trace.request_id() != request_id {
            return Err(RealizationError::TraceRequestMismatch);
        }
        let inputs = canonical_ids(inputs.into(), "derivation input")?;
        let id = derive_derivation_id(request_id, &inputs, &trace, &decisions, &provenance);
        Ok(Self {
            id,
            request_id,
            inputs,
            trace,
            decisions,
            provenance,
        })
    }

    /// Return node identity.
    #[must_use]
    pub const fn id(&self) -> DerivationNodeId {
        self.id
    }

    /// Return trace step.
    #[must_use]
    pub const fn trace(&self) -> &TransformTraceStep {
        &self.trace
    }

    /// Return predecessor nodes.
    #[must_use]
    pub fn inputs(&self) -> &[DerivationNodeId] {
        &self.inputs
    }

    /// Return the realization request this node derives.
    #[must_use]
    pub const fn request_id(&self) -> RealizationId {
        self.request_id
    }

    /// Return typed decisions made at this derivation node.
    #[must_use]
    pub const fn decisions(&self) -> &ExtensionPayload {
        &self.decisions
    }

    /// Return immutable derivation provenance.
    #[must_use]
    pub const fn provenance(&self) -> &StructuralProvenance {
        &self.provenance
    }
}

impl From<DerivationStep> for DerivationWire {
    fn from(value: DerivationStep) -> Self {
        Self {
            id: value.id,
            request_id: value.request_id,
            inputs: value.inputs,
            trace: value.trace,
            decisions: value.decisions,
            provenance: value.provenance,
        }
    }
}

impl TryFrom<DerivationWire> for DerivationStep {
    type Error = RealizationError;

    fn try_from(value: DerivationWire) -> Result<Self, Self::Error> {
        let id = value.id;
        let step = Self::new(
            value.request_id,
            value.inputs,
            value.trace,
            value.decisions,
            value.provenance,
        )?;
        if step.id != id {
            return Err(RealizationError::StoredIdentityMismatch { kind: "derivation" });
        }
        Ok(step)
    }
}

fn derive_derivation_id(
    request: RealizationId,
    inputs: &[DerivationNodeId],
    trace: &TransformTraceStep,
    decisions: &ExtensionPayload,
    provenance: &StructuralProvenance,
) -> DerivationNodeId {
    let mut canonical = CanonicalBytes::new();
    for input in inputs {
        canonical.push_id("input", input.semantic_id());
    }
    canonical.push_id("trace", trace.id().semantic_id());
    canonical.push_bytes("decisions", &decisions.canonical_bytes());
    canonical.push_bytes("provenance", &provenance.canonical_bytes());
    DerivationNodeId::from_parent(request, &canonical)
}

/// Complete origin evidence for one concrete entity.
///
/// An empty `abstract_sources` set denotes a degree-derived target entry. The
/// derivation and transform-step links still explain where it was introduced.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "EntityTraceWire", into = "EntityTraceWire")]
pub struct ConcreteEntityTrace {
    concrete_entity_id: EntityId,
    abstract_sources: Vec<EntityId>,
    correspondence_id: CorrespondenceId,
    derivation_node_id: DerivationNodeId,
    transform_step_id: TransformStepId,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct EntityTraceWire {
    concrete_entity_id: EntityId,
    abstract_sources: Vec<EntityId>,
    correspondence_id: CorrespondenceId,
    derivation_node_id: DerivationNodeId,
    transform_step_id: TransformStepId,
}

impl ConcreteEntityTrace {
    /// Construct canonical trace evidence.
    pub fn new(
        concrete_entity_id: EntityId,
        abstract_sources: impl Into<Vec<EntityId>>,
        correspondence_id: CorrespondenceId,
        derivation_node_id: DerivationNodeId,
        transform_step_id: TransformStepId,
    ) -> Result<Self, RealizationError> {
        let abstract_sources = canonical_ids(abstract_sources.into(), "abstract source")?;
        Ok(Self {
            concrete_entity_id,
            abstract_sources,
            correspondence_id,
            derivation_node_id,
            transform_step_id,
        })
    }

    /// Return concrete entity.
    #[must_use]
    pub const fn concrete_entity_id(&self) -> EntityId {
        self.concrete_entity_id
    }

    /// Return abstract origins.
    #[must_use]
    pub fn abstract_sources(&self) -> &[EntityId] {
        &self.abstract_sources
    }

    /// Return the correspondence that relates this entity to its origins.
    #[must_use]
    pub const fn correspondence_id(&self) -> CorrespondenceId {
        self.correspondence_id
    }

    /// Return the derivation node that introduced this entity.
    #[must_use]
    pub const fn derivation_node_id(&self) -> DerivationNodeId {
        self.derivation_node_id
    }

    /// Return the transform trace step that produced this entity.
    #[must_use]
    pub const fn transform_step_id(&self) -> TransformStepId {
        self.transform_step_id
    }
}

impl From<ConcreteEntityTrace> for EntityTraceWire {
    fn from(value: ConcreteEntityTrace) -> Self {
        Self {
            concrete_entity_id: value.concrete_entity_id,
            abstract_sources: value.abstract_sources,
            correspondence_id: value.correspondence_id,
            derivation_node_id: value.derivation_node_id,
            transform_step_id: value.transform_step_id,
        }
    }
}

impl TryFrom<EntityTraceWire> for ConcreteEntityTrace {
    type Error = RealizationError;

    fn try_from(value: EntityTraceWire) -> Result<Self, Self::Error> {
        Self::new(
            value.concrete_entity_id,
            value.abstract_sources,
            value.correspondence_id,
            value.derivation_node_id,
            value.transform_step_id,
        )
    }
}

/// Concrete role or resource chosen for one entity.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntityAssignment {
    entity_id: EntityId,
    role: AssignmentRole,
    value: ExtensionPayload,
}

impl EntityAssignment {
    /// Construct an assignment.
    #[must_use]
    pub const fn new(entity_id: EntityId, role: AssignmentRole, value: ExtensionPayload) -> Self {
        Self {
            entity_id,
            role,
            value,
        }
    }

    /// Return concrete entity.
    #[must_use]
    pub const fn entity_id(&self) -> EntityId {
        self.entity_id
    }

    /// Return assignment role.
    #[must_use]
    pub const fn role(&self) -> &AssignmentRole {
        &self.role
    }

    /// Return typed assignment value.
    #[must_use]
    pub const fn value(&self) -> &ExtensionPayload {
        &self.value
    }
}

/// Fully traced result of realization.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ResultWire", into = "ResultWire")]
pub struct RealizationResult {
    id: RealizationId,
    request_id: RealizationId,
    context_id: neume_structure::ContextId,
    concrete: MusicalDiagram,
    correspondence: CorrespondenceRecord,
    derivation: Vec<DerivationStep>,
    traces: Vec<ConcreteEntityTrace>,
    assignments: Vec<EntityAssignment>,
    cost: ExactCost,
    tie_break_diagnostics: Vec<TieBreakDiagnostic>,
    provenance: StructuralProvenance,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ResultWire {
    id: RealizationId,
    request_id: RealizationId,
    context_id: neume_structure::ContextId,
    concrete: MusicalDiagram,
    correspondence: CorrespondenceRecord,
    derivation: Vec<DerivationStep>,
    traces: Vec<ConcreteEntityTrace>,
    assignments: Vec<EntityAssignment>,
    cost: ExactCost,
    tie_break_diagnostics: Vec<TieBreakDiagnostic>,
    provenance: StructuralProvenance,
}

impl RealizationResult {
    /// Validate and construct a fully traced realization result.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        request: &RealizationRequest,
        abstract_diagram: &MusicalDiagram,
        concrete: MusicalDiagram,
        correspondence: CorrespondenceRecord,
        derivation: impl Into<Vec<DerivationStep>>,
        traces: impl Into<Vec<ConcreteEntityTrace>>,
        assignments: impl Into<Vec<EntityAssignment>>,
        cost: ExactCost,
        tie_break_diagnostics: impl Into<Vec<TieBreakDiagnostic>>,
        provenance: StructuralProvenance,
    ) -> Result<Self, RealizationError> {
        if correspondence.source_diagram_id != abstract_diagram.id()
            || correspondence.target_diagram_id != concrete.id()
        {
            return Err(RealizationError::CorrespondenceDiagramMismatch);
        }
        let derivation = canonical_derivation(derivation.into())?;
        let traces = canonical_traces(traces.into())?;
        let assignments = canonical_assignments(assignments.into())?;
        let tie_break_diagnostics = tie_break_diagnostics.into();
        validate_result_evidence(
            request,
            abstract_diagram,
            &concrete,
            &correspondence,
            &derivation,
            &traces,
            &assignments,
        )?;
        let id = derive_result_id(
            request.id,
            abstract_diagram.scope().context_id(),
            concrete.id(),
            correspondence.id,
            &derivation,
            &traces,
            &assignments,
            &cost,
            &tie_break_diagnostics,
            &provenance,
        );
        Ok(Self {
            id,
            request_id: request.id,
            context_id: abstract_diagram.scope().context_id(),
            concrete,
            correspondence,
            derivation,
            traces,
            assignments,
            cost,
            tie_break_diagnostics,
            provenance,
        })
    }

    /// Reconstruct a serialized result and validate its complete evidence graph.
    ///
    /// This is the structural-boundary counterpart to [`Self::new`]: callers
    /// provide the stored request identity directly when decoding immutable
    /// evidence, while all canonical ordering, referential-integrity, and
    /// content-derived identity checks remain enforced.
    #[allow(clippy::too_many_arguments)]
    pub fn from_stored_parts(
        stored_id: RealizationId,
        request_id: RealizationId,
        context_id: neume_structure::ContextId,
        concrete: MusicalDiagram,
        correspondence: CorrespondenceRecord,
        derivation: impl Into<Vec<DerivationStep>>,
        traces: impl Into<Vec<ConcreteEntityTrace>>,
        assignments: impl Into<Vec<EntityAssignment>>,
        cost: ExactCost,
        tie_break_diagnostics: impl Into<Vec<TieBreakDiagnostic>>,
        provenance: StructuralProvenance,
    ) -> Result<Self, RealizationError> {
        if correspondence.target_diagram_id != concrete.id() {
            return Err(RealizationError::CorrespondenceDiagramMismatch);
        }
        let derivation = canonical_derivation(derivation.into())?;
        let traces = canonical_traces(traces.into())?;
        let assignments = canonical_assignments(assignments.into())?;
        let tie_break_diagnostics = tie_break_diagnostics.into();
        validate_serialized_result(
            request_id,
            context_id,
            &concrete,
            &correspondence,
            &derivation,
            &traces,
            &assignments,
        )?;
        let id = derive_result_id(
            request_id,
            context_id,
            concrete.id(),
            correspondence.id,
            &derivation,
            &traces,
            &assignments,
            &cost,
            &tie_break_diagnostics,
            &provenance,
        );
        if id != stored_id {
            return Err(RealizationError::StoredIdentityMismatch { kind: "result" });
        }
        Ok(Self {
            id,
            request_id,
            context_id,
            concrete,
            correspondence,
            derivation,
            traces,
            assignments,
            cost,
            tie_break_diagnostics,
            provenance,
        })
    }

    /// Return result identity.
    #[must_use]
    pub const fn id(&self) -> RealizationId {
        self.id
    }

    /// Return the realization request this result satisfies.
    #[must_use]
    pub const fn request_id(&self) -> RealizationId {
        self.request_id
    }

    /// Return the explicit source musical context used by the transform.
    #[must_use]
    pub const fn context_id(&self) -> neume_structure::ContextId {
        self.context_id
    }

    /// Return concrete diagram.
    #[must_use]
    pub const fn concrete(&self) -> &MusicalDiagram {
        &self.concrete
    }

    /// Return correspondence evidence.
    #[must_use]
    pub const fn correspondence(&self) -> &CorrespondenceRecord {
        &self.correspondence
    }

    /// Return finite exact soft cost.
    #[must_use]
    pub const fn cost(&self) -> &ExactCost {
        &self.cost
    }

    /// Return canonical derivation nodes.
    #[must_use]
    pub fn derivation(&self) -> &[DerivationStep] {
        &self.derivation
    }

    /// Return one origin trace per concrete entity.
    #[must_use]
    pub fn traces(&self) -> &[ConcreteEntityTrace] {
        &self.traces
    }

    /// Return canonical concrete assignments.
    #[must_use]
    pub fn assignments(&self) -> &[EntityAssignment] {
        &self.assignments
    }

    /// Return deterministic equal-cost comparison diagnostics.
    #[must_use]
    pub fn tie_break_diagnostics(&self) -> &[TieBreakDiagnostic] {
        &self.tie_break_diagnostics
    }

    /// Return result provenance.
    #[must_use]
    pub const fn provenance(&self) -> &StructuralProvenance {
        &self.provenance
    }

    /// Report assignment changes between results.
    #[must_use]
    pub fn structural_diff(&self, other: &Self) -> Vec<StructuralChange> {
        diff_assignments(&self.assignments, &other.assignments)
    }
}

impl From<RealizationResult> for ResultWire {
    fn from(value: RealizationResult) -> Self {
        Self {
            id: value.id,
            request_id: value.request_id,
            context_id: value.context_id,
            concrete: value.concrete,
            correspondence: value.correspondence,
            derivation: value.derivation,
            traces: value.traces,
            assignments: value.assignments,
            cost: value.cost,
            tie_break_diagnostics: value.tie_break_diagnostics,
            provenance: value.provenance,
        }
    }
}

impl TryFrom<ResultWire> for RealizationResult {
    type Error = RealizationError;

    fn try_from(value: ResultWire) -> Result<Self, Self::Error> {
        if value.correspondence.target_diagram_id != value.concrete.id() {
            return Err(RealizationError::CorrespondenceDiagramMismatch);
        }
        let derivation = canonical_derivation(value.derivation)?;
        let traces = canonical_traces(value.traces)?;
        let assignments = canonical_assignments(value.assignments)?;
        validate_serialized_result(
            value.request_id,
            value.context_id,
            &value.concrete,
            &value.correspondence,
            &derivation,
            &traces,
            &assignments,
        )?;
        let id = derive_result_id(
            value.request_id,
            value.context_id,
            value.concrete.id(),
            value.correspondence.id,
            &derivation,
            &traces,
            &assignments,
            &value.cost,
            &value.tie_break_diagnostics,
            &value.provenance,
        );
        if id != value.id {
            return Err(RealizationError::StoredIdentityMismatch { kind: "result" });
        }
        Ok(Self {
            id,
            request_id: value.request_id,
            context_id: value.context_id,
            concrete: value.concrete,
            correspondence: value.correspondence,
            derivation,
            traces,
            assignments,
            cost: value.cost,
            tie_break_diagnostics: value.tie_break_diagnostics,
            provenance: value.provenance,
        })
    }
}

fn validate_serialized_result(
    request_id: RealizationId,
    context_id: neume_structure::ContextId,
    concrete: &MusicalDiagram,
    correspondence: &CorrespondenceRecord,
    derivation: &[DerivationStep],
    traces: &[ConcreteEntityTrace],
    assignments: &[EntityAssignment],
) -> Result<(), RealizationError> {
    let nodes = derivation
        .iter()
        .map(|step| (step.id, step))
        .collect::<BTreeMap<_, _>>();
    for step in derivation {
        if step.request_id != request_id {
            return Err(RealizationError::TraceRequestMismatch);
        }
        if step.trace.context_id() != context_id {
            return Err(RealizationError::TraceContextMismatch);
        }
        if let Some(id) = step.inputs.iter().find(|id| !nodes.contains_key(id)) {
            return Err(RealizationError::MissingDerivationNode { id: *id });
        }
    }
    ensure_acyclic_derivation(&nodes)?;
    let trace_entities = traces
        .iter()
        .map(|trace| trace.concrete_entity_id)
        .collect::<BTreeSet<_>>();
    for entity in concrete.entities() {
        if !trace_entities.contains(&entity.id()) {
            return Err(RealizationError::UntracedConcreteEntity {
                entity_id: entity.id(),
            });
        }
    }
    for trace in traces {
        if trace.correspondence_id != correspondence.id {
            return Err(RealizationError::TraceCorrespondenceMismatch {
                entity_id: trace.concrete_entity_id,
            });
        }
        let step = nodes.get(&trace.derivation_node_id).ok_or(
            RealizationError::MissingDerivationNode {
                id: trace.derivation_node_id,
            },
        )?;
        if step.trace.id() != trace.transform_step_id
            || !step
                .trace
                .output_entities()
                .contains(&trace.concrete_entity_id)
            || concrete.entity(trace.concrete_entity_id).is_none()
        {
            return Err(RealizationError::TraceStepMismatch {
                entity_id: trace.concrete_entity_id,
            });
        }
        let represented = if trace.abstract_sources.is_empty() {
            correspondence
                .branches
                .iter()
                .all(|branch| branch.target != trace.concrete_entity_id)
        } else {
            trace.abstract_sources.iter().all(|source| {
                correspondence.branches.iter().any(|branch| {
                    branch.source == *source && branch.target == trace.concrete_entity_id
                })
            })
        };
        if !represented {
            return Err(RealizationError::TraceCorrespondenceMismatch {
                entity_id: trace.concrete_entity_id,
            });
        }
    }
    if let Some(assignment) = assignments
        .iter()
        .find(|assignment| concrete.entity(assignment.entity_id).is_none())
    {
        return Err(RealizationError::MissingEntity {
            side: "assignment",
            entity_id: assignment.entity_id,
        });
    }
    Ok(())
}

fn canonical_derivation(
    mut steps: Vec<DerivationStep>,
) -> Result<Vec<DerivationStep>, RealizationError> {
    steps.sort_by_key(DerivationStep::id);
    if let Some(pair) = steps.windows(2).find(|pair| pair[0].id == pair[1].id) {
        return Err(RealizationError::DuplicateDerivationNode { id: pair[0].id });
    }
    Ok(steps)
}

fn canonical_traces(
    mut traces: Vec<ConcreteEntityTrace>,
) -> Result<Vec<ConcreteEntityTrace>, RealizationError> {
    traces.sort_by_key(|trace| trace.concrete_entity_id);
    if let Some(pair) = traces
        .windows(2)
        .find(|pair| pair[0].concrete_entity_id == pair[1].concrete_entity_id)
    {
        return Err(RealizationError::DuplicateEntityTrace {
            entity_id: pair[0].concrete_entity_id,
        });
    }
    Ok(traces)
}

fn canonical_assignments(
    mut assignments: Vec<EntityAssignment>,
) -> Result<Vec<EntityAssignment>, RealizationError> {
    assignments
        .sort_by(|left, right| (left.entity_id, &left.role).cmp(&(right.entity_id, &right.role)));
    if let Some(pair) = assignments
        .windows(2)
        .find(|pair| pair[0].entity_id == pair[1].entity_id && pair[0].role == pair[1].role)
    {
        return Err(RealizationError::DuplicateAssignment {
            entity_id: pair[0].entity_id,
            role: pair[0].role.clone(),
        });
    }
    Ok(assignments)
}

fn validate_result_evidence(
    request: &RealizationRequest,
    abstract_diagram: &MusicalDiagram,
    concrete: &MusicalDiagram,
    correspondence: &CorrespondenceRecord,
    derivation: &[DerivationStep],
    traces: &[ConcreteEntityTrace],
    assignments: &[EntityAssignment],
) -> Result<(), RealizationError> {
    let nodes = derivation
        .iter()
        .map(|step| (step.id, step))
        .collect::<BTreeMap<_, _>>();
    for step in derivation {
        if step.request_id != request.id {
            return Err(RealizationError::TraceRequestMismatch);
        }
        if step.trace.context_id() != abstract_diagram.scope().context_id() {
            return Err(RealizationError::TraceContextMismatch);
        }
        if let Some(id) = step.inputs.iter().find(|id| !nodes.contains_key(id)) {
            return Err(RealizationError::MissingDerivationNode { id: *id });
        }
    }
    ensure_acyclic_derivation(&nodes)?;
    let traces_by_entity = traces
        .iter()
        .map(|trace| (trace.concrete_entity_id, trace))
        .collect::<BTreeMap<_, _>>();
    for entity in concrete.entities() {
        let trace =
            traces_by_entity
                .get(&entity.id())
                .ok_or(RealizationError::UntracedConcreteEntity {
                    entity_id: entity.id(),
                })?;
        if trace.correspondence_id != correspondence.id {
            return Err(RealizationError::TraceCorrespondenceMismatch {
                entity_id: entity.id(),
            });
        }
        let step = nodes.get(&trace.derivation_node_id).ok_or(
            RealizationError::MissingDerivationNode {
                id: trace.derivation_node_id,
            },
        )?;
        if step.trace.id() != trace.transform_step_id
            || !step.trace.output_entities().contains(&entity.id())
        {
            return Err(RealizationError::TraceStepMismatch {
                entity_id: entity.id(),
            });
        }
        if trace
            .abstract_sources
            .iter()
            .any(|source| abstract_diagram.entity(*source).is_none())
        {
            return Err(RealizationError::TraceSourceMissing {
                entity_id: entity.id(),
            });
        }
        let represented = if trace.abstract_sources.is_empty() {
            correspondence
                .branches
                .iter()
                .all(|branch| branch.target != entity.id())
        } else {
            trace.abstract_sources.iter().all(|source| {
                correspondence
                    .branches
                    .iter()
                    .any(|branch| branch.source == *source && branch.target == entity.id())
            })
        };
        if !represented {
            return Err(RealizationError::TraceCorrespondenceMismatch {
                entity_id: entity.id(),
            });
        }
    }
    if let Some(trace) = traces
        .iter()
        .find(|trace| concrete.entity(trace.concrete_entity_id).is_none())
    {
        return Err(RealizationError::MissingEntity {
            side: "concrete trace",
            entity_id: trace.concrete_entity_id,
        });
    }
    if let Some(assignment) = assignments
        .iter()
        .find(|assignment| concrete.entity(assignment.entity_id).is_none())
    {
        return Err(RealizationError::MissingEntity {
            side: "assignment",
            entity_id: assignment.entity_id,
        });
    }
    Ok(())
}

fn ensure_acyclic_derivation(
    nodes: &BTreeMap<DerivationNodeId, &DerivationStep>,
) -> Result<(), RealizationError> {
    fn visit(
        id: DerivationNodeId,
        nodes: &BTreeMap<DerivationNodeId, &DerivationStep>,
        visiting: &mut BTreeSet<DerivationNodeId>,
        visited: &mut BTreeSet<DerivationNodeId>,
    ) -> Result<(), RealizationError> {
        if visited.contains(&id) {
            return Ok(());
        }
        if !visiting.insert(id) {
            return Err(RealizationError::CyclicDerivation { id });
        }
        for input in &nodes[&id].inputs {
            visit(*input, nodes, visiting, visited)?;
        }
        visiting.remove(&id);
        visited.insert(id);
        Ok(())
    }

    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    for id in nodes.keys() {
        visit(*id, nodes, &mut visiting, &mut visited)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn derive_result_id(
    request: RealizationId,
    context_id: neume_structure::ContextId,
    concrete: DiagramId,
    correspondence: CorrespondenceId,
    derivation: &[DerivationStep],
    traces: &[ConcreteEntityTrace],
    assignments: &[EntityAssignment],
    cost: &ExactCost,
    tie_break_diagnostics: &[TieBreakDiagnostic],
    provenance: &StructuralProvenance,
) -> RealizationId {
    let mut canonical = CanonicalBytes::new();
    canonical.push_id("context", context_id.semantic_id());
    canonical.push_id("concrete", concrete.semantic_id());
    canonical.push_id("correspondence", correspondence.semantic_id());
    for step in derivation {
        canonical.push_id("derivation", step.id.semantic_id());
    }
    for trace in traces {
        canonical.push_id("trace_entity", trace.concrete_entity_id.semantic_id());
        for source in &trace.abstract_sources {
            canonical.push_id("trace_source", source.semantic_id());
        }
        canonical.push_id("trace_step", trace.transform_step_id.semantic_id());
    }
    for assignment in assignments {
        canonical.push_id("assignment_entity", assignment.entity_id.semantic_id());
        canonical.push_str("assignment_role", assignment.role.as_str());
        canonical.push_bytes("assignment_value", &assignment.value.canonical_bytes());
    }
    canonical.push_u64("cost_numerator", cost.0.numerator);
    canonical.push_u64("cost_denominator", cost.0.denominator);
    for diagnostic in tie_break_diagnostics {
        canonical.push_str("tie_break_rule", diagnostic.rule.as_str());
        canonical.push_bytes(
            "tie_break_candidate",
            &diagnostic.compared_candidate.canonical_bytes(),
        );
        canonical.push_bytes("tie_break_outcome", &diagnostic.outcome.canonical_bytes());
    }
    canonical.push_bytes("provenance", &provenance.canonical_bytes());
    RealizationId::from_parent(request, &canonical)
}

/// One localized semantic edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StructuralChange {
    /// The explicit abstract material changed.
    AbstractMaterialChanged,
    /// The requested concrete model changed.
    TargetModelChanged,
    /// Available ensemble capabilities changed.
    CapabilitiesChanged,
    /// Stable realization anchors changed.
    AnchorsChanged,
    /// A transform subtree changed.
    TransformChanged {
        /// Stable structural path.
        path: String,
    },
    /// A hard constraint was added.
    HardConstraintAdded(HardConstraintKind),
    /// A hard constraint was removed.
    HardConstraintRemoved(HardConstraintKind),
    /// A weighted preference was added.
    SoftPolicyAdded(SoftPolicyKind),
    /// A weighted preference was removed.
    SoftPolicyRemoved(SoftPolicyKind),
    /// Only a preference weight changed.
    PolicyWeightChanged {
        /// Preference kind.
        kind: SoftPolicyKind,
        /// Previous weight.
        from: ExactQuantity,
        /// New weight.
        to: ExactQuantity,
    },
    /// Deterministic draw path changed.
    SeedPathChanged,
    /// Assignment was added.
    AssignmentAdded {
        /// Concrete entity.
        entity_id: EntityId,
        /// Role.
        role: AssignmentRole,
    },
    /// Assignment was removed.
    AssignmentRemoved {
        /// Concrete entity.
        entity_id: EntityId,
        /// Role.
        role: AssignmentRole,
    },
    /// Assignment value changed.
    AssignmentChanged {
        /// Concrete entity.
        entity_id: EntityId,
        /// Role.
        role: AssignmentRole,
    },
}

fn diff_transform(
    path: &str,
    left: &TransformTerm,
    right: &TransformTerm,
    changes: &mut Vec<StructuralChange>,
) {
    if left.signature() != right.signature() {
        changes.push(StructuralChange::TransformChanged {
            path: format!("{path}.signature"),
        });
        return;
    }
    match (left.expression(), right.expression()) {
        (TransformExpression::Sequential(left), TransformExpression::Sequential(right))
        | (TransformExpression::Parallel(left), TransformExpression::Parallel(right))
            if left.len() == right.len() =>
        {
            for (index, (left, right)) in left.iter().zip(right).enumerate() {
                diff_transform(&format!("{path}.{index}"), left, right, changes);
            }
        }
        (
            TransformExpression::Focus {
                focus: left_focus,
                term: left,
            },
            TransformExpression::Focus {
                focus: right_focus,
                term: right,
            },
        ) if left_focus == right_focus => {
            diff_transform(&format!("{path}.focus"), left, right, changes);
        }
        (
            TransformExpression::Iteration {
                term: left,
                count: left_count,
                law: left_law,
            },
            TransformExpression::Iteration {
                term: right,
                count: right_count,
                law: right_law,
            },
        ) if left_count == right_count && left_law == right_law => {
            diff_transform(&format!("{path}.iteration"), left, right, changes);
        }
        _ if left != right => changes.push(StructuralChange::TransformChanged {
            path: path.to_owned(),
        }),
        _ => {}
    }
}

fn diff_policy(
    left: &RealizationPolicy,
    right: &RealizationPolicy,
    changes: &mut Vec<StructuralChange>,
) {
    let left_hard = left
        .hard_constraints
        .iter()
        .map(|term| (&term.kind, term))
        .collect::<BTreeMap<_, _>>();
    let right_hard = right
        .hard_constraints
        .iter()
        .map(|term| (&term.kind, term))
        .collect::<BTreeMap<_, _>>();
    for kind in left_hard.keys() {
        if !right_hard.contains_key(kind) {
            changes.push(StructuralChange::HardConstraintRemoved((*kind).clone()));
        }
    }
    for kind in right_hard.keys() {
        if !left_hard.contains_key(kind) {
            changes.push(StructuralChange::HardConstraintAdded((*kind).clone()));
        }
    }
    for (kind, left_term) in &left_hard {
        if let Some(right_term) = right_hard.get(kind)
            && left_term.parameters != right_term.parameters
        {
            changes.push(StructuralChange::TransformChanged {
                path: format!("policy.hard.{}", kind.as_str()),
            });
        }
    }
    let left_soft = left
        .soft_terms
        .iter()
        .map(|term| (&term.kind, term))
        .collect::<BTreeMap<_, _>>();
    let right_soft = right
        .soft_terms
        .iter()
        .map(|term| (&term.kind, term))
        .collect::<BTreeMap<_, _>>();
    for kind in left_soft.keys() {
        if !right_soft.contains_key(kind) {
            changes.push(StructuralChange::SoftPolicyRemoved((*kind).clone()));
        }
    }
    for kind in right_soft.keys() {
        if !left_soft.contains_key(kind) {
            changes.push(StructuralChange::SoftPolicyAdded((*kind).clone()));
        }
    }
    for (kind, left_term) in &left_soft {
        if let Some(right_term) = right_soft.get(kind) {
            if left_term.weight != right_term.weight {
                changes.push(StructuralChange::PolicyWeightChanged {
                    kind: (*kind).clone(),
                    from: left_term.weight,
                    to: right_term.weight,
                });
            } else if left_term.parameters != right_term.parameters {
                changes.push(StructuralChange::TransformChanged {
                    path: format!("policy.soft.{}", kind.as_str()),
                });
            }
        }
    }
}

fn diff_assignments(
    left: &[EntityAssignment],
    right: &[EntityAssignment],
) -> Vec<StructuralChange> {
    let left = left
        .iter()
        .map(|assignment| ((assignment.entity_id, &assignment.role), assignment))
        .collect::<BTreeMap<_, _>>();
    let right = right
        .iter()
        .map(|assignment| ((assignment.entity_id, &assignment.role), assignment))
        .collect::<BTreeMap<_, _>>();
    let mut changes = Vec::new();
    for ((entity_id, role), assignment) in &left {
        match right.get(&(*entity_id, *role)) {
            None => changes.push(StructuralChange::AssignmentRemoved {
                entity_id: *entity_id,
                role: (*role).clone(),
            }),
            Some(other) if assignment.value != other.value => {
                changes.push(StructuralChange::AssignmentChanged {
                    entity_id: *entity_id,
                    role: (*role).clone(),
                });
            }
            Some(_) => {}
        }
    }
    for (entity_id, role) in right.keys() {
        if !left.contains_key(&(*entity_id, *role)) {
            changes.push(StructuralChange::AssignmentAdded {
                entity_id: *entity_id,
                role: (*role).clone(),
            });
        }
    }
    changes
}

fn canonical_ids<T: Ord + Copy>(
    mut ids: Vec<T>,
    kind: &'static str,
) -> Result<Vec<T>, RealizationError> {
    ids.sort_unstable();
    if ids.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(RealizationError::DuplicateIdentity { kind });
    }
    Ok(ids)
}

/// Realization declaration or evidence validation diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RealizationError {
    /// Invalid stable name.
    #[error("{kind} {reason}")]
    InvalidName {
        /// Name category.
        kind: &'static str,
        /// Validation reason.
        reason: String,
    },
    /// Rational denominator was zero.
    #[error("exact quantity denominator must be positive")]
    ZeroDenominator,
    /// Exact rational arithmetic exceeded the serialized carrier.
    #[error("exact realization arithmetic exceeded the u64 rational carrier")]
    ExactArithmeticOverflow,
    /// Selected analysis and explicit abstract material disagreed.
    #[error("explicit abstract material does not match the selected analysis diagram")]
    AbstractMaterialMismatch,
    /// A cardinality operation had incompatible endpoint arity.
    #[error("invalid source/target arity for {operation:?}")]
    InvalidCardinalityShape {
        /// Operation whose arity was invalid.
        operation: CardinalityOperation,
    },
    /// Two policy terms shared a key.
    #[error("duplicate {kind} key `{name}`")]
    DuplicatePolicyKey {
        /// Policy category.
        kind: &'static str,
        /// Duplicate name.
        name: String,
    },
    /// Tie-break rule did not name a declared soft policy.
    #[error("tie-break rule `{kind:?}` is not a declared soft policy")]
    UnknownTieBreakPolicy {
        /// Unknown preference kind.
        kind: SoftPolicyKind,
    },
    /// Duplicate provenance source.
    #[error("provenance sources must be unique")]
    DuplicateProvenanceSource,
    /// Duplicate identity in a canonical set.
    #[error("duplicate {kind} identity")]
    DuplicateIdentity {
        /// Identity category.
        kind: &'static str,
    },
    /// Correspondence entry repeated.
    #[error("duplicate correspondence entry")]
    DuplicateCorrespondenceEntry,
    /// A branch endpoint was absent from the serialized finite carrier.
    #[error("correspondence branch endpoint is outside its finite carrier")]
    CorrespondenceEndpointOutsideCarrier,
    /// Rejected candidate had no hard-rule violation.
    #[error("a rejected candidate must record at least one hard-constraint violation")]
    RejectedCandidateWithoutViolation,
    /// A hard rule was recorded twice for one rejected candidate.
    #[error("a rejected candidate must not duplicate a hard-constraint violation")]
    DuplicateConstraintViolation,
    /// Referenced entity was absent.
    #[error("{side} entity {entity_id} is absent")]
    MissingEntity {
        /// Carrier side.
        side: &'static str,
        /// Missing entity.
        entity_id: EntityId,
    },
    /// Stored canonical ID was altered.
    #[error("stored {kind} identity does not match canonical content")]
    StoredIdentityMismatch {
        /// Carrier kind.
        kind: &'static str,
    },
    /// Trace belonged to another request.
    #[error("transform trace belongs to another realization request")]
    TraceRequestMismatch,
    /// Trace recorded a different musical context.
    #[error("transform trace belongs to another musical context")]
    TraceContextMismatch,
    /// Correspondence connected different diagrams.
    #[error("correspondence does not connect the supplied abstract and concrete diagrams")]
    CorrespondenceDiagramMismatch,
    /// Derivation node repeated.
    #[error("derivation node {id} occurs more than once")]
    DuplicateDerivationNode {
        /// Duplicate node.
        id: DerivationNodeId,
    },
    /// Concrete trace repeated.
    #[error("entity {entity_id} has multiple concrete traces")]
    DuplicateEntityTrace {
        /// Entity.
        entity_id: EntityId,
    },
    /// Assignment key repeated.
    #[error("entity {entity_id} has multiple `{role:?}` assignments")]
    DuplicateAssignment {
        /// Entity.
        entity_id: EntityId,
        /// Assignment role.
        role: AssignmentRole,
    },
    /// Referenced derivation node absent.
    #[error("derivation node {id} is absent")]
    MissingDerivationNode {
        /// Missing node.
        id: DerivationNodeId,
    },
    /// Derivation graph contained a cycle.
    #[error("derivation graph contains a cycle through {id}")]
    CyclicDerivation {
        /// Node participating in the cycle.
        id: DerivationNodeId,
    },
    /// Concrete entity lacked trace evidence.
    #[error("concrete entity {entity_id} is untraced")]
    UntracedConcreteEntity {
        /// Concrete entity.
        entity_id: EntityId,
    },
    /// Trace did not match correspondence.
    #[error("entity {entity_id} trace does not match correspondence")]
    TraceCorrespondenceMismatch {
        /// Concrete entity.
        entity_id: EntityId,
    },
    /// Trace did not match transform step.
    #[error("entity {entity_id} trace does not match transform step")]
    TraceStepMismatch {
        /// Concrete entity.
        entity_id: EntityId,
    },
    /// Abstract trace source absent.
    #[error("entity {entity_id} trace references an absent abstract source")]
    TraceSourceMissing {
        /// Concrete entity.
        entity_id: EntityId,
    },
    /// Canonical category-level correspondence rejected the adapter.
    #[error("category correspondence rejected structural evidence: {0}")]
    CategoryCorrespondence(String),
    /// Candidate diagram did not use the request's target model.
    #[error("candidate diagram does not use the requested target model")]
    CandidateTargetMismatch,
    /// Candidate exceeded the declared simultaneous-entity capability.
    #[error("candidate exceeds the declared ensemble capability bound")]
    CandidateExceedsCapabilities,
    /// Instrument demand did not name any concrete entity.
    #[error("candidate instrument demand must name at least one concrete entity")]
    EmptyInstrumentDemandEntities,
    /// Candidate repeated one profile/entity demand key.
    #[error("candidate contains a duplicate instrument demand")]
    DuplicateInstrumentDemand,
    /// Candidate did not preserve a required identity anchor.
    #[error("candidate does not preserve anchor {abstract_entity} -> {concrete_entity}")]
    UnsatisfiedAnchor {
        /// Anchored abstract entity.
        abstract_entity: EntityId,
        /// Required concrete entity.
        concrete_entity: EntityId,
    },
    /// Cardinality evidence referenced an entity outside the correspondence.
    #[error("cardinality event endpoint is outside its correspondence carrier")]
    CardinalityEndpointOutsideCarrier,
    /// Cardinality evidence disagreed with relation branches or missing endpoints.
    #[error("cardinality event does not match its correspondence")]
    CardinalityEvidenceMismatch,
    /// Two generators produced the same concrete diagram in one layer.
    #[error("duplicate concrete candidate in one generated layer")]
    DuplicateCandidate,
    /// Two transitions connected the same concrete diagrams.
    #[error("duplicate candidate transition")]
    DuplicateCandidateTransition,
    /// A generator declared no finite candidate capacity.
    #[error("candidate generator bound must be positive")]
    ZeroCandidateBound,
    /// A registered generator exceeded its declared finite bound.
    #[error("candidate generator `{generator:?}` exceeded its bound of {bound}")]
    CandidateBoundExceeded {
        /// Offending generator.
        generator: CandidateGeneratorName,
        /// Declared finite bound.
        bound: usize,
    },
    /// A data-backed generator did not contain the requested progression position.
    #[error("candidate generator `{generator:?}` has no layer {position}")]
    MissingCandidateLayer {
        /// Generator name.
        generator: CandidateGeneratorName,
        /// Missing position.
        position: usize,
    },
    /// Candidate-generator registry name repeated.
    #[error("candidate generator `{name:?}` is already registered")]
    DuplicateCandidateGenerator {
        /// Duplicate name.
        name: CandidateGeneratorName,
    },
    /// Search was attempted without a candidate source.
    #[error("realization search has no registered candidate generators")]
    NoCandidateGenerators,
    /// Hard evaluator registry key repeated.
    #[error("hard-constraint evaluator `{kind:?}` is already registered")]
    DuplicateHardEvaluator {
        /// Duplicate kind.
        kind: HardConstraintKind,
    },
    /// Soft evaluator registry key repeated.
    #[error("soft-policy evaluator `{kind:?}` is already registered")]
    DuplicateSoftEvaluator {
        /// Duplicate kind.
        kind: SoftPolicyKind,
    },
    /// A scheduled constraint voice had no structural identity projection.
    #[error("constraint voice `{voice}` has no projected structural entity")]
    MissingConstraintVoice {
        /// Missing voice.
        voice: String,
    },
    /// A request named a hard rule without registering its evaluator.
    #[error("hard-constraint evaluator `{kind:?}` is not registered")]
    MissingHardEvaluator {
        /// Missing kind.
        kind: HardConstraintKind,
    },
    /// A request named a soft term without registering its evaluator.
    #[error("soft-policy evaluator `{kind:?}` is not registered")]
    MissingSoftEvaluator {
        /// Missing kind.
        kind: SoftPolicyKind,
    },
    /// Realization requires at least one progression position.
    #[error("realization progression must not be empty")]
    EmptyRealizationProgression,
    /// Hard feasibility removed every candidate at a position.
    #[error("no hard-feasible candidate at progression position {position}")]
    NoFeasibleCandidates {
        /// Failed position.
        position: usize,
    },
    /// No explicit transition connected adjacent candidates.
    #[error("missing candidate transition {source_diagram} -> {target_diagram}")]
    MissingCandidateTransition {
        /// Concrete source diagram.
        source_diagram: DiagramId,
        /// Concrete target diagram.
        target_diagram: DiagramId,
    },
    /// A requested selected position does not exist.
    #[error("realization search has no selected position {position}")]
    MissingSelectedPosition {
        /// Missing zero-based position.
        position: usize,
    },
    /// A requested position-local audition rank does not exist.
    #[error("realization search has no candidate at position {position} with rank {rank}")]
    MissingRankedCandidate {
        /// Missing zero-based position.
        position: usize,
        /// Missing one-based rank.
        rank: usize,
    },
    /// A selected candidate was finalized with a different request.
    #[error("selected request {selected} does not match supplied request {supplied}")]
    SelectedRequestMismatch {
        /// Request recorded by search.
        selected: RealizationId,
        /// Request supplied for finalization.
        supplied: RealizationId,
    },
    /// Every partial path became unreachable at a position.
    #[error("no globally reachable candidate at progression position {position}")]
    NoReachableCandidate {
        /// Failed position.
        position: usize,
    },
    /// A named policy changed weight inside one progression.
    #[error("soft policy `{kind:?}` changed weight within one progression")]
    PolicyWeightChangedWithinProgression {
        /// Changed policy.
        kind: SoftPolicyKind,
    },
    /// Tie-break policy shape differed between progression positions.
    #[error("tie-break vector shape changed within one progression")]
    TieBreakShapeChanged,
    /// A structural extension carrier rejected generated diagnostic evidence.
    #[error("invalid realization diagnostic payload: {0}")]
    InvalidDiagnosticPayload(String),
}

impl From<neume_structure::DiagramError> for RealizationError {
    fn from(value: neume_structure::DiagramError) -> Self {
        Self::InvalidDiagnosticPayload(value.to_string())
    }
}

impl From<neume_structure::ReferenceError> for RealizationError {
    fn from(value: neume_structure::ReferenceError) -> Self {
        Self::InvalidDiagnosticPayload(value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_cat::correspondence::{Witness, WitnessAlgebra, WitnessSet};
    use neume_structure::{
        Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod,
        AnalysisOverlay, AnalysisProvenance, AnalysisSpec, AnalysisStatus, ContextId, Entity,
        EntityKey, EntityKind, ExtensionField, ExtensionKey, ExtensionValue, FiniteInterval,
        ModelContextRequirements, ModelRef, MusicalContext, MusicalRegion, RealizationKind,
        RegionSupport, SourceReference, TemporalContext, TheoryRef,
    };
    use neume_transform::{
        TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
        TransformSortRef,
    };

    fn hard(name: &str) -> HardConstraint {
        HardConstraint::new(
            HardConstraintKind::new(name).unwrap(),
            ExtensionPayload::new(),
        )
    }

    fn soft(name: &str, numerator: u64) -> SoftPolicyTerm {
        SoftPolicyTerm::new(
            SoftPolicyKind::new(name).unwrap(),
            ExactQuantity::new(numerator, 1).unwrap(),
            ExtensionPayload::new(),
        )
    }

    fn context(theory_key: &str, seed: u64) -> MusicalContext {
        let theory = TheoryRef::new(theory_key, "1").unwrap();
        let model = ModelRef::new(
            &theory,
            "fixture.model",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap();
        MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(seed),
        )
        .build()
        .unwrap()
    }

    fn one_entity_diagram(context: &MusicalContext, key: &str) -> (MusicalDiagram, EntityId) {
        let entity = Entity::new(
            context,
            EntityKey::new(key).unwrap(),
            EntityKind::new("fixture.entity").unwrap(),
            ExtensionPayload::new(),
        );
        let id = entity.id();
        let mut builder = MusicalDiagram::builder(context);
        builder.add_entity(entity).unwrap();
        (builder.build().unwrap(), id)
    }

    fn provenance(operation: &str) -> StructuralProvenance {
        StructuralProvenance::new(
            PackageRef::new("fixture.package", "1").unwrap(),
            StructuralOperation::new(operation).unwrap(),
            [ProvenanceSource::whole(
                SourceReference::new("fixture.source").unwrap(),
            )],
            ExtensionPayload::new(),
        )
        .unwrap()
    }

    fn request_fixture(
        context: &MusicalContext,
        diagram: &MusicalDiagram,
        entity: EntityId,
    ) -> RealizationRequest {
        let region = MusicalRegion::new(
            diagram,
            RegionSupport::Interval(FiniteInterval::new(0, 960).unwrap()),
            [entity],
            [],
        )
        .unwrap();
        let frame = AnalysisFrameRef::new("fixture.frame", "1").unwrap();
        let analysis_provenance = AnalysisProvenance::new(
            AnalysisMethod::new("fixture.method").unwrap(),
            PackageRef::new("fixture.package", "1").unwrap(),
            [],
            ExtensionPayload::new(),
        )
        .unwrap();
        let analysis = Analysis::new(
            context,
            &region,
            AnalysisSpec::new(
                frame,
                AnalysisKind::new("fixture.analysis").unwrap(),
                ExtensionPayload::new(),
                analysis_provenance,
                AnalysisAuthority::Authored,
                AnalysisStatus::Prescriptive,
            ),
        )
        .unwrap();
        let analysis_id = analysis.id();
        let mut overlay = AnalysisOverlay::new(&region);
        overlay.add(analysis).unwrap();
        let selected = overlay
            .select_for_realization(
                analysis_id,
                RealizationKind::new("fixture.realization").unwrap(),
                ExtensionPayload::new(),
            )
            .unwrap();
        let sort = TransformSort::atom(TransformSortRef::new(
            PackageRef::new("fixture.package", "1").unwrap(),
            context.model(),
            TransformSortName::new("material").unwrap(),
        ));
        let transform = TransformTerm::primitive(
            TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
            TransformName::new("realize").unwrap(),
            ExtensionPayload::new(),
            None,
        )
        .unwrap();
        RealizationRequest::new(
            selected,
            RealizationRequestSpec::new(
                diagram.clone(),
                context.model().clone(),
                context.ensemble().clone(),
                transform,
                RealizationPolicy::new(vec![hard("playable")], vec![soft("stable-order", 1)])
                    .unwrap()
                    .with_tie_break_order(vec![SoftPolicyKind::new("stable-order").unwrap()])
                    .unwrap(),
                DeterministicSeedPath::root(7),
                provenance("request"),
            ),
        )
        .unwrap()
    }

    fn result_fixture() -> RealizationResult {
        let context = context("fixture.shared-theory", 3);
        let (abstract_diagram, abstract_id) = one_entity_diagram(&context, "abstract");
        let (concrete, concrete_id) = one_entity_diagram(&context, "concrete");
        let request = request_fixture(&context, &abstract_diagram, abstract_id);
        let correspondence = CorrespondenceRecord::new(
            &abstract_diagram,
            &concrete,
            [CorrespondenceBranch::new(
                abstract_id,
                concrete_id,
                ExtensionPayload::new(),
            )],
            provenance("correspond"),
        )
        .unwrap();
        let trace_step = TransformTraceStep::new(
            request.id(),
            context.id(),
            request.transform().clone(),
            [abstract_id],
            [concrete_id],
            PackageRef::new("fixture.package", "1").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();
        let derivation = DerivationStep::new(
            request.id(),
            Vec::new(),
            trace_step.clone(),
            ExtensionPayload::new(),
            provenance("derive"),
        )
        .unwrap();
        let trace = ConcreteEntityTrace::new(
            concrete_id,
            vec![abstract_id],
            correspondence.id(),
            derivation.id(),
            trace_step.id(),
        )
        .unwrap();
        RealizationResult::new(
            &request,
            &abstract_diagram,
            concrete,
            correspondence,
            [derivation],
            [trace],
            [EntityAssignment::new(
                concrete_id,
                AssignmentRole::new("instrument").unwrap(),
                ExtensionPayload::new(),
            )],
            ExactCost::new(ExactQuantity::new(3, 2).unwrap()),
            [TieBreakDiagnostic::new(
                SoftPolicyKind::new("stable-order").unwrap(),
                ExtensionPayload::new(),
                ExtensionPayload::new(),
            )],
            provenance("result"),
        )
        .unwrap()
    }

    fn integer_payload(name: &str, value: i64) -> ExtensionPayload {
        ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new(name).unwrap(),
            ExtensionValue::Integer(value),
        )])
        .unwrap()
    }

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct FixtureEvent {
        start: i64,
        duration: i64,
        degree: i64,
    }

    impl neume_core::Event for FixtureEvent {
        fn start_tick(&self) -> i64 {
            self.start
        }

        fn duration_ticks(&self) -> i64 {
            self.duration
        }

        fn shift(&self, ticks: i64) -> Self {
            Self {
                start: self.start.saturating_add(ticks).max(0),
                ..self.clone()
            }
        }

        fn with_timing(&self, start_tick: i64, duration_ticks: i64) -> Self {
            Self {
                start: start_tick.max(0),
                duration: duration_ticks.max(0),
                ..self.clone()
            }
        }

        fn event_sort_name() -> &'static str {
            "fixture.materialized_event"
        }
    }

    fn materialization_draft(
        result: &RealizationResult,
        degree: i64,
    ) -> MaterializationDraft<FixtureEvent> {
        let concrete_entity = result.traces()[0].concrete_entity_id();
        let event_fingerprint = integer_payload("degree", degree);
        let control = ControlSignal::new(
            ExtensionKey::new("fixture.intensity").unwrap(),
            [
                ControlPoint::new(0, integer_payload("value", 2)),
                ControlPoint::new(480, integer_payload("value", 5)),
            ],
        )
        .unwrap();
        MaterializationDraft {
            pattern: neume_core::Pattern::from_events(
                [FixtureEvent {
                    start: 0,
                    duration: 480,
                    degree,
                }],
                "fixture",
            ),
            controls: vec![control],
            provenance: vec![
                OutputProvenance::from_result(
                    result,
                    OutputReference::Event(0),
                    concrete_entity,
                    event_fingerprint,
                    integer_payload("register", 1),
                )
                .unwrap(),
                OutputProvenance::from_result(
                    result,
                    OutputReference::Control(0),
                    concrete_entity,
                    integer_payload("control", 1),
                    integer_payload("curve", 1),
                )
                .unwrap(),
            ],
        }
    }

    struct FixtureMaterializer {
        name: MaterializerName,
        degree: i64,
    }

    impl Materializer<FixtureEvent> for FixtureMaterializer {
        fn name(&self) -> &MaterializerName {
            &self.name
        }

        fn materialize(
            &self,
            result: &RealizationResult,
        ) -> Result<MaterializationDraft<FixtureEvent>, MaterializationError> {
            Ok(materialization_draft(result, self.degree))
        }
    }

    #[test]
    fn hard_constraints_and_soft_costs_remain_distinct() {
        let policy = RealizationPolicy::new(
            vec![hard("range"), hard("playability")],
            vec![soft("voice-leading", 3)],
        )
        .unwrap();
        assert_eq!(policy.hard_constraints().len(), 2);
        assert_eq!(policy.soft_terms().len(), 1);
        let request = RealizationId::from_canonical_slice(b"request");
        assert!(
            RejectedCandidate::new(request, ExtensionPayload::new(), Vec::new(), Vec::new(),)
                .is_err()
        );
        assert!(
            RejectedCandidate::new(
                request,
                ExtensionPayload::new(),
                vec![
                    ConstraintViolation::new(
                        HardConstraintKind::new("range").unwrap(),
                        [],
                        ExtensionPayload::new(),
                    )
                    .unwrap()
                ],
                Vec::new(),
            )
            .is_ok()
        );
        let encoded = serde_json::to_string(&policy).unwrap();
        assert_eq!(
            serde_json::from_str::<RealizationPolicy>(&encoded).unwrap(),
            policy
        );
    }

    #[test]
    fn policy_diff_is_local_and_exact() {
        let left = RealizationPolicy::new(vec![hard("range")], vec![soft("motion", 1)]).unwrap();
        let right = RealizationPolicy::new(
            vec![hard("range"), hard("density")],
            vec![soft("motion", 2)],
        )
        .unwrap();
        let mut changes = Vec::new();
        diff_policy(&left, &right, &mut changes);
        assert!(changes.iter().any(|change| matches!(
            change,
            StructuralChange::HardConstraintAdded(kind) if kind.as_str() == "density"
        )));
        assert!(changes.iter().any(|change| matches!(
            change,
            StructuralChange::PolicyWeightChanged { kind, from, to }
                if kind.as_str() == "motion"
                    && from.numerator() == 1
                    && to.numerator() == 2
        )));
    }

    #[test]
    fn correspondence_wire_is_a_labelled_relation_branch() {
        let source = EntityId::from_canonical_slice(b"source");
        let target = EntityId::from_canonical_slice(b"target");
        let branch = CorrespondenceBranch::new(source, target, ExtensionPayload::new());
        let encoded = serde_json::to_string(&branch).unwrap();
        assert_eq!(
            serde_json::from_str::<CorrespondenceBranch>(&encoded).unwrap(),
            branch
        );
    }

    #[test]
    fn assignment_diff_distinguishes_add_remove_and_change() {
        let one = EntityId::from_canonical_slice(b"one");
        let two = EntityId::from_canonical_slice(b"two");
        let role = AssignmentRole::new("instrument").unwrap();
        let left = vec![EntityAssignment::new(
            one,
            role.clone(),
            ExtensionPayload::new(),
        )];
        let right = vec![EntityAssignment::new(
            two,
            role.clone(),
            ExtensionPayload::new(),
        )];
        let changes = diff_assignments(&left, &right);
        assert!(matches!(
            changes.as_slice(),
            [
                StructuralChange::AssignmentRemoved { .. },
                StructuralChange::AssignmentAdded { .. }
            ]
        ));
    }

    #[test]
    fn correspondence_scope_tampering_is_rejected_and_shape_is_degree_derived() {
        let source_context = context("fixture.source-theory", 1);
        let target_context = context("fixture.target-theory", 2);
        let (source, source_id) = one_entity_diagram(&source_context, "source");
        let (target, target_id) = one_entity_diagram(&target_context, "target");
        let record = CorrespondenceRecord::new(
            &source,
            &target,
            [CorrespondenceBranch::new(
                source_id,
                target_id,
                ExtensionPayload::new(),
            )],
            provenance("correspond"),
        )
        .unwrap();
        let category = FiniteCorrespondenceCategory::new(WitnessAlgebra::<(), ()>::new());
        let relation = record
            .to_finite_correspondence(&source, &target, &category, |_| {
                WitnessSet::singleton(Witness::new((), ()))
            })
            .unwrap();
        assert_eq!(relation.shape().continuations, vec![(source_id, target_id)]);

        let mut encoded = serde_json::to_value(&record).unwrap();
        encoded["source_scope"] = serde_json::to_value(target.scope()).unwrap();
        assert!(serde_json::from_value::<CorrespondenceRecord>(encoded).is_err());
    }

    #[test]
    fn request_result_trace_and_tie_break_evidence_round_trip() {
        let context = context("fixture.shared-theory", 3);
        let (abstract_diagram, abstract_id) = one_entity_diagram(&context, "abstract");
        let (concrete, concrete_id) = one_entity_diagram(&context, "concrete");
        let request = request_fixture(&context, &abstract_diagram, abstract_id);
        let correspondence = CorrespondenceRecord::new(
            &abstract_diagram,
            &concrete,
            [CorrespondenceBranch::new(
                abstract_id,
                concrete_id,
                ExtensionPayload::new(),
            )],
            provenance("correspond"),
        )
        .unwrap();
        let trace_step = TransformTraceStep::new(
            request.id(),
            context.id(),
            request.transform().clone(),
            [abstract_id],
            [concrete_id],
            PackageRef::new("fixture.package", "1").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();
        let derivation = DerivationStep::new(
            request.id(),
            Vec::new(),
            trace_step.clone(),
            ExtensionPayload::new(),
            provenance("derive"),
        )
        .unwrap();
        let trace = ConcreteEntityTrace::new(
            concrete_id,
            vec![abstract_id],
            correspondence.id(),
            derivation.id(),
            trace_step.id(),
        )
        .unwrap();
        let result = RealizationResult::new(
            &request,
            &abstract_diagram,
            concrete,
            correspondence,
            [derivation],
            [trace],
            [EntityAssignment::new(
                concrete_id,
                AssignmentRole::new("instrument").unwrap(),
                ExtensionPayload::new(),
            )],
            ExactCost::new(ExactQuantity::new(3, 2).unwrap()),
            [TieBreakDiagnostic::new(
                SoftPolicyKind::new("stable-order").unwrap(),
                ExtensionPayload::new(),
                ExtensionPayload::new(),
            )],
            provenance("result"),
        )
        .unwrap();
        assert_eq!(
            serde_json::from_str::<RealizationRequest>(&serde_json::to_string(&request).unwrap())
                .unwrap(),
            request
        );
        assert_eq!(
            serde_json::from_str::<RealizationResult>(&serde_json::to_string(&result).unwrap())
                .unwrap(),
            result
        );
        assert_eq!(result.tie_break_diagnostics().len(), 1);

        let mut mismatched_context = serde_json::to_value(&result).unwrap();
        mismatched_context["context_id"] =
            serde_json::to_value(ContextId::from_parent(context.id(), &CanonicalBytes::new()))
                .unwrap();
        assert!(matches!(
            serde_json::from_value::<RealizationResult>(mismatched_context),
            Err(error) if error.to_string().contains("another musical context")
        ));
    }

    #[test]
    fn registered_materializer_shares_one_provenance_complete_plan() {
        let result = result_fixture();
        let name = MaterializerName::new("fixture.materializer").unwrap();
        let mut registry = MaterializationRegistry::new();
        registry
            .register(FixtureMaterializer {
                name: name.clone(),
                degree: 5,
            })
            .unwrap();

        let plan = registry.materialize(&name, &result).unwrap();
        assert_eq!(plan.pattern().events()[0].degree, 5);
        assert_eq!(plan.controls()[0].points().len(), 2);
        assert_eq!(plan.provenance().len(), 2);
        assert_eq!(plan.realization_result_id(), result.id());
        for usage in [
            MaterializationUse::Playback,
            MaterializationUse::OfflineRender,
            MaterializationUse::Export,
            MaterializationUse::Highlighting,
            MaterializationUse::History,
        ] {
            assert_eq!(plan.for_use(usage).id(), plan.id());
        }
        assert_eq!(
            registry.materialize(&name, &result).unwrap().id(),
            plan.id(),
            "identical materialization must preserve plan identity"
        );
    }

    #[test]
    fn materialization_rejects_missing_and_duplicate_provenance() {
        let result = result_fixture();
        let mut missing = materialization_draft(&result, 3);
        missing.provenance.pop();
        assert!(matches!(
            MaterializationPlan::new(&result, missing),
            Err(MaterializationError::MissingProvenance {
                output: OutputReference::Control(0)
            })
        ));

        let mut duplicate = materialization_draft(&result, 3);
        duplicate.provenance.push(duplicate.provenance[0].clone());
        assert!(matches!(
            MaterializationPlan::new(&result, duplicate),
            Err(MaterializationError::DuplicateProvenance {
                output: OutputReference::Event(0)
            })
        ));
    }

    #[test]
    fn exact_event_fingerprint_participates_in_plan_identity() {
        let result = result_fixture();
        let lower = MaterializationPlan::new(&result, materialization_draft(&result, 4)).unwrap();
        let upper = MaterializationPlan::new(&result, materialization_draft(&result, 5)).unwrap();
        assert_ne!(lower.id(), upper.id());
    }

    #[test]
    fn materialization_schema_is_strict_ordered_recursive_and_nominal() {
        let schema = materialization_plan_schema().unwrap();
        assert_eq!(schema.protocol, "neume_materialization_plan_v1");
        assert_eq!(
            panproto_schema::primary_entry(&schema).map(ToString::to_string),
            Some("materialization_plan".to_owned())
        );
        for vertex in [
            "materialization_plan",
            "realization_result",
            "pattern",
            "event_payload",
            "control_signal",
            "output_provenance",
            "output_reference",
            "extension_payload",
            "extension_value",
        ] {
            assert!(schema.vertices.contains_key(vertex), "{vertex}");
        }
        assert!(schema.edges.keys().any(|edge| {
            edge.src.as_ref() == "events"
                && edge.tgt.as_ref() == "event_payload"
                && edge
                    .name
                    .as_ref()
                    .is_some_and(|name| name.as_ref() == "event")
        }));
        assert!(schema.edges.keys().any(|edge| {
            edge.src.as_ref() == "extension_value"
                && edge.tgt.as_ref() == "extension_payload"
                && edge
                    .name
                    .as_ref()
                    .is_some_and(|name| name.as_ref() == "record")
        }));
        for variant in ["event_index", "control_index"] {
            assert!(schema.edges.keys().any(|edge| {
                edge.src.as_ref() == "output_reference"
                    && edge
                        .name
                        .as_ref()
                        .is_some_and(|name| name.as_ref() == variant)
            }));
        }
        for variant in [
            "boolean", "integer", "count", "ratio", "text", "symbol", "sequence", "record",
        ] {
            assert!(schema.edges.keys().any(|edge| {
                edge.src.as_ref() == "extension_value"
                    && edge
                        .name
                        .as_ref()
                        .is_some_and(|name| name.as_ref() == variant)
            }));
        }
    }

    #[test]
    fn materialization_plan_round_trips_without_rerunning_realization() {
        let result = result_fixture();
        let plan = MaterializationPlan::new(&result, materialization_draft(&result, 11)).unwrap();
        let encoded = MaterializationPlanCodec::<FixtureEvent>::encode(&plan).unwrap();
        assert_eq!(
            encoded,
            MaterializationPlanCodec::<FixtureEvent>::encode(&plan).unwrap(),
            "canonical plan bytes must be deterministic"
        );

        let decoded = MaterializationPlanCodec::<FixtureEvent>::decode(&encoded).unwrap();
        assert_eq!(decoded.id(), plan.id());
        assert_eq!(decoded.realization(), plan.realization());
        assert_eq!(decoded.pattern(), plan.pattern());
        assert_eq!(decoded.controls(), plan.controls());
        assert_eq!(decoded.provenance(), plan.provenance());
        assert_eq!(
            decoded.provenance()[0].output_fingerprint(),
            plan.provenance()[0].output_fingerprint()
        );
    }

    #[test]
    fn shared_reloaded_plan_serves_every_downstream_surface() {
        let result = result_fixture();
        let plan = MaterializationPlan::new(&result, materialization_draft(&result, 7)).unwrap();
        let encoded = MaterializationPlanCodec::<FixtureEvent>::encode(&plan).unwrap();
        let shared = MaterializationPlanCodec::<FixtureEvent>::decode_shared(&encoded).unwrap();
        let playback = shared.for_use(MaterializationUse::Playback);
        for usage in [
            MaterializationUse::OfflineRender,
            MaterializationUse::Export,
            MaterializationUse::Highlighting,
            MaterializationUse::History,
        ] {
            let consumer = shared.for_use(usage);
            assert!(std::sync::Arc::ptr_eq(&playback, &consumer));
            assert_eq!(consumer.id(), plan.id());
        }
    }

    #[test]
    fn changed_event_payload_with_equal_timing_cannot_reuse_plan_identity() {
        let result = result_fixture();
        let plan = MaterializationPlan::new(&result, materialization_draft(&result, 4)).unwrap();
        let encoded = MaterializationPlanCodec::<FixtureEvent>::encode(&plan).unwrap();
        let mut altered = serde_json::from_slice::<serde_json::Value>(&encoded).unwrap();
        altered["pattern"]["events"][0]["degree"] = serde_json::json!(99);
        let altered = serde_json::to_vec(&altered).unwrap();

        assert!(matches!(
            MaterializationPlanCodec::<FixtureEvent>::decode(&altered),
            Err(MaterializationPlanCodecError::PlanIdentityMismatch { .. })
        ));
    }

    #[test]
    fn persisted_plan_rejects_wrong_event_sort_and_output_fingerprint() {
        let result = result_fixture();
        let plan = MaterializationPlan::new(&result, materialization_draft(&result, 4)).unwrap();
        let encoded = MaterializationPlanCodec::<FixtureEvent>::encode(&plan).unwrap();
        let mut wrong_sort = serde_json::from_slice::<serde_json::Value>(&encoded).unwrap();
        wrong_sort["event_sort"] = serde_json::json!("another.event");
        assert!(matches!(
            MaterializationPlanCodec::<FixtureEvent>::decode(
                &serde_json::to_vec(&wrong_sort).unwrap()
            ),
            Err(MaterializationPlanCodecError::EventSortMismatch { .. })
        ));

        let mut altered_fingerprint =
            serde_json::from_slice::<serde_json::Value>(&encoded).unwrap();
        altered_fingerprint["provenance"][0]["output_fingerprint"]["fields"][0]["value"]["value"] =
            serde_json::json!(41);
        assert!(matches!(
            MaterializationPlanCodec::<FixtureEvent>::decode(
                &serde_json::to_vec(&altered_fingerprint).unwrap()
            ),
            Err(MaterializationPlanCodecError::PlanIdentityMismatch { .. })
        ));
    }

    #[test]
    fn control_signals_require_strictly_increasing_points() {
        let control = ExtensionKey::new("fixture.curve").unwrap();
        assert!(matches!(
            ControlSignal::new(control.clone(), []),
            Err(MaterializationError::EmptyControlSignal)
        ));
        assert!(matches!(
            ControlSignal::new(
                control,
                [
                    ControlPoint::new(2, ExtensionPayload::new()),
                    ControlPoint::new(2, ExtensionPayload::new()),
                ],
            ),
            Err(MaterializationError::NonMonotoneControlSignal)
        ));
    }
}
