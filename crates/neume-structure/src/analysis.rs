//! Contextual analyses over immutable musical regions.
//!
//! Analyses are interpretation overlays. They reference a region but never
//! own, replace, or remove the diagram entities selected by that region.
//! Mutually incompatible interpretations may therefore coexist, and selecting
//! a prescriptive analysis for realization creates only an explicit request
//! and derivation link.

use std::collections::BTreeMap;

use neume_core::{CanonicalBytes, SourceSpan};
use serde::{Deserialize, Serialize};

use crate::diagram::canonical_payload;
use crate::reference::{ReferenceError, validate_reference};
use crate::{
    AnalysisFrameRef, AnalysisId, ContextId, DerivationNodeId, DiagramId, DiagramScope,
    ExtensionKey, ExtensionPayload, ModelId, MusicalContext, MusicalRegion, PackageRef,
    RealizationId, RegionId, TheoryId,
};

macro_rules! define_analysis_name {
    ($(#[$meta:meta])* $name:ident, $kind:literal) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Construct a validated stable name.
            ///
            /// # Errors
            ///
            /// Returns [`ReferenceError`] when the name is empty or contains
            /// whitespace or control characters.
            pub fn new(value: impl Into<String>) -> Result<Self, ReferenceError> {
                validate_reference($kind, value).map(Self)
            }

            /// Return the stable text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = ReferenceError;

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

define_analysis_name!(
    /// Stable package-defined kind of an analysis.
    AnalysisKind,
    "analysis kind"
);
define_analysis_name!(
    /// Stable method name recorded in analysis provenance.
    AnalysisMethod,
    "analysis method"
);
define_analysis_name!(
    /// Stable source document, corpus, observation, or artifact reference.
    SourceReference,
    "analysis source reference"
);
define_analysis_name!(
    /// Stable package-defined kind of a deferred realization request.
    RealizationKind,
    "realization kind"
);

/// Exact confidence in the inclusive range zero through one.
///
/// Confidence is stored as a reduced rational instead of a floating-point
/// value, so NaN, infinity, signed zero, and representation-dependent
/// identities are impossible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "ConfidenceWire", into = "ConfidenceWire")]
pub struct Confidence {
    numerator: u32,
    denominator: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct ConfidenceWire {
    numerator: u32,
    denominator: u32,
}

impl Confidence {
    /// Construct and reduce an exact confidence fraction.
    ///
    /// # Errors
    ///
    /// Returns [`AnalysisError::InvalidConfidence`] when the denominator is
    /// zero or the numerator exceeds it.
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, AnalysisError> {
        if denominator == 0 || numerator > denominator {
            return Err(AnalysisError::InvalidConfidence {
                numerator,
                denominator,
            });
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
    pub const fn numerator(self) -> u32 {
        self.numerator
    }

    /// Return the positive reduced denominator.
    #[must_use]
    pub const fn denominator(self) -> u32 {
        self.denominator
    }
}

impl From<Confidence> for ConfidenceWire {
    fn from(value: Confidence) -> Self {
        Self {
            numerator: value.numerator,
            denominator: value.denominator,
        }
    }
}

impl TryFrom<ConfidenceWire> for Confidence {
    type Error = AnalysisError;

    fn try_from(value: ConfidenceWire) -> Result<Self, Self::Error> {
        Self::new(value.numerator, value.denominator)
    }
}

const fn gcd(mut left: u32, mut right: u32) -> u32 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

/// Authority under which an analysis is asserted.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum AnalysisAuthority {
    /// Explicitly authored assertion.
    Authored,
    /// Editorial assertion supplied by a curator or edition.
    Editorial,
    /// Inference produced by an analytical method.
    Inferred,
    /// Tentative analytical hypothesis.
    Hypothesized,
    /// Package-defined authority class.
    PackageDefined(ExtensionKey),
}

/// Whether an analysis describes, prescribes, or records generated material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisStatus {
    /// Interpretation of existing material.
    Descriptive,
    /// Instruction eligible for an explicit later realization request.
    Prescriptive,
    /// Interpretation produced by a generator or inference process.
    Generated,
}

/// One validated source and optional byte range used as evidence.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "ProvenanceSourceWire", into = "ProvenanceSourceWire")]
pub struct ProvenanceSource {
    reference: SourceReference,
    span: Option<SourceSpan>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ProvenanceSourceWire {
    reference: SourceReference,
    span: Option<SourceSpan>,
}

impl ProvenanceSource {
    /// Construct a source reference covering an entire artifact.
    #[must_use]
    pub const fn whole(reference: SourceReference) -> Self {
        Self {
            reference,
            span: None,
        }
    }

    /// Construct a source reference with a validated byte span.
    ///
    /// # Errors
    ///
    /// Returns [`AnalysisError::InvalidSourceSpan`] when a directly
    /// constructed core span is empty or reversed.
    pub fn with_span(reference: SourceReference, span: SourceSpan) -> Result<Self, AnalysisError> {
        let span = SourceSpan::new(span.byte_start, span.byte_end).ok_or(
            AnalysisError::InvalidSourceSpan {
                byte_start: span.byte_start,
                byte_end: span.byte_end,
            },
        )?;
        Ok(Self {
            reference,
            span: Some(span),
        })
    }

    /// Return the stable source reference.
    #[must_use]
    pub const fn reference(&self) -> &SourceReference {
        &self.reference
    }

    /// Return the optional half-open core source span.
    #[must_use]
    pub const fn span(&self) -> Option<SourceSpan> {
        self.span
    }

    fn sort_key(&self) -> (&str, Option<(u32, u32)>) {
        (
            self.reference.as_str(),
            self.span.map(|span| (span.byte_start, span.byte_end)),
        )
    }
}

impl From<ProvenanceSource> for ProvenanceSourceWire {
    fn from(value: ProvenanceSource) -> Self {
        Self {
            reference: value.reference,
            span: value.span,
        }
    }
}

impl TryFrom<ProvenanceSourceWire> for ProvenanceSource {
    type Error = AnalysisError;

    fn try_from(value: ProvenanceSourceWire) -> Result<Self, Self::Error> {
        let span = value
            .span
            .map(|span| {
                SourceSpan::new(span.byte_start, span.byte_end).ok_or(
                    AnalysisError::InvalidSourceSpan {
                        byte_start: span.byte_start,
                        byte_end: span.byte_end,
                    },
                )
            })
            .transpose()?;
        Ok(Self {
            reference: value.reference,
            span,
        })
    }
}

/// Deterministic provenance for an analysis.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "AnalysisProvenanceWire", into = "AnalysisProvenanceWire")]
pub struct AnalysisProvenance {
    method: AnalysisMethod,
    package: PackageRef,
    sources: Vec<ProvenanceSource>,
    parameters: ExtensionPayload,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct AnalysisProvenanceWire {
    method: AnalysisMethod,
    package: PackageRef,
    sources: Vec<ProvenanceSource>,
    parameters: ExtensionPayload,
}

impl AnalysisProvenance {
    /// Construct canonical analysis provenance.
    ///
    /// Source order has no semantic effect.
    ///
    /// # Errors
    ///
    /// Returns [`AnalysisError::DuplicateProvenanceSource`] when the exact
    /// same source and span occur more than once.
    pub fn new(
        method: AnalysisMethod,
        package: PackageRef,
        sources: impl IntoIterator<Item = ProvenanceSource>,
        parameters: ExtensionPayload,
    ) -> Result<Self, AnalysisError> {
        let mut sources = sources.into_iter().collect::<Vec<_>>();
        sources.sort_by(|left, right| left.sort_key().cmp(&right.sort_key()));
        if let Some(duplicate) = sources
            .windows(2)
            .find(|pair| pair[0].sort_key() == pair[1].sort_key())
        {
            return Err(AnalysisError::DuplicateProvenanceSource {
                reference: duplicate[0].reference.clone(),
                span: duplicate[0].span,
            });
        }
        Ok(Self {
            method,
            package,
            sources,
            parameters,
        })
    }

    /// Return the analysis method.
    #[must_use]
    pub const fn method(&self) -> &AnalysisMethod {
        &self.method
    }

    /// Return the package defining the method.
    #[must_use]
    pub const fn package(&self) -> &PackageRef {
        &self.package
    }

    /// Return canonical evidence sources.
    #[must_use]
    pub fn sources(&self) -> &[ProvenanceSource] {
        &self.sources
    }

    /// Return package-defined method parameters.
    #[must_use]
    pub const fn parameters(&self) -> &ExtensionPayload {
        &self.parameters
    }
}

impl From<AnalysisProvenance> for AnalysisProvenanceWire {
    fn from(value: AnalysisProvenance) -> Self {
        Self {
            method: value.method,
            package: value.package,
            sources: value.sources,
            parameters: value.parameters,
        }
    }
}

impl TryFrom<AnalysisProvenanceWire> for AnalysisProvenance {
    type Error = AnalysisError;

    fn try_from(value: AnalysisProvenanceWire) -> Result<Self, Self::Error> {
        Self::new(value.method, value.package, value.sources, value.parameters)
    }
}

/// Validated semantic specification used to construct an [`Analysis`].
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AnalysisSpec {
    frame: AnalysisFrameRef,
    kind: AnalysisKind,
    payload: ExtensionPayload,
    provenance: AnalysisProvenance,
    confidence: Option<Confidence>,
    authority: AnalysisAuthority,
    status: AnalysisStatus,
}

impl AnalysisSpec {
    /// Construct an explicit analysis specification without confidence.
    #[must_use]
    pub const fn new(
        frame: AnalysisFrameRef,
        kind: AnalysisKind,
        payload: ExtensionPayload,
        provenance: AnalysisProvenance,
        authority: AnalysisAuthority,
        status: AnalysisStatus,
    ) -> Self {
        Self {
            frame,
            kind,
            payload,
            provenance,
            confidence: None,
            authority,
            status,
        }
    }

    /// Attach exact confidence.
    #[must_use]
    pub fn with_confidence(mut self, confidence: Confidence) -> Self {
        self.confidence = Some(confidence);
        self
    }

    /// Return the contextual analysis frame.
    #[must_use]
    pub const fn frame(&self) -> &AnalysisFrameRef {
        &self.frame
    }

    /// Return the package-defined analysis kind.
    #[must_use]
    pub const fn kind(&self) -> &AnalysisKind {
        &self.kind
    }

    /// Return the package-defined analytical value.
    #[must_use]
    pub const fn payload(&self) -> &ExtensionPayload {
        &self.payload
    }

    /// Return the analysis provenance.
    #[must_use]
    pub const fn provenance(&self) -> &AnalysisProvenance {
        &self.provenance
    }

    /// Return the exact optional confidence.
    #[must_use]
    pub const fn confidence(&self) -> Option<Confidence> {
        self.confidence
    }

    /// Return the analytical authority.
    #[must_use]
    pub const fn authority(&self) -> &AnalysisAuthority {
        &self.authority
    }

    /// Return descriptive, prescriptive, or generated status.
    #[must_use]
    pub const fn status(&self) -> AnalysisStatus {
        self.status
    }
}

/// One theory/model/context/frame-indexed analysis of a musical region.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "AnalysisWire", into = "AnalysisWire")]
pub struct Analysis {
    id: AnalysisId,
    scope: DiagramScope,
    diagram_id: DiagramId,
    region_id: RegionId,
    frame: AnalysisFrameRef,
    kind: AnalysisKind,
    payload: ExtensionPayload,
    provenance: AnalysisProvenance,
    confidence: Option<Confidence>,
    authority: AnalysisAuthority,
    status: AnalysisStatus,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct AnalysisWire {
    id: AnalysisId,
    scope: DiagramScope,
    diagram_id: DiagramId,
    region_id: RegionId,
    frame: AnalysisFrameRef,
    kind: AnalysisKind,
    payload: ExtensionPayload,
    provenance: AnalysisProvenance,
    confidence: Option<Confidence>,
    authority: AnalysisAuthority,
    status: AnalysisStatus,
}

impl Analysis {
    /// Construct an analysis under an explicit context and immutable region.
    ///
    /// When the context selects an analysis frame, `spec` must use that exact
    /// frame. Contexts without a selected frame permit package-defined frames.
    ///
    /// # Errors
    ///
    /// Returns a typed theory/model/context or frame mismatch.
    pub fn new(
        context: &MusicalContext,
        region: &MusicalRegion,
        spec: AnalysisSpec,
    ) -> Result<Self, AnalysisError> {
        validate_context_scope(context, region.scope())?;
        if let Some(expected) = context.analysis_frame() {
            if expected.id() != spec.frame.id() {
                return Err(AnalysisError::FrameMismatch {
                    expected: expected.id(),
                    actual: spec.frame.id(),
                });
            }
        }
        Ok(Self::from_parts(
            region.scope(),
            region.diagram_id(),
            region.id(),
            spec,
        ))
    }

    fn from_parts(
        scope: DiagramScope,
        diagram_id: DiagramId,
        region_id: RegionId,
        spec: AnalysisSpec,
    ) -> Self {
        let id = derive_analysis_id(scope, diagram_id, region_id, &spec);
        Self {
            id,
            scope,
            diagram_id,
            region_id,
            frame: spec.frame,
            kind: spec.kind,
            payload: spec.payload,
            provenance: spec.provenance,
            confidence: spec.confidence,
            authority: spec.authority,
            status: spec.status,
        }
    }

    /// Return the stable analysis identity.
    #[must_use]
    pub const fn id(&self) -> AnalysisId {
        self.id
    }

    /// Return the theory/model/context scope.
    #[must_use]
    pub const fn scope(&self) -> DiagramScope {
        self.scope
    }

    /// Return the subject diagram identity.
    #[must_use]
    pub const fn diagram_id(&self) -> DiagramId {
        self.diagram_id
    }

    /// Return the subject region identity.
    #[must_use]
    pub const fn region_id(&self) -> RegionId {
        self.region_id
    }

    /// Return the contextual analysis frame.
    #[must_use]
    pub const fn frame(&self) -> &AnalysisFrameRef {
        &self.frame
    }

    /// Return the package-defined analytical kind.
    #[must_use]
    pub const fn kind(&self) -> &AnalysisKind {
        &self.kind
    }

    /// Return the package-defined analytical value.
    #[must_use]
    pub const fn payload(&self) -> &ExtensionPayload {
        &self.payload
    }

    /// Return method, package, source, and parameter provenance.
    #[must_use]
    pub const fn provenance(&self) -> &AnalysisProvenance {
        &self.provenance
    }

    /// Return exact optional confidence.
    #[must_use]
    pub const fn confidence(&self) -> Option<Confidence> {
        self.confidence
    }

    /// Return analytical authority.
    #[must_use]
    pub const fn authority(&self) -> &AnalysisAuthority {
        &self.authority
    }

    /// Return descriptive, prescriptive, or generated status.
    #[must_use]
    pub const fn status(&self) -> AnalysisStatus {
        self.status
    }

    /// Reconstruct the validated semantic specification embedded in this
    /// analysis.
    #[must_use]
    pub fn spec(&self) -> AnalysisSpec {
        AnalysisSpec {
            frame: self.frame.clone(),
            kind: self.kind.clone(),
            payload: self.payload.clone(),
            provenance: self.provenance.clone(),
            confidence: self.confidence,
            authority: self.authority.clone(),
            status: self.status,
        }
    }
}

impl From<Analysis> for AnalysisWire {
    fn from(value: Analysis) -> Self {
        Self {
            id: value.id,
            scope: value.scope,
            diagram_id: value.diagram_id,
            region_id: value.region_id,
            frame: value.frame,
            kind: value.kind,
            payload: value.payload,
            provenance: value.provenance,
            confidence: value.confidence,
            authority: value.authority,
            status: value.status,
        }
    }
}

impl TryFrom<AnalysisWire> for Analysis {
    type Error = AnalysisError;

    fn try_from(value: AnalysisWire) -> Result<Self, Self::Error> {
        let id = value.id;
        let analysis = Self::from_parts(
            value.scope,
            value.diagram_id,
            value.region_id,
            AnalysisSpec {
                frame: value.frame,
                kind: value.kind,
                payload: value.payload,
                provenance: value.provenance,
                confidence: value.confidence,
                authority: value.authority,
                status: value.status,
            },
        );
        if analysis.id != id {
            return Err(AnalysisError::StoredIdentityMismatch {
                carrier: "analysis",
            });
        }
        Ok(analysis)
    }
}

/// Deterministic zero-or-more analysis overlay for one immutable region.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "AnalysisOverlayWire", into = "AnalysisOverlayWire")]
pub struct AnalysisOverlay {
    scope: DiagramScope,
    diagram_id: DiagramId,
    region_id: RegionId,
    analyses: BTreeMap<AnalysisId, Analysis>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct AnalysisOverlayWire {
    scope: DiagramScope,
    diagram_id: DiagramId,
    region_id: RegionId,
    analyses: Vec<Analysis>,
}

impl AnalysisOverlay {
    /// Construct an empty, valid overlay for `region`.
    #[must_use]
    pub fn new(region: &MusicalRegion) -> Self {
        Self {
            scope: region.scope(),
            diagram_id: region.diagram_id(),
            region_id: region.id(),
            analyses: BTreeMap::new(),
        }
    }

    /// Return the theory/model/context scope shared by every analysis.
    #[must_use]
    pub const fn scope(&self) -> DiagramScope {
        self.scope
    }

    /// Return the immutable subject region.
    #[must_use]
    pub const fn region_id(&self) -> RegionId {
        self.region_id
    }

    /// Return the immutable subject diagram.
    #[must_use]
    pub const fn diagram_id(&self) -> DiagramId {
        self.diagram_id
    }

    /// Add a compatible analysis without interpreting compatibility between
    /// package-defined analytical values.
    ///
    /// # Errors
    ///
    /// Returns a typed scope, diagram, region, duplicate, or identity
    /// collision diagnostic.
    pub fn add(&mut self, analysis: Analysis) -> Result<(), AnalysisError> {
        validate_analysis_subject(self.scope, self.diagram_id, self.region_id, &analysis)?;
        if let Some(existing) = self.analyses.get(&analysis.id) {
            return if existing == &analysis {
                Err(AnalysisError::DuplicateAnalysis { id: analysis.id })
            } else {
                Err(AnalysisError::AnalysisIdentityCollision { id: analysis.id })
            };
        }
        self.analyses.insert(analysis.id, analysis);
        Ok(())
    }

    /// Remove one interpretation by stable ID.
    ///
    /// The subject diagram and region are external immutable values and are
    /// therefore unaffected.
    #[must_use]
    pub fn remove(&mut self, id: AnalysisId) -> Option<Analysis> {
        self.analyses.remove(&id)
    }

    /// Return one analysis by stable ID.
    #[must_use]
    pub fn get(&self, id: AnalysisId) -> Option<&Analysis> {
        self.analyses.get(&id)
    }

    /// Iterate over analyses in canonical identity order.
    pub fn analyses(&self) -> impl ExactSizeIterator<Item = &Analysis> {
        self.analyses.values()
    }

    /// Query analyses by package-defined kind.
    pub fn by_kind<'a>(&'a self, kind: &'a AnalysisKind) -> impl Iterator<Item = &'a Analysis> {
        self.analyses
            .values()
            .filter(move |analysis| analysis.kind == *kind)
    }

    /// Query analyses by frame identity.
    pub fn by_frame(&self, frame: &AnalysisFrameRef) -> impl Iterator<Item = &Analysis> {
        let frame_id = frame.id();
        self.analyses
            .values()
            .filter(move |analysis| analysis.frame.id() == frame_id)
    }

    /// Query analyses by kind and frame.
    pub fn by_kind_and_frame<'a>(
        &'a self,
        kind: &'a AnalysisKind,
        frame: &AnalysisFrameRef,
    ) -> impl Iterator<Item = &'a Analysis> {
        let frame_id = frame.id();
        self.analyses
            .values()
            .filter(move |analysis| analysis.kind == *kind && analysis.frame.id() == frame_id)
    }

    /// Return the number of attached analyses.
    #[must_use]
    pub fn len(&self) -> usize {
        self.analyses.len()
    }

    /// Return whether the region has zero attached analyses.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.analyses.is_empty()
    }

    /// Select a prescriptive analysis for a later realization.
    ///
    /// This method records a request and a pending derivation edge. It does not
    /// choose performers, rewrite the diagram, schedule events, or realize
    /// sound.
    ///
    /// # Errors
    ///
    /// Returns [`AnalysisError::MissingAnalysis`] when `analysis_id` is not in
    /// the overlay or [`AnalysisError::AnalysisNotPrescriptive`] for any other
    /// status.
    pub fn select_for_realization(
        &self,
        analysis_id: AnalysisId,
        kind: RealizationKind,
        payload: ExtensionPayload,
    ) -> Result<AnalysisRealizationRequest, AnalysisError> {
        let analysis = self
            .analyses
            .get(&analysis_id)
            .ok_or(AnalysisError::MissingAnalysis { id: analysis_id })?;
        if analysis.status != AnalysisStatus::Prescriptive {
            return Err(AnalysisError::AnalysisNotPrescriptive {
                id: analysis_id,
                status: analysis.status,
            });
        }
        Ok(AnalysisRealizationRequest::from_analysis(
            analysis, kind, payload,
        ))
    }

    fn from_wire(value: AnalysisOverlayWire) -> Result<Self, AnalysisError> {
        let mut overlay = Self {
            scope: value.scope,
            diagram_id: value.diagram_id,
            region_id: value.region_id,
            analyses: BTreeMap::new(),
        };
        for analysis in value.analyses {
            overlay.add(analysis)?;
        }
        Ok(overlay)
    }
}

impl From<AnalysisOverlay> for AnalysisOverlayWire {
    fn from(value: AnalysisOverlay) -> Self {
        Self {
            scope: value.scope,
            diagram_id: value.diagram_id,
            region_id: value.region_id,
            analyses: value.analyses.into_values().collect(),
        }
    }
}

impl TryFrom<AnalysisOverlayWire> for AnalysisOverlay {
    type Error = AnalysisError;

    fn try_from(value: AnalysisOverlayWire) -> Result<Self, Self::Error> {
        Self::from_wire(value)
    }
}

/// Explicit derivation edge from a prescriptive analysis to a pending node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AnalysisDerivationEdge {
    source_analysis_id: AnalysisId,
    target_node_id: DerivationNodeId,
}

impl AnalysisDerivationEdge {
    /// Return the selected source analysis.
    #[must_use]
    pub const fn source_analysis_id(self) -> AnalysisId {
        self.source_analysis_id
    }

    /// Return the pending derivation node created for the request.
    #[must_use]
    pub const fn target_node_id(self) -> DerivationNodeId {
        self.target_node_id
    }
}

/// Deferred realization request selected from a prescriptive analysis.
///
/// This carrier has no result entities. Realization is intentionally deferred
/// to later structural and runtime layers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    try_from = "AnalysisRealizationRequestWire",
    into = "AnalysisRealizationRequestWire"
)]
pub struct AnalysisRealizationRequest {
    id: RealizationId,
    scope: DiagramScope,
    diagram_id: DiagramId,
    region_id: RegionId,
    edge: AnalysisDerivationEdge,
    kind: RealizationKind,
    payload: ExtensionPayload,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct AnalysisRealizationRequestWire {
    id: RealizationId,
    scope: DiagramScope,
    diagram_id: DiagramId,
    region_id: RegionId,
    source_status: AnalysisStatus,
    edge: AnalysisDerivationEdge,
    kind: RealizationKind,
    payload: ExtensionPayload,
}

impl AnalysisRealizationRequest {
    fn from_analysis(
        analysis: &Analysis,
        kind: RealizationKind,
        payload: ExtensionPayload,
    ) -> Self {
        let canonical = canonical_realization_request(
            analysis.scope,
            analysis.diagram_id,
            analysis.region_id,
            analysis.id,
            &kind,
            &payload,
        );
        let id = RealizationId::from_parent(analysis.id, &canonical);
        let mut edge_canonical = CanonicalBytes::new();
        edge_canonical.push_str("edge", "analysis-selected-for-realization");
        edge_canonical.push_id("analysis", analysis.id.semantic_id());
        edge_canonical.push_id("request", id.semantic_id());
        let edge = AnalysisDerivationEdge {
            source_analysis_id: analysis.id,
            target_node_id: DerivationNodeId::from_parent(analysis.id, &edge_canonical),
        };
        Self {
            id,
            scope: analysis.scope,
            diagram_id: analysis.diagram_id,
            region_id: analysis.region_id,
            edge,
            kind,
            payload,
        }
    }

    /// Return the stable realization-request identity.
    #[must_use]
    pub const fn id(&self) -> RealizationId {
        self.id
    }

    /// Return the theory/model/context scope.
    #[must_use]
    pub const fn scope(&self) -> DiagramScope {
        self.scope
    }

    /// Return the source diagram identity.
    #[must_use]
    pub const fn diagram_id(&self) -> DiagramId {
        self.diagram_id
    }

    /// Return the source region identity.
    #[must_use]
    pub const fn region_id(&self) -> RegionId {
        self.region_id
    }

    /// Return the explicit pending derivation edge.
    #[must_use]
    pub const fn edge(&self) -> AnalysisDerivationEdge {
        self.edge
    }

    /// Return the package-defined request kind.
    #[must_use]
    pub const fn kind(&self) -> &RealizationKind {
        &self.kind
    }

    /// Return package-defined request parameters.
    #[must_use]
    pub const fn payload(&self) -> &ExtensionPayload {
        &self.payload
    }
}

impl From<AnalysisRealizationRequest> for AnalysisRealizationRequestWire {
    fn from(value: AnalysisRealizationRequest) -> Self {
        Self {
            id: value.id,
            scope: value.scope,
            diagram_id: value.diagram_id,
            region_id: value.region_id,
            source_status: AnalysisStatus::Prescriptive,
            edge: value.edge,
            kind: value.kind,
            payload: value.payload,
        }
    }
}

impl TryFrom<AnalysisRealizationRequestWire> for AnalysisRealizationRequest {
    type Error = AnalysisError;

    fn try_from(value: AnalysisRealizationRequestWire) -> Result<Self, Self::Error> {
        if value.source_status != AnalysisStatus::Prescriptive {
            return Err(AnalysisError::RequestSourceNotPrescriptive {
                status: value.source_status,
            });
        }
        let canonical = canonical_realization_request(
            value.scope,
            value.diagram_id,
            value.region_id,
            value.edge.source_analysis_id,
            &value.kind,
            &value.payload,
        );
        let expected_id = RealizationId::from_parent(value.edge.source_analysis_id, &canonical);
        if expected_id != value.id {
            return Err(AnalysisError::StoredIdentityMismatch {
                carrier: "realization request",
            });
        }
        let mut edge_canonical = CanonicalBytes::new();
        edge_canonical.push_str("edge", "analysis-selected-for-realization");
        edge_canonical.push_id("analysis", value.edge.source_analysis_id.semantic_id());
        edge_canonical.push_id("request", expected_id.semantic_id());
        let expected_target =
            DerivationNodeId::from_parent(value.edge.source_analysis_id, &edge_canonical);
        if expected_target != value.edge.target_node_id {
            return Err(AnalysisError::StoredIdentityMismatch {
                carrier: "derivation edge",
            });
        }
        Ok(Self {
            id: expected_id,
            scope: value.scope,
            diagram_id: value.diagram_id,
            region_id: value.region_id,
            edge: value.edge,
            kind: value.kind,
            payload: value.payload,
        })
    }
}

/// Analysis construction, overlay, or realization-selection diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AnalysisError {
    /// Stable analysis text was invalid.
    #[error(transparent)]
    Reference(#[from] ReferenceError),
    /// Confidence was not in the exact interval zero through one.
    #[error("confidence must satisfy 0 <= numerator <= denominator, got {numerator}/{denominator}")]
    InvalidConfidence {
        /// Supplied numerator.
        numerator: u32,
        /// Supplied denominator.
        denominator: u32,
    },
    /// A core source span was empty or reversed.
    #[error("source span must satisfy byte_start < byte_end, got [{byte_start}..{byte_end})")]
    InvalidSourceSpan {
        /// Inclusive byte start.
        byte_start: u32,
        /// Exclusive byte end.
        byte_end: u32,
    },
    /// Identical source evidence occurred twice.
    #[error(
        "provenance source `{}` with span {span:?} occurs more than once",
        reference.as_str()
    )]
    DuplicateProvenanceSource {
        /// Duplicate source.
        reference: SourceReference,
        /// Duplicate optional byte span.
        span: Option<SourceSpan>,
    },
    /// Context and region theory identities differed.
    #[error("analysis context theory {expected} does not match region theory {actual}")]
    TheoryMismatch {
        /// Context theory.
        expected: TheoryId,
        /// Region theory.
        actual: TheoryId,
    },
    /// Context and region model identities differed.
    #[error("analysis context model {expected} does not match region model {actual}")]
    ModelMismatch {
        /// Context model.
        expected: ModelId,
        /// Region model.
        actual: ModelId,
    },
    /// Context and region context identities differed.
    #[error("analysis context {expected} does not match region context {actual}")]
    ContextMismatch {
        /// Selected context.
        expected: ContextId,
        /// Region context.
        actual: ContextId,
    },
    /// Analysis frame differed from the context-selected frame.
    #[error("analysis frame {actual} does not match context frame {expected}")]
    FrameMismatch {
        /// Context-selected frame.
        expected: AnalysisId,
        /// Supplied frame.
        actual: AnalysisId,
    },
    /// Analysis and overlay diagram identities differed.
    #[error("analysis diagram {actual} does not match overlay diagram {expected}")]
    DiagramMismatch {
        /// Overlay diagram.
        expected: DiagramId,
        /// Analysis diagram.
        actual: DiagramId,
    },
    /// Analysis and overlay region identities differed.
    #[error("analysis region {actual} does not match overlay region {expected}")]
    RegionMismatch {
        /// Overlay region.
        expected: RegionId,
        /// Analysis region.
        actual: RegionId,
    },
    /// The same analysis was inserted twice.
    #[error("analysis {id} occurs more than once")]
    DuplicateAnalysis {
        /// Duplicate analysis identity.
        id: AnalysisId,
    },
    /// Unequal analyses unexpectedly shared a semantic identity.
    #[error("unequal analyses share identity {id}")]
    AnalysisIdentityCollision {
        /// Colliding identity.
        id: AnalysisId,
    },
    /// Requested analysis was absent from the overlay.
    #[error("overlay does not contain analysis {id}")]
    MissingAnalysis {
        /// Missing analysis identity.
        id: AnalysisId,
    },
    /// Realization selection was attempted from a non-prescriptive analysis.
    #[error("analysis {id} has {status:?} status and cannot be selected for realization")]
    AnalysisNotPrescriptive {
        /// Selected analysis.
        id: AnalysisId,
        /// Ineligible status.
        status: AnalysisStatus,
    },
    /// Serialized request did not claim prescriptive source status.
    #[error("realization request source must be prescriptive, got {status:?}")]
    RequestSourceNotPrescriptive {
        /// Invalid stored source status.
        status: AnalysisStatus,
    },
    /// Stored semantic identity did not match canonical content.
    #[error("stored {carrier} identity does not match canonical semantic content")]
    StoredIdentityMismatch {
        /// Carrier whose identity was invalid.
        carrier: &'static str,
    },
}

fn validate_context_scope(
    context: &MusicalContext,
    actual: DiagramScope,
) -> Result<(), AnalysisError> {
    if context.theory().id() != actual.theory_id() {
        return Err(AnalysisError::TheoryMismatch {
            expected: context.theory().id(),
            actual: actual.theory_id(),
        });
    }
    if context.model().id() != actual.model_id() {
        return Err(AnalysisError::ModelMismatch {
            expected: context.model().id(),
            actual: actual.model_id(),
        });
    }
    if context.id() != actual.context_id() {
        return Err(AnalysisError::ContextMismatch {
            expected: context.id(),
            actual: actual.context_id(),
        });
    }
    Ok(())
}

fn validate_analysis_subject(
    scope: DiagramScope,
    diagram_id: DiagramId,
    region_id: RegionId,
    analysis: &Analysis,
) -> Result<(), AnalysisError> {
    if scope.theory_id() != analysis.scope.theory_id() {
        return Err(AnalysisError::TheoryMismatch {
            expected: scope.theory_id(),
            actual: analysis.scope.theory_id(),
        });
    }
    if scope.model_id() != analysis.scope.model_id() {
        return Err(AnalysisError::ModelMismatch {
            expected: scope.model_id(),
            actual: analysis.scope.model_id(),
        });
    }
    if scope.context_id() != analysis.scope.context_id() {
        return Err(AnalysisError::ContextMismatch {
            expected: scope.context_id(),
            actual: analysis.scope.context_id(),
        });
    }
    if diagram_id != analysis.diagram_id {
        return Err(AnalysisError::DiagramMismatch {
            expected: diagram_id,
            actual: analysis.diagram_id,
        });
    }
    if region_id != analysis.region_id {
        return Err(AnalysisError::RegionMismatch {
            expected: region_id,
            actual: analysis.region_id,
        });
    }
    Ok(())
}

fn derive_analysis_id(
    scope: DiagramScope,
    diagram_id: DiagramId,
    region_id: RegionId,
    spec: &AnalysisSpec,
) -> AnalysisId {
    let mut canonical = CanonicalBytes::new();
    push_scope(&mut canonical, scope);
    canonical.push_id("diagram", diagram_id.semantic_id());
    canonical.push_id("region", region_id.semantic_id());
    canonical.push_id("frame", spec.frame.id().semantic_id());
    canonical.push_str("kind", spec.kind.as_str());
    canonical.push_bytes("payload", &canonical_payload(&spec.payload));
    push_provenance(&mut canonical, &spec.provenance);
    match spec.confidence {
        Some(confidence) => {
            canonical.push_bool("has_confidence", true);
            canonical.push_u64("confidence_numerator", u64::from(confidence.numerator));
            canonical.push_u64("confidence_denominator", u64::from(confidence.denominator));
        }
        None => canonical.push_bool("has_confidence", false),
    }
    push_authority(&mut canonical, &spec.authority);
    canonical.push_str("status", status_name(spec.status));
    AnalysisId::from_parent(region_id, &canonical)
}

fn canonical_realization_request(
    scope: DiagramScope,
    diagram_id: DiagramId,
    region_id: RegionId,
    analysis_id: AnalysisId,
    kind: &RealizationKind,
    payload: &ExtensionPayload,
) -> CanonicalBytes {
    let mut canonical = CanonicalBytes::new();
    push_scope(&mut canonical, scope);
    canonical.push_id("diagram", diagram_id.semantic_id());
    canonical.push_id("region", region_id.semantic_id());
    canonical.push_id("analysis", analysis_id.semantic_id());
    canonical.push_str("source_status", "prescriptive");
    canonical.push_str("kind", kind.as_str());
    canonical.push_bytes("payload", &canonical_payload(payload));
    canonical
}

fn push_scope(canonical: &mut CanonicalBytes, scope: DiagramScope) {
    canonical.push_id("theory", scope.theory_id().semantic_id());
    canonical.push_id("model", scope.model_id().semantic_id());
    canonical.push_id("context", scope.context_id().semantic_id());
}

fn push_provenance(canonical: &mut CanonicalBytes, provenance: &AnalysisProvenance) {
    canonical.push_str("method", provenance.method.as_str());
    canonical.push_str("package_key", provenance.package.key());
    canonical.push_str("package_version", provenance.package.version());
    canonical.push_u64(
        "source_count",
        u64::try_from(provenance.sources.len()).expect("source count must fit u64"),
    );
    for source in &provenance.sources {
        canonical.push_str("source", source.reference.as_str());
        match source.span {
            Some(span) => {
                canonical.push_bool("has_span", true);
                canonical.push_u64("byte_start", u64::from(span.byte_start));
                canonical.push_u64("byte_end", u64::from(span.byte_end));
            }
            None => canonical.push_bool("has_span", false),
        }
    }
    canonical.push_bytes("parameters", &canonical_payload(&provenance.parameters));
}

fn push_authority(canonical: &mut CanonicalBytes, authority: &AnalysisAuthority) {
    match authority {
        AnalysisAuthority::Authored => canonical.push_str("authority", "authored"),
        AnalysisAuthority::Editorial => canonical.push_str("authority", "editorial"),
        AnalysisAuthority::Inferred => canonical.push_str("authority", "inferred"),
        AnalysisAuthority::Hypothesized => canonical.push_str("authority", "hypothesized"),
        AnalysisAuthority::PackageDefined(kind) => {
            canonical.push_str("authority", "package_defined");
            canonical.push_str("authority_kind", kind.as_str());
        }
    }
}

const fn status_name(status: AnalysisStatus) -> &'static str {
    match status {
        AnalysisStatus::Descriptive => "descriptive",
        AnalysisStatus::Prescriptive => "prescriptive",
        AnalysisStatus::Generated => "generated",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::{
        DeterministicSeedPath, Entity, EntityKey, EntityKind, ExtensionField, ExtensionText,
        ExtensionValue, FiniteInterval, ModelContextRequirements, ModelRef, MusicalDiagram,
        RegionSupport, TemporalContext, TheoryRef,
    };

    fn frame(key: &str) -> AnalysisFrameRef {
        AnalysisFrameRef::new(key, "1").unwrap()
    }

    fn context(
        theory_key: &str,
        model_key: &str,
        seed: u64,
        selected_frame: Option<AnalysisFrameRef>,
    ) -> MusicalContext {
        let theory = TheoryRef::new(theory_key, "1").unwrap();
        let model =
            ModelRef::new(&theory, model_key, "1", ModelContextRequirements::default()).unwrap();
        let builder = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(seed),
        );
        match selected_frame {
            Some(frame) => builder.with_analysis_frame(frame).build().unwrap(),
            None => builder.build().unwrap(),
        }
    }

    fn extension_key(value: &str) -> ExtensionKey {
        ExtensionKey::new(value).unwrap()
    }

    fn payload(
        fields: impl IntoIterator<Item = (&'static str, ExtensionValue)>,
    ) -> ExtensionPayload {
        ExtensionPayload::from_fields(
            fields
                .into_iter()
                .map(|(key, value)| ExtensionField::new(extension_key(key), value)),
        )
        .unwrap()
    }

    fn source(reference: &str) -> ProvenanceSource {
        ProvenanceSource::whole(SourceReference::new(reference).unwrap())
    }

    fn provenance(sources: impl IntoIterator<Item = ProvenanceSource>) -> AnalysisProvenance {
        AnalysisProvenance::new(
            AnalysisMethod::new("method.fixture").unwrap(),
            PackageRef::new("package.fixture", "1.0.0").unwrap(),
            sources,
            ExtensionPayload::new(),
        )
        .unwrap()
    }

    fn diagram_and_region(context: &MusicalContext) -> (MusicalDiagram, MusicalRegion, Entity) {
        let entity = Entity::new(
            context,
            EntityKey::new("sounding-material").unwrap(),
            EntityKind::new("material.sounding").unwrap(),
            ExtensionPayload::new(),
        );
        let mut builder = MusicalDiagram::builder(context);
        builder.add_entity(entity.clone()).unwrap();
        let diagram = builder.build().unwrap();
        let region = MusicalRegion::new(
            &diagram,
            RegionSupport::Interval(FiniteInterval::new(0, 1_920).unwrap()),
            [entity.id()],
            [],
        )
        .unwrap();
        (diagram, region, entity)
    }

    fn analysis(
        context: &MusicalContext,
        region: &MusicalRegion,
        frame: AnalysisFrameRef,
        kind: &str,
        status: AnalysisStatus,
    ) -> Analysis {
        Analysis::new(
            context,
            region,
            AnalysisSpec::new(
                frame,
                AnalysisKind::new(kind).unwrap(),
                ExtensionPayload::new(),
                provenance([]),
                AnalysisAuthority::Authored,
                status,
            ),
        )
        .unwrap()
    }

    #[test]
    fn incompatible_tonal_and_set_class_analyses_coexist_and_are_queryable() {
        let context = context("theory.plural", "model.open-analysis", 1, None);
        let (_, region, _) = diagram_and_region(&context);
        let tonal_frame = frame("frame.tonal");
        let set_frame = frame("frame.pitch-class-set");
        let tonal_kind = AnalysisKind::new("tonal.roman-numeral").unwrap();
        let set_kind = AnalysisKind::new("set-class.forte").unwrap();
        let tonal = Analysis::new(
            &context,
            &region,
            AnalysisSpec::new(
                tonal_frame.clone(),
                tonal_kind.clone(),
                payload([
                    (
                        "label",
                        ExtensionValue::Text(ExtensionText::new("V7/IV").unwrap()),
                    ),
                    (
                        "root",
                        ExtensionValue::Symbol(extension_key("pitch-class.g")),
                    ),
                ]),
                provenance([source("score.example")]),
                AnalysisAuthority::Authored,
                AnalysisStatus::Descriptive,
            )
            .with_confidence(Confidence::new(9, 10).unwrap()),
        )
        .unwrap();
        let set_class = Analysis::new(
            &context,
            &region,
            AnalysisSpec::new(
                set_frame.clone(),
                set_kind.clone(),
                payload([
                    (
                        "forte",
                        ExtensionValue::Text(ExtensionText::new("4-Z29").unwrap()),
                    ),
                    (
                        "prime-form",
                        ExtensionValue::Sequence(
                            [0_u64, 1, 3, 7]
                                .map(ExtensionValue::Count)
                                .into_iter()
                                .collect(),
                        ),
                    ),
                ]),
                provenance([source("pcset.analysis")]),
                AnalysisAuthority::Inferred,
                AnalysisStatus::Descriptive,
            )
            .with_confidence(Confidence::new(3, 4).unwrap()),
        )
        .unwrap();

        let mut overlay = AnalysisOverlay::new(&region);
        overlay.add(tonal.clone()).unwrap();
        overlay.add(set_class.clone()).unwrap();
        assert_eq!(overlay.len(), 2);
        assert_eq!(overlay.by_kind(&tonal_kind).count(), 1);
        assert_eq!(overlay.by_kind(&set_kind).count(), 1);
        assert_eq!(overlay.by_frame(&tonal_frame).count(), 1);
        assert_eq!(
            overlay
                .by_kind_and_frame(&set_kind, &set_frame)
                .next()
                .unwrap()
                .id(),
            set_class.id()
        );
        assert_eq!(overlay.get(tonal.id()), Some(&tonal));
    }

    #[test]
    fn zero_analyses_are_valid_and_removal_cannot_remove_material() {
        let context = context("theory.overlay", "model.overlay", 1, None);
        let (diagram, region, entity) = diagram_and_region(&context);
        let mut overlay = AnalysisOverlay::new(&region);
        assert!(overlay.is_empty());
        assert_eq!(
            serde_json::from_str::<AnalysisOverlay>(&serde_json::to_string(&overlay).unwrap())
                .unwrap(),
            overlay
        );

        let interpretation = analysis(
            &context,
            &region,
            frame("frame.generic"),
            "generic.label",
            AnalysisStatus::Descriptive,
        );
        let analysis_id = interpretation.id();
        let diagram_id = diagram.id();
        let region_id = region.id();
        overlay.add(interpretation.clone()).unwrap();
        assert_eq!(overlay.remove(analysis_id), Some(interpretation));
        assert!(overlay.is_empty());

        assert_eq!(diagram.id(), diagram_id);
        assert_eq!(region.id(), region_id);
        assert_eq!(diagram.entity(entity.id()), Some(&entity));
        assert_eq!(region.entities().collect::<Vec<_>>(), vec![entity.id()]);
    }

    #[test]
    fn confidence_authority_and_source_ranges_are_unambiguous_and_validated() {
        assert_eq!(
            Confidence::new(1, 0).unwrap_err(),
            AnalysisError::InvalidConfidence {
                numerator: 1,
                denominator: 0
            }
        );
        assert_eq!(
            Confidence::new(3, 2).unwrap_err(),
            AnalysisError::InvalidConfidence {
                numerator: 3,
                denominator: 2
            }
        );
        assert_eq!(
            Confidence::new(50, 100).unwrap(),
            Confidence::new(1, 2).unwrap()
        );
        assert_eq!(
            Confidence::new(0, 99).unwrap(),
            Confidence::new(0, 1).unwrap()
        );

        let malformed = SourceSpan {
            byte_start: 20,
            byte_end: 10,
        };
        assert_eq!(
            ProvenanceSource::with_span(SourceReference::new("score.invalid").unwrap(), malformed,)
                .unwrap_err(),
            AnalysisError::InvalidSourceSpan {
                byte_start: 20,
                byte_end: 10
            }
        );
        let valid = ProvenanceSource::with_span(
            SourceReference::new("score.valid").unwrap(),
            SourceSpan::new(10, 20).unwrap(),
        )
        .unwrap();
        assert_eq!(valid.span().unwrap().len(), 10);

        let invalid_authority = serde_json::json!({"kind": "package_defined", "value": ""});
        assert!(
            serde_json::from_value::<AnalysisAuthority>(invalid_authority)
                .unwrap_err()
                .to_string()
                .contains("must not be empty")
        );
    }

    #[test]
    fn provenance_and_identity_are_canonical_across_source_order() {
        let context = context("theory.provenance", "model.provenance", 1, None);
        let (_, region, _) = diagram_and_region(&context);
        let score = ProvenanceSource::with_span(
            SourceReference::new("score.main").unwrap(),
            SourceSpan::new(10, 20).unwrap(),
        )
        .unwrap();
        let corpus = source("corpus.reference");
        let first_provenance = provenance([score.clone(), corpus.clone()]);
        let second_provenance = provenance([corpus.clone(), score.clone()]);
        assert_eq!(first_provenance, second_provenance);

        let first = Analysis::new(
            &context,
            &region,
            AnalysisSpec::new(
                frame("frame.provenance"),
                AnalysisKind::new("motif.identity").unwrap(),
                ExtensionPayload::new(),
                first_provenance,
                AnalysisAuthority::Editorial,
                AnalysisStatus::Descriptive,
            )
            .with_confidence(Confidence::new(2, 4).unwrap()),
        )
        .unwrap();
        let second = Analysis::new(
            &context,
            &region,
            AnalysisSpec::new(
                frame("frame.provenance"),
                AnalysisKind::new("motif.identity").unwrap(),
                ExtensionPayload::new(),
                second_provenance,
                AnalysisAuthority::Editorial,
                AnalysisStatus::Descriptive,
            )
            .with_confidence(Confidence::new(1, 2).unwrap()),
        )
        .unwrap();
        assert_eq!(first.id(), second.id());

        assert!(matches!(
            AnalysisProvenance::new(
                AnalysisMethod::new("method.duplicate").unwrap(),
                PackageRef::new("package.fixture", "1").unwrap(),
                [score.clone(), score],
                ExtensionPayload::new(),
            ),
            Err(AnalysisError::DuplicateProvenanceSource { .. })
        ));
    }

    #[test]
    fn descriptive_prescriptive_and_generated_statuses_remain_explicit() {
        let context = context("theory.status", "model.status", 1, None);
        let (_, region, _) = diagram_and_region(&context);
        let descriptive = analysis(
            &context,
            &region,
            frame("frame.status"),
            "analysis.descriptive",
            AnalysisStatus::Descriptive,
        );
        let prescriptive = analysis(
            &context,
            &region,
            frame("frame.status"),
            "analysis.prescriptive",
            AnalysisStatus::Prescriptive,
        );
        let generated = analysis(
            &context,
            &region,
            frame("frame.status"),
            "analysis.generated",
            AnalysisStatus::Generated,
        );
        assert_ne!(descriptive.id(), prescriptive.id());
        assert_ne!(prescriptive.id(), generated.id());

        let mut overlay = AnalysisOverlay::new(&region);
        overlay.add(descriptive.clone()).unwrap();
        overlay.add(prescriptive.clone()).unwrap();
        overlay.add(generated.clone()).unwrap();
        assert_eq!(overlay.len(), 3);
        assert_eq!(descriptive.status(), AnalysisStatus::Descriptive);
        assert_eq!(prescriptive.status(), AnalysisStatus::Prescriptive);
        assert_eq!(generated.status(), AnalysisStatus::Generated);
        assert!(matches!(
            overlay.select_for_realization(
                descriptive.id(),
                RealizationKind::new("realize.notes").unwrap(),
                ExtensionPayload::new(),
            ),
            Err(AnalysisError::AnalysisNotPrescriptive {
                status: AnalysisStatus::Descriptive,
                ..
            })
        ));
        assert!(matches!(
            overlay.select_for_realization(
                generated.id(),
                RealizationKind::new("realize.notes").unwrap(),
                ExtensionPayload::new(),
            ),
            Err(AnalysisError::AnalysisNotPrescriptive {
                status: AnalysisStatus::Generated,
                ..
            })
        ));
    }

    #[test]
    fn prescriptive_selection_records_a_new_deferred_derivation_link() {
        let context = context("theory.realize", "model.realize", 1, None);
        let (diagram, region, entity) = diagram_and_region(&context);
        let prescriptive = analysis(
            &context,
            &region,
            frame("frame.realize"),
            "voicing.plan",
            AnalysisStatus::Prescriptive,
        );
        let mut overlay = AnalysisOverlay::new(&region);
        overlay.add(prescriptive.clone()).unwrap();
        let request_payload = payload([("voices", ExtensionValue::Count(4))]);
        let request = overlay
            .select_for_realization(
                prescriptive.id(),
                RealizationKind::new("realize.ensemble-voicing").unwrap(),
                request_payload.clone(),
            )
            .unwrap();

        assert_eq!(request.edge().source_analysis_id(), prescriptive.id());
        assert_eq!(request.region_id(), region.id());
        assert_eq!(request.diagram_id(), diagram.id());
        assert_eq!(request.payload(), &request_payload);
        assert_eq!(overlay.len(), 1);
        assert_eq!(diagram.entity(entity.id()), Some(&entity));
        assert_eq!(
            serde_json::from_str::<AnalysisRealizationRequest>(
                &serde_json::to_string(&request).unwrap()
            )
            .unwrap(),
            request
        );

        let repeated = overlay
            .select_for_realization(
                prescriptive.id(),
                RealizationKind::new("realize.ensemble-voicing").unwrap(),
                request_payload,
            )
            .unwrap();
        assert_eq!(request.id(), repeated.id());
        assert_eq!(
            request.edge().target_node_id(),
            repeated.edge().target_node_id()
        );

        let mut tampered = serde_json::to_value(&request).unwrap();
        tampered["edge"]["target_node_id"] =
            Value::String(DerivationNodeId::from_canonical_slice(b"tampered").to_string());
        let error = serde_json::from_value::<AnalysisRealizationRequest>(tampered).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("stored derivation edge identity")
        );

        let mut wrong_status = serde_json::to_value(&request).unwrap();
        wrong_status["source_status"] = Value::String("descriptive".to_owned());
        let error = serde_json::from_value::<AnalysisRealizationRequest>(wrong_status).unwrap_err();
        assert!(error.to_string().contains("source must be prescriptive"));
    }

    #[test]
    fn scope_frame_region_and_diagram_mismatches_are_typed() {
        let base_context = context("theory.base", "model.base", 1, None);
        let (base_diagram, base_region, base_entity) = diagram_and_region(&base_context);
        let spec = || {
            AnalysisSpec::new(
                frame("frame.scope"),
                AnalysisKind::new("analysis.scope").unwrap(),
                ExtensionPayload::new(),
                provenance([]),
                AnalysisAuthority::Authored,
                AnalysisStatus::Descriptive,
            )
        };

        let foreign_theory = context("theory.foreign", "model.base", 1, None);
        assert!(matches!(
            Analysis::new(&foreign_theory, &base_region, spec()),
            Err(AnalysisError::TheoryMismatch { .. })
        ));
        let foreign_model = context("theory.base", "model.foreign", 1, None);
        assert!(matches!(
            Analysis::new(&foreign_model, &base_region, spec()),
            Err(AnalysisError::ModelMismatch { .. })
        ));
        let foreign_context = context("theory.base", "model.base", 2, None);
        assert!(matches!(
            Analysis::new(&foreign_context, &base_region, spec()),
            Err(AnalysisError::ContextMismatch { .. })
        ));

        let selected_frame = frame("frame.selected");
        let framed_context = context(
            "theory.framed",
            "model.framed",
            1,
            Some(selected_frame.clone()),
        );
        let (_, framed_region, _) = diagram_and_region(&framed_context);
        assert!(matches!(
            Analysis::new(
                &framed_context,
                &framed_region,
                AnalysisSpec::new(
                    frame("frame.wrong"),
                    AnalysisKind::new("analysis.frame").unwrap(),
                    ExtensionPayload::new(),
                    provenance([]),
                    AnalysisAuthority::Authored,
                    AnalysisStatus::Descriptive,
                ),
            ),
            Err(AnalysisError::FrameMismatch { .. })
        ));

        let first_region = MusicalRegion::new(
            &base_diagram,
            RegionSupport::Point(0),
            [base_entity.id()],
            [],
        )
        .unwrap();
        let second_region = MusicalRegion::new(
            &base_diagram,
            RegionSupport::Point(1),
            [base_entity.id()],
            [],
        )
        .unwrap();
        let second_analysis = analysis(
            &base_context,
            &second_region,
            frame("frame.region"),
            "analysis.region",
            AnalysisStatus::Descriptive,
        );
        let mut overlay = AnalysisOverlay::new(&first_region);
        assert!(matches!(
            overlay.add(second_analysis),
            Err(AnalysisError::RegionMismatch { .. })
        ));

        let mut expanded_builder = MusicalDiagram::builder(&base_context);
        expanded_builder.add_entity(base_entity.clone()).unwrap();
        let extra = Entity::new(
            &base_context,
            EntityKey::new("extra").unwrap(),
            EntityKind::new("material.extra").unwrap(),
            ExtensionPayload::new(),
        );
        expanded_builder.add_entity(extra).unwrap();
        let expanded = expanded_builder.build().unwrap();
        let expanded_region =
            MusicalRegion::new(&expanded, RegionSupport::Point(2), [base_entity.id()], []).unwrap();
        let expanded_analysis = analysis(
            &base_context,
            &expanded_region,
            frame("frame.diagram"),
            "analysis.diagram",
            AnalysisStatus::Descriptive,
        );
        assert!(matches!(
            overlay.add(expanded_analysis),
            Err(AnalysisError::DiagramMismatch { .. })
        ));
    }

    #[test]
    fn analysis_overlay_and_request_serde_reject_semantic_tampering() {
        let context = context("theory.serde", "model.serde", 1, None);
        let (_, region, _) = diagram_and_region(&context);
        let interpreted = Analysis::new(
            &context,
            &region,
            AnalysisSpec::new(
                frame("frame.serde"),
                AnalysisKind::new("analysis.serde").unwrap(),
                payload([("value", ExtensionValue::Integer(3))]),
                provenance([source("score.serde")]),
                AnalysisAuthority::Hypothesized,
                AnalysisStatus::Descriptive,
            ),
        )
        .unwrap();
        let mut overlay = AnalysisOverlay::new(&region);
        overlay.add(interpreted.clone()).unwrap();

        let mut tampered_analysis = serde_json::to_value(&interpreted).unwrap();
        tampered_analysis["payload"]["fields"][0]["value"]["value"] = Value::from(4);
        let error = serde_json::from_value::<Analysis>(tampered_analysis).unwrap_err();
        assert!(error.to_string().contains("stored analysis identity"));

        let mut duplicate_overlay = serde_json::to_value(&overlay).unwrap();
        let duplicate = duplicate_overlay["analyses"][0].clone();
        duplicate_overlay["analyses"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        let error = serde_json::from_value::<AnalysisOverlay>(duplicate_overlay).unwrap_err();
        assert!(error.to_string().contains("occurs more than once"));

        let mut invalid_source = serde_json::to_value(interpreted.provenance()).unwrap();
        invalid_source["sources"][0]["span"] = serde_json::json!({"byte_start": 9, "byte_end": 2});
        let error = serde_json::from_value::<AnalysisProvenance>(invalid_source).unwrap_err();
        assert!(error.to_string().contains("source span"));
    }
}
