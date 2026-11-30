//! Control-side declarations and certification for categorical models.
//!
//! This module owns no global registry and performs no package selection. It
//! defines the declaration and validation contract from which an integration
//! layer can build those facilities. Model implementations remain external:
//! any type can implement [`CategoricalModelRegistration`] without adding a
//! central match arm here.
//!
//! A declaration names its theory and model, carrier strategy, typed value
//! codec, operations, capabilities, categorical claims, and exact scoped
//! checker requirements. [`certify_model`] consumes the implementation, runs
//! codec round-trip/rejection fixtures and its control-side checks once, and
//! returns [`CertifiedModelDeclaration`] only if declaration consistency and
//! every required result pass. The certified wrapper has no public unchecked
//! constructor and is the only implementation of the sealed
//! [`RegistryReadyModel`] trait.
//!
//! Certification is intentionally a preparation-time operation. A host should
//! construct and cache the immutable certified value before entering a
//! real-time path; inspecting it performs no checking, allocation, audio I/O,
//! scheduling, or runtime discovery.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::realization_lift::LiftCheckLevel;
use crate::realization_preservation::RealizationCapability;

/// Stable external-facing identifier used throughout a model declaration.
///
/// Keys are lowercase ASCII, start with a letter or digit, and may otherwise
/// contain letters, digits, `.`, `_`, `-`, `/`, or `:`. They are owned so a
/// test-defined or package-defined model need not register static constants in
/// this crate.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct StableKey(String);

impl StableKey {
    /// Validate and construct a stable key.
    ///
    /// # Errors
    ///
    /// Returns [`StableKeyError`] when the key is empty, too long, begins with
    /// punctuation, contains uppercase text, or contains unsupported bytes.
    pub fn new(value: impl Into<String>) -> Result<Self, StableKeyError> {
        let value = value.into();
        if value.is_empty() {
            return Err(StableKeyError::Empty);
        }
        if value.len() > 128 {
            return Err(StableKeyError::TooLong {
                length: value.len(),
            });
        }
        let mut bytes = value.bytes();
        let first = bytes.next().expect("nonempty key");
        if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
            return Err(StableKeyError::InvalidFirstByte { byte: first });
        }
        if let Some((index, byte)) = value.bytes().enumerate().find(|(_, byte)| {
            !byte.is_ascii_lowercase()
                && !byte.is_ascii_digit()
                && !matches!(byte, b'.' | b'_' | b'-' | b'/' | b':')
        }) {
            return Err(StableKeyError::InvalidByte { index, byte });
        }
        Ok(Self(value))
    }

    /// Borrow the stable text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StableKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl TryFrom<String> for StableKey {
    type Error = StableKeyError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<StableKey> for String {
    fn from(value: StableKey) -> Self {
        value.0
    }
}

/// Invalid stable-key diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StableKeyError {
    /// Key is empty.
    Empty,
    /// Key exceeds the fixed interoperability limit.
    TooLong {
        /// Actual byte length.
        length: usize,
    },
    /// First byte is not a lowercase letter or digit.
    InvalidFirstByte {
        /// Rejected byte.
        byte: u8,
    },
    /// A later byte is not in the stable alphabet.
    InvalidByte {
        /// Byte offset.
        index: usize,
        /// Rejected byte.
        byte: u8,
    },
}

impl fmt::Display for StableKeyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("stable key must not be empty"),
            Self::TooLong { length } => {
                write!(formatter, "stable key length {length} exceeds 128 bytes")
            }
            Self::InvalidFirstByte { byte } => {
                write!(formatter, "stable key starts with invalid byte {byte}")
            }
            Self::InvalidByte { index, byte } => {
                write!(
                    formatter,
                    "stable key contains invalid byte {byte} at {index}"
                )
            }
        }
    }
}

impl Error for StableKeyError {}

/// Stable declaration key for an existing realization capability.
///
/// Custom capabilities remain free to use [`StableKey::new`] directly.
#[must_use]
pub fn realization_capability_key(capability: RealizationCapability) -> StableKey {
    StableKey(format!("realization.{}", capability.name()))
}

/// Stable typed decoding failure from an ordinary-Rust value codec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueCodecError {
    /// Stable error key.
    pub key: StableKey,
    /// Human-readable rejection detail.
    pub detail: String,
}

impl ValueCodecError {
    /// Construct a typed decoding failure.
    #[must_use]
    pub fn new(key: StableKey, detail: impl Into<String>) -> Self {
        Self {
            key,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for ValueCodecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.key, self.detail)
    }
}

impl Error for ValueCodecError {}

/// Ordinary-Rust value/wire codec required by every registration.
///
/// The wire carrier is deliberately generic. Integration layers choose their
/// own transport representation outside this crate.
pub trait RegistrationValueCodec: Send + Sync + 'static {
    /// In-memory model value.
    type Value: Clone + PartialEq + Eq + fmt::Debug + Send + Sync + 'static;
    /// Encoded carrier owned by the integration layer.
    type Wire: Clone + PartialEq + Eq + fmt::Debug + Send + Sync + 'static;

    /// Stable codec identity and version.
    #[must_use]
    fn key(&self) -> StableKey;

    /// Encode one valid model value.
    #[must_use]
    fn encode(&self, value: &Self::Value) -> Self::Wire;

    /// Strictly decode one wire value.
    ///
    /// Malformed, unknown, or out-of-carrier values must return a typed error.
    fn decode(&self, wire: &Self::Wire) -> Result<Self::Value, ValueCodecError>;
}

