//! Structural schema and strict codecs for contextual analysis overlays.

use neume_core::SourceSpan;
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisDerivationEdge, AnalysisId, AnalysisKind, AnalysisMethod,
    AnalysisOverlay, AnalysisProvenance, AnalysisRealizationRequest, AnalysisSpec, AnalysisStatus,
    Confidence, DerivationNodeId, DiagramId, DiagramScope, MusicalContext, MusicalDiagram,
    MusicalRegion, ProvenanceSource, RealizationId, RealizationKind, RegionId, SourceReference,
};
use panproto_gat::ModelValue;
use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

use crate::context::{
    ContextBridgeError, decode_analysis_frame_value, decode_package_value,
    encode_analysis_frame_ref, encode_package_ref,
};
use crate::diagram::{
    DiagramBridgeError, decode_diagram_scope_value, decode_extension_key_value,
    decode_extension_payload_value, encode_diagram_scope, encode_extension_key,
    encode_extension_payload,
};
use crate::identity::{IdentityBridgeError, decode_identity_value, encode_identity};

const PROTOCOL_NAME: &str = "neume.contextual-analysis.v1";
const SCHEMA_THEORY: &str = "ThNeumeContextualAnalysis";
const INSTANCE_THEORY: &str = "ThNeumeContextualAnalysisInstance";

const ENTRIES: &[&str] = &[
    "analysis_kind",
    "analysis_method",
    "source_reference",
    "realization_kind",
    "source_span",
    "confidence",
    "analysis_authority",
    "analysis_status",
    "provenance_source",
    "analysis_provenance",
    "analysis_spec",
    "analysis",
    "analysis_overlay",
    "analysis_derivation_edge",
    "analysis_realization_request",
];

const VERTICES: &[(&str, &str)] = &[
    ("analysis_kind", "string"),
    ("analysis_method", "string"),
    ("source_reference", "string"),
    ("realization_kind", "string"),
    ("source_span", "record"),
    ("source_span.byte_start", "integer"),
    ("source_span.byte_end", "integer"),
    ("confidence", "record"),
    ("confidence.numerator", "integer"),
    ("confidence.denominator", "integer"),
    ("analysis_authority", "sum"),
    ("authority.authored", "record"),
    ("authority.editorial", "record"),
    ("authority.inferred", "record"),
    ("authority.hypothesized", "record"),
    ("authority.package_defined", "string"),
    ("analysis_status", "enum"),
    ("provenance_source", "record"),
    ("provenance_source.reference", "string"),
    ("provenance_source.span", "optional"),
    ("analysis_provenance", "record"),
    ("analysis_provenance.method", "string"),
    ("analysis_provenance.package", "record"),
    ("analysis_provenance.sources", "list"),
    ("analysis_provenance.parameters", "record"),
    ("analysis_spec", "record"),
    ("analysis_spec.frame", "record"),
    ("analysis_spec.kind", "string"),
    ("analysis_spec.payload", "record"),
    ("analysis_spec.provenance", "record"),
    ("analysis_spec.confidence", "optional"),
    ("analysis_spec.authority", "sum"),
    ("analysis_spec.status", "enum"),
    ("diagram_scope", "record"),
    ("diagram_scope.theory_id", "identity"),
    ("diagram_scope.model_id", "identity"),
    ("diagram_scope.context_id", "identity"),
    ("analysis", "record"),
    ("analysis.id", "identity"),
    ("analysis.scope", "record"),
    ("analysis.diagram_id", "identity"),
    ("analysis.region_id", "identity"),
    ("analysis.spec", "record"),
    ("analysis_overlay", "record"),
    ("analysis_overlay.scope", "record"),
    ("analysis_overlay.diagram_id", "identity"),
    ("analysis_overlay.region_id", "identity"),
    ("analysis_overlay.analyses", "list"),
    ("analysis_derivation_edge", "record"),
    ("analysis_derivation_edge.source_analysis_id", "identity"),
    ("analysis_derivation_edge.target_node_id", "identity"),
    ("analysis_realization_request", "record"),
    ("analysis_realization_request.id", "identity"),
    ("analysis_realization_request.scope", "record"),
    ("analysis_realization_request.diagram_id", "identity"),
    ("analysis_realization_request.region_id", "identity"),
    ("analysis_realization_request.source_status", "enum"),
    ("analysis_realization_request.edge", "record"),
    ("analysis_realization_request.kind", "string"),
    ("analysis_realization_request.payload", "record"),
];

const EDGES: &[(&str, &str, &str, &str)] = &[
    (
        "source_span",
        "source_span.byte_start",
        "prop",
        "byte_start",
    ),
    ("source_span", "source_span.byte_end", "prop", "byte_end"),
    ("confidence", "confidence.numerator", "prop", "numerator"),
    (
        "confidence",
        "confidence.denominator",
        "prop",
        "denominator",
    ),
    (
        "analysis_authority",
        "authority.authored",
        "variant",
        "authored",
    ),
    (
        "analysis_authority",
        "authority.editorial",
        "variant",
        "editorial",
    ),
    (
        "analysis_authority",
        "authority.inferred",
        "variant",
        "inferred",
    ),
    (
        "analysis_authority",
        "authority.hypothesized",
        "variant",
        "hypothesized",
    ),
    (
        "analysis_authority",
        "authority.package_defined",
        "variant",
        "package_defined",
    ),
    (
        "provenance_source",
        "provenance_source.reference",
        "prop",
        "reference",
    ),
    (
        "provenance_source",
        "provenance_source.span",
        "prop",
        "span",
    ),
    ("provenance_source.span", "source_span", "type", "span"),
    (
        "analysis_provenance",
        "analysis_provenance.method",
        "prop",
        "method",
    ),
    (
        "analysis_provenance",
        "analysis_provenance.package",
        "prop",
        "package",
    ),
    (
        "analysis_provenance",
        "analysis_provenance.sources",
        "prop",
        "sources",
    ),
    (
        "analysis_provenance.sources",
        "provenance_source",
        "item",
        "source",
    ),
    (
        "analysis_provenance",
        "analysis_provenance.parameters",
        "prop",
        "parameters",
    ),
    ("analysis_spec", "analysis_spec.frame", "prop", "frame"),
    ("analysis_spec", "analysis_spec.kind", "prop", "kind"),
    ("analysis_spec", "analysis_spec.payload", "prop", "payload"),
    (
        "analysis_spec",
        "analysis_spec.provenance",
        "prop",
        "provenance",
    ),
    (
        "analysis_spec",
        "analysis_spec.confidence",
        "prop",
        "confidence",
    ),
    (
        "analysis_spec",
        "analysis_spec.authority",
        "prop",
        "authority",
    ),
    ("analysis_spec", "analysis_spec.status", "prop", "status"),
    (
        "diagram_scope",
        "diagram_scope.theory_id",
        "prop",
        "theory_id",
    ),
    (
        "diagram_scope",
        "diagram_scope.model_id",
        "prop",
        "model_id",
    ),
    (
        "diagram_scope",
        "diagram_scope.context_id",
        "prop",
        "context_id",
    ),
    ("analysis", "analysis.id", "prop", "id"),
    ("analysis", "analysis.scope", "prop", "scope"),
    ("analysis.scope", "diagram_scope", "type", "scope"),
    ("analysis", "analysis.diagram_id", "prop", "diagram_id"),
    ("analysis", "analysis.region_id", "prop", "region_id"),
    ("analysis", "analysis.spec", "prop", "spec"),
    ("analysis.spec", "analysis_spec", "type", "spec"),
    (
        "analysis_overlay",
        "analysis_overlay.scope",
        "prop",
        "scope",
    ),
    ("analysis_overlay.scope", "diagram_scope", "type", "scope"),
    (
        "analysis_overlay",
        "analysis_overlay.diagram_id",
        "prop",
        "diagram_id",
    ),
    (
        "analysis_overlay",
        "analysis_overlay.region_id",
        "prop",
        "region_id",
    ),
    (
        "analysis_overlay",
        "analysis_overlay.analyses",
        "prop",
        "analyses",
    ),
    ("analysis_overlay.analyses", "analysis", "item", "analysis"),
    (
        "analysis_derivation_edge",
        "analysis_derivation_edge.source_analysis_id",
        "prop",
        "source_analysis_id",
    ),
    (
        "analysis_derivation_edge",
        "analysis_derivation_edge.target_node_id",
        "prop",
        "target_node_id",
    ),
    (
        "analysis_realization_request",
        "analysis_realization_request.id",
        "prop",
        "id",
    ),
    (
        "analysis_realization_request",
        "analysis_realization_request.scope",
        "prop",
        "scope",
    ),
    (
        "analysis_realization_request.scope",
        "diagram_scope",
        "type",
        "scope",
    ),
    (
        "analysis_realization_request",
        "analysis_realization_request.diagram_id",
        "prop",
        "diagram_id",
    ),
    (
        "analysis_realization_request",
        "analysis_realization_request.region_id",
        "prop",
        "region_id",
    ),
    (
        "analysis_realization_request",
        "analysis_realization_request.source_status",
        "prop",
        "source_status",
    ),
    (
        "analysis_realization_request",
        "analysis_realization_request.edge",
        "prop",
        "edge",
    ),
    (
        "analysis_realization_request.edge",
        "analysis_derivation_edge",
        "type",
        "edge",
    ),
    (
        "analysis_realization_request",
        "analysis_realization_request.kind",
        "prop",
        "kind",
    ),
    (
        "analysis_realization_request",
        "analysis_realization_request.payload",
        "prop",
        "payload",
    ),
];

