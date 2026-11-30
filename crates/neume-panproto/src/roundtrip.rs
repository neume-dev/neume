//! Cross-family structural round-trip conformance support.
//!
//! Focused codecs live in their owning modules. This module supplies one
//! canonical schema bundle and a machine-readable coverage inventory so
//! workspace-level conformance tests do not invent a second representation.

use neume_structure::{AnalysisOverlay, ModelRef, MusicalContext, MusicalDiagram, MusicalRegion};
use panproto_schema::Schema;

use crate::{
    AnalysisCodec, ContextBridgeError, DiagramCodec, IdentityBridgeError, PackageBridgeError,
    PackageProjectionCodec, PanprotoIdentity, RealizationCodec, RealizeBridgeError, RegionCodec,
    TransformBridgeError, TransformCodec, analysis_schema, context_schema, decode_identity,
    diagram_schema, encode_identity, identity_schema, package_schema, realization_schema,
    region_schema, transform_schema, validate_analysis_schema, validate_context_schema,
    validate_diagram_schema, validate_identity_schema, validate_package_schema,
    validate_realization_schema, validate_region_schema, validate_transform_schema,
};

/// How a public structural carrier participates in canonical conformance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CoverageClass {
    /// The carrier has a public encode/decode round trip.
    RoundTripped,
    /// The carrier is validated as a field or variant of an enclosing codec.
    IntentionallyLeafOnly,
    /// The structural carrier is public but its bridge is still pending.
    NotYetBridged,
}

/// Policy for open extension data encountered by a codec.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnknownExtensionBehavior {
    /// The carrier contains no open extension data.
    NotApplicable,
    /// Open keys and recursively typed known values are preserved exactly,
    /// while unknown value tags and malformed field shapes are rejected.
    PreserveTypedFieldsRejectUnknownVariants,
}

/// One machine-readable structural bridge coverage declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StructuralCoverage {
    /// Rust carrier name.
    pub carrier: &'static str,
    /// Owning codec/schema family.
    pub family: &'static str,
    /// Round-trip disposition.
    pub class: CoverageClass,
    /// Unknown extension handling.
    pub unknown_extensions: UnknownExtensionBehavior,
}

const fn covered(
    carrier: &'static str,
    family: &'static str,
    unknown_extensions: UnknownExtensionBehavior,
) -> StructuralCoverage {
    StructuralCoverage {
        carrier,
        family,
        class: CoverageClass::RoundTripped,
        unknown_extensions,
    }
}

const fn leaf(carrier: &'static str, family: &'static str) -> StructuralCoverage {
    StructuralCoverage {
        carrier,
        family,
        class: CoverageClass::IntentionallyLeafOnly,
        unknown_extensions: UnknownExtensionBehavior::NotApplicable,
    }
}