/// Control-side fixtures used to certify a value codec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecValidationInput<V, W> {
    /// Values required to survive `decode(encode(value))`.
    pub round_trip_values: Vec<V>,
    /// Wire values required to be rejected by strict decoding.
    pub rejected_wires: Vec<W>,
}

impl<V, W> CodecValidationInput<V, W> {
    /// Construct codec validation fixtures.
    #[must_use]
    pub fn new(round_trip_values: impl Into<Vec<V>>, rejected_wires: impl Into<Vec<W>>) -> Self {
        Self {
            round_trip_values: round_trip_values.into(),
            rejected_wires: rejected_wires.into(),
        }
    }
}

/// Declared strategy for the model's carrier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CarrierStrategy {
    /// The stated carrier is complete and finite.
    CompleteFinite {
        /// Number of values in the complete carrier.
        values: usize,
    },
    /// A finite bound is checked inside a larger carrier.
    Bounded {
        /// Semantic meaning of the bound.
        description: String,
        /// Number of checked values.
        values: usize,
    },
    /// Explicit examples are sampled from a larger carrier.
    Sampled {
        /// Sampling procedure or fixture name.
        description: String,
        /// Number of sampled values.
        samples: usize,
    },
    /// Carrier is infinite and finite checking is necessarily incomplete.
    Infinite {
        /// Mathematical carrier description.
        description: String,
    },
}

impl CarrierStrategy {
    /// Whether finite enumeration covers the complete declared carrier.
    #[must_use]
    pub const fn is_exhaustive(&self) -> bool {
        matches!(self, Self::CompleteFinite { .. })
    }

    /// Stable strategy name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::CompleteFinite { .. } => "complete_finite",
            Self::Bounded { .. } => "bounded",
            Self::Sampled { .. } => "sampled",
            Self::Infinite { .. } => "infinite",
        }
    }
}

/// Arity exposed by a declared operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OperationArity {
    /// No inputs.
    Nullary,
    /// A fixed positive number of inputs.
    Fixed(usize),
    /// Arity is data-dependent.
    Variadic,
}

/// One operation exposed by a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationDeclaration {
    /// Stable operation key.
    pub key: StableKey,
    /// Declared arity.
    pub arity: OperationArity,
}

impl OperationDeclaration {
    /// Construct an operation declaration.
    #[must_use]
    pub const fn new(key: StableKey, arity: OperationArity) -> Self {
        Self { key, arity }
    }
}

/// Whether a declared capability can be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclaredAvailability {
    /// Capability is implemented.
    Supported,
    /// Capability is explicitly unavailable.
    Unsupported {
        /// Nonempty reason; validated during certification.
        reason: String,
    },
}

/// One extensible capability declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityDeclaration {
    /// Stable capability key.
    pub key: StableKey,
    /// Supported or explicitly unsupported.
    pub availability: DeclaredAvailability,
}

impl CapabilityDeclaration {
    /// Declare a supported capability.
    #[must_use]
    pub const fn supported(key: StableKey) -> Self {
        Self {
            key,
            availability: DeclaredAvailability::Supported,
        }
    }

    /// Declare an unsupported capability with an explanation.
    #[must_use]
    pub fn unsupported(key: StableKey, reason: impl Into<String>) -> Self {
        Self {
            key,
            availability: DeclaredAvailability::Unsupported {
                reason: reason.into(),
            },
        }
    }
}

/// Projection claim made by a declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionClaim {
    /// No projection-functor claim is made.
    Unsupported,
    /// Source, target, identity, and composition preservation are claimed.
    Functor,
}

/// Lift claim made by a declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiftClaim {
    /// No admissible-lift claim is made.
    Unsupported,
    /// Admissible lifts exist.
    Existence,
    /// A valid chosen lift is declared.
    Chosen,
    /// Chosen lifts satisfy the checked cocartesian universal property.
    Cocartesian,
}

impl LiftClaim {
    /// Corresponding checker level, if a claim is made.
    #[must_use]
    pub const fn check_level(self) -> Option<LiftCheckLevel> {
        match self {
            Self::Unsupported => None,
            Self::Existence => Some(LiftCheckLevel::Existence),
            Self::Chosen => Some(LiftCheckLevel::Chosen),
            Self::Cocartesian => Some(LiftCheckLevel::Cocartesian),
        }
    }

    const fn supports_preservation(self) -> bool {
        matches!(self, Self::Chosen | Self::Cocartesian)
    }
}

/// Exact mathematical claims made by a declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelClaims {
    /// Algebraic laws, keyed by the existing trait/theory contract.
    pub algebraic: Vec<StableKey>,
    /// Projection claim.
    pub projection: ProjectionClaim,
    /// Admissible-lift claim.
    pub lift: LiftClaim,
    /// Capability keys whose realization preservation is claimed.
    pub preservation: Vec<StableKey>,
}

impl Default for ModelClaims {
    fn default() -> Self {
        Self {
            algebraic: Vec::new(),
            projection: ProjectionClaim::Unsupported,
            lift: LiftClaim::Unsupported,
            preservation: Vec::new(),
        }
    }
}

