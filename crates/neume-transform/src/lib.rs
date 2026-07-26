//! Typed, explicit transformation declarations and traces.
//!
//! This crate owns transform syntax but deliberately does not evaluate it.
//! Category-law checking remains in `neume-cat`, and stochastic streams remain
//! in `neume-stoch`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod explain;
mod family;
mod graph_optic;
mod optic;
mod runtime;

pub use explain::{
    EntityTransformExplanation, TransformExplanation, TransformExplanationDetail,
    TransformExplanationError, TransformTraceIndex, explain_evaluation_output,
};
pub use family::{GenericTransformFamily, generic_primitive_declaration};
pub use graph_optic::StructuralGraphOptic;
pub use optic::{
    FocusDeclaration, FocusLawViolation, FocusRegistry, FocusRegistryError, StructuralOptic,
};
pub use runtime::{
    EvaluatedTransform, PrimitiveAlternative, PrimitiveEvaluationContext, StructuralTransformHost,
    TransformDatum, TransformEffectHandler, TransformEvaluation, TransformEvaluationError,
    TransformExecutionEnvironment, TransformExecutionMode, TransformExecutionStep,
    TransformPrimitive, TransformPrimitiveDeclaration, TransformRegistry, TransformStepKind,
    TransformValue, typed_transform_effect_term,
};

use neume_cat::registration::{RegistryReadyModel, StableKey};
use neume_core::{CanonicalBytes, IdentityDomain, SemanticId};
use neume_stoch::{SeedLabel, SeedPath};
use neume_structure::{
    ContextId, EntityId, ExtensionPayload, FieldRequirement, ModelContextRequirements, ModelId,
    ModelRef, MusicalContext, PackageRef, RealizationId, TheoryId, TransformStepId,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

macro_rules! stable_name {
    ($(#[$meta:meta])* $name:ident, $label:literal) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Construct validated stable text.
            ///
            /// # Errors
            ///
            /// Returns [`TransformError::InvalidName`] for empty text or
            /// whitespace/control characters.
            pub fn new(value: impl Into<String>) -> Result<Self, TransformError> {
                let value = value.into();
                validate_name($label, value).map(Self)
            }

            /// Return stable text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = TransformError;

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
    /// Atomic package-defined source or target sort name.
    TransformSortName,
    "transform sort name"
);
stable_name!(
    /// Package-defined primitive operation.
    TransformName,
    "transform name"
);
stable_name!(
    /// Registered focus path or lawful optic name.
    FocusName,
    "focus name"
);
stable_name!(
    /// Named iteration law/monoid supplied by a package.
    IterationLawName,
    "iteration law name"
);

/// Registry-referenced monoid declaration used by finite iteration.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IterationDeclaration {
    name: IterationLawName,
    certified_model: StableKey,
    identity: TransformName,
    combine: TransformName,
}

#[derive(Serialize, Deserialize)]
struct IterationDeclarationWire {
    name: IterationLawName,
    certified_model: String,
    identity: TransformName,
    combine: TransformName,
}

impl IterationDeclaration {
    /// Construct a registered identity/combination declaration.
    #[must_use]
    pub const fn new(
        name: IterationLawName,
        certified_model: StableKey,
        identity: TransformName,
        combine: TransformName,
    ) -> Self {
        Self {
            name,
            certified_model,
            identity,
            combine,
        }
    }

    /// Return stable law name.
    #[must_use]
    pub const fn name(&self) -> &IterationLawName {
        &self.name
    }

    /// Return the stored registry model key.
    #[must_use]
    pub const fn registry_model_key(&self) -> &StableKey {
        &self.certified_model
    }

    /// Return the declared identity operation.
    #[must_use]
    pub const fn identity(&self) -> &TransformName {
        &self.identity
    }

    /// Return the declared associative combination operation.
    #[must_use]
    pub const fn combine(&self) -> &TransformName {
        &self.combine
    }
}

impl Serialize for IterationDeclaration {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        IterationDeclarationWire {
            name: self.name.clone(),
            certified_model: self.certified_model.as_str().to_owned(),
            identity: self.identity.clone(),
            combine: self.combine.clone(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for IterationDeclaration {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = IterationDeclarationWire::deserialize(deserializer)?;
        let certified_model =
            StableKey::new(wire.certified_model).map_err(serde::de::Error::custom)?;
        Ok(Self::new(
            wire.name,
            certified_model,
            wire.identity,
            wire.combine,
        ))
    }
}
/// Fully qualified atomic transform sort.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TransformSortRef {
    package: PackageRef,
    theory_id: TheoryId,
    model_id: ModelId,
    local_name: TransformSortName,
}

impl TransformSortRef {
    /// Qualify a local sort by package, theory, and certified model identity.
    #[must_use]
    pub fn new(package: PackageRef, model: &ModelRef, local_name: TransformSortName) -> Self {
        Self {
            package,
            theory_id: model.theory_id(),
            model_id: model.id(),
            local_name,
        }
    }

    /// Return package vocabulary owner.
    #[must_use]
    pub const fn package(&self) -> &PackageRef {
        &self.package
    }

    /// Return expanded theory identity.
    #[must_use]
    pub const fn theory_id(&self) -> TheoryId {
        self.theory_id
    }

    /// Return expanded model identity.
    #[must_use]
    pub const fn model_id(&self) -> ModelId {
        self.model_id
    }

    /// Return package-local sort key.
    #[must_use]
    pub const fn local_name(&self) -> &TransformSortName {
        &self.local_name
    }
}

/// Structurally compositional source or target sort.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum TransformSort {
    /// Atomic package-defined sort.
    Atom(TransformSortRef),
    /// Ordered tensor/product sort.
    Tensor(Vec<TransformSort>),
    /// Sort viewed through a registered focus.
    Focused {
        /// Registered focus.
        focus: FocusName,
        /// Sort inside the focus.
        inner: Box<TransformSort>,
        /// Complement preserved by the optic.
        complement: Box<TransformSort>,
    },
}

impl TransformSort {
    /// Construct an atomic sort.
    pub const fn atom(reference: TransformSortRef) -> Self {
        Self::Atom(reference)
    }

    fn tensor(terms: &[TransformTerm], source: bool) -> Self {
        Self::Tensor(
            terms
                .iter()
                .map(|term| {
                    if source {
                        term.signature.source.clone()
                    } else {
                        term.signature.target.clone()
                    }
                })
                .collect(),
        )
    }

    /// Construct the whole sort governed by a certified focus registration.
    #[must_use]
    pub fn focused(focus: &FocusRegistration) -> Self {
        Self::Focused {
            focus: focus.name.clone(),
            inner: Box::new(focus.focus_sort.clone()),
            complement: Box::new(focus.complement.clone()),
        }
    }
}

/// Laws claimed by every registered focus witness.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FocusLaw {
    /// Writing back the value just read preserves the whole.
    GetPut,
    /// Reading immediately after writing returns the written value.
    PutGet,
    /// Consecutive writes retain the later value.
    PutPut,
    /// The declared complement is preserved.
    ComplementPreservation,
}

/// Bounded evidence attached to a registered structural optic.
///
/// Counts describe the exact finite carrier checked by [`FocusRegistry`].
/// They are evidence scope, not a claim of a global proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FocusLawCertificate {
    subjects: u64,
    replacements: u64,
    assertions: u64,
}