/// Canonical coverage inventory for every structural carrier currently owned
/// by the identity, context, diagram, region, analysis, package, transform,
/// and realization bridges.
///
/// This list is deliberately data rather than prose. Conformance tooling can
/// require each newly exported semantic carrier to be added as round-tripped,
/// intentionally leaf-only, or not-yet-bridged.
pub const STRUCTURAL_COVERAGE: &[StructuralCoverage] = &[
    covered(
        "SemanticId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TheoryId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ModelId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ContextId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "DiagramId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "EntityId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "RelationId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "RegionId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "AnalysisId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TransformStepId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "RealizationId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "CorrespondenceId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "DerivationNodeId",
        "identity",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TheoryRef",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "AnalysisFrameRef",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "PackageRef",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ModelContextRequirements",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ModelRef",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TuningReference",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TemporalContext",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "DeterministicSeedPath",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "EnsembleCapabilities",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "CapabilityRange",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "CapabilityCoordinate",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "InstrumentCapabilities",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "InstrumentDemand",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "MusicalContext",
        "context",
        UnknownExtensionBehavior::NotApplicable,
    ),
    leaf("ContextField", "context"),
    leaf("FieldRequirement", "context"),
    leaf("TemporalMode", "context"),
    leaf("SeedPathSegment", "context"),
    leaf("CapabilityName", "context"),
    leaf("TuningControl", "context"),
    leaf("OutputCapability", "context"),
    leaf("TuningRatio", "context"),
    leaf("EqualDivisionTuning", "context"),
    leaf("RatioTuning", "context"),
    leaf("FrequencyTuning", "context"),
    leaf("NamedTuningRef", "context"),
    leaf("Frequency", "context"),
    leaf("FrequencyReference", "context"),
    leaf("MeterContext", "context"),
    leaf("CycleContext", "context"),
    covered(
        "DiagramScope",
        "diagram",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "EntityKind",
        "diagram",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "RelationKind",
        "diagram",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "EntityKey",
        "diagram",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "RelationKey",
        "diagram",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ExtensionKey",
        "diagram",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ExtensionText",
        "diagram",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ExtensionValue",
        "diagram",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "ExtensionPayload",
        "diagram",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    leaf("ExtensionField", "diagram"),
    covered(
        "Entity",
        "diagram",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "RelationEndpoint",
        "diagram",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "Relation",
        "diagram",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "MusicalDiagram",
        "diagram",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    leaf("DiagramCarrier", "diagram"),
    leaf("ScopeField", "diagram"),
    leaf("ScopeIdentity", "diagram"),
    covered(
        "TickRange",
        "region",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "FiniteInterval",
        "region",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "StrokeClass",
        "region",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "CycleForm",
        "region",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "CyclicSupport",
        "region",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "HierarchyNode",
        "region",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "LiveHorizon",
        "region",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "DisjointSupport",
        "region",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "RegionSupport",
        "region",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "MusicalRegion",
        "region",
        UnknownExtensionBehavior::NotApplicable,
    ),
    leaf("SupportKind", "region"),
    covered(
        "AnalysisKind",
        "analysis",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "AnalysisMethod",
        "analysis",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "SourceReference",
        "analysis",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "RealizationKind",
        "analysis",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "SourceSpan",
        "analysis",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "Confidence",
        "analysis",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "AnalysisAuthority",
        "analysis",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "AnalysisStatus",
        "analysis",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ProvenanceSource",
        "analysis",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "AnalysisProvenance",
        "analysis",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "AnalysisSpec",
        "analysis",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "Analysis",
        "analysis",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "AnalysisOverlay",
        "analysis",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "AnalysisDerivationEdge",
        "analysis",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "AnalysisRealizationRequest",
        "analysis",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "ModelEvidenceFingerprint",
        "package",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ComponentProjection",
        "package",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ModelDependencyProjection",
        "package",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ModelProjection",
        "package",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "PackageProjection",
        "package",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "RegistryProjection",
        "package",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TransformSortName",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TransformName",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "FocusName",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "IterationLawName",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TransformSortRef",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TransformSort",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TransformClass",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TransformProfile",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "CategoryArrowDeclaration",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "FocusRegistration",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    leaf("FocusLaw", "transform"),
    covered(
        "IterationDeclaration",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TransformSignature",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "StochasticBinding",
        "transform",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "TransformExpression",
        "transform",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "TransformTerm",
        "transform",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "TransformTraceStep",
        "transform",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "HardConstraintKind",
        "realize",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "SoftPolicyKind",
        "realize",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "AssignmentRole",
        "realize",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "StructuralOperation",
        "realize",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ExactQuantity",
        "realize",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ExactCost",
        "realize",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "ConstraintViolation",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "TieBreakDiagnostic",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "RejectedCandidate",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "HardConstraint",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "SoftPolicyTerm",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "RealizationPolicy",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "StructuralProvenance",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "CorrespondenceBranch",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "CorrespondenceRecord",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "RealizationRequest",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "DerivationStep",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "ConcreteEntityTrace",
        "realize",
        UnknownExtensionBehavior::NotApplicable,
    ),
    covered(
        "EntityAssignment",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    covered(
        "RealizationResult",
        "realize",
        UnknownExtensionBehavior::PreserveTypedFieldsRejectUnknownVariants,
    ),
    leaf("StructuralChange", "realize"),
];

/// Return the canonical machine-readable coverage inventory.
#[must_use]
pub const fn structural_coverage_inventory() -> &'static [StructuralCoverage] {
    STRUCTURAL_COVERAGE
}

/// Canonical schemas shared by cross-family structural conformance suites.
#[derive(Debug)]
pub struct StructuralRoundTripHarness {
    identity: Schema,
    context: Schema,
    diagram: Schema,
    region: Schema,
    analysis: Schema,
    package: Schema,
    transform: Schema,
    realization: Schema,
}

/// Failure to build or validate the canonical schema bundle.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("could not construct canonical {family} schema: {message}")]
pub struct StructuralHarnessError {
    /// Schema family.
    pub family: &'static str,
    /// Construction or validation diagnostic.
    pub message: String,
}

impl StructuralRoundTripHarness {
    /// Construct and validate every currently bridged structural schema.
    ///
    /// # Errors
    ///
    /// Returns the family and exact schema diagnostic on failure.
    pub fn new() -> Result<Self, StructuralHarnessError> {
        let identity = identity_schema().map_err(|error| harness_error("identity", error))?;
        let context = context_schema().map_err(|error| harness_error("context", error))?;
        let diagram = diagram_schema().map_err(|error| harness_error("diagram", error))?;
        let region = region_schema().map_err(|error| harness_error("region", error))?;
        let analysis = analysis_schema().map_err(|error| harness_error("analysis", error))?;
        let package = package_schema().map_err(|error| harness_error("package", error))?;
        let transform = transform_schema().map_err(|error| harness_error("transform", error))?;
        let realization =
            realization_schema().map_err(|error| harness_error("realization", error))?;
        validate_identity_schema(&identity).map_err(|error| harness_error("identity", error))?;
        validate_context_schema(&context).map_err(|error| harness_error("context", error))?;
        validate_diagram_schema(&diagram).map_err(|error| harness_error("diagram", error))?;
        validate_region_schema(&region).map_err(|error| harness_error("region", error))?;
        validate_analysis_schema(&analysis).map_err(|error| harness_error("analysis", error))?;
        validate_package_schema(&package).map_err(|error| harness_error("package", error))?;
        validate_transform_schema(&transform).map_err(|error| harness_error("transform", error))?;
        validate_realization_schema(&realization)
            .map_err(|error| harness_error("realization", error))?;
        Ok(Self {
            identity,
            context,
            diagram,
            region,
            analysis,
            package,
            transform,
            realization,
        })
    }

    /// Canonical identity schema.
    #[must_use]
    pub const fn identity_schema(&self) -> &Schema {
        &self.identity
    }

    /// Canonical context schema.
    #[must_use]
    pub const fn context_schema(&self) -> &Schema {
        &self.context
    }

    /// Canonical diagram schema.
    #[must_use]
    pub const fn diagram_schema(&self) -> &Schema {
        &self.diagram
    }

    /// Canonical region schema.
    #[must_use]
    pub const fn region_schema(&self) -> &Schema {
        &self.region
    }

    /// Canonical analysis schema.
    #[must_use]
    pub const fn analysis_schema(&self) -> &Schema {
        &self.analysis
    }

    /// Canonical package/registry projection schema.
    #[must_use]
    pub const fn package_schema(&self) -> &Schema {
        &self.package
    }

    /// Canonical transform schema.
    #[must_use]
    pub const fn transform_schema(&self) -> &Schema {
        &self.transform
    }

    /// Canonical realization schema.
    #[must_use]
    pub const fn realization_schema(&self) -> &Schema {
        &self.realization
    }

    /// Bind qualified model references to the canonical transform schema.
    pub fn transforms<'a>(
        &'a self,
        models: &'a [ModelRef],
    ) -> Result<TransformCodec<'a>, TransformBridgeError> {
        TransformCodec::new(&self.transform, models)
    }

    /// Bind the canonical package/registry projection schema.
    pub fn packages(&self) -> Result<PackageProjectionCodec<'_>, PackageBridgeError> {
        PackageProjectionCodec::new(&self.package)
    }

    /// Bind realization decoding to its existing analysis, transform, and
    /// diagram subjects.
    #[allow(clippy::too_many_arguments)]
    pub fn realizations<'a>(
        &'a self,
        context: &'a MusicalContext,
        abstract_diagram: &'a MusicalDiagram,
        region: &'a MusicalRegion,
        overlay: &'a AnalysisOverlay,
        models: &'a [ModelRef],
    ) -> Result<RealizationCodec<'a>, RealizeBridgeError> {
        RealizationCodec::new(
            &self.realization,
            &self.analysis,
            &self.transform,
            &self.diagram,
            context,
            abstract_diagram,
            region,
            overlay,
            models,
        )
    }

    /// Round-trip one typed identity without erasing its wrapper.
    ///
    /// # Errors
    ///
    /// Returns a strict identity codec diagnostic.
    pub fn round_trip_identity<T>(&self, value: T) -> Result<T, IdentityBridgeError>
    where
        T: PanprotoIdentity,
    {
        decode_identity(&self.identity, &encode_identity(value))
    }

    /// Bind the canonical diagram schema to one context.
    ///
    /// # Errors
    ///
    /// Returns a strict diagram schema diagnostic.
    pub fn diagrams<'a>(
        &'a self,
        context: &'a MusicalContext,
    ) -> Result<DiagramCodec<'a>, crate::DiagramBridgeError> {
        DiagramCodec::new(&self.diagram, context)
    }

    /// Bind the canonical region schema to one context and diagram.
    ///
    /// # Errors
    ///
    /// Returns a strict region schema or subject diagnostic.
    pub fn regions<'a>(
        &'a self,
        context: &'a MusicalContext,
        diagram: &'a MusicalDiagram,
    ) -> Result<RegionCodec<'a>, crate::RegionBridgeError> {
        RegionCodec::new(&self.region, context, diagram)
    }

    /// Bind the canonical analysis schema to one immutable subject.
    ///
    /// # Errors
    ///
    /// Returns a strict analysis schema or subject diagnostic.
    pub fn analyses<'a>(
        &'a self,
        context: &'a MusicalContext,
        diagram: &'a MusicalDiagram,
        region: &'a MusicalRegion,
    ) -> Result<AnalysisCodec<'a>, crate::AnalysisBridgeError> {
        AnalysisCodec::new(&self.analysis, context, diagram, region)
    }
}

impl Default for StructuralRoundTripHarness {
    fn default() -> Self {
        Self::new().expect("canonical in-crate schemas must remain valid")
    }
}

fn harness_error(family: &'static str, error: impl std::fmt::Display) -> StructuralHarnessError {
    StructuralHarnessError {
        family,
        message: error.to_string(),
    }
}

/// Strictly round-trip one complete context through the canonical harness.
///
/// # Errors
///
/// Returns a context schema, value, validation, or identity diagnostic.
pub fn round_trip_context(
    harness: &StructuralRoundTripHarness,
    value: &MusicalContext,
) -> Result<MusicalContext, ContextBridgeError> {
    crate::decode_musical_context(
        harness.context_schema(),
        &crate::encode_musical_context(value),
    )
}