/// Mathematical target of a control-side checker.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckTarget {
    /// An existing algebraic trait/theory contract.
    Algebraic(StableKey),
    /// Ordinary projection-functor laws.
    ProjectionFunctor,
    /// Requested admissible-lift strength.
    Lift(LiftCheckLevel),
    /// One capability-specific preservation contract.
    Preservation(StableKey),
}

impl fmt::Display for CheckTarget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Algebraic(key) => write!(formatter, "algebraic:{key}"),
            Self::ProjectionFunctor => formatter.write_str("projection_functor"),
            Self::Lift(level) => write!(formatter, "lift:{level:?}"),
            Self::Preservation(key) => write!(formatter, "preservation:{key}"),
        }
    }
}

/// Exact finite or non-finite scope of one checker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckerScope {
    /// Stable scope key.
    pub key: StableKey,
    /// Carrier strategy used by this check.
    pub carrier: CarrierStrategy,
    /// Number of assignments actually evaluated.
    pub checked_assignments: usize,
}

impl CheckerScope {
    /// Construct a checker scope.
    #[must_use]
    pub const fn new(key: StableKey, carrier: CarrierStrategy, checked_assignments: usize) -> Self {
        Self {
            key,
            carrier,
            checked_assignments,
        }
    }
}

/// Required value-codec identity and validation scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueCodecDeclaration {
    /// Stable codec identity and version.
    pub key: StableKey,
    /// Scope covering round-trip and malformed-wire fixtures.
    pub scope: CheckerScope,
}

impl ValueCodecDeclaration {
    /// Construct a required codec declaration.
    #[must_use]
    pub const fn new(key: StableKey, scope: CheckerScope) -> Self {
        Self { key, scope }
    }
}

/// One exact checker invocation required by a model declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRequirement {
    /// Mathematical target.
    pub target: CheckTarget,
    /// Required scope.
    pub scope: CheckerScope,
}

impl CheckRequirement {
    /// Construct a validation requirement.
    #[must_use]
    pub const fn new(target: CheckTarget, scope: CheckerScope) -> Self {
        Self { target, scope }
    }
}

/// Stable failure produced by one underlying checker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckerFailure {
    /// Stable law key.
    pub law: StableKey,
    /// Stable carrier indices, flattened by the checker adapter.
    pub assignment: Vec<usize>,
    /// Human-readable witness detail.
    pub detail: String,
}

impl CheckerFailure {
    /// Construct one failed checker witness.
    #[must_use]
    pub fn new(
        law: StableKey,
        assignment: impl Into<Vec<usize>>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            law,
            assignment: assignment.into(),
            detail: detail.into(),
        }
    }
}

/// Outcome of an exact scoped checker invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckerOutcome {
    /// The checker found no violations on the declared scope.
    Passed,
    /// The checker found one or more violations.
    Failed(Vec<CheckerFailure>),
}

/// Result returned by an external model's control-side validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedCheckerResult {
    /// Checked mathematical target.
    pub target: CheckTarget,
    /// Exact checked scope.
    pub scope: CheckerScope,
    /// Pass or detailed failure.
    pub outcome: CheckerOutcome,
}

impl ScopedCheckerResult {
    /// Construct a passing scoped result.
    #[must_use]
    pub const fn passed(target: CheckTarget, scope: CheckerScope) -> Self {
        Self {
            target,
            scope,
            outcome: CheckerOutcome::Passed,
        }
    }

    /// Construct a failed scoped result.
    #[must_use]
    pub fn failed(
        target: CheckTarget,
        scope: CheckerScope,
        failures: impl Into<Vec<CheckerFailure>>,
    ) -> Self {
        Self {
            target,
            scope,
            outcome: CheckerOutcome::Failed(failures.into()),
        }
    }
}

/// Complete, unchecked model declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDeclaration {
    /// Stable theory key.
    pub theory_key: StableKey,
    /// Stable model key.
    pub model_key: StableKey,
    /// Overall carrier strategy.
    pub carrier: CarrierStrategy,
    /// Required ordinary-Rust value codec.
    pub codec: ValueCodecDeclaration,
    /// Exposed operations.
    pub operations: Vec<OperationDeclaration>,
    /// Supported and unsupported capabilities.
    pub capabilities: Vec<CapabilityDeclaration>,
    /// Mathematical claims.
    pub claims: ModelClaims,
    /// Exact control-side checks required before readiness.
    pub required_checks: Vec<CheckRequirement>,
}

impl ModelDeclaration {
    /// Construct a minimal unchecked declaration.
    #[must_use]
    pub const fn new(
        theory_key: StableKey,
        model_key: StableKey,
        carrier: CarrierStrategy,
        codec: ValueCodecDeclaration,
    ) -> Self {
        Self {
            theory_key,
            model_key,
            carrier,
            codec,
            operations: Vec::new(),
            capabilities: Vec::new(),
            claims: ModelClaims {
                algebraic: Vec::new(),
                projection: ProjectionClaim::Unsupported,
                lift: LiftClaim::Unsupported,
                preservation: Vec::new(),
            },
            required_checks: Vec::new(),
        }
    }

    /// Replace the operation declarations.
    #[must_use]
    pub fn with_operations(mut self, operations: impl Into<Vec<OperationDeclaration>>) -> Self {
        self.operations = operations.into();
        self
    }