/// Failure to validate an analysis schema or decode an analysis value.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AnalysisBridgeError {
    /// The supplied schema differs from the canonical analysis schema.
    #[error("malformed contextual-analysis schema: {0}")]
    MalformedSchema(String),
    /// A value does not have the exact expected structural shape.
    #[error("malformed contextual-analysis value: {0}")]
    MalformedValue(String),
    /// A typed identity was malformed or had the wrong kind.
    #[error(transparent)]
    Identity(#[from] IdentityBridgeError),
    /// A shared context codec rejected a frame or package.
    #[error(transparent)]
    Context(#[from] ContextBridgeError),
    /// A shared diagram codec rejected scope or extension data.
    #[error(transparent)]
    Diagram(#[from] DiagramBridgeError),
    /// An authoritative constructor rejected decoded fields.
    #[error("invalid decoded {kind}: {message}")]
    InvalidCarrier {
        /// Carrier being reconstructed.
        kind: &'static str,
        /// Constructor diagnostic.
        message: String,
    },
    /// Supplied context, diagram, and region do not describe one subject.
    #[error("analysis subject mismatch: {0}")]
    SubjectMismatch(&'static str),
    /// A stored semantic identity differs from the reconstructed identity.
    #[error("stored {0} identity does not match decoded semantic fields")]
    IdentityMismatch(&'static str),
}

/// Panproto protocol for contextual analysis overlays and requests.
#[must_use]
pub fn analysis_protocol() -> Protocol {
    Protocol {
        name: PROTOCOL_NAME.to_owned(),
        schema_theory: SCHEMA_THEORY.to_owned(),
        instance_theory: INSTANCE_THEORY.to_owned(),
        ..Protocol::default()
    }
}

/// Build the complete contextual-analysis structural schema.
///
/// # Errors
///
/// Returns [`SchemaError`] if Panproto rejects the graph.
pub fn analysis_schema() -> Result<Schema, SchemaError> {
    let protocol = analysis_protocol();
    let mut builder = SchemaBuilder::new(&protocol);
    for entry in ENTRIES {
        builder = builder.entry(entry);
    }
    for (id, kind) in VERTICES {
        builder = builder.vertex(id, kind, None)?;
    }
    for (src, tgt, kind, name) in EDGES {
        builder = builder.edge(src, tgt, kind, Some(name))?;
    }
    builder.build()
}

/// Validate the exact analysis schema and its adjacency indices.
///
/// # Errors
///
/// Rejects any missing, extra, changed, or stale schema component.
pub fn validate_analysis_schema(schema: &Schema) -> Result<(), AnalysisBridgeError> {
    if schema.protocol != PROTOCOL_NAME
        || schema.vertices.len() != VERTICES.len()
        || schema.edges.len() != EDGES.len()
        || schema.entries.len() != ENTRIES.len()
        || !schema
            .entries
            .iter()
            .zip(ENTRIES)
            .all(|(actual, expected)| actual.as_ref() == *expected)
    {
        return schema_error("protocol, entry, vertex, or edge count changed".to_owned());
    }
    for (id, kind) in VERTICES {
        let Some(vertex) = schema.vertices.get(*id) else {
            return schema_error(format!("missing vertex `{id}`"));
        };
        if vertex.id.as_ref() != *id || vertex.kind.as_ref() != *kind || vertex.nsid.is_some() {
            return schema_error(format!("vertex `{id}` changed"));
        }
    }
    for (src, tgt, kind, name) in EDGES {
        let edge = schema.edges.keys().find(|edge| {
            edge.src.as_ref() == *src
                && edge.tgt.as_ref() == *tgt
                && edge.kind.as_ref() == *kind
                && edge.name.as_ref().map(AsRef::as_ref) == Some(*name)
        });
        let Some(edge) = edge else {
            return schema_error(format!("missing `{src}` -{kind}:{name}-> `{tgt}`"));
        };
        if schema
            .edges
            .get(edge)
            .is_none_or(|stored| stored != &edge.kind)
        {
            return schema_error(format!("edge `{src}` -{kind}:{name}-> `{tgt}` changed"));
        }
    }
    if !schema.hyper_edges.is_empty()
        || !schema.constraints.is_empty()
        || !schema.required.is_empty()
        || !schema.nsids.is_empty()
        || !schema.variants.is_empty()
        || !schema.orderings.is_empty()
        || !schema.recursion_points.is_empty()
        || !schema.spans.is_empty()
        || !schema.usage_modes.is_empty()
        || !schema.nominal.is_empty()
        || !schema.coercions.is_empty()
        || !schema.mergers.is_empty()
        || !schema.defaults.is_empty()
        || !schema.policies.is_empty()
    {
        return schema_error("unexpected schema enrichment".to_owned());
    }
    let canonical = analysis_schema()
        .map_err(|error| AnalysisBridgeError::MalformedSchema(error.to_string()))?;
    if schema.outgoing != canonical.outgoing
        || schema.incoming != canonical.incoming
        || schema.between != canonical.between
    {
        return schema_error("adjacency indices changed".to_owned());
    }
    Ok(())
}

/// Reusable strict codec bound to one immutable analysis subject.
#[derive(Clone, Copy, Debug)]
pub struct AnalysisCodec<'a> {
    schema: &'a Schema,
    context: &'a MusicalContext,
    diagram: &'a MusicalDiagram,
    region: &'a MusicalRegion,
}

impl<'a> AnalysisCodec<'a> {
    /// Validate the schema and subject context, diagram, and region.
    ///
    /// # Errors
    ///
    /// Rejects schema or subject mismatches.
    pub fn new(
        schema: &'a Schema,
        context: &'a MusicalContext,
        diagram: &'a MusicalDiagram,
        region: &'a MusicalRegion,
    ) -> Result<Self, AnalysisBridgeError> {
        validate_analysis_schema(schema)?;
        validate_subject(context, diagram, region)?;
        Ok(Self {
            schema,
            context,
            diagram,
            region,
        })
    }

    /// Return the validated schema.
    #[must_use]
    pub const fn schema(self) -> &'a Schema {
        self.schema
    }

    /// Decode an analysis under this immutable subject.
    ///
    /// # Errors
    ///
    /// Rejects malformed values, subject mismatches, and tampered IDs.
    pub fn decode_analysis(self, value: &ModelValue) -> Result<Analysis, AnalysisBridgeError> {
        decode_analysis_value(value, self.context, self.diagram, self.region)
    }

    /// Round-trip an analysis with exact typed identity preservation.
    ///
    /// # Errors
    ///
    /// Returns the strict diagnostics from [`Self::decode_analysis`].
    pub fn round_trip_analysis(self, value: &Analysis) -> Result<Analysis, AnalysisBridgeError> {
        self.decode_analysis(&encode_analysis(value))
    }

    /// Decode a zero-or-more overlay under this immutable subject.
    ///
    /// # Errors
    ///
    /// Rejects malformed, duplicate, out-of-order, or incompatible analyses.
    pub fn decode_overlay(
        self,
        value: &ModelValue,
    ) -> Result<AnalysisOverlay, AnalysisBridgeError> {
        decode_analysis_overlay_value(value, self.context, self.diagram, self.region)
    }
}

fn validate_subject(
    context: &MusicalContext,
    diagram: &MusicalDiagram,
    region: &MusicalRegion,
) -> Result<(), AnalysisBridgeError> {
    let scope = DiagramScope::from_context(context);
    if diagram.scope() != scope {
        return Err(AnalysisBridgeError::SubjectMismatch("diagram scope"));
    }
    if region.scope() != scope {
        return Err(AnalysisBridgeError::SubjectMismatch("region scope"));
    }
    if region.diagram_id() != diagram.id() {
        return Err(AnalysisBridgeError::SubjectMismatch("region diagram"));
    }
    Ok(())
}

fn checked<T>(
    schema: &Schema,
    decode: impl FnOnce() -> Result<T, AnalysisBridgeError>,
) -> Result<T, AnalysisBridgeError> {
    validate_analysis_schema(schema)?;
    decode()
}

fn record(fields: impl IntoIterator<Item = (String, ModelValue)>) -> ModelValue {
    ModelValue::Map(fields.into_iter().collect())
}

fn tagged(kind: &str, value: ModelValue) -> ModelValue {
    record([
        ("kind".to_owned(), ModelValue::Str(kind.to_owned())),
        ("value".to_owned(), value),
    ])
}

fn require_record(
    value: &ModelValue,
    expected: &[&str],
    name: &str,
) -> Result<(), AnalysisBridgeError> {
    let ModelValue::Map(fields) = value else {
        return value_error(format!("{name} must be a record"));
    };
    if fields.len() != expected.len() || !expected.iter().all(|field| fields.contains_key(*field)) {
        return value_error(format!(
            "{name} must contain exactly {}",
            expected.join(", ")
        ));
    }
    Ok(())
}

fn field<'a>(value: &'a ModelValue, name: &str) -> Result<&'a ModelValue, AnalysisBridgeError> {
    let ModelValue::Map(fields) = value else {
        return value_error("field lookup requires a record".to_owned());
    };
    fields
        .get(name)
        .ok_or_else(|| AnalysisBridgeError::MalformedValue(format!("missing field `{name}`")))
}