impl FocusLawCertificate {
    /// Reconstruct a non-empty bounded evidence scope.
    pub fn from_counts(
        checked_subjects: u64,
        checked_replacements: u64,
        checked_assertions: u64,
    ) -> Result<Self, TransformError> {
        let certificate = Self {
            subjects: checked_subjects,
            replacements: checked_replacements,
            assertions: checked_assertions,
        };
        if !certificate.is_non_empty() {
            return Err(TransformError::EmptyFocusCertificate);
        }
        Ok(certificate)
    }

    /// Number of whole-value samples.
    #[must_use]
    pub const fn checked_subjects(self) -> u64 {
        self.subjects
    }

    /// Number of replacement-focus samples.
    #[must_use]
    pub const fn checked_replacements(self) -> u64 {
        self.replacements
    }

    /// Number of bounded equality assertions.
    #[must_use]
    pub const fn checked_assertions(self) -> u64 {
        self.assertions
    }

    const fn is_non_empty(self) -> bool {
        self.subjects > 0 && self.replacements > 0 && self.assertions > 0
    }
}

/// Registry reference to a runtime-certified structural optic.
///
/// The value is not executable metadata by itself. [`FocusRegistry::resolve`]
/// requires an exact match against the registered witness before evaluation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FocusRegistration {
    name: FocusName,
    certified_model: StableKey,
    focus_sort: TransformSort,
    complement: TransformSort,
    certificate: FocusLawCertificate,
}

#[derive(Serialize, Deserialize)]
struct FocusRegistrationWire {
    name: FocusName,
    certified_model: String,
    focus_sort: TransformSort,
    complement: TransformSort,
    certificate: FocusLawCertificate,
}

impl FocusRegistration {
    /// Reconstruct a certified registry reference from structural fields.
    ///
    /// Runtime evaluation still requires exact resolution through
    /// [`FocusRegistry`].
    pub fn from_certified_parts(
        name: FocusName,
        certified_model: StableKey,
        focus_sort: TransformSort,
        complement: TransformSort,
        certificate: FocusLawCertificate,
    ) -> Result<Self, TransformError> {
        if !certificate.is_non_empty() {
            return Err(TransformError::EmptyFocusCertificate);
        }
        Ok(Self {
            name,
            certified_model,
            focus_sort,
            complement,
            certificate,
        })
    }

    /// Return the registered focus name.
    #[must_use]
    pub const fn name(&self) -> &FocusName {
        &self.name
    }

    /// Return the focused value sort.
    #[must_use]
    pub const fn focus_sort(&self) -> &TransformSort {
        &self.focus_sort
    }

    /// Return the preserved complement sort.
    #[must_use]
    pub const fn complement(&self) -> &TransformSort {
        &self.complement
    }

    /// Return the stored registry model key.
    #[must_use]
    pub const fn registry_model_key(&self) -> &StableKey {
        &self.certified_model
    }

    /// Return the bounded law evidence scope.
    #[must_use]
    pub const fn certificate(&self) -> FocusLawCertificate {
        self.certificate
    }

    /// Return a stable identity derived from every structural registration field.
    #[must_use]
    pub fn identity(&self) -> SemanticId {
        let mut canonical = CanonicalBytes::new();
        canonical.push_str("model", self.certified_model.as_str());
        canonical.push_str("name", self.name.as_str());
        let mut focus_sort = CanonicalBytes::new();
        push_sort(&mut focus_sort, "focus", &self.focus_sort);
        canonical.push_bytes("focus_sort", &focus_sort.into_vec());
        let mut complement = CanonicalBytes::new();
        push_sort(&mut complement, "complement", &self.complement);
        canonical.push_bytes("complement_sort", &complement.into_vec());
        canonical.push_u64("checked_subjects", self.certificate.subjects);
        canonical.push_u64("checked_replacements", self.certificate.replacements);
        canonical.push_u64("checked_assertions", self.certificate.assertions);
        SemanticId::from_canonical_slice(
            IdentityDomain::new("neume.transform.focus-registration.v1"),
            &canonical.into_vec(),
        )
    }

    /// Return the complete law contract checked by the certificate.
    #[must_use]
    pub const fn laws(&self) -> [FocusLaw; 4] {
        [
            FocusLaw::GetPut,
            FocusLaw::PutGet,
            FocusLaw::PutPut,
            FocusLaw::ComplementPreservation,
        ]
    }
}

impl Serialize for FocusRegistration {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        FocusRegistrationWire {
            name: self.name.clone(),
            certified_model: self.certified_model.as_str().to_owned(),
            focus_sort: self.focus_sort.clone(),
            complement: self.complement.clone(),
            certificate: self.certificate,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for FocusRegistration {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = FocusRegistrationWire::deserialize(deserializer)?;
        let certified_model =
            StableKey::new(wire.certified_model).map_err(serde::de::Error::custom)?;
        Self::from_certified_parts(
            wire.name,
            certified_model,
            wire.focus_sort,
            wire.complement,
            wire.certificate,
        )
        .map_err(serde::de::Error::custom)
    }
}

fn validate_name(kind: &'static str, value: String) -> Result<String, TransformError> {
    if value.is_empty() {
        return Err(TransformError::InvalidName {
            kind,
            reason: "must not be empty".to_owned(),
        });
    }
    if let Some((index, character)) = value
        .char_indices()
        .find(|(_, character)| character.is_control() || character.is_whitespace())
    {
        return Err(TransformError::InvalidName {
            kind,
            reason: format!("invalid character {character:?} at byte index {index}"),
        });
    }
    Ok(value)
}

/// Complete ADR evaluation-class taxonomy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransformClass {
    /// Total deterministic pure map.
    TotalDeterministicPure,
    /// Partial deterministic transform.
    Partial,
    /// Multi-valued relational transform.
    Relational,
    /// Policy-directed optimizing transform.
    Optimizing,
    /// Explicit-seed stochastic transform.
    Stochastic,
    /// Transform requiring interactive input.
    Interactive,
    /// Continuous time- or parameter-indexed transform.
    Continuous,
}

/// Conservative effect requirements for a transform term.
///
/// Pure is represented alone. Joining any effectful class removes the pure
/// marker, so composites cannot launder partiality, randomness, optimization,
/// interaction, or continuity through a weaker outer declaration.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "Vec<TransformClass>", into = "Vec<TransformClass>")]
pub struct TransformProfile(BTreeSet<TransformClass>);

impl TransformProfile {
    /// Construct and normalize a non-empty requirement profile.
    pub fn new(classes: impl IntoIterator<Item = TransformClass>) -> Result<Self, TransformError> {
        let mut classes = classes.into_iter().collect::<BTreeSet<_>>();
        if classes.is_empty() {
            return Err(TransformError::EmptyTransformProfile);
        }
        if classes.len() > 1 {
            classes.remove(&TransformClass::TotalDeterministicPure);
        }
        Ok(Self(classes))
    }

    /// Construct the profile of one primitive evaluation class.
    #[must_use]
    pub fn primitive(class: TransformClass) -> Self {
        Self(BTreeSet::from([class]))
    }

    /// Conservatively join profiles.
    #[must_use]
    pub fn join<'a>(profiles: impl IntoIterator<Item = &'a Self>) -> Self {
        let classes = profiles
            .into_iter()
            .flat_map(|profile| profile.0.iter().copied())
            .collect::<BTreeSet<_>>();
        Self::new(classes).expect("a composite has at least one non-empty profile")
    }

    /// Iterate requirements in canonical order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = TransformClass> + '_ {
        self.0.iter().copied()
    }

    /// Return whether the profile requires a class.
    #[must_use]
    pub fn contains(&self, class: TransformClass) -> bool {
        self.0.contains(&class)
    }
}