    /// Replace the capability declarations.
    #[must_use]
    pub fn with_capabilities(
        mut self,
        capabilities: impl Into<Vec<CapabilityDeclaration>>,
    ) -> Self {
        self.capabilities = capabilities.into();
        self
    }

    /// Replace the mathematical claims.
    #[must_use]
    pub fn with_claims(mut self, claims: ModelClaims) -> Self {
        self.claims = claims;
        self
    }

    /// Replace the exact control-side validation plan.
    #[must_use]
    pub fn with_required_checks(mut self, checks: impl Into<Vec<CheckRequirement>>) -> Self {
        self.required_checks = checks.into();
        self
    }
}

/// Extensible declaration and validation contract implemented by model owners.
///
/// `run_control_checks` must execute the declaration's exact
/// [`CheckRequirement`] plan. [`certify_model`] rejects missing, extra,
/// mismatched, duplicate, or failed results.
pub trait CategoricalModelRegistration: Send + Sync + 'static {
    /// Ordinary-Rust codec validated before registration readiness.
    type Codec: RegistrationValueCodec;

    /// Produce the owned declaration to validate and cache.
    #[must_use]
    fn declaration(&self) -> ModelDeclaration;

    /// Borrow the declared codec.
    fn value_codec(&self) -> &Self::Codec;

    /// Values and malformed wires used for control-side codec certification.
    #[must_use]
    fn codec_validation_input(
        &self,
    ) -> CodecValidationInput<
        <Self::Codec as RegistrationValueCodec>::Value,
        <Self::Codec as RegistrationValueCodec>::Wire,
    >;

    /// Run all declared checks on a control thread.
    #[must_use]
    fn run_control_checks(&self) -> Vec<ScopedCheckerResult>;
}

/// Stable declaration/certification checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CertificationLaw {
    /// Complete/bounded/sample carrier size is zero.
    EmptyCarrier,
    /// A bounded, sampled, or infinite strategy lacks a description.
    EmptyCarrierDescription,
    /// Codec implementation key differs from its declaration.
    CodecKeyMismatch,
    /// Codec validation has no round-trip values.
    EmptyCodecRoundTrip,
    /// Codec validation has no malformed wire required to be rejected.
    EmptyCodecRejection,
    /// Codec scope count differs from the supplied fixtures.
    CodecScopeMismatch,
    /// Decoding an encoded valid value failed or changed it.
    CodecRoundTripFailed,
    /// Strict decoding accepted a wire declared malformed.
    CodecAcceptedMalformed,
    /// A fixed operation arity is zero.
    InvalidOperationArity,
    /// Operation key occurs more than once.
    DuplicateOperation,
    /// Capability key occurs more than once.
    DuplicateCapability,
    /// Unsupported capability has no reason.
    EmptyUnsupportedReason,
    /// Algebraic claim occurs more than once.
    DuplicateAlgebraicClaim,
    /// Preservation claim occurs more than once.
    DuplicatePreservationClaim,
    /// A lift claim was made without projection.
    LiftRequiresProjection,
    /// A preservation claim was made without a chosen-or-stronger lift.
    PreservationRequiresChosenLift,
    /// Preservation claim names no declared capability.
    UndeclaredCapability,
    /// Preservation was claimed for an unsupported capability.
    UnsupportedCapabilityClaimed,
    /// Required check does not correspond to a declared claim.
    CheckWithoutClaim,
    /// A declared claim has no required checker.
    ClaimWithoutCheck,
    /// Exact target/scope requirement occurs more than once.
    DuplicateRequirement,
    /// Checker scope has no evaluated assignments.
    EmptyCheckerScope,
    /// Returned target/scope has no matching requirement.
    UnexpectedCheckResult,
    /// A required target/scope has no returned result.
    MissingCheckResult,
    /// More than one result was returned for one target/scope.
    DuplicateCheckResult,
    /// Underlying checker reported failure.
    CheckerFailed,
}

impl CertificationLaw {
    /// Stable adapter-facing law name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::EmptyCarrier => "empty_carrier",
            Self::EmptyCarrierDescription => "empty_carrier_description",
            Self::CodecKeyMismatch => "codec_key_mismatch",
            Self::EmptyCodecRoundTrip => "empty_codec_round_trip",
            Self::EmptyCodecRejection => "empty_codec_rejection",
            Self::CodecScopeMismatch => "codec_scope_mismatch",
            Self::CodecRoundTripFailed => "codec_round_trip_failed",
            Self::CodecAcceptedMalformed => "codec_accepted_malformed",
            Self::InvalidOperationArity => "invalid_operation_arity",
            Self::DuplicateOperation => "duplicate_operation",
            Self::DuplicateCapability => "duplicate_capability",
            Self::EmptyUnsupportedReason => "empty_unsupported_reason",
            Self::DuplicateAlgebraicClaim => "duplicate_algebraic_claim",
            Self::DuplicatePreservationClaim => "duplicate_preservation_claim",
            Self::LiftRequiresProjection => "lift_requires_projection",
            Self::PreservationRequiresChosenLift => "preservation_requires_chosen_lift",
            Self::UndeclaredCapability => "undeclared_capability",
            Self::UnsupportedCapabilityClaimed => "unsupported_capability_claimed",
            Self::CheckWithoutClaim => "check_without_claim",
            Self::ClaimWithoutCheck => "claim_without_check",
            Self::DuplicateRequirement => "duplicate_requirement",
            Self::EmptyCheckerScope => "empty_checker_scope",
            Self::UnexpectedCheckResult => "unexpected_check_result",
            Self::MissingCheckResult => "missing_check_result",
            Self::DuplicateCheckResult => "duplicate_check_result",
            Self::CheckerFailed => "checker_failed",
        }
    }
}