fn string(value: &ModelValue, name: &str) -> Result<String, AnalysisBridgeError> {
    match value {
        ModelValue::Str(value) => Ok(value.clone()),
        _ => value_error(format!("{name} must be a string")),
    }
}

fn list<'a>(value: &'a ModelValue, name: &str) -> Result<&'a [ModelValue], AnalysisBridgeError> {
    match value {
        ModelValue::List(values) => Ok(values),
        _ => value_error(format!("{name} must be a list")),
    }
}

fn integer(value: &ModelValue, name: &str) -> Result<i64, AnalysisBridgeError> {
    match value {
        ModelValue::Int(value) => Ok(*value),
        _ => value_error(format!("{name} must be an integer")),
    }
}

fn u32_value(value: &ModelValue, name: &str) -> Result<u32, AnalysisBridgeError> {
    u32::try_from(integer(value, name)?)
        .map_err(|_| AnalysisBridgeError::MalformedValue(format!("{name} is outside u32")))
}

fn tagged_value<'a>(
    value: &'a ModelValue,
    name: &str,
) -> Result<(String, &'a ModelValue), AnalysisBridgeError> {
    require_record(value, &["kind", "value"], name)?;
    Ok((
        string(field(value, "kind")?, "kind")?,
        field(value, "value")?,
    ))
}

fn carrier<T>(
    kind: &'static str,
    result: Result<T, impl std::fmt::Display>,
) -> Result<T, AnalysisBridgeError> {
    result.map_err(|error| AnalysisBridgeError::InvalidCarrier {
        kind,
        message: error.to_string(),
    })
}

fn schema_error<T>(message: String) -> Result<T, AnalysisBridgeError> {
    Err(AnalysisBridgeError::MalformedSchema(message))
}

fn value_error<T>(message: String) -> Result<T, AnalysisBridgeError> {
    Err(AnalysisBridgeError::MalformedValue(message))
}

macro_rules! name_codec {
    ($enc:ident, $dec:ident, $inner:ident, $ty:ty, $label:literal) => {
        #[doc = concat!("Encode a validated ", $label, ".")]
        #[must_use]
        pub fn $enc(value: &$ty) -> ModelValue {
            ModelValue::Str(value.as_str().to_owned())
        }

        #[doc = concat!("Decode and validate a ", $label, ".")]
        ///
        /// # Errors
        ///
        /// Rejects a changed schema, non-string value, or invalid stable name.
        pub fn $dec(schema: &Schema, value: &ModelValue) -> Result<$ty, AnalysisBridgeError> {
            checked(schema, || $inner(value))
        }

        fn $inner(value: &ModelValue) -> Result<$ty, AnalysisBridgeError> {
            carrier($label, <$ty>::new(string(value, $label)?))
        }
    };
}

name_codec!(
    encode_analysis_kind,
    decode_analysis_kind,
    analysis_kind_value,
    AnalysisKind,
    "analysis kind"
);
name_codec!(
    encode_analysis_method,
    decode_analysis_method,
    analysis_method_value,
    AnalysisMethod,
    "analysis method"
);
name_codec!(
    encode_source_reference,
    decode_source_reference,
    source_reference_value,
    SourceReference,
    "source reference"
);
name_codec!(
    encode_realization_kind,
    decode_realization_kind,
    realization_kind_value,
    RealizationKind,
    "realization kind"
);