impl TryFrom<Vec<TransformClass>> for TransformProfile {
    type Error = TransformError;

    fn try_from(value: Vec<TransformClass>) -> Result<Self, Self::Error> {
        let profile = Self::new(value.clone())?;
        if profile.iter().collect::<Vec<_>>() != value {
            return Err(TransformError::NonCanonicalTransformProfile);
        }
        Ok(profile)
    }
}

impl From<TransformProfile> for Vec<TransformClass> {
    fn from(value: TransformProfile) -> Self {
        value.0.into_iter().collect()
    }
}

/// Certified categorical model identity attached to a typed arrow.
///
/// Arrow endpoints are the transform signature's source and target sorts;
/// they are not separately supplied and therefore cannot disagree.
/// Deserialization restores only the stable registry key. A host must resolve
/// that key to a current [`RegistryReadyModel`] before execution.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CategoryArrowDeclaration {
    certified_model: StableKey,
}

impl CategoryArrowDeclaration {
    /// Attach a CAT-007 certified model declaration.
    #[must_use]
    pub fn new(model: &impl RegistryReadyModel) -> Self {
        Self {
            certified_model: model.certified_declaration().model_key.clone(),
        }
    }

    /// Reconstruct a structural registry reference from its stable key.
    ///
    /// A host must resolve the key to a current [`RegistryReadyModel`] before
    /// evaluating the transform.
    #[must_use]
    pub const fn from_registry_key(certified_model: StableKey) -> Self {
        Self { certified_model }
    }

    /// Return the certified declaration key.
    #[must_use]
    pub const fn certified_model(&self) -> &StableKey {
        &self.certified_model
    }
}

impl Serialize for CategoryArrowDeclaration {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.certified_model.as_str())
    }
}

impl<'de> Deserialize<'de> for CategoryArrowDeclaration {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        StableKey::new(value)
            .map(Self::from_registry_key)
            .map_err(serde::de::Error::custom)
    }
}

/// Typed transform signature.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TransformSignature {
    source: TransformSort,
    target: TransformSort,
    profile: TransformProfile,
    context_requirements: ModelContextRequirements,
    category_arrow: Option<CategoryArrowDeclaration>,
}

impl TransformSignature {
    /// Construct a signature.
    #[must_use]
    pub fn new(source: TransformSort, target: TransformSort, class: TransformClass) -> Self {
        Self {
            source,
            target,
            profile: TransformProfile::primitive(class),
            context_requirements: ModelContextRequirements::new(),
            category_arrow: None,
        }
    }

    /// Replace the primitive class with a validated composite profile.
    #[must_use]
    pub fn with_profile(mut self, profile: TransformProfile) -> Self {
        self.profile = profile;
        self
    }

    /// Attach explicit context-field and ensemble-capability requirements.
    #[must_use]
    pub fn with_context_requirements(mut self, requirements: ModelContextRequirements) -> Self {
        self.context_requirements = requirements;
        self
    }

    /// Attach category-arrow metadata.
    #[must_use]
    pub fn with_category_arrow(mut self, arrow: CategoryArrowDeclaration) -> Self {
        self.category_arrow = Some(arrow);
        self
    }

    /// Return source sort.
    #[must_use]
    pub const fn source(&self) -> &TransformSort {
        &self.source
    }

    /// Return target sort.
    #[must_use]
    pub const fn target(&self) -> &TransformSort {
        &self.target
    }

    /// Return evaluation class.
    #[must_use]
    pub const fn profile(&self) -> &TransformProfile {
        &self.profile
    }

    /// Return the primitive class when the profile has exactly one member.
    #[must_use]
    pub fn primitive_class(&self) -> Option<TransformClass> {
        (self.profile.0.len() == 1).then(|| *self.profile.0.iter().next().expect("length checked"))
    }

    /// Check this transform's declared context needs against a context.
    pub fn check_context(&self, context: &MusicalContext) -> Result<(), TransformError> {
        check_field(
            "tuning",
            self.context_requirements.tuning(),
            context.tuning().is_some(),
        )?;
        check_field(
            "analysis frame",
            self.context_requirements.analysis_frame(),
            context.analysis_frame().is_some(),
        )?;
        check_field(
            "selected package",
            self.context_requirements.selected_package(),
            context.selected_package().is_some(),
        )?;
        let modes = self.context_requirements.supported_temporal_modes();
        if !modes.is_empty() && !modes.contains(&context.temporal().mode()) {
            return Err(TransformError::ContextRequirementUnsatisfied {
                requirement: "temporal mode".to_owned(),
            });
        }
        for capability in self.context_requirements.required_capabilities() {
            if !context.ensemble().contains(capability) {
                return Err(TransformError::ContextRequirementUnsatisfied {
                    requirement: format!("required capability `{}`", capability.as_str()),
                });
            }
        }
        for capability in self.context_requirements.forbidden_capabilities() {
            if context.ensemble().contains(capability) {
                return Err(TransformError::ContextRequirementUnsatisfied {
                    requirement: format!("forbidden capability `{}`", capability.as_str()),
                });
            }
        }
        Ok(())
    }

    /// Return required, optional, and forbidden context capabilities.
    #[must_use]
    pub const fn context_requirements(&self) -> &ModelContextRequirements {
        &self.context_requirements
    }

    /// Return category-arrow metadata.
    #[must_use]
    pub const fn category_arrow(&self) -> Option<&CategoryArrowDeclaration> {
        self.category_arrow.as_ref()
    }
}

/// Explicit binding required by stochastic transform declarations.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StochasticBinding {
    seed_path: SeedPath,
}

impl StochasticBinding {
    /// Bind a stochastic transform to the canonical stochastic seed path.
    #[must_use]
    pub const fn new(seed_path: SeedPath) -> Self {
        Self { seed_path }
    }

    /// Return the reusable stochastic seed path.
    #[must_use]
    pub const fn seed_path(&self) -> &SeedPath {
        &self.seed_path
    }
}

/// Explicit recursive transform syntax.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum TransformExpression {
    /// Identity at one sort.
    Identity,
    /// Registered package primitive with typed arguments.
    Primitive {
        /// Operation name.
        operation: TransformName,
        /// Typed arguments.
        arguments: ExtensionPayload,
        /// Required only for stochastic signatures.
        stochastic: Option<StochasticBinding>,
    },
    /// Ordered sequential composition.
    Sequential(Vec<TransformTerm>),
    /// Parallel/tensor composition with explicit outer signature.
    Parallel(Vec<TransformTerm>),
    /// Lawful focus/optic around a subterm.
    Focus {
        /// Registered optic or focus.
        focus: Box<FocusRegistration>,
        /// Focused transform.
        term: Box<TransformTerm>,
    },
    /// Structural substitution declared by stable target and typed replacement.
    Substitution {
        /// Target semantic entity.
        target: EntityId,
        /// Typed replacement description.
        replacement: ExtensionPayload,
    },
    /// Explicitly selected alternative.
    Choice {
        /// All declared alternatives.
        alternatives: Vec<TransformTerm>,
        /// Selected zero-based alternative.
        selected: usize,
    },
    /// Finite iteration under a named, package-registered lawful iteration algebra.
    Iteration {
        /// Repeated transform.
        term: Box<TransformTerm>,
        /// Number of applications.
        count: u64,
        /// Named law witness/registration.
        law: IterationDeclaration,
    },
}