/// One stable certification diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificationDiagnostic {
    /// Violated certification law.
    pub law: CertificationLaw,
    /// Related declaration/check key, when applicable.
    pub key: Option<StableKey>,
    /// Related checker target, when applicable.
    pub target: Option<CheckTarget>,
    /// Related checker scope, when applicable.
    pub scope: Option<StableKey>,
    /// Human-readable detail.
    pub detail: String,
}

impl fmt::Display for CertificationDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.law.name(), self.detail)
    }
}

/// Failed declaration certification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificationFailure {
    diagnostics: Vec<CertificationDiagnostic>,
}

impl CertificationFailure {
    /// All declaration and checker failures.
    #[must_use]
    pub fn diagnostics(&self) -> &[CertificationDiagnostic] {
        &self.diagnostics
    }
}

impl fmt::Display for CertificationFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "model certification failed with {} diagnostic(s)",
            self.diagnostics.len()
        )
    }
}

impl Error for CertificationFailure {}

/// Coverage carried by a successful certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertificationCoverage {
    /// Model and every required checker used complete finite carriers.
    ExhaustiveCompleteFinite,
    /// At least one declared carrier or checker scope is non-exhaustive.
    NonExhaustive,
}

/// Readiness state available to a later registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertificationReadiness {
    /// Control-side certification is complete and exhaustive.
    ControlCertifiedExhaustive,
    /// Control-side certification is complete but explicitly non-exhaustive.
    ControlCertifiedNonExhaustive,
}

/// Cached evidence that the declared value codec passed control-side checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecCertification {
    /// Certified codec key.
    pub key: StableKey,
    /// Exact checked scope.
    pub scope: CheckerScope,
    /// Number of successful value round trips.
    pub round_trip_values: usize,
    /// Number of malformed wires successfully rejected.
    pub rejected_wires: usize,
}

/// Successfully certified model declaration.
///
/// The fields and constructor are private. Create this value only with
/// [`certify_model`], cache it during control-side preparation, then hand it to
/// a consumer accepting [`RegistryReadyModel`].
pub struct CertifiedModelDeclaration<R> {
    registration: R,
    declaration: ModelDeclaration,
    results: Vec<ScopedCheckerResult>,
    codec: CodecCertification,
    coverage: CertificationCoverage,
}

impl<R> CertifiedModelDeclaration<R> {
    /// Certified declaration.
    #[must_use]
    pub const fn declaration(&self) -> &ModelDeclaration {
        &self.declaration
    }

    /// Passing scoped checker results cached at certification time.
    #[must_use]
    pub fn results(&self) -> &[ScopedCheckerResult] {
        &self.results
    }

    /// Cached successful value-codec certification.
    #[must_use]
    pub const fn codec_certification(&self) -> &CodecCertification {
        &self.codec
    }

    /// Exhaustive or explicitly non-exhaustive coverage.
    #[must_use]
    pub const fn coverage(&self) -> CertificationCoverage {
        self.coverage
    }

    /// Control-side readiness marker.
    #[must_use]
    pub const fn readiness(&self) -> CertificationReadiness {
        match self.coverage {
            CertificationCoverage::ExhaustiveCompleteFinite => {
                CertificationReadiness::ControlCertifiedExhaustive
            }
            CertificationCoverage::NonExhaustive => {
                CertificationReadiness::ControlCertifiedNonExhaustive
            }
        }
    }

    /// Borrow the external registration implementation.
    #[must_use]
    pub const fn registration(&self) -> &R {
        &self.registration
    }

    /// Consume the certificate and recover the external implementation.
    #[must_use]
    pub fn into_registration(self) -> R {
        self.registration
    }
}

mod sealed {
    pub trait Sealed {}
}

impl<R: Send + Sync> sealed::Sealed for CertifiedModelDeclaration<R> {}

/// Sealed readiness contract for a future package/model registry.
///
/// Unchecked [`ModelDeclaration`] and arbitrary external types cannot
/// implement this trait. Only [`CertifiedModelDeclaration`] can cross this
/// boundary.
pub trait RegistryReadyModel: sealed::Sealed + Send + Sync {
    /// Certified declaration.
    fn certified_declaration(&self) -> &ModelDeclaration;

    /// Cached passing checker results.
    fn certified_results(&self) -> &[ScopedCheckerResult];

    /// Cached successful value-codec certification.
    fn certified_codec(&self) -> &CodecCertification;

    /// Control-side certification readiness.
    fn certification_readiness(&self) -> CertificationReadiness;
}

impl<R: Send + Sync> RegistryReadyModel for CertifiedModelDeclaration<R> {
    fn certified_declaration(&self) -> &ModelDeclaration {
        self.declaration()
    }

    fn certified_results(&self) -> &[ScopedCheckerResult] {
        self.results()
    }

    fn certified_codec(&self) -> &CodecCertification {
        self.codec_certification()
    }

    fn certification_readiness(&self) -> CertificationReadiness {
        self.readiness()
    }
}