/// Encode a core half-open source span.
#[must_use]
pub fn encode_source_span(value: SourceSpan) -> ModelValue {
    record([
        (
            "byte_start".to_owned(),
            ModelValue::Int(i64::from(value.byte_start)),
        ),
        (
            "byte_end".to_owned(),
            ModelValue::Int(i64::from(value.byte_end)),
        ),
    ])
}

/// Decode a nonempty core source span.
///
/// # Errors
///
/// Rejects changed schemas, extra fields, overflow, and empty/reversed spans.
pub fn decode_source_span(
    schema: &Schema,
    value: &ModelValue,
) -> Result<SourceSpan, AnalysisBridgeError> {
    checked(schema, || source_span_value(value))
}

fn source_span_value(value: &ModelValue) -> Result<SourceSpan, AnalysisBridgeError> {
    require_record(value, &["byte_start", "byte_end"], "source span")?;
    let start = u32_value(field(value, "byte_start")?, "source span start")?;
    let end = u32_value(field(value, "byte_end")?, "source span end")?;
    SourceSpan::new(start, end).ok_or_else(|| AnalysisBridgeError::InvalidCarrier {
        kind: "source span",
        message: format!("[{start}..{end}) is empty or reversed"),
    })
}

/// Encode exact reduced confidence.
#[must_use]
pub fn encode_confidence(value: Confidence) -> ModelValue {
    record([
        (
            "numerator".to_owned(),
            ModelValue::Int(i64::from(value.numerator())),
        ),
        (
            "denominator".to_owned(),
            ModelValue::Int(i64::from(value.denominator())),
        ),
    ])
}

/// Decode exact confidence and require its canonical reduced form.
///
/// # Errors
///
/// Rejects invalid, unreduced, or out-of-range fractions.
pub fn decode_confidence(
    schema: &Schema,
    value: &ModelValue,
) -> Result<Confidence, AnalysisBridgeError> {
    checked(schema, || confidence_value(value))
}

fn confidence_value(value: &ModelValue) -> Result<Confidence, AnalysisBridgeError> {
    require_record(value, &["numerator", "denominator"], "confidence")?;
    let numerator = u32_value(field(value, "numerator")?, "confidence numerator")?;
    let denominator = u32_value(field(value, "denominator")?, "confidence denominator")?;
    let confidence = carrier("confidence", Confidence::new(numerator, denominator))?;
    if confidence.numerator() != numerator || confidence.denominator() != denominator {
        return value_error("confidence must already be reduced".to_owned());
    }
    Ok(confidence)
}

/// Encode analysis authority as a closed tagged sum.
#[must_use]
pub fn encode_analysis_authority(value: &AnalysisAuthority) -> ModelValue {
    match value {
        AnalysisAuthority::Authored => tagged("authored", record([])),
        AnalysisAuthority::Editorial => tagged("editorial", record([])),
        AnalysisAuthority::Inferred => tagged("inferred", record([])),
        AnalysisAuthority::Hypothesized => tagged("hypothesized", record([])),
        AnalysisAuthority::PackageDefined(key) => {
            tagged("package_defined", encode_extension_key(key))
        }
    }
}

/// Decode a closed analysis-authority variant.
///
/// # Errors
///
/// Rejects unknown variants, extra unit fields, and invalid package keys.
pub fn decode_analysis_authority(
    schema: &Schema,
    value: &ModelValue,
) -> Result<AnalysisAuthority, AnalysisBridgeError> {
    checked(schema, || authority_value(value))
}

fn authority_value(value: &ModelValue) -> Result<AnalysisAuthority, AnalysisBridgeError> {
    let (kind, payload) = tagged_value(value, "analysis authority")?;
    let unit = |variant| require_record(payload, &[], variant);
    match kind.as_str() {
        "authored" => {
            unit("authored authority")?;
            Ok(AnalysisAuthority::Authored)
        }
        "editorial" => {
            unit("editorial authority")?;
            Ok(AnalysisAuthority::Editorial)
        }
        "inferred" => {
            unit("inferred authority")?;
            Ok(AnalysisAuthority::Inferred)
        }
        "hypothesized" => {
            unit("hypothesized authority")?;
            Ok(AnalysisAuthority::Hypothesized)
        }
        "package_defined" => decode_extension_key_value(payload)
            .map(AnalysisAuthority::PackageDefined)
            .map_err(Into::into),
        other => value_error(format!("unknown analysis authority `{other}`")),
    }
}

/// Encode descriptive, prescriptive, or generated status.
#[must_use]
pub fn encode_analysis_status(value: AnalysisStatus) -> ModelValue {
    ModelValue::Str(
        match value {
            AnalysisStatus::Descriptive => "descriptive",
            AnalysisStatus::Prescriptive => "prescriptive",
            AnalysisStatus::Generated => "generated",
        }
        .to_owned(),
    )
}

/// Decode the closed analysis-status enum.
///
/// # Errors
///
/// Rejects changed schemas or unknown status strings.
pub fn decode_analysis_status(
    schema: &Schema,
    value: &ModelValue,
) -> Result<AnalysisStatus, AnalysisBridgeError> {
    checked(schema, || status_value(value))
}

fn status_value(value: &ModelValue) -> Result<AnalysisStatus, AnalysisBridgeError> {
    match string(value, "analysis status")?.as_str() {
        "descriptive" => Ok(AnalysisStatus::Descriptive),
        "prescriptive" => Ok(AnalysisStatus::Prescriptive),
        "generated" => Ok(AnalysisStatus::Generated),
        other => value_error(format!("unknown analysis status `{other}`")),
    }
}

/// Encode one provenance source and optional core span.
#[must_use]
pub fn encode_provenance_source(value: &ProvenanceSource) -> ModelValue {
    record([
        (
            "reference".to_owned(),
            encode_source_reference(value.reference()),
        ),
        (
            "span".to_owned(),
            value.span().map_or(ModelValue::Null, encode_source_span),
        ),
    ])
}