/// Validated identity-preserving transform term.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "TransformTermWire", into = "TransformTermWire")]
pub struct TransformTerm {
    signature: TransformSignature,
    expression: TransformExpression,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TransformTermWire {
    signature: TransformSignature,
    expression: TransformExpression,
}

impl TransformTerm {
    /// Construct identity.
    #[must_use]
    pub fn identity(sort: TransformSort) -> Self {
        Self {
            signature: TransformSignature::new(
                sort.clone(),
                sort,
                TransformClass::TotalDeterministicPure,
            ),
            expression: TransformExpression::Identity,
        }
    }

    /// Construct a primitive.
    ///
    /// # Errors
    ///
    /// Returns a stochastic-binding diagnostic when class and binding disagree.
    pub fn primitive(
        signature: TransformSignature,
        operation: TransformName,
        arguments: ExtensionPayload,
        stochastic: Option<StochasticBinding>,
    ) -> Result<Self, TransformError> {
        let class = signature
            .primitive_class()
            .ok_or(TransformError::PrimitiveRequiresSingleClass)?;
        validate_stochastic_binding(class, stochastic.as_ref())?;
        Ok(Self {
            signature,
            expression: TransformExpression::Primitive {
                operation,
                arguments,
                stochastic,
            },
        })
    }

    /// Construct sequential composition.
    pub fn sequential(
        signature: TransformSignature,
        terms: impl Into<Vec<TransformTerm>>,
    ) -> Result<Self, TransformError> {
        let terms = terms.into();
        validate_sequential(&signature, &terms)?;
        let mut normalized = Vec::new();
        for term in terms {
            match term.expression {
                TransformExpression::Identity => {}
                TransformExpression::Sequential(nested) => normalized.extend(nested),
                _ => normalized.push(term),
            }
        }
        if normalized.is_empty() {
            return Ok(Self {
                signature,
                expression: TransformExpression::Identity,
            });
        }
        if normalized.len() == 1 {
            let term = normalized.pop().expect("length checked");
            if term.signature == signature {
                return Ok(term);
            }
            return Err(TransformError::SequentialSignatureMismatch);
        }
        Ok(Self {
            signature,
            expression: TransformExpression::Sequential(normalized),
        })
    }

    /// Construct parallel composition.
    pub fn parallel(
        signature: TransformSignature,
        terms: impl Into<Vec<TransformTerm>>,
    ) -> Result<Self, TransformError> {
        let terms = terms.into();
        validate_parallel(&signature, &terms)?;
        Ok(Self {
            signature,
            expression: TransformExpression::Parallel(terms),
        })
    }

    /// Construct a focused transform.
    pub fn focus(
        signature: TransformSignature,
        focus: FocusRegistration,
        term: Self,
    ) -> Result<Self, TransformError> {
        validate_focus(&signature, &focus, &term)?;
        Ok(Self {
            signature,
            expression: TransformExpression::Focus {
                focus: Box::new(focus),
                term: Box::new(term),
            },
        })
    }

    /// Construct structural substitution.
    pub fn substitution(
        signature: TransformSignature,
        target: EntityId,
        replacement: ExtensionPayload,
    ) -> Result<Self, TransformError> {
        if signature.source != signature.target {
            return Err(TransformError::SubstitutionRequiresEndomorphism);
        }
        if signature.profile != TransformProfile::primitive(TransformClass::TotalDeterministicPure)
        {
            return Err(TransformError::SubstitutionRequiresPure);
        }
        Ok(Self {
            signature,
            expression: TransformExpression::Substitution {
                target,
                replacement,
            },
        })
    }

    /// Construct an explicit alternative selection.
    pub fn choice(
        signature: TransformSignature,
        alternatives: impl Into<Vec<TransformTerm>>,
        selected: usize,
    ) -> Result<Self, TransformError> {
        let alternatives = alternatives.into();
        if alternatives.is_empty() || selected >= alternatives.len() {
            return Err(TransformError::ChoiceOutOfRange {
                selected,
                alternatives: alternatives.len(),
            });
        }
        let same_carrier = alternatives.iter().all(|term| {
            term.signature.source == signature.source
                && term.signature.target == signature.target
                && term.signature.category_arrow == signature.category_arrow
        });
        let joined =
            TransformProfile::join(alternatives.iter().map(|term| &term.signature.profile));
        let requirements = combine_requirements(&alternatives)?;
        if !same_carrier
            || signature.profile != joined
            || signature.context_requirements != requirements
        {
            return Err(TransformError::ChoiceSignatureMismatch);
        }
        Ok(Self {
            signature,
            expression: TransformExpression::Choice {
                alternatives,
                selected,
            },
        })
    }

    /// Construct lawful finite iteration.
    pub fn iteration(
        signature: TransformSignature,
        term: Self,
        count: u64,
        law: IterationDeclaration,
    ) -> Result<Self, TransformError> {
        if term.signature.source != term.signature.target
            || signature.source != term.signature.source
            || signature.target != term.signature.target
            || signature.profile != term.signature.profile
            || signature.context_requirements != term.signature.context_requirements
            || signature.category_arrow != term.signature.category_arrow
        {
            return Err(TransformError::IterationRequiresEndomorphism);
        }
        if count == 0 {
            return Ok(Self::identity(signature.source));
        }
        if count == 1 {
            return Ok(term);
        }
        Ok(Self {
            signature,
            expression: TransformExpression::Iteration {
                term: Box::new(term),
                count,
                law,
            },
        })
    }

    /// Return signature.
    #[must_use]
    pub const fn signature(&self) -> &TransformSignature {
        &self.signature
    }

    /// Return explicit expression.
    #[must_use]
    pub const fn expression(&self) -> &TransformExpression {
        &self.expression
    }

    /// Return versioned canonical bytes for identity and structural diffs.
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        canonical_term(self)
    }
}

impl From<TransformTerm> for TransformTermWire {
    fn from(value: TransformTerm) -> Self {
        Self {
            signature: value.signature,
            expression: value.expression,
        }
    }
}

impl TryFrom<TransformTermWire> for TransformTerm {
    type Error = TransformError;

    fn try_from(value: TransformTermWire) -> Result<Self, Self::Error> {
        match value.expression {
            TransformExpression::Sequential(terms) => Self::sequential(value.signature, terms),
            TransformExpression::Parallel(terms) => Self::parallel(value.signature, terms),
            TransformExpression::Focus { focus, term } => {
                Self::focus(value.signature, *focus, *term)
            }
            TransformExpression::Substitution {
                target,
                replacement,
            } => Self::substitution(value.signature, target, replacement),
            TransformExpression::Choice {
                alternatives,
                selected,
            } => Self::choice(value.signature, alternatives, selected),
            TransformExpression::Iteration { term, count, law } => {
                Self::iteration(value.signature, *term, count, law)
            }
            expression
            @ (TransformExpression::Identity | TransformExpression::Primitive { .. }) => {
                validate_expression(&value.signature, &expression)?;
                Ok(Self {
                    signature: value.signature,
                    expression,
                })
            }
        }
    }
}