/// Run control-side checks and certify an external model declaration.
///
/// # Errors
///
/// Returns all declaration inconsistencies, plan/result mismatches, and
/// underlying checker failures. No partially certified value is returned.
pub fn certify_model<R>(
    registration: R,
) -> Result<CertifiedModelDeclaration<R>, CertificationFailure>
where
    R: CategoricalModelRegistration,
{
    let declaration = registration.declaration();
    let results = registration.run_control_checks();
    let codec_input = registration.codec_validation_input();
    let (codec, mut codec_diagnostics) =
        validate_codec(&declaration.codec, registration.value_codec(), &codec_input);
    let mut diagnostics = validate(&declaration, &results);
    diagnostics.append(&mut codec_diagnostics);
    if !diagnostics.is_empty() {
        return Err(CertificationFailure { diagnostics });
    }
    let exhaustive = declaration.carrier.is_exhaustive()
        && declaration.codec.scope.carrier.is_exhaustive()
        && declaration
            .required_checks
            .iter()
            .all(|requirement| requirement.scope.carrier.is_exhaustive());
    Ok(CertifiedModelDeclaration {
        registration,
        declaration,
        results,
        codec: codec.expect("codec validation succeeded without diagnostics"),
        coverage: if exhaustive {
            CertificationCoverage::ExhaustiveCompleteFinite
        } else {
            CertificationCoverage::NonExhaustive
        },
    })
}

fn validate_codec<C>(
    declaration: &ValueCodecDeclaration,
    codec: &C,
    input: &CodecValidationInput<C::Value, C::Wire>,
) -> (Option<CodecCertification>, Vec<CertificationDiagnostic>)
where
    C: RegistrationValueCodec,
{
    let mut diagnostics = Vec::new();
    validate_carrier(
        &declaration.scope.carrier,
        Some(&declaration.scope.key),
        &mut diagnostics,
    );
    let implementation_key = codec.key();
    if implementation_key != declaration.key {
        diagnostics.push(diagnostic(
            CertificationLaw::CodecKeyMismatch,
            Some(implementation_key.clone()),
            None,
            Some(declaration.scope.key.clone()),
            format!(
                "codec implementation `{implementation_key}` != declaration `{}`",
                declaration.key
            ),
        ));
    }
    if input.round_trip_values.is_empty() {
        diagnostics.push(diagnostic(
            CertificationLaw::EmptyCodecRoundTrip,
            Some(declaration.key.clone()),
            None,
            Some(declaration.scope.key.clone()),
            "codec validation supplies no valid values".to_owned(),
        ));
    }
    if input.rejected_wires.is_empty() {
        diagnostics.push(diagnostic(
            CertificationLaw::EmptyCodecRejection,
            Some(declaration.key.clone()),
            None,
            Some(declaration.scope.key.clone()),
            "codec validation supplies no malformed wires to reject".to_owned(),
        ));
    }
    let expected_assignments = input.round_trip_values.len() + input.rejected_wires.len();
    if declaration.scope.checked_assignments != expected_assignments {
        diagnostics.push(diagnostic(
            CertificationLaw::CodecScopeMismatch,
            Some(declaration.key.clone()),
            None,
            Some(declaration.scope.key.clone()),
            format!(
                "declared {} codec assignments != {} supplied fixtures",
                declaration.scope.checked_assignments, expected_assignments
            ),
        ));
    }

    for (index, value) in input.round_trip_values.iter().enumerate() {
        let wire = codec.encode(value);
        match codec.decode(&wire) {
            Ok(decoded) if decoded == *value => {}
            Ok(decoded) => diagnostics.push(diagnostic(
                CertificationLaw::CodecRoundTripFailed,
                Some(declaration.key.clone()),
                None,
                Some(declaration.scope.key.clone()),
                format!("round-trip value {index} decoded as {decoded:?}, expected {value:?}"),
            )),
            Err(error) => diagnostics.push(diagnostic(
                CertificationLaw::CodecRoundTripFailed,
                Some(error.key),
                None,
                Some(declaration.scope.key.clone()),
                format!("round-trip value {index} was rejected: {}", error.detail),
            )),
        }
    }
    for (index, wire) in input.rejected_wires.iter().enumerate() {
        if let Ok(value) = codec.decode(wire) {
            diagnostics.push(diagnostic(
                CertificationLaw::CodecAcceptedMalformed,
                Some(declaration.key.clone()),
                None,
                Some(declaration.scope.key.clone()),
                format!("malformed wire {index} decoded as {value:?}"),
            ));
        }
    }

    let certification = diagnostics.is_empty().then(|| CodecCertification {
        key: declaration.key.clone(),
        scope: declaration.scope.clone(),
        round_trip_values: input.round_trip_values.len(),
        rejected_wires: input.rejected_wires.len(),
    });
    (certification, diagnostics)
}

fn validate(
    declaration: &ModelDeclaration,
    results: &[ScopedCheckerResult],
) -> Vec<CertificationDiagnostic> {
    let mut diagnostics = Vec::new();
    validate_carrier(&declaration.carrier, None, &mut diagnostics);
    validate_operations(&declaration.operations, &mut diagnostics);
    let capabilities = validate_capabilities(&declaration.capabilities, &mut diagnostics);
    validate_claims(declaration, &capabilities, &mut diagnostics);
    validate_plan(declaration, results, &mut diagnostics);
    diagnostics
}