/// Decode one validated provenance source.
///
/// # Errors
///
/// Rejects invalid names, spans, and extra fields.
pub fn decode_provenance_source(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ProvenanceSource, AnalysisBridgeError> {
    checked(schema, || provenance_source_value(value))
}

pub(crate) fn provenance_source_value(
    value: &ModelValue,
) -> Result<ProvenanceSource, AnalysisBridgeError> {
    require_record(value, &["reference", "span"], "provenance source")?;
    let reference = source_reference_value(field(value, "reference")?)?;
    match field(value, "span")? {
        ModelValue::Null => Ok(ProvenanceSource::whole(reference)),
        span => carrier(
            "provenance source",
            ProvenanceSource::with_span(reference, source_span_value(span)?),
        ),
    }
}

/// Encode canonical analysis provenance.
#[must_use]
pub fn encode_analysis_provenance(value: &AnalysisProvenance) -> ModelValue {
    record([
        ("method".to_owned(), encode_analysis_method(value.method())),
        ("package".to_owned(), encode_package_ref(value.package())),
        (
            "sources".to_owned(),
            ModelValue::List(
                value
                    .sources()
                    .iter()
                    .map(encode_provenance_source)
                    .collect(),
            ),
        ),
        (
            "parameters".to_owned(),
            encode_extension_payload(value.parameters()),
        ),
    ])
}

/// Decode canonical analysis provenance.
///
/// # Errors
///
/// Rejects duplicate/out-of-order sources, invalid packages, and payloads.
pub fn decode_analysis_provenance(
    schema: &Schema,
    value: &ModelValue,
) -> Result<AnalysisProvenance, AnalysisBridgeError> {
    checked(schema, || provenance_value(value))
}

fn provenance_value(value: &ModelValue) -> Result<AnalysisProvenance, AnalysisBridgeError> {
    require_record(
        value,
        &["method", "package", "sources", "parameters"],
        "analysis provenance",
    )?;
    let sources = list(field(value, "sources")?, "provenance sources")?
        .iter()
        .map(provenance_source_value)
        .collect::<Result<Vec<_>, _>>()?;
    let provenance = carrier(
        "analysis provenance",
        AnalysisProvenance::new(
            analysis_method_value(field(value, "method")?)?,
            decode_package_value(field(value, "package")?)?,
            sources.clone(),
            decode_extension_payload_value(field(value, "parameters")?)?,
        ),
    )?;
    if provenance.sources() != sources {
        return value_error("provenance sources must be unique and canonically ordered".to_owned());
    }
    Ok(provenance)
}

/// Encode a validated semantic analysis specification.
#[must_use]
pub fn encode_analysis_spec(value: &AnalysisSpec) -> ModelValue {
    record([
        ("frame".to_owned(), encode_analysis_frame_ref(value.frame())),
        ("kind".to_owned(), encode_analysis_kind(value.kind())),
        (
            "payload".to_owned(),
            encode_extension_payload(value.payload()),
        ),
        (
            "provenance".to_owned(),
            encode_analysis_provenance(value.provenance()),
        ),
        (
            "confidence".to_owned(),
            value
                .confidence()
                .map_or(ModelValue::Null, encode_confidence),
        ),
        (
            "authority".to_owned(),
            encode_analysis_authority(value.authority()),
        ),
        ("status".to_owned(), encode_analysis_status(value.status())),
    ])
}

/// Decode a validated semantic analysis specification.
///
/// # Errors
///
/// Rejects malformed/extra fields and every invalid nested carrier.
pub fn decode_analysis_spec(
    schema: &Schema,
    value: &ModelValue,
) -> Result<AnalysisSpec, AnalysisBridgeError> {
    checked(schema, || analysis_spec_value(value))
}

fn analysis_spec_value(value: &ModelValue) -> Result<AnalysisSpec, AnalysisBridgeError> {
    require_record(
        value,
        &[
            "frame",
            "kind",
            "payload",
            "provenance",
            "confidence",
            "authority",
            "status",
        ],
        "analysis spec",
    )?;
    let mut spec = AnalysisSpec::new(
        decode_analysis_frame_value(field(value, "frame")?)?,
        analysis_kind_value(field(value, "kind")?)?,
        decode_extension_payload_value(field(value, "payload")?)?,
        provenance_value(field(value, "provenance")?)?,
        authority_value(field(value, "authority")?)?,
        status_value(field(value, "status")?)?,
    );
    let confidence = field(value, "confidence")?;
    if !matches!(confidence, ModelValue::Null) {
        spec = spec.with_confidence(confidence_value(confidence)?);
    }
    Ok(spec)
}

/// Encode a complete analysis with stored subject and identity.
#[must_use]
pub fn encode_analysis(value: &Analysis) -> ModelValue {
    let spec = value.spec();
    record([
        ("id".to_owned(), encode_identity(value.id())),
        ("scope".to_owned(), encode_diagram_scope(value.scope())),
        ("diagram_id".to_owned(), encode_identity(value.diagram_id())),
        ("region_id".to_owned(), encode_identity(value.region_id())),
        ("spec".to_owned(), encode_analysis_spec(&spec)),
    ])
}

/// Decode an analysis against the supplied immutable subject.
///
/// # Errors
///
/// Rejects schema, scope, diagram, region, frame, or identity mismatches.
pub fn decode_analysis(
    schema: &Schema,
    value: &ModelValue,
    context: &MusicalContext,
    diagram: &MusicalDiagram,
    region: &MusicalRegion,
) -> Result<Analysis, AnalysisBridgeError> {
    checked(schema, || {
        validate_subject(context, diagram, region)?;
        decode_analysis_value(value, context, diagram, region)
    })
}

fn decode_analysis_value(
    value: &ModelValue,
    context: &MusicalContext,
    diagram: &MusicalDiagram,
    region: &MusicalRegion,
) -> Result<Analysis, AnalysisBridgeError> {
    require_record(
        value,
        &["id", "scope", "diagram_id", "region_id", "spec"],
        "analysis",
    )?;
    let stored = decode_identity_value::<AnalysisId>(field(value, "id")?)?;
    if decode_diagram_scope_value(field(value, "scope")?, context)? != diagram.scope()
        || decode_identity_value::<DiagramId>(field(value, "diagram_id")?)? != diagram.id()
        || decode_identity_value::<RegionId>(field(value, "region_id")?)? != region.id()
    {
        return Err(AnalysisBridgeError::SubjectMismatch("analysis subject"));
    }
    let analysis = carrier(
        "analysis",
        Analysis::new(context, region, analysis_spec_value(field(value, "spec")?)?),
    )?;
    if analysis.id() != stored {
        return Err(AnalysisBridgeError::IdentityMismatch("analysis"));
    }
    Ok(analysis)
}

/// Encode a zero-or-more overlay in canonical analysis-ID order.
#[must_use]
pub fn encode_analysis_overlay(value: &AnalysisOverlay) -> ModelValue {
    record([
        ("scope".to_owned(), encode_diagram_scope(value.scope())),
        ("diagram_id".to_owned(), encode_identity(value.diagram_id())),
        ("region_id".to_owned(), encode_identity(value.region_id())),
        (
            "analyses".to_owned(),
            ModelValue::List(value.analyses().map(encode_analysis).collect()),
        ),
    ])
}

/// Decode a zero-or-more overlay against the supplied immutable subject.
///
/// # Errors
///
/// Rejects incompatible, duplicate, or noncanonically ordered analyses.
pub fn decode_analysis_overlay(
    schema: &Schema,
    value: &ModelValue,
    context: &MusicalContext,
    diagram: &MusicalDiagram,
    region: &MusicalRegion,
) -> Result<AnalysisOverlay, AnalysisBridgeError> {
    checked(schema, || {
        validate_subject(context, diagram, region)?;
        decode_analysis_overlay_value(value, context, diagram, region)
    })
}

fn decode_analysis_overlay_value(
    value: &ModelValue,
    context: &MusicalContext,
    diagram: &MusicalDiagram,
    region: &MusicalRegion,
) -> Result<AnalysisOverlay, AnalysisBridgeError> {
    require_record(
        value,
        &["scope", "diagram_id", "region_id", "analyses"],
        "analysis overlay",
    )?;
    if decode_diagram_scope_value(field(value, "scope")?, context)? != diagram.scope()
        || decode_identity_value::<DiagramId>(field(value, "diagram_id")?)? != diagram.id()
        || decode_identity_value::<RegionId>(field(value, "region_id")?)? != region.id()
    {
        return Err(AnalysisBridgeError::SubjectMismatch("overlay subject"));
    }
    let mut overlay = AnalysisOverlay::new(region);
    let mut previous = None;
    for encoded in list(field(value, "analyses")?, "overlay analyses")? {
        let analysis = decode_analysis_value(encoded, context, diagram, region)?;
        if previous.is_some_and(|id: AnalysisId| id >= analysis.id()) {
            return value_error(
                "overlay analyses must have unique, strictly increasing IDs".to_owned(),
            );
        }
        previous = Some(analysis.id());
        carrier("analysis overlay", overlay.add(analysis))?;
    }
    Ok(overlay)
}

/// Encode the explicit analysis-to-pending-node derivation edge.
#[must_use]
pub fn encode_analysis_derivation_edge(value: AnalysisDerivationEdge) -> ModelValue {
    record([
        (
            "source_analysis_id".to_owned(),
            encode_identity(value.source_analysis_id()),
        ),
        (
            "target_node_id".to_owned(),
            encode_identity(value.target_node_id()),
        ),
    ])
}

/// Validate an encoded derivation edge against an existing request.
///
/// # Errors
///
/// Rejects malformed fields or tampered source/target identities.
pub fn decode_analysis_derivation_edge(
    schema: &Schema,
    value: &ModelValue,
    request: &AnalysisRealizationRequest,
) -> Result<AnalysisDerivationEdge, AnalysisBridgeError> {
    checked(schema, || {
        let edge = request.edge();
        let (source, target) = derivation_ids(value)?;
        if source != edge.source_analysis_id() || target != edge.target_node_id() {
            return Err(AnalysisBridgeError::IdentityMismatch("derivation edge"));
        }
        Ok(edge)
    })
}

fn derivation_ids(
    value: &ModelValue,
) -> Result<(AnalysisId, DerivationNodeId), AnalysisBridgeError> {
    require_record(
        value,
        &["source_analysis_id", "target_node_id"],
        "analysis derivation edge",
    )?;
    Ok((
        decode_identity_value(field(value, "source_analysis_id")?)?,
        decode_identity_value(field(value, "target_node_id")?)?,
    ))
}

/// Encode a deferred realization request and its prescriptive source claim.
#[must_use]
pub fn encode_analysis_realization_request(value: &AnalysisRealizationRequest) -> ModelValue {
    record([
        ("id".to_owned(), encode_identity(value.id())),
        ("scope".to_owned(), encode_diagram_scope(value.scope())),
        ("diagram_id".to_owned(), encode_identity(value.diagram_id())),
        ("region_id".to_owned(), encode_identity(value.region_id())),
        (
            "source_status".to_owned(),
            encode_analysis_status(AnalysisStatus::Prescriptive),
        ),
        (
            "edge".to_owned(),
            encode_analysis_derivation_edge(value.edge()),
        ),
        ("kind".to_owned(), encode_realization_kind(value.kind())),
        (
            "payload".to_owned(),
            encode_extension_payload(value.payload()),
        ),
    ])
}

/// Decode a deferred request by selecting its source from a validated overlay.
///
/// # Errors
///
/// Rejects non-prescriptive or missing sources, subject mismatches, and
/// tampered request or derivation identities.
pub fn decode_analysis_realization_request(
    schema: &Schema,
    value: &ModelValue,
    context: &MusicalContext,
    diagram: &MusicalDiagram,
    region: &MusicalRegion,
    overlay: &AnalysisOverlay,
) -> Result<AnalysisRealizationRequest, AnalysisBridgeError> {
    checked(schema, || {
        validate_subject(context, diagram, region)?;
        require_record(
            value,
            &[
                "id",
                "scope",
                "diagram_id",
                "region_id",
                "source_status",
                "edge",
                "kind",
                "payload",
            ],
            "analysis realization request",
        )?;
        if status_value(field(value, "source_status")?)? != AnalysisStatus::Prescriptive {
            return Err(AnalysisBridgeError::InvalidCarrier {
                kind: "realization request",
                message: "source must be prescriptive".to_owned(),
            });
        }
        if decode_diagram_scope_value(field(value, "scope")?, context)? != diagram.scope()
            || decode_identity_value::<DiagramId>(field(value, "diagram_id")?)? != diagram.id()
            || decode_identity_value::<RegionId>(field(value, "region_id")?)? != region.id()
        {
            return Err(AnalysisBridgeError::SubjectMismatch("request subject"));
        }
        let stored = decode_identity_value::<RealizationId>(field(value, "id")?)?;
        let (source, target) = derivation_ids(field(value, "edge")?)?;
        let request = carrier(
            "realization request",
            overlay.select_for_realization(
                source,
                realization_kind_value(field(value, "kind")?)?,
                decode_extension_payload_value(field(value, "payload")?)?,
            ),
        )?;
        if request.id() != stored {
            return Err(AnalysisBridgeError::IdentityMismatch("realization request"));
        }
        if request.edge().source_analysis_id() != source
            || request.edge().target_node_id() != target
        {
            return Err(AnalysisBridgeError::IdentityMismatch("derivation edge"));
        }
        Ok(request)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_structure::{
        AnalysisFrameRef, DeterministicSeedPath, Entity, EntityKey, EntityKind, ExtensionField,
        ExtensionKey, ExtensionPayload, ExtensionText, ExtensionValue, FiniteInterval,
        ModelContextRequirements, ModelRef, PackageRef, RegionSupport, TemporalContext, TheoryRef,
    };

    struct Fixture {
        context: MusicalContext,
        diagram: MusicalDiagram,
        region: MusicalRegion,
        entity: Entity,
    }

    fn fixture(selected_frame: Option<AnalysisFrameRef>) -> Fixture {
        let theory = TheoryRef::new("plural-analysis", "1").unwrap();
        let model = ModelRef::new(
            &theory,
            "open-model",
            "1",
            ModelContextRequirements::default(),
        )
        .unwrap();
        let mut builder = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(90),
        );
        if let Some(frame) = selected_frame {
            builder = builder.with_analysis_frame(frame);
        }
        let context = builder.build().unwrap();
        let entity = Entity::new(
            &context,
            EntityKey::new("sounding-material").unwrap(),
            EntityKind::new("material").unwrap(),
            ExtensionPayload::new(),
        );
        let mut diagram_builder = MusicalDiagram::builder(&context);
        diagram_builder.add_entity(entity.clone()).unwrap();
        let diagram = diagram_builder.build().unwrap();
        let region = MusicalRegion::new(
            &diagram,
            RegionSupport::Interval(FiniteInterval::new(0, 1_920).unwrap()),
            [entity.id()],
            [],
        )
        .unwrap();
        Fixture {
            context,
            diagram,
            region,
            entity,
        }
    }

    fn key(value: &str) -> ExtensionKey {
        ExtensionKey::new(value).unwrap()
    }

    fn payload(
        values: impl IntoIterator<Item = (&'static str, ExtensionValue)>,
    ) -> ExtensionPayload {
        ExtensionPayload::from_fields(
            values
                .into_iter()
                .map(|(name, value)| ExtensionField::new(key(name), value)),
        )
        .unwrap()
    }

    fn source(reference: &str, span: Option<(u32, u32)>) -> ProvenanceSource {
        let reference = SourceReference::new(reference).unwrap();
        match span {
            None => ProvenanceSource::whole(reference),
            Some((start, end)) => {
                ProvenanceSource::with_span(reference, SourceSpan::new(start, end).unwrap())
                    .unwrap()
            }
        }
    }

    fn provenance(sources: impl IntoIterator<Item = ProvenanceSource>) -> AnalysisProvenance {
        AnalysisProvenance::new(
            AnalysisMethod::new("method").unwrap(),
            PackageRef::new("analysis-package", "1.0.0").unwrap(),
            sources,
            payload([("iterations", ExtensionValue::Count(8))]),
        )
        .unwrap()
    }

    fn analysis(
        fixture: &Fixture,
        frame: &str,
        kind: &str,
        status: AnalysisStatus,
        value: ExtensionPayload,
    ) -> Analysis {
        Analysis::new(
            &fixture.context,
            &fixture.region,
            AnalysisSpec::new(
                AnalysisFrameRef::new(frame, "1").unwrap(),
                AnalysisKind::new(kind).unwrap(),
                value,
                provenance([source("corpus", None), source("score", Some((10, 20)))]),
                AnalysisAuthority::Authored,
                status,
            )
            .with_confidence(Confidence::new(9, 10).unwrap()),
        )
        .unwrap()
    }

    fn field_mut<'a>(value: &'a mut ModelValue, name: &str) -> &'a mut ModelValue {
        let ModelValue::Map(fields) = value else {
            panic!("expected record");
        };
        fields.get_mut(name).unwrap()
    }

    fn list_mut(value: &mut ModelValue) -> &mut Vec<ModelValue> {
        let ModelValue::List(values) = value else {
            panic!("expected list");
        };
        values
    }

    #[test]
    fn incompatible_tonal_and_set_class_analyses_coexist_and_round_trip() {
        let fixture = fixture(None);
        let tonal = analysis(
            &fixture,
            "tonal-frame",
            "roman-numeral",
            AnalysisStatus::Descriptive,
            payload([(
                "label",
                ExtensionValue::Text(ExtensionText::new("V7/IV").unwrap()),
            )]),
        );
        let set_class = analysis(
            &fixture,
            "set-class-frame",
            "forte-class",
            AnalysisStatus::Descriptive,
            payload([(
                "prime-form",
                ExtensionValue::Sequence(
                    [0_u64, 1, 3, 7]
                        .into_iter()
                        .map(ExtensionValue::Count)
                        .collect(),
                ),
            )]),
        );
        let mut overlay = AnalysisOverlay::new(&fixture.region);
        overlay.add(tonal.clone()).unwrap();
        overlay.add(set_class.clone()).unwrap();

        let schema = analysis_schema().unwrap();
        let codec =
            AnalysisCodec::new(&schema, &fixture.context, &fixture.diagram, &fixture.region)
                .unwrap();
        assert_eq!(codec.round_trip_analysis(&tonal).unwrap(), tonal);
        assert_eq!(codec.round_trip_analysis(&set_class).unwrap(), set_class);
        let decoded = codec
            .decode_overlay(&encode_analysis_overlay(&overlay))
            .unwrap();
        assert_eq!(decoded, overlay);
        assert_eq!(decoded.len(), 2);
    }

    #[test]
    fn zero_overlay_and_removal_never_change_material() {
        let fixture = fixture(None);
        let schema = analysis_schema().unwrap();
        let mut overlay = AnalysisOverlay::new(&fixture.region);
        assert!(overlay.is_empty());
        assert_eq!(
            decode_analysis_overlay(
                &schema,
                &encode_analysis_overlay(&overlay),
                &fixture.context,
                &fixture.diagram,
                &fixture.region,
            )
            .unwrap(),
            overlay
        );
        let interpreted = analysis(
            &fixture,
            "generic-frame",
            "generic-label",
            AnalysisStatus::Descriptive,
            ExtensionPayload::new(),
        );
        overlay.add(interpreted.clone()).unwrap();
        assert_eq!(overlay.remove(interpreted.id()), Some(interpreted));
        assert!(overlay.is_empty());
        assert_eq!(
            fixture.diagram.entity(fixture.entity.id()),
            Some(&fixture.entity)
        );
        assert_eq!(
            fixture.region.entities().collect::<Vec<_>>(),
            [fixture.entity.id()]
        );
    }

    #[test]
    fn leaf_provenance_spec_and_authority_codecs_are_exact() {
        let schema = analysis_schema().unwrap();
        for authority in [
            AnalysisAuthority::Authored,
            AnalysisAuthority::Editorial,
            AnalysisAuthority::Inferred,
            AnalysisAuthority::Hypothesized,
            AnalysisAuthority::PackageDefined(key("peer-reviewed")),
        ] {
            assert_eq!(
                decode_analysis_authority(&schema, &encode_analysis_authority(&authority)).unwrap(),
                authority
            );
        }
        for status in [
            AnalysisStatus::Descriptive,
            AnalysisStatus::Prescriptive,
            AnalysisStatus::Generated,
        ] {
            assert_eq!(
                decode_analysis_status(&schema, &encode_analysis_status(status)).unwrap(),
                status
            );
        }
        let provenance = provenance([source("corpus", None), source("score", Some((100, 140)))]);
        assert_eq!(
            decode_analysis_provenance(&schema, &encode_analysis_provenance(&provenance)).unwrap(),
            provenance
        );
        let fixture = fixture(None);
        let original = analysis(
            &fixture,
            "spec-frame",
            "spec-kind",
            AnalysisStatus::Generated,
            ExtensionPayload::new(),
        );
        let decoded_spec =
            decode_analysis_spec(&schema, &encode_analysis_spec(&original.spec())).unwrap();
        assert_eq!(
            Analysis::new(&fixture.context, &fixture.region, decoded_spec)
                .unwrap()
                .id(),
            original.id()
        );
    }

    #[test]
    fn prescriptive_request_and_derivation_round_trip() {
        let fixture = fixture(None);
        let prescriptive = analysis(
            &fixture,
            "voicing-frame",
            "voicing-plan",
            AnalysisStatus::Prescriptive,
            ExtensionPayload::new(),
        );
        let mut overlay = AnalysisOverlay::new(&fixture.region);
        overlay.add(prescriptive.clone()).unwrap();
        let request = overlay
            .select_for_realization(
                prescriptive.id(),
                RealizationKind::new("ensemble-voicing").unwrap(),
                payload([("voices", ExtensionValue::Count(4))]),
            )
            .unwrap();
        let schema = analysis_schema().unwrap();
        let decoded = decode_analysis_realization_request(
            &schema,
            &encode_analysis_realization_request(&request),
            &fixture.context,
            &fixture.diagram,
            &fixture.region,
            &overlay,
        )
        .unwrap();
        assert_eq!(decoded, request);
        assert_eq!(
            decode_analysis_derivation_edge(
                &schema,
                &encode_analysis_derivation_edge(request.edge()),
                &request,
            )
            .unwrap(),
            request.edge()
        );
    }

    #[test]
    fn malformed_names_spans_confidence_and_provenance_fail() {
        let schema = analysis_schema().unwrap();
        assert!(decode_analysis_kind(&schema, &ModelValue::Str("bad name".to_owned())).is_err());
        let invalid_span = record([
            ("byte_start".to_owned(), ModelValue::Int(10)),
            ("byte_end".to_owned(), ModelValue::Int(10)),
        ]);
        assert!(decode_source_span(&schema, &invalid_span).is_err());
        let unreduced = record([
            ("numerator".to_owned(), ModelValue::Int(2)),
            ("denominator".to_owned(), ModelValue::Int(4)),
        ]);
        assert!(matches!(
            decode_confidence(&schema, &unreduced),
            Err(AnalysisBridgeError::MalformedValue(_))
        ));
        let invalid = record([
            ("numerator".to_owned(), ModelValue::Int(2)),
            ("denominator".to_owned(), ModelValue::Int(1)),
        ]);
        assert!(matches!(
            decode_confidence(&schema, &invalid),
            Err(AnalysisBridgeError::InvalidCarrier {
                kind: "confidence",
                ..
            })
        ));

        let provenance = provenance([source("corpus", None), source("score", Some((10, 20)))]);
        let mut duplicate = encode_analysis_provenance(&provenance);
        let sources = list_mut(field_mut(&mut duplicate, "sources"));
        sources.push(sources[0].clone());
        assert!(decode_analysis_provenance(&schema, &duplicate).is_err());
        let mut reversed = encode_analysis_provenance(&provenance);
        list_mut(field_mut(&mut reversed, "sources")).reverse();
        assert!(matches!(
            decode_analysis_provenance(&schema, &reversed),
            Err(AnalysisBridgeError::MalformedValue(_))
        ));
    }

    #[test]
    fn overlays_reject_extra_duplicate_out_of_order_and_tampered_analysis() {
        let fixture = fixture(None);
        let first = analysis(
            &fixture,
            "a-frame",
            "a-kind",
            AnalysisStatus::Descriptive,
            ExtensionPayload::new(),
        );
        let second = analysis(
            &fixture,
            "b-frame",
            "b-kind",
            AnalysisStatus::Generated,
            ExtensionPayload::new(),
        );
        let mut overlay = AnalysisOverlay::new(&fixture.region);
        overlay.add(first).unwrap();
        overlay.add(second).unwrap();
        let schema = analysis_schema().unwrap();

        let mut extra = encode_analysis_overlay(&overlay);
        let ModelValue::Map(fields) = &mut extra else {
            unreachable!();
        };
        fields.insert("material".to_owned(), ModelValue::Null);
        assert!(
            decode_analysis_overlay(
                &schema,
                &extra,
                &fixture.context,
                &fixture.diagram,
                &fixture.region
            )
            .is_err()
        );

        let mut duplicate = encode_analysis_overlay(&overlay);
        let values = list_mut(field_mut(&mut duplicate, "analyses"));
        values.push(values[0].clone());
        assert!(
            decode_analysis_overlay(
                &schema,
                &duplicate,
                &fixture.context,
                &fixture.diagram,
                &fixture.region
            )
            .is_err()
        );

        let mut reversed = encode_analysis_overlay(&overlay);
        list_mut(field_mut(&mut reversed, "analyses")).reverse();
        assert!(matches!(
            decode_analysis_overlay(
                &schema,
                &reversed,
                &fixture.context,
                &fixture.diagram,
                &fixture.region
            ),
            Err(AnalysisBridgeError::MalformedValue(_))
        ));

        let mut tampered = encode_analysis_overlay(&overlay);
        let analysis = &mut list_mut(field_mut(&mut tampered, "analyses"))[0];
        *field_mut(analysis, "id") = encode_identity(AnalysisId::from_canonical_slice(b"tampered"));
        assert!(matches!(
            decode_analysis_overlay(
                &schema,
                &tampered,
                &fixture.context,
                &fixture.diagram,
                &fixture.region
            ),
            Err(AnalysisBridgeError::IdentityMismatch("analysis"))
        ));
    }

    #[test]
    fn requests_reject_status_missing_sources_and_tampered_identities() {
        let fixture = fixture(None);
        let prescriptive = analysis(
            &fixture,
            "request-frame",
            "request-kind",
            AnalysisStatus::Prescriptive,
            ExtensionPayload::new(),
        );
        let descriptive = analysis(
            &fixture,
            "request-frame",
            "description",
            AnalysisStatus::Descriptive,
            ExtensionPayload::new(),
        );
        let mut overlay = AnalysisOverlay::new(&fixture.region);
        overlay.add(prescriptive.clone()).unwrap();
        overlay.add(descriptive).unwrap();
        let request = overlay
            .select_for_realization(
                prescriptive.id(),
                RealizationKind::new("realize").unwrap(),
                ExtensionPayload::new(),
            )
            .unwrap();
        let schema = analysis_schema().unwrap();

        let mut status = encode_analysis_realization_request(&request);
        *field_mut(&mut status, "source_status") =
            encode_analysis_status(AnalysisStatus::Descriptive);
        assert!(
            decode_analysis_realization_request(
                &schema,
                &status,
                &fixture.context,
                &fixture.diagram,
                &fixture.region,
                &overlay,
            )
            .is_err()
        );

        let mut missing = encode_analysis_realization_request(&request);
        *field_mut(field_mut(&mut missing, "edge"), "source_analysis_id") =
            encode_identity(AnalysisId::from_canonical_slice(b"missing"));
        assert!(
            decode_analysis_realization_request(
                &schema,
                &missing,
                &fixture.context,
                &fixture.diagram,
                &fixture.region,
                &overlay,
            )
            .is_err()
        );

        let mut request_id = encode_analysis_realization_request(&request);
        *field_mut(&mut request_id, "id") =
            encode_identity(RealizationId::from_canonical_slice(b"tampered"));
        assert!(matches!(
            decode_analysis_realization_request(
                &schema,
                &request_id,
                &fixture.context,
                &fixture.diagram,
                &fixture.region,
                &overlay
            ),
            Err(AnalysisBridgeError::IdentityMismatch("realization request"))
        ));

        let mut edge_id = encode_analysis_realization_request(&request);
        *field_mut(field_mut(&mut edge_id, "edge"), "target_node_id") =
            encode_identity(DerivationNodeId::from_canonical_slice(b"tampered"));
        assert!(matches!(
            decode_analysis_realization_request(
                &schema,
                &edge_id,
                &fixture.context,
                &fixture.diagram,
                &fixture.region,
                &overlay
            ),
            Err(AnalysisBridgeError::IdentityMismatch("derivation edge"))
        ));
    }

    #[test]
    fn selected_frame_cross_subject_and_schema_mismatches_fail() {
        let selected = AnalysisFrameRef::new("selected-frame", "1").unwrap();
        let selected_fixture = fixture(Some(selected));
        let wrong = AnalysisSpec::new(
            AnalysisFrameRef::new("wrong-frame", "1").unwrap(),
            AnalysisKind::new("kind").unwrap(),
            ExtensionPayload::new(),
            provenance([]),
            AnalysisAuthority::Authored,
            AnalysisStatus::Descriptive,
        );
        assert!(Analysis::new(&selected_fixture.context, &selected_fixture.region, wrong).is_err());

        let foreign = fixture(None);
        let schema = analysis_schema().unwrap();
        assert!(
            AnalysisCodec::new(
                &schema,
                &selected_fixture.context,
                &foreign.diagram,
                &foreign.region
            )
            .is_err()
        );

        let mut malformed = schema;
        malformed.entries.push("source_blob".into());
        assert!(matches!(
            validate_analysis_schema(&malformed),
            Err(AnalysisBridgeError::MalformedSchema(_))
        ));
    }
}