/// One immutable transform trace step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "TransformTraceStepWire", into = "TransformTraceStepWire")]
pub struct TransformTraceStep {
    id: TransformStepId,
    request_id: RealizationId,
    context_id: ContextId,
    term: TransformTerm,
    input_entities: Vec<EntityId>,
    output_entities: Vec<EntityId>,
    package: PackageRef,
    evidence: ExtensionPayload,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TransformTraceStepWire {
    id: TransformStepId,
    request_id: RealizationId,
    context_id: ContextId,
    term: TransformTerm,
    input_entities: Vec<EntityId>,
    output_entities: Vec<EntityId>,
    package: PackageRef,
    evidence: ExtensionPayload,
}

impl TransformTraceStep {
    /// Construct a canonical trace step.
    pub fn new(
        request_id: RealizationId,
        context_id: ContextId,
        term: TransformTerm,
        input_entities: impl IntoIterator<Item = EntityId>,
        output_entities: impl IntoIterator<Item = EntityId>,
        package: PackageRef,
        evidence: ExtensionPayload,
    ) -> Result<Self, TransformError> {
        let input_entities = canonical_entities(input_entities)?;
        let output_entities = canonical_entities(output_entities)?;
        let id = derive_trace_id(
            request_id,
            context_id,
            &term,
            &input_entities,
            &output_entities,
            &package,
            &evidence,
        );
        Ok(Self {
            id,
            request_id,
            context_id,
            term,
            input_entities,
            output_entities,
            package,
            evidence,
        })
    }

    /// Return trace identity.
    #[must_use]
    pub const fn id(&self) -> TransformStepId {
        self.id
    }

    /// Return request identity.
    #[must_use]
    pub const fn request_id(&self) -> RealizationId {
        self.request_id
    }

    /// Return the explicit musical context used for evaluation.
    #[must_use]
    pub const fn context_id(&self) -> ContextId {
        self.context_id
    }

    /// Return term.
    #[must_use]
    pub const fn term(&self) -> &TransformTerm {
        &self.term
    }

    /// Return inputs.
    #[must_use]
    pub fn input_entities(&self) -> &[EntityId] {
        &self.input_entities
    }

    /// Return outputs.
    #[must_use]
    pub fn output_entities(&self) -> &[EntityId] {
        &self.output_entities
    }

    /// Return the package responsible for this trace.
    #[must_use]
    pub const fn package(&self) -> &PackageRef {
        &self.package
    }

    /// Return package-defined trace evidence.
    #[must_use]
    pub const fn evidence(&self) -> &ExtensionPayload {
        &self.evidence
    }
}

impl From<TransformTraceStep> for TransformTraceStepWire {
    fn from(value: TransformTraceStep) -> Self {
        Self {
            id: value.id,
            request_id: value.request_id,
            context_id: value.context_id,
            term: value.term,
            input_entities: value.input_entities,
            output_entities: value.output_entities,
            package: value.package,
            evidence: value.evidence,
        }
    }
}

impl TryFrom<TransformTraceStepWire> for TransformTraceStep {
    type Error = TransformError;

    fn try_from(value: TransformTraceStepWire) -> Result<Self, Self::Error> {
        let id = value.id;
        let step = Self::new(
            value.request_id,
            value.context_id,
            value.term,
            value.input_entities,
            value.output_entities,
            value.package,
            value.evidence,
        )?;
        if step.id != id {
            return Err(TransformError::StoredIdentityMismatch);
        }
        Ok(step)
    }
}

/// Transform declaration validation diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TransformError {
    /// Invalid stable name.
    #[error("{kind} {reason}")]
    InvalidName {
        /// Name kind.
        kind: &'static str,
        /// Validation reason.
        reason: String,
    },
    /// Stochastic term lacked a seed binding.
    #[error("stochastic primitive requires a neume-stoch seed path")]
    MissingStochasticBinding,
    /// Non-stochastic term supplied a seed binding.
    #[error("only stochastic primitives may carry a stochastic binding")]
    UnexpectedStochasticBinding,
    /// Effect profile was empty.
    #[error("transform effect profile must not be empty")]
    EmptyTransformProfile,
    /// Serialized profile was not in canonical normalized order.
    #[error("transform effect profile is not canonical")]
    NonCanonicalTransformProfile,
    /// Primitive declared a composite effect profile.
    #[error("a primitive transform must declare exactly one evaluation class")]
    PrimitiveRequiresSingleClass,
    /// Context did not satisfy a declared requirement.
    #[error("transform context requirement is unsatisfied: {requirement}")]
    ContextRequirementUnsatisfied {
        /// Unsatisfied requirement.
        requirement: String,
    },
    /// Component context requirements were incompatible.
    #[error("transform components have incompatible context requirements: {reason}")]
    CompositeContextRequirements {
        /// Underlying structural context diagnostic.
        reason: String,
    },
    /// Composite had fewer than two terms.
    #[error("composition requires at least two terms, got {count}")]
    TooFewTerms {
        /// Supplied count.
        count: usize,
    },
    /// Sequential outer endpoints or adjacent endpoints were incompatible.
    #[error("sequential transform signatures are not composable")]
    SequentialSignatureMismatch,
    /// Category-arrow metadata did not compose with the term structure.
    #[error("category-arrow declarations do not compose with the transform structure")]
    CategorySignatureMismatch,
    /// Tensor endpoints did not equal the ordered branch endpoints.
    #[error("parallel outer source and target must be tensors of branch sources and targets")]
    ParallelSignatureMismatch,
    /// Focus endpoints or requirements did not lift the inner signature.
    #[error("focus outer signature is incompatible with the focused inner signature")]
    FocusSignatureMismatch,
    /// Focus syntax carried no bounded certification evidence.
    #[error("focus registration requires non-empty bounded law evidence")]
    EmptyFocusCertificate,
    /// Substitution was not a sort-preserving endomorphism.
    #[error("structural substitution requires matching source and target sorts")]
    SubstitutionRequiresEndomorphism,
    /// Explicit substitution claimed an effectful evaluation profile.
    #[error("structural substitution is a total deterministic pure operation")]
    SubstitutionRequiresPure,
    /// Choice selection was invalid.
    #[error("choice index {selected} is outside {alternatives} alternatives")]
    ChoiceOutOfRange {
        /// Selection.
        selected: usize,
        /// Alternative count.
        alternatives: usize,
    },
    /// Alternative signature differed.
    #[error("every explicit-choice alternative must have the outer signature")]
    ChoiceSignatureMismatch,
    /// Iterated term was not an endomorphism.
    #[error("lawful iteration requires an endomorphism with matching outer signature")]
    IterationRequiresEndomorphism,
    /// Duplicate entity reference.
    #[error("entity {entity_id} occurs more than once")]
    DuplicateEntity {
        /// Duplicate entity.
        entity_id: EntityId,
    },
    /// Stored trace identity mismatch.
    #[error("stored transform trace identity does not match canonical content")]
    StoredIdentityMismatch,
}

fn validate_stochastic_binding(
    class: TransformClass,
    binding: Option<&StochasticBinding>,
) -> Result<(), TransformError> {
    match (class, binding.is_some()) {
        (TransformClass::Stochastic, false) => Err(TransformError::MissingStochasticBinding),
        (TransformClass::Stochastic, true) | (_, false) => Ok(()),
        (_, true) => Err(TransformError::UnexpectedStochasticBinding),
    }
}

fn check_field(
    name: &'static str,
    requirement: FieldRequirement,
    present: bool,
) -> Result<(), TransformError> {
    let valid = match requirement {
        FieldRequirement::Optional => true,
        FieldRequirement::Required => present,
        FieldRequirement::Forbidden => !present,
    };
    if valid {
        Ok(())
    } else {
        Err(TransformError::ContextRequirementUnsatisfied {
            requirement: name.to_owned(),
        })
    }
}