fn validate_carrier(
    carrier: &CarrierStrategy,
    scope: Option<&StableKey>,
    diagnostics: &mut Vec<CertificationDiagnostic>,
) {
    let (size, description) = match carrier {
        CarrierStrategy::CompleteFinite { values } => (Some(*values), None),
        CarrierStrategy::Bounded {
            description,
            values,
        } => (Some(*values), Some(description)),
        CarrierStrategy::Sampled {
            description,
            samples,
        } => (Some(*samples), Some(description)),
        CarrierStrategy::Infinite { description } => (None, Some(description)),
    };
    if size == Some(0) {
        diagnostics.push(diagnostic(
            CertificationLaw::EmptyCarrier,
            None,
            None,
            scope.cloned(),
            format!("{} carrier has no values", carrier.name()),
        ));
    }
    if description.is_some_and(|text| text.trim().is_empty()) {
        diagnostics.push(diagnostic(
            CertificationLaw::EmptyCarrierDescription,
            None,
            None,
            scope.cloned(),
            format!("{} carrier has no description", carrier.name()),
        ));
    }
}

fn validate_operations(
    operations: &[OperationDeclaration],
    diagnostics: &mut Vec<CertificationDiagnostic>,
) {
    let mut seen = BTreeSet::new();
    for operation in operations {
        if operation.arity == OperationArity::Fixed(0) {
            diagnostics.push(diagnostic(
                CertificationLaw::InvalidOperationArity,
                Some(operation.key.clone()),
                None,
                None,
                "use Nullary rather than Fixed(0)".to_owned(),
            ));
        }
        if !seen.insert(operation.key.clone()) {
            diagnostics.push(diagnostic(
                CertificationLaw::DuplicateOperation,
                Some(operation.key.clone()),
                None,
                None,
                format!("operation `{}` is declared more than once", operation.key),
            ));
        }
    }
}

fn validate_capabilities(
    capabilities: &[CapabilityDeclaration],
    diagnostics: &mut Vec<CertificationDiagnostic>,
) -> BTreeMap<StableKey, DeclaredAvailability> {
    let mut by_key = BTreeMap::new();
    for capability in capabilities {
        if let DeclaredAvailability::Unsupported { reason } = &capability.availability
            && reason.trim().is_empty()
        {
            diagnostics.push(diagnostic(
                CertificationLaw::EmptyUnsupportedReason,
                Some(capability.key.clone()),
                None,
                None,
                format!(
                    "unsupported capability `{}` has no explanation",
                    capability.key
                ),
            ));
        }
        if by_key
            .insert(capability.key.clone(), capability.availability.clone())
            .is_some()
        {
            diagnostics.push(diagnostic(
                CertificationLaw::DuplicateCapability,
                Some(capability.key.clone()),
                None,
                None,
                format!("capability `{}` is declared more than once", capability.key),
            ));
        }
    }
    by_key
}

fn validate_claims(
    declaration: &ModelDeclaration,
    capabilities: &BTreeMap<StableKey, DeclaredAvailability>,
    diagnostics: &mut Vec<CertificationDiagnostic>,
) {
    report_duplicates(
        &declaration.claims.algebraic,
        CertificationLaw::DuplicateAlgebraicClaim,
        "algebraic claim",
        diagnostics,
    );
    report_duplicates(
        &declaration.claims.preservation,
        CertificationLaw::DuplicatePreservationClaim,
        "preservation claim",
        diagnostics,
    );
    if declaration.claims.lift != LiftClaim::Unsupported
        && declaration.claims.projection != ProjectionClaim::Functor
    {
        diagnostics.push(diagnostic(
            CertificationLaw::LiftRequiresProjection,
            None,
            None,
            None,
            "an admissible-lift claim requires a projection-functor claim".to_owned(),
        ));
    }
    if !declaration.claims.preservation.is_empty()
        && !declaration.claims.lift.supports_preservation()
    {
        diagnostics.push(diagnostic(
            CertificationLaw::PreservationRequiresChosenLift,
            None,
            None,
            None,
            "realization preservation requires a chosen-or-cocartesian lift claim".to_owned(),
        ));
    }
    for key in &declaration.claims.preservation {
        match capabilities.get(key) {
            None => diagnostics.push(diagnostic(
                CertificationLaw::UndeclaredCapability,
                Some(key.clone()),
                Some(CheckTarget::Preservation(key.clone())),
                None,
                format!("preservation capability `{key}` is not declared"),
            )),
            Some(DeclaredAvailability::Unsupported { .. }) => diagnostics.push(diagnostic(
                CertificationLaw::UnsupportedCapabilityClaimed,
                Some(key.clone()),
                Some(CheckTarget::Preservation(key.clone())),
                None,
                format!("unsupported capability `{key}` cannot make a preservation claim"),
            )),
            Some(DeclaredAvailability::Supported) => {}
        }
    }
}

fn validate_plan(
    declaration: &ModelDeclaration,
    results: &[ScopedCheckerResult],
    diagnostics: &mut Vec<CertificationDiagnostic>,
) {
    let claimed_targets = claimed_targets(&declaration.claims);
    let mut requirements = BTreeMap::<(CheckTarget, StableKey), usize>::new();
    for requirement in &declaration.required_checks {
        validate_carrier(
            &requirement.scope.carrier,
            Some(&requirement.scope.key),
            diagnostics,
        );
        if requirement.scope.checked_assignments == 0 {
            diagnostics.push(diagnostic(
                CertificationLaw::EmptyCheckerScope,
                None,
                Some(requirement.target.clone()),
                Some(requirement.scope.key.clone()),
                "checker scope evaluated no assignments".to_owned(),
            ));
        }
        if !claimed_targets.contains(&requirement.target) {
            diagnostics.push(diagnostic(
                CertificationLaw::CheckWithoutClaim,
                None,
                Some(requirement.target.clone()),
                Some(requirement.scope.key.clone()),
                format!(
                    "required check `{}` has no matching claim",
                    requirement.target
                ),
            ));
        }
        let count = requirements
            .entry((requirement.target.clone(), requirement.scope.key.clone()))
            .or_default();
        *count += 1;
        if *count > 1 {
            diagnostics.push(diagnostic(
                CertificationLaw::DuplicateRequirement,
                None,
                Some(requirement.target.clone()),
                Some(requirement.scope.key.clone()),
                "target/scope requirement occurs more than once".to_owned(),
            ));
        }
    }

    for target in &claimed_targets {
        if !declaration
            .required_checks
            .iter()
            .any(|requirement| requirement.target == *target)
        {
            diagnostics.push(diagnostic(
                CertificationLaw::ClaimWithoutCheck,
                target_key(target),
                Some(target.clone()),
                None,
                format!("claim `{target}` has no required checker"),
            ));
        }
    }

    let mut returned = BTreeMap::<(CheckTarget, StableKey), usize>::new();
    for result in results {
        let identity = (result.target.clone(), result.scope.key.clone());
        let matching = declaration.required_checks.iter().find(|requirement| {
            requirement.target == result.target && requirement.scope.key == result.scope.key
        });
        if matching.is_none_or(|requirement| requirement.scope != result.scope) {
            diagnostics.push(diagnostic(
                CertificationLaw::UnexpectedCheckResult,
                None,
                Some(result.target.clone()),
                Some(result.scope.key.clone()),
                "returned target/scope does not exactly match the validation plan".to_owned(),
            ));
        }
        let count = returned.entry(identity).or_default();
        *count += 1;
        if *count > 1 {
            diagnostics.push(diagnostic(
                CertificationLaw::DuplicateCheckResult,
                None,
                Some(result.target.clone()),
                Some(result.scope.key.clone()),
                "target/scope returned more than once".to_owned(),
            ));
        }
        match &result.outcome {
            CheckerOutcome::Passed => {}
            CheckerOutcome::Failed(failures) if failures.is_empty() => {
                diagnostics.push(diagnostic(
                    CertificationLaw::CheckerFailed,
                    None,
                    Some(result.target.clone()),
                    Some(result.scope.key.clone()),
                    "checker reported failure without a witness".to_owned(),
                ));
            }
            CheckerOutcome::Failed(failures) => {
                for failure in failures {
                    diagnostics.push(diagnostic(
                        CertificationLaw::CheckerFailed,
                        Some(failure.law.clone()),
                        Some(result.target.clone()),
                        Some(result.scope.key.clone()),
                        format!(
                            "{} at assignment {:?}: {}",
                            failure.law, failure.assignment, failure.detail
                        ),
                    ));
                }
            }
        }
    }
    for requirement in &declaration.required_checks {
        let identity = (requirement.target.clone(), requirement.scope.key.clone());
        if returned.get(&identity).copied().unwrap_or(0) == 0 {
            diagnostics.push(diagnostic(
                CertificationLaw::MissingCheckResult,
                None,
                Some(requirement.target.clone()),
                Some(requirement.scope.key.clone()),
                "required target/scope returned no result".to_owned(),
            ));
        }
    }
}

fn claimed_targets(claims: &ModelClaims) -> BTreeSet<CheckTarget> {
    let mut targets = claims
        .algebraic
        .iter()
        .cloned()
        .map(CheckTarget::Algebraic)
        .collect::<BTreeSet<_>>();
    if claims.projection == ProjectionClaim::Functor {
        targets.insert(CheckTarget::ProjectionFunctor);
    }
    if let Some(level) = claims.lift.check_level() {
        targets.insert(CheckTarget::Lift(level));
    }
    targets.extend(
        claims
            .preservation
            .iter()
            .cloned()
            .map(CheckTarget::Preservation),
    );
    targets
}

fn report_duplicates(
    keys: &[StableKey],
    law: CertificationLaw,
    noun: &str,
    diagnostics: &mut Vec<CertificationDiagnostic>,
) {
    let mut seen = BTreeSet::new();
    for key in keys {
        if !seen.insert(key.clone()) {
            diagnostics.push(diagnostic(
                law,
                Some(key.clone()),
                None,
                None,
                format!("{noun} `{key}` occurs more than once"),
            ));
        }
    }
}

fn target_key(target: &CheckTarget) -> Option<StableKey> {
    match target {
        CheckTarget::Algebraic(key) | CheckTarget::Preservation(key) => Some(key.clone()),
        CheckTarget::ProjectionFunctor | CheckTarget::Lift(_) => None,
    }
}

fn diagnostic(
    law: CertificationLaw,
    key: Option<StableKey>,
    target: Option<CheckTarget>,
    scope: Option<StableKey>,
    detail: String,
) -> CertificationDiagnostic {
    CertificationDiagnostic {
        law,
        key,
        target,
        scope,
        detail,
    }
}