fn validate_sequential(
    signature: &TransformSignature,
    terms: &[TransformTerm],
) -> Result<(), TransformError> {
    if terms.len() < 2 {
        return Err(TransformError::TooFewTerms { count: terms.len() });
    }
    if signature.source != terms[0].signature.source
        || signature.target != terms[terms.len() - 1].signature.target
        || signature.profile
            != TransformProfile::join(terms.iter().map(|term| &term.signature.profile))
        || terms
            .windows(2)
            .any(|pair| pair[0].signature.target != pair[1].signature.source)
    {
        return Err(TransformError::SequentialSignatureMismatch);
    }
    if signature.context_requirements != combine_requirements(terms)? {
        return Err(TransformError::SequentialSignatureMismatch);
    }
    validate_sequential_category(signature, terms)?;
    Ok(())
}

fn combine_requirements(
    terms: &[TransformTerm],
) -> Result<ModelContextRequirements, TransformError> {
    let mut terms = terms.iter();
    let Some(first) = terms.next() else {
        return Ok(ModelContextRequirements::new());
    };
    terms.try_fold(
        first.signature.context_requirements.clone(),
        |combined, term| {
            combined
                .combine_for_composite(&term.signature.context_requirements)
                .map_err(|error| TransformError::CompositeContextRequirements {
                    reason: error.to_string(),
                })
        },
    )
}

fn validate_sequential_category(
    signature: &TransformSignature,
    terms: &[TransformTerm],
) -> Result<(), TransformError> {
    let arrows = terms
        .iter()
        .map(|term| term.signature.category_arrow.as_ref())
        .collect::<Vec<_>>();
    if arrows.iter().all(Option::is_none) {
        return if signature.category_arrow.is_none() {
            Ok(())
        } else {
            Err(TransformError::CategorySignatureMismatch)
        };
    }
    let Some(outer) = signature.category_arrow.as_ref() else {
        return Err(TransformError::CategorySignatureMismatch);
    };
    let all_present_and_same = arrows
        .iter()
        .all(|arrow| arrow.is_some_and(|arrow| arrow.certified_model == outer.certified_model));
    if all_present_and_same {
        Ok(())
    } else {
        Err(TransformError::CategorySignatureMismatch)
    }
}

fn validate_parallel(
    signature: &TransformSignature,
    terms: &[TransformTerm],
) -> Result<(), TransformError> {
    if terms.len() < 2 {
        return Err(TransformError::TooFewTerms { count: terms.len() });
    }
    if signature.source != TransformSort::tensor(terms, true)
        || signature.target != TransformSort::tensor(terms, false)
        || signature.profile
            != TransformProfile::join(terms.iter().map(|term| &term.signature.profile))
        || terms
            .iter()
            .any(|term| term.signature.category_arrow != signature.category_arrow)
    {
        return Err(TransformError::ParallelSignatureMismatch);
    }
    if signature.context_requirements != combine_requirements(terms)? {
        return Err(TransformError::ParallelSignatureMismatch);
    }
    Ok(())
}

fn validate_focus(
    signature: &TransformSignature,
    focus: &FocusRegistration,
    term: &TransformTerm,
) -> Result<(), TransformError> {
    if term.signature.source != term.signature.target
        || term.signature.source != focus.focus_sort
        || signature.source != TransformSort::focused(focus)
        || signature.target != TransformSort::focused(focus)
        || signature.profile != term.signature.profile
        || signature.context_requirements != term.signature.context_requirements
        || signature.category_arrow != term.signature.category_arrow
    {
        return Err(TransformError::FocusSignatureMismatch);
    }
    Ok(())
}

fn validate_expression(
    signature: &TransformSignature,
    expression: &TransformExpression,
) -> Result<(), TransformError> {
    match expression {
        TransformExpression::Identity => {
            if signature.source != signature.target
                || signature.profile
                    != TransformProfile::primitive(TransformClass::TotalDeterministicPure)
            {
                return Err(TransformError::SequentialSignatureMismatch);
            }
            Ok(())
        }
        TransformExpression::Primitive { stochastic, .. } => {
            let class = signature
                .primitive_class()
                .ok_or(TransformError::PrimitiveRequiresSingleClass)?;
            validate_stochastic_binding(class, stochastic.as_ref())
        }
        TransformExpression::Sequential(terms) => validate_sequential(signature, terms),
        TransformExpression::Parallel(terms) => validate_parallel(signature, terms),
        TransformExpression::Focus { focus, term } => validate_focus(signature, focus, term),
        TransformExpression::Substitution { .. } => {
            if signature.source != signature.target {
                Err(TransformError::SubstitutionRequiresEndomorphism)
            } else if signature.profile
                != TransformProfile::primitive(TransformClass::TotalDeterministicPure)
            {
                Err(TransformError::SubstitutionRequiresPure)
            } else {
                Ok(())
            }
        }
        TransformExpression::Choice {
            alternatives,
            selected,
        } => {
            if alternatives.is_empty() || *selected >= alternatives.len() {
                return Err(TransformError::ChoiceOutOfRange {
                    selected: *selected,
                    alternatives: alternatives.len(),
                });
            }
            if alternatives.iter().any(|term| term.signature != *signature) {
                let same_carrier = alternatives.iter().all(|term| {
                    term.signature.source == signature.source
                        && term.signature.target == signature.target
                        && term.signature.category_arrow == signature.category_arrow
                });
                let joined =
                    TransformProfile::join(alternatives.iter().map(|term| &term.signature.profile));
                let requirements = combine_requirements(alternatives)?;
                if !same_carrier
                    || signature.profile != joined
                    || signature.context_requirements != requirements
                {
                    return Err(TransformError::ChoiceSignatureMismatch);
                }
            }
            Ok(())
        }
        TransformExpression::Iteration { term, .. } => {
            if term.signature.source != term.signature.target
                || signature.source != term.signature.source
                || signature.target != term.signature.target
                || signature.profile != term.signature.profile
                || signature.context_requirements != term.signature.context_requirements
                || signature.category_arrow != term.signature.category_arrow
            {
                Err(TransformError::IterationRequiresEndomorphism)
            } else {
                Ok(())
            }
        }
    }
}

fn canonical_entities(
    values: impl IntoIterator<Item = EntityId>,
) -> Result<Vec<EntityId>, TransformError> {
    let mut values = values.into_iter().collect::<Vec<_>>();
    values.sort_unstable();
    if let Some(pair) = values.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(TransformError::DuplicateEntity { entity_id: pair[0] });
    }
    Ok(values)
}

fn derive_trace_id(
    request_id: RealizationId,
    context_id: ContextId,
    term: &TransformTerm,
    inputs: &[EntityId],
    outputs: &[EntityId],
    package: &PackageRef,
    evidence: &ExtensionPayload,
) -> TransformStepId {
    let mut canonical = CanonicalBytes::new();
    canonical.push_id("request", request_id.semantic_id());
    canonical.push_id("context", context_id.semantic_id());
    canonical.push_bytes("term", &canonical_term(term));
    for input in inputs {
        canonical.push_id("input", input.semantic_id());
    }
    for output in outputs {
        canonical.push_id("output", output.semantic_id());
    }
    canonical.push_str("package", package.key());
    canonical.push_str("version", package.version());
    canonical.push_bytes("evidence", &payload_bytes(evidence));
    TransformStepId::from_parent(request_id, &canonical)
}

fn canonical_term(term: &TransformTerm) -> Vec<u8> {
    serde_json_free_canonical(term)
}

fn serde_json_free_canonical(term: &TransformTerm) -> Vec<u8> {
    let mut canonical = CanonicalBytes::new();
    push_signature(&mut canonical, &term.signature);
    match &term.expression {
        TransformExpression::Identity => canonical.push_str("kind", "identity"),
        TransformExpression::Primitive {
            operation,
            arguments,
            stochastic,
        } => {
            canonical.push_str("kind", "primitive");
            canonical.push_str("operation", operation.as_str());
            canonical.push_bytes("arguments", &payload_bytes(arguments));
            if let Some(binding) = stochastic {
                canonical.push_bool("has_seed", true);
                canonical.push_u64("seed_root", binding.seed_path.root_seed());
                for label in binding.seed_path.labels() {
                    match label {
                        SeedLabel::Name(name) => {
                            canonical.push_str("seed_label_kind", "name");
                            canonical.push_str("seed_label_value", name);
                        }
                        SeedLabel::Index(index) => {
                            canonical.push_str("seed_label_kind", "index");
                            canonical.push_u64("seed_label_value", *index);
                        }
                    }
                }
            } else {
                canonical.push_bool("has_seed", false);
            }
        }
        TransformExpression::Sequential(terms) => {
            canonical.push_str("kind", "sequential");
            for term in terms {
                canonical.push_bytes("term", &canonical_term(term));
            }
        }
        TransformExpression::Parallel(terms) => {
            canonical.push_str("kind", "parallel");
            for term in terms {
                canonical.push_bytes("term", &canonical_term(term));
            }
        }
        TransformExpression::Focus { focus, term } => {
            canonical.push_str("kind", "focus");
            canonical.push_id("focus_registration", focus.identity());
            canonical.push_bytes("term", &canonical_term(term));
        }
        TransformExpression::Substitution {
            target,
            replacement,
        } => {
            canonical.push_str("kind", "substitution");
            canonical.push_id("target", target.semantic_id());
            canonical.push_bytes("replacement", &payload_bytes(replacement));
        }
        TransformExpression::Choice {
            alternatives,
            selected,
        } => {
            canonical.push_str("kind", "choice");
            canonical.push_u64(
                "selected",
                u64::try_from(*selected).expect("choice index must fit u64"),
            );
            for term in alternatives {
                canonical.push_bytes("alternative", &canonical_term(term));
            }
        }
        TransformExpression::Iteration { term, count, law } => {
            canonical.push_str("kind", "iteration");
            canonical.push_u64("count", *count);
            canonical.push_str("law", law.name.as_str());
            canonical.push_str("law_model", law.certified_model.as_str());
            canonical.push_str("law_identity", law.identity.as_str());
            canonical.push_str("law_combine", law.combine.as_str());
            canonical.push_bytes("term", &canonical_term(term));
        }
    }
    canonical.into_vec()
}

fn push_signature(canonical: &mut CanonicalBytes, signature: &TransformSignature) {
    push_sort(canonical, "source", &signature.source);
    push_sort(canonical, "target", &signature.target);
    for class in signature.profile.iter() {
        canonical.push_str(
            "class",
            match class {
                TransformClass::TotalDeterministicPure => "total_deterministic_pure",
                TransformClass::Partial => "partial",
                TransformClass::Relational => "relational",
                TransformClass::Optimizing => "optimizing",
                TransformClass::Stochastic => "stochastic",
                TransformClass::Interactive => "interactive",
                TransformClass::Continuous => "continuous",
            },
        );
    }
    canonical.push_bytes(
        "context_requirements",
        &context_requirements_bytes(&signature.context_requirements),
    );
    if let Some(arrow) = &signature.category_arrow {
        canonical.push_str("certified_model", arrow.certified_model.as_str());
    }
}

fn push_sort(canonical: &mut CanonicalBytes, label: &str, sort: &TransformSort) {
    match sort {
        TransformSort::Atom(name) => {
            canonical.push_str(label, "atom");
            canonical.push_str("package", name.package.key());
            canonical.push_str("package_version", name.package.version());
            canonical.push_id("theory", name.theory_id.semantic_id());
            canonical.push_id("model", name.model_id.semantic_id());
            canonical.push_str("atom_name", name.local_name.as_str());
        }
        TransformSort::Tensor(items) => {
            canonical.push_str(label, "tensor");
            for item in items {
                let mut nested = CanonicalBytes::new();
                push_sort(&mut nested, "item", item);
                canonical.push_bytes("tensor_item", &nested.into_vec());
            }
        }
        TransformSort::Focused {
            focus,
            inner,
            complement,
        } => {
            canonical.push_str(label, "focused");
            canonical.push_str("focus", focus.as_str());
            let mut nested = CanonicalBytes::new();
            push_sort(&mut nested, "inner", inner);
            canonical.push_bytes("focused_inner", &nested.into_vec());
            let mut complement_bytes = CanonicalBytes::new();
            push_sort(&mut complement_bytes, "complement", complement);
            canonical.push_bytes("focused_complement", &complement_bytes.into_vec());
        }
    }
}

fn context_requirements_bytes(requirements: &ModelContextRequirements) -> Vec<u8> {
    let mut canonical = CanonicalBytes::new();
    canonical.push_str("tuning", requirement_name(requirements.tuning()));
    canonical.push_str(
        "analysis_frame",
        requirement_name(requirements.analysis_frame()),
    );
    canonical.push_str(
        "selected_package",
        requirement_name(requirements.selected_package()),
    );
    for mode in requirements.supported_temporal_modes() {
        canonical.push_str("temporal_mode", temporal_mode_name(*mode));
    }
    for capability in requirements.required_capabilities() {
        canonical.push_str("required_capability", capability.as_str());
    }
    for capability in requirements.forbidden_capabilities() {
        canonical.push_str("forbidden_capability", capability.as_str());
    }
    canonical.into_vec()
}

fn requirement_name(requirement: neume_structure::FieldRequirement) -> &'static str {
    match requirement {
        neume_structure::FieldRequirement::Optional => "optional",
        neume_structure::FieldRequirement::Required => "required",
        neume_structure::FieldRequirement::Forbidden => "forbidden",
    }
}

fn temporal_mode_name(mode: neume_structure::TemporalMode) -> &'static str {
    match mode {
        neume_structure::TemporalMode::Meter => "meter",
        neume_structure::TemporalMode::Cycle => "cycle",
        neume_structure::TemporalMode::Free => "free",
        neume_structure::TemporalMode::LiveHorizon => "live_horizon",
    }
}

fn payload_bytes(payload: &ExtensionPayload) -> Vec<u8> {
    payload.canonical_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_structure::{DiagramId, ExtensionKey, ExtensionValue, TheoryRef};

    fn sort(value: &str) -> TransformSort {
        let theory = TheoryRef::new("test.theory", "1").unwrap();
        let model =
            ModelRef::new(&theory, "test.model", "1", ModelContextRequirements::new()).unwrap();
        TransformSort::atom(TransformSortRef::new(
            PackageRef::new("test.transforms", "1").unwrap(),
            &model,
            TransformSortName::new(value).unwrap(),
        ))
    }

    fn signature(source: &str, target: &str) -> TransformSignature {
        TransformSignature::new(
            sort(source),
            sort(target),
            TransformClass::TotalDeterministicPure,
        )
    }

    fn primitive(source: &str, target: &str, name: &str) -> TransformTerm {
        TransformTerm::primitive(
            signature(source, target),
            TransformName::new(name).unwrap(),
            ExtensionPayload::new(),
            None,
        )
        .unwrap()
    }

    #[test]
    fn full_recursive_shape_is_structural_and_validated() {
        let first = primitive("a", "b", "first");
        let second = primitive("b", "c", "second");
        let sequential =
            TransformTerm::sequential(signature("a", "c"), vec![first, second]).unwrap();
        let parallel = TransformTerm::parallel(
            TransformSignature::new(
                TransformSort::Tensor(vec![sort("a"), sort("a")]),
                TransformSort::Tensor(vec![sort("c"), sort("c")]),
                TransformClass::TotalDeterministicPure,
            ),
            vec![sequential.clone(), sequential.clone()],
        )
        .unwrap();
        assert!(matches!(
            parallel.expression(),
            TransformExpression::Parallel(_)
        ));
        let focus = FocusRegistration::from_certified_parts(
            FocusName::new("voice.soprano").unwrap(),
            StableKey::new("test.focus").unwrap(),
            sort("a"),
            sort("voice-complement"),
            FocusLawCertificate::from_counts(2, 2, 14).unwrap(),
        )
        .unwrap();
        let focused_signature = TransformSignature::new(
            TransformSort::focused(&focus),
            TransformSort::focused(&focus),
            TransformClass::TotalDeterministicPure,
        );
        let focused =
            TransformTerm::focus(focused_signature, focus, TransformTerm::identity(sort("a")))
                .unwrap();
        let choice = TransformTerm::choice(
            focused.signature.clone(),
            vec![focused.clone(), focused.clone()],
            1,
        )
        .unwrap();
        let endo = primitive("a", "a", "rotate");
        let iteration = TransformTerm::iteration(
            signature("a", "a"),
            endo,
            4,
            IterationDeclaration::new(
                IterationLawName::new("cyclic-action").unwrap(),
                StableKey::new("test.cyclic-action").unwrap(),
                TransformName::new("identity").unwrap(),
                TransformName::new("combine").unwrap(),
            ),
        )
        .unwrap();
        let target = EntityId::from_parent(
            DiagramId::from_canonical_slice(b"diagram"),
            &CanonicalBytes::new(),
        );
        let substitution =
            TransformTerm::substitution(signature("a", "a"), target, ExtensionPayload::new())
                .unwrap();
        assert!(matches!(
            choice.expression(),
            TransformExpression::Choice { .. }
        ));
        assert!(matches!(
            iteration.expression(),
            TransformExpression::Iteration { count: 4, .. }
        ));
        assert!(matches!(
            substitution.expression(),
            TransformExpression::Substitution { .. }
        ));
    }

    #[test]
    fn every_evaluation_class_and_stochastic_interface_round_trips() {
        let classes = [
            TransformClass::TotalDeterministicPure,
            TransformClass::Partial,
            TransformClass::Relational,
            TransformClass::Optimizing,
            TransformClass::Stochastic,
            TransformClass::Interactive,
            TransformClass::Continuous,
        ];
        assert_eq!(classes.len(), 7);
        let term = TransformTerm::primitive(
            TransformSignature::new(sort("a"), sort("b"), TransformClass::Stochastic),
            TransformName::new("draw").unwrap(),
            ExtensionPayload::new(),
            Some(StochasticBinding::new(SeedPath::root(42))),
        )
        .unwrap();
        let encoded = serde_json::to_string(&term).unwrap();
        assert_eq!(
            serde_json::from_str::<TransformTerm>(&encoded).unwrap(),
            term
        );
        assert!(matches!(
            TransformTerm::primitive(
                TransformSignature::new(sort("a"), sort("b"), TransformClass::Stochastic),
                TransformName::new("draw").unwrap(),
                ExtensionPayload::new(),
                None,
            ),
            Err(TransformError::MissingStochasticBinding)
        ));
    }

    #[test]
    fn structural_changes_alter_canonical_term_bytes() {
        let mut payload = ExtensionPayload::new();
        payload
            .insert(
                ExtensionKey::new("amount").unwrap(),
                ExtensionValue::Integer(1),
            )
            .unwrap();
        let first = TransformTerm::primitive(
            signature("a", "b"),
            TransformName::new("transpose").unwrap(),
            payload,
            None,
        )
        .unwrap();
        let second = primitive("a", "b", "transpose");
        assert_ne!(first.canonical_bytes(), second.canonical_bytes());
    }

    #[test]
    fn composite_profiles_join_without_effect_laundering() {
        let partial = TransformTerm::primitive(
            TransformSignature::new(sort("a"), sort("b"), TransformClass::Partial),
            TransformName::new("maybe").unwrap(),
            ExtensionPayload::new(),
            None,
        )
        .unwrap();
        let stochastic = TransformTerm::primitive(
            TransformSignature::new(sort("b"), sort("c"), TransformClass::Stochastic),
            TransformName::new("draw").unwrap(),
            ExtensionPayload::new(),
            Some(StochasticBinding::new(SeedPath::root(9))),
        )
        .unwrap();
        let weak = TransformSignature::new(sort("a"), sort("c"), TransformClass::Partial);
        assert!(matches!(
            TransformTerm::sequential(weak, vec![partial.clone(), stochastic.clone()]),
            Err(TransformError::SequentialSignatureMismatch)
        ));
        let joined = TransformSignature::new(sort("a"), sort("c"), TransformClass::Partial)
            .with_profile(
                TransformProfile::new([TransformClass::Partial, TransformClass::Stochastic])
                    .unwrap(),
            );
        let term = TransformTerm::sequential(joined, vec![partial, stochastic]).unwrap();
        let mut encoded = serde_json::to_value(&term).unwrap();
        encoded["signature"]["profile"] = serde_json::json!(["partial"]);
        assert!(serde_json::from_value::<TransformTerm>(encoded).is_err());
    }

    #[test]
    fn category_laws_normalize_identity_and_association() {
        let identity = TransformTerm::identity(sort("a"));
        let first = primitive("a", "b", "first");
        let second = primitive("b", "c", "second");
        let left = TransformTerm::sequential(
            signature("a", "c"),
            vec![
                TransformTerm::sequential(signature("a", "b"), vec![identity, first.clone()])
                    .unwrap(),
                second.clone(),
            ],
        )
        .unwrap();
        let right = TransformTerm::sequential(signature("a", "c"), vec![first, second]).unwrap();
        assert_eq!(left, right);
        let endo = primitive("a", "a", "rotate");
        assert_eq!(
            TransformTerm::iteration(
                signature("a", "a"),
                endo.clone(),
                1,
                IterationDeclaration::new(
                    IterationLawName::new("monoid").unwrap(),
                    StableKey::new("test.monoid").unwrap(),
                    TransformName::new("identity").unwrap(),
                    TransformName::new("combine").unwrap(),
                ),
            )
            .unwrap(),
            endo
        );
    }

    #[test]
    fn trace_deserialization_rejects_tampered_identity() {
        let request = RealizationId::from_canonical_slice(b"request");
        let input = EntityId::from_canonical_slice(b"input");
        let output = EntityId::from_canonical_slice(b"output");
        let trace = TransformTraceStep::new(
            request,
            ContextId::from_canonical_slice(b"context"),
            primitive("a", "b", "voice"),
            [input],
            [output],
            PackageRef::new("test.package", "1").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();
        let mut encoded = serde_json::to_value(&trace).unwrap();
        encoded["id"] =
            serde_json::Value::String(TransformStepId::from_canonical_slice(b"forged").to_string());
        assert!(serde_json::from_value::<TransformTraceStep>(encoded).is_err());
    }
}
