//! Structural schemas and strict field codecs for musical contexts.

use std::collections::BTreeSet;

use neume_core::SemanticId;
use neume_structure::{
    AnalysisFrameRef, AnalysisId, CapabilityCoordinate, CapabilityName, CapabilityRange, ContextId,
    CycleContext, DeterministicSeedPath, EnsembleCapabilities, EqualDivisionTuning,
    FieldRequirement, Frequency, FrequencyReference, FrequencyTuning, InstrumentCapabilities,
    InstrumentDemand, LiveHorizon, MeterContext, ModelContextRequirements, ModelRef,
    MusicalContext, NamedTuningRef, OutputCapability, PackageRef, RatioTuning, SeedPathSegment,
    TemporalContext, TemporalMode, TheoryId, TheoryRef, TuningControl, TuningRatio,
    TuningReference,
};
use panproto_gat::ModelValue;
use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

use crate::identity::{IdentityBridgeError, decode_identity_value, encode_identity};

const PROTOCOL_NAME: &str = "neume.musical-context.v1";
const SCHEMA_THEORY: &str = "ThNeumeMusicalContext";
const INSTANCE_THEORY: &str = "ThNeumeMusicalContextInstance";

const ENTRIES: &[&str] = &[
    "theory_ref",
    "model_requirements",
    "model_ref",
    "tuning_reference",
    "temporal_context",
    "capability_range",
    "instrument_capabilities",
    "capability_coordinate",
    "instrument_demand",
    "ensemble_capabilities",
    "analysis_frame_ref",
    "package_ref",
    "seed_path",
    "musical_context",
];

const VERTICES: &[(&str, &str)] = &[
    ("theory_ref", "record"),
    ("theory_ref.id", "identity"),
    ("theory_ref.key", "string"),
    ("theory_ref.revision", "string"),
    ("analysis_frame_ref", "record"),
    ("analysis_frame_ref.id", "identity"),
    ("analysis_frame_ref.key", "string"),
    ("analysis_frame_ref.revision", "string"),
    ("package_ref", "record"),
    ("package_ref.key", "string"),
    ("package_ref.version", "string"),
    ("model_requirements", "record"),
    ("model_requirements.tuning", "enum"),
    ("model_requirements.analysis_frame", "enum"),
    ("model_requirements.selected_package", "enum"),
    ("model_requirements.temporal_modes", "list"),
    ("model_requirements.required_capabilities", "list"),
    ("model_requirements.forbidden_capabilities", "list"),
    ("model_ref", "record"),
    ("model_ref.id", "identity"),
    ("model_ref.theory_id", "identity"),
    ("model_ref.key", "string"),
    ("model_ref.revision", "string"),
    ("model_ref.requirements", "record"),
    ("tuning_ratio", "record"),
    ("tuning_ratio.numerator", "u64"),
    ("tuning_ratio.denominator", "u64"),
    ("frequency_reference", "record"),
    ("frequency_reference.label", "string"),
    ("frequency_reference.hz_bits", "u64"),
    ("tuning_reference", "sum"),
    ("tuning.equal_division", "record"),
    ("tuning.equal_division.divisions", "integer"),
    ("tuning.equal_division.period", "record"),
    ("tuning.equal_division.anchor", "optional"),
    ("tuning.ratios", "record"),
    ("tuning.ratios.values", "list"),
    ("tuning.ratios.period", "optional"),
    ("tuning.frequencies", "record"),
    ("tuning.frequencies.values", "list"),
    ("tuning.named", "record"),
    ("tuning.named.key", "string"),
    ("tuning.named.revision", "string"),
    ("temporal_context", "sum"),
    ("temporal.meter", "record"),
    ("temporal.meter.beats_per_cycle", "integer"),
    ("temporal.meter.beat_unit", "integer"),
    ("temporal.cycle", "record"),
    ("temporal.cycle.groups", "list"),
    ("temporal.cycle.anchor", "integer"),
    ("temporal.free", "record"),
    ("temporal.live_horizon", "record"),
    ("temporal.live_horizon.starts_at", "integer"),
    ("temporal.live_horizon.known_until", "optional"),
    ("ensemble_capabilities", "record"),
    ("ensemble_capabilities.capabilities", "list"),
    (
        "ensemble_capabilities.max_simultaneous_entities",
        "optional",
    ),
    ("ensemble_capabilities.instrument_profiles", "list"),
    ("instrument_profile_entry", "record"),
    ("instrument_profile_entry.name", "string"),
    ("instrument_profile_entry.profile", "record"),
    ("instrument_capabilities", "record"),
    ("instrument_capabilities.sounding_ranges", "list"),
    ("instrument_capabilities.physical_positions", "list"),
    (
        "instrument_capabilities.max_simultaneous_entities",
        "integer",
    ),
    ("instrument_capabilities.tuning_control", "enum"),
    ("instrument_capabilities.bend_range", "optional"),
    ("instrument_capabilities.max_divisi_parts", "integer"),
    ("instrument_capabilities.outputs", "list"),
    ("capability_range", "record"),
    ("capability_range.dimension", "string"),
    ("capability_range.unit", "string"),
    ("capability_range.minimum", "integer"),
    ("capability_range.maximum", "integer"),
    ("capability_coordinate", "record"),
    ("capability_coordinate.dimension", "string"),
    ("capability_coordinate.unit", "string"),
    ("capability_coordinate.value", "integer"),
    ("instrument_demand", "record"),
    ("instrument_demand.sounding_coordinates", "list"),
    ("instrument_demand.physical_positions", "list"),
    ("instrument_demand.simultaneous_entities", "integer"),
    ("instrument_demand.tuning_control", "enum"),
    ("instrument_demand.bend", "optional"),
    ("instrument_demand.divisi_parts", "integer"),
    ("instrument_demand.output", "enum"),
    ("seed_path", "record"),
    ("seed_path.root", "u64"),
    ("seed_path.segments", "list"),
    ("seed_segment", "sum"),
    ("seed_segment.name", "string"),
    ("seed_segment.semantic_id", "identity"),
    ("seed_segment.iteration", "u64"),
    ("musical_context", "record"),
    ("musical_context.id", "identity"),
    ("musical_context.theory", "record"),
    ("musical_context.model", "record"),
    ("musical_context.tuning", "optional"),
    ("musical_context.temporal", "sum"),
    ("musical_context.ensemble", "record"),
    ("musical_context.analysis_frame", "optional"),
    ("musical_context.selected_package", "optional"),
    ("musical_context.seed_path", "record"),
];

const EDGES: &[(&str, &str, &str, &str)] = &[
    ("theory_ref", "theory_ref.id", "prop", "id"),
    ("theory_ref", "theory_ref.key", "prop", "key"),
    ("theory_ref", "theory_ref.revision", "prop", "revision"),
    ("analysis_frame_ref", "analysis_frame_ref.id", "prop", "id"),
    (
        "analysis_frame_ref",
        "analysis_frame_ref.key",
        "prop",
        "key",
    ),
    (
        "analysis_frame_ref",
        "analysis_frame_ref.revision",
        "prop",
        "revision",
    ),
    ("package_ref", "package_ref.key", "prop", "key"),
    ("package_ref", "package_ref.version", "prop", "version"),
    (
        "model_requirements",
        "model_requirements.tuning",
        "prop",
        "tuning",
    ),
    (
        "model_requirements",
        "model_requirements.analysis_frame",
        "prop",
        "analysis_frame",
    ),
    (
        "model_requirements",
        "model_requirements.selected_package",
        "prop",
        "selected_package",
    ),
    (
        "model_requirements",
        "model_requirements.temporal_modes",
        "prop",
        "temporal_modes",
    ),
    (
        "model_requirements",
        "model_requirements.required_capabilities",
        "prop",
        "required_capabilities",
    ),
    (
        "model_requirements",
        "model_requirements.forbidden_capabilities",
        "prop",
        "forbidden_capabilities",
    ),
    ("model_ref", "model_ref.id", "prop", "id"),
    ("model_ref", "model_ref.theory_id", "prop", "theory_id"),
    ("model_ref", "model_ref.key", "prop", "key"),
    ("model_ref", "model_ref.revision", "prop", "revision"),
    (
        "model_ref",
        "model_ref.requirements",
        "prop",
        "requirements",
    ),
    (
        "tuning_ratio",
        "tuning_ratio.numerator",
        "prop",
        "numerator",
    ),
    (
        "tuning_ratio",
        "tuning_ratio.denominator",
        "prop",
        "denominator",
    ),
    (
        "frequency_reference",
        "frequency_reference.label",
        "prop",
        "label",
    ),
    (
        "frequency_reference",
        "frequency_reference.hz_bits",
        "prop",
        "hz_bits",
    ),
    (
        "tuning_reference",
        "tuning.equal_division",
        "variant",
        "equal_division",
    ),
    ("tuning_reference", "tuning.ratios", "variant", "ratios"),
    (
        "tuning_reference",
        "tuning.frequencies",
        "variant",
        "frequencies",
    ),
    ("tuning_reference", "tuning.named", "variant", "named"),
    (
        "tuning.equal_division",
        "tuning.equal_division.divisions",
        "prop",
        "divisions",
    ),
    (
        "tuning.equal_division",
        "tuning.equal_division.period",
        "prop",
        "period",
    ),
    (
        "tuning.equal_division",
        "tuning.equal_division.anchor",
        "prop",
        "anchor",
    ),
    ("tuning.ratios", "tuning.ratios.values", "prop", "ratios"),
    ("tuning.ratios", "tuning.ratios.period", "prop", "period"),
    (
        "tuning.frequencies",
        "tuning.frequencies.values",
        "prop",
        "frequencies",
    ),
    ("tuning.named", "tuning.named.key", "prop", "key"),
    ("tuning.named", "tuning.named.revision", "prop", "revision"),
    ("temporal_context", "temporal.meter", "variant", "meter"),
    ("temporal_context", "temporal.cycle", "variant", "cycle"),
    ("temporal_context", "temporal.free", "variant", "free"),
    (
        "temporal_context",
        "temporal.live_horizon",
        "variant",
        "live_horizon",
    ),
    (
        "temporal.meter",
        "temporal.meter.beats_per_cycle",
        "prop",
        "beats_per_cycle",
    ),
    (
        "temporal.meter",
        "temporal.meter.beat_unit",
        "prop",
        "beat_unit",
    ),
    ("temporal.cycle", "temporal.cycle.groups", "prop", "groups"),
    ("temporal.cycle", "temporal.cycle.anchor", "prop", "anchor"),
    (
        "temporal.live_horizon",
        "temporal.live_horizon.starts_at",
        "prop",
        "starts_at",
    ),
    (
        "temporal.live_horizon",
        "temporal.live_horizon.known_until",
        "prop",
        "known_until",
    ),
    (
        "ensemble_capabilities",
        "ensemble_capabilities.capabilities",
        "prop",
        "capabilities",
    ),
    (
        "ensemble_capabilities",
        "ensemble_capabilities.max_simultaneous_entities",
        "prop",
        "max_simultaneous_entities",
    ),
    (
        "ensemble_capabilities",
        "ensemble_capabilities.instrument_profiles",
        "prop",
        "instrument_profiles",
    ),
    (
        "instrument_profile_entry",
        "instrument_profile_entry.name",
        "prop",
        "name",
    ),
    (
        "instrument_profile_entry",
        "instrument_profile_entry.profile",
        "prop",
        "profile",
    ),
    (
        "instrument_capabilities",
        "instrument_capabilities.sounding_ranges",
        "prop",
        "sounding_ranges",
    ),
    (
        "instrument_capabilities",
        "instrument_capabilities.physical_positions",
        "prop",
        "physical_positions",
    ),
    (
        "instrument_capabilities",
        "instrument_capabilities.max_simultaneous_entities",
        "prop",
        "max_simultaneous_entities",
    ),
    (
        "instrument_capabilities",
        "instrument_capabilities.tuning_control",
        "prop",
        "tuning_control",
    ),
    (
        "instrument_capabilities",
        "instrument_capabilities.bend_range",
        "prop",
        "bend_range",
    ),
    (
        "instrument_capabilities",
        "instrument_capabilities.max_divisi_parts",
        "prop",
        "max_divisi_parts",
    ),
    (
        "instrument_capabilities",
        "instrument_capabilities.outputs",
        "prop",
        "outputs",
    ),
    (
        "capability_range",
        "capability_range.dimension",
        "prop",
        "dimension",
    ),
    ("capability_range", "capability_range.unit", "prop", "unit"),
    (
        "capability_range",
        "capability_range.minimum",
        "prop",
        "minimum",
    ),
    (
        "capability_range",
        "capability_range.maximum",
        "prop",
        "maximum",
    ),
    (
        "capability_coordinate",
        "capability_coordinate.dimension",
        "prop",
        "dimension",
    ),
    (
        "capability_coordinate",
        "capability_coordinate.unit",
        "prop",
        "unit",
    ),
    (
        "capability_coordinate",
        "capability_coordinate.value",
        "prop",
        "value",
    ),
    (
        "instrument_demand",
        "instrument_demand.sounding_coordinates",
        "prop",
        "sounding_coordinates",
    ),
    (
        "instrument_demand",
        "instrument_demand.physical_positions",
        "prop",
        "physical_positions",
    ),
    (
        "instrument_demand",
        "instrument_demand.simultaneous_entities",
        "prop",
        "simultaneous_entities",
    ),
    (
        "instrument_demand",
        "instrument_demand.tuning_control",
        "prop",
        "tuning_control",
    ),
    (
        "instrument_demand",
        "instrument_demand.bend",
        "prop",
        "bend",
    ),
    (
        "instrument_demand",
        "instrument_demand.divisi_parts",
        "prop",
        "divisi_parts",
    ),
    (
        "instrument_demand",
        "instrument_demand.output",
        "prop",
        "output",
    ),
    ("seed_path", "seed_path.root", "prop", "root"),
    ("seed_path", "seed_path.segments", "prop", "segments"),
    ("seed_segment", "seed_segment.name", "variant", "name"),
    (
        "seed_segment",
        "seed_segment.semantic_id",
        "variant",
        "semantic_id",
    ),
    (
        "seed_segment",
        "seed_segment.iteration",
        "variant",
        "iteration",
    ),
    ("musical_context", "musical_context.id", "prop", "id"),
    (
        "musical_context",
        "musical_context.theory",
        "prop",
        "theory",
    ),
    ("musical_context", "musical_context.model", "prop", "model"),
    (
        "musical_context",
        "musical_context.tuning",
        "prop",
        "tuning",
    ),
    (
        "musical_context",
        "musical_context.temporal",
        "prop",
        "temporal",
    ),
    (
        "musical_context",
        "musical_context.ensemble",
        "prop",
        "ensemble",
    ),
    (
        "musical_context",
        "musical_context.analysis_frame",
        "prop",
        "analysis_frame",
    ),
    (
        "musical_context",
        "musical_context.selected_package",
        "prop",
        "selected_package",
    ),
    (
        "musical_context",
        "musical_context.seed_path",
        "prop",
        "seed_path",
    ),
];

/// Failure to validate a context schema or decode a structural context value.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ContextBridgeError {
    /// The supplied Panproto schema is not the canonical context schema.
    #[error("malformed musical-context schema: {0}")]
    MalformedSchema(String),
    /// A model value does not have the exact expected structural shape.
    #[error("malformed musical-context value: {0}")]
    MalformedValue(String),
    /// A nested stable identity was malformed or had the wrong typed kind.
    #[error(transparent)]
    Identity(#[from] IdentityBridgeError),
    /// Public structural constructors rejected decoded fields.
    #[error("invalid decoded {kind}: {message}")]
    InvalidCarrier {
        /// Carrier being reconstructed.
        kind: &'static str,
        /// Validation diagnostic from `neume-structure`.
        message: String,
    },
    /// A stored ID differs from the ID derived from decoded semantic fields.
    #[error("stored {0} ID does not match decoded semantic fields")]
    IdentityMismatch(&'static str),
}

/// Panproto protocol for theory/model/context carriers.
#[must_use]
pub fn context_protocol() -> Protocol {
    Protocol {
        name: PROTOCOL_NAME.to_owned(),
        schema_theory: SCHEMA_THEORY.to_owned(),
        instance_theory: INSTANCE_THEORY.to_owned(),
        ..Protocol::default()
    }
}

/// Build the complete structural schema for STR-002 context carriers.
///
/// # Errors
///
/// Returns [`SchemaError`] if Panproto rejects the hand-authored graph.
pub fn context_schema() -> Result<Schema, SchemaError> {
    let protocol = context_protocol();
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

/// Validate the exact context schema, including its adjacency indices.
///
/// # Errors
///
/// Returns [`ContextBridgeError::MalformedSchema`] for any missing, extra, or
/// changed vertex, edge, entry, enrichment, or precomputed index.
pub fn validate_context_schema(schema: &Schema) -> Result<(), ContextBridgeError> {
    if schema.protocol != PROTOCOL_NAME {
        return schema_error(format!(
            "protocol must be `{PROTOCOL_NAME}`, found `{}`",
            schema.protocol
        ));
    }
    if schema.vertices.len() != VERTICES.len() || schema.edges.len() != EDGES.len() {
        return schema_error(format!(
            "expected {} vertices and {} edges, found {} and {}",
            VERTICES.len(),
            EDGES.len(),
            schema.vertices.len(),
            schema.edges.len()
        ));
    }
    if schema.entries.len() != ENTRIES.len()
        || !schema
            .entries
            .iter()
            .zip(ENTRIES)
            .all(|(actual, expected)| actual.as_ref() == *expected)
    {
        return schema_error("entry vertices changed".to_owned());
    }
    for (id, kind) in VERTICES {
        let Some(vertex) = schema.vertices.get(*id) else {
            return schema_error(format!("missing vertex `{id}`"));
        };
        if vertex.id.as_ref() != *id || vertex.kind.as_ref() != *kind || vertex.nsid.is_some() {
            return schema_error(format!("vertex `{id}` changed shape"));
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
    let canonical =
        context_schema().map_err(|error| ContextBridgeError::MalformedSchema(error.to_string()))?;
    if schema.outgoing != canonical.outgoing
        || schema.incoming != canonical.incoming
        || schema.between != canonical.between
    {
        return schema_error("adjacency indices do not match structural edges".to_owned());
    }
    Ok(())
}

fn checked<T>(
    schema: &Schema,
    decode: impl FnOnce() -> Result<T, ContextBridgeError>,
) -> Result<T, ContextBridgeError> {
    validate_context_schema(schema)?;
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
) -> Result<(), ContextBridgeError> {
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

fn field<'a>(value: &'a ModelValue, name: &str) -> Result<&'a ModelValue, ContextBridgeError> {
    let ModelValue::Map(fields) = value else {
        return value_error("field lookup requires a record".to_owned());
    };
    fields
        .get(name)
        .ok_or_else(|| ContextBridgeError::MalformedValue(format!("missing field `{name}`")))
}

fn string(value: &ModelValue, name: &str) -> Result<String, ContextBridgeError> {
    match value {
        ModelValue::Str(value) => Ok(value.clone()),
        _ => value_error(format!("{name} must be a string")),
    }
}

fn list<'a>(value: &'a ModelValue, name: &str) -> Result<&'a [ModelValue], ContextBridgeError> {
    match value {
        ModelValue::List(values) => Ok(values),
        _ => value_error(format!("{name} must be a list")),
    }
}

fn integer(value: &ModelValue, name: &str) -> Result<i64, ContextBridgeError> {
    match value {
        ModelValue::Int(value) => Ok(*value),
        _ => value_error(format!("{name} must be an integer")),
    }
}

fn u32_value(value: &ModelValue, name: &str) -> Result<u32, ContextBridgeError> {
    u32::try_from(integer(value, name)?)
        .map_err(|_| ContextBridgeError::MalformedValue(format!("{name} is outside u32")))
}

fn encode_u64(value: u64) -> ModelValue {
    ModelValue::List(vec![
        ModelValue::Int(i64::from((value >> 32) as u32)),
        ModelValue::Int(i64::from(value as u32)),
    ])
}

fn u64_value(value: &ModelValue, name: &str) -> Result<u64, ContextBridgeError> {
    let words = list(value, name)?;
    if words.len() != 2 {
        return value_error(format!("{name} must contain exactly two u32 words"));
    }
    let high = u32_value(&words[0], name)?;
    let low = u32_value(&words[1], name)?;
    Ok((u64::from(high) << 32) | u64::from(low))
}

fn option(value: &ModelValue) -> Option<&ModelValue> {
    if matches!(value, ModelValue::Null) {
        None
    } else {
        Some(value)
    }
}

fn decode_tagged<'a>(
    value: &'a ModelValue,
    name: &str,
) -> Result<(String, &'a ModelValue), ContextBridgeError> {
    require_record(value, &["kind", "value"], name)?;
    Ok((
        string(field(value, "kind")?, "kind")?,
        field(value, "value")?,
    ))
}

fn carrier<T>(
    kind: &'static str,
    result: Result<T, impl std::fmt::Display>,
) -> Result<T, ContextBridgeError> {
    result.map_err(|error| ContextBridgeError::InvalidCarrier {
        kind,
        message: error.to_string(),
    })
}

fn schema_error<T>(message: String) -> Result<T, ContextBridgeError> {
    Err(ContextBridgeError::MalformedSchema(message))
}

fn value_error<T>(message: String) -> Result<T, ContextBridgeError> {
    Err(ContextBridgeError::MalformedValue(message))
}

/// Encode a stable theory reference field by field.
#[must_use]
pub fn encode_theory_ref(value: &TheoryRef) -> ModelValue {
    record([
        ("id".to_owned(), encode_identity(value.id())),
        ("key".to_owned(), ModelValue::Str(value.key().to_owned())),
        (
            "revision".to_owned(),
            ModelValue::Str(value.revision().to_owned()),
        ),
    ])
}

/// Decode and re-derive a theory reference.
pub fn decode_theory_ref(
    schema: &Schema,
    value: &ModelValue,
) -> Result<TheoryRef, ContextBridgeError> {
    checked(schema, || decode_theory_ref_value(value))
}

fn decode_theory_ref_value(value: &ModelValue) -> Result<TheoryRef, ContextBridgeError> {
    require_record(value, &["id", "key", "revision"], "theory_ref")?;
    let stored = decode_identity_value::<TheoryId>(field(value, "id")?)?;
    let decoded = carrier(
        "theory reference",
        TheoryRef::new(
            string(field(value, "key")?, "theory key")?,
            string(field(value, "revision")?, "theory revision")?,
        ),
    )?;
    if decoded.id() != stored {
        return Err(ContextBridgeError::IdentityMismatch("theory"));
    }
    Ok(decoded)
}

/// Encode a stable analysis-frame reference.
#[must_use]
pub fn encode_analysis_frame_ref(value: &AnalysisFrameRef) -> ModelValue {
    record([
        ("id".to_owned(), encode_identity(value.id())),
        ("key".to_owned(), ModelValue::Str(value.key().to_owned())),
        (
            "revision".to_owned(),
            ModelValue::Str(value.revision().to_owned()),
        ),
    ])
}

/// Decode and re-derive an analysis-frame reference.
pub fn decode_analysis_frame_ref(
    schema: &Schema,
    value: &ModelValue,
) -> Result<AnalysisFrameRef, ContextBridgeError> {
    checked(schema, || decode_analysis_frame_value(value))
}

pub(crate) fn decode_analysis_frame_value(
    value: &ModelValue,
) -> Result<AnalysisFrameRef, ContextBridgeError> {
    require_record(value, &["id", "key", "revision"], "analysis_frame_ref")?;
    let stored = decode_identity_value::<AnalysisId>(field(value, "id")?)?;
    let decoded = carrier(
        "analysis frame",
        AnalysisFrameRef::new(
            string(field(value, "key")?, "analysis-frame key")?,
            string(field(value, "revision")?, "analysis-frame revision")?,
        ),
    )?;
    if decoded.id() != stored {
        return Err(ContextBridgeError::IdentityMismatch("analysis-frame"));
    }
    Ok(decoded)
}

/// Encode a stable package reference.
#[must_use]
pub fn encode_package_ref(value: &PackageRef) -> ModelValue {
    record([
        ("key".to_owned(), ModelValue::Str(value.key().to_owned())),
        (
            "version".to_owned(),
            ModelValue::Str(value.version().to_owned()),
        ),
    ])
}

/// Decode a stable package reference.
pub fn decode_package_ref(
    schema: &Schema,
    value: &ModelValue,
) -> Result<PackageRef, ContextBridgeError> {
    checked(schema, || decode_package_value(value))
}

pub(crate) fn decode_package_value(value: &ModelValue) -> Result<PackageRef, ContextBridgeError> {
    require_record(value, &["key", "version"], "package_ref")?;
    carrier(
        "package reference",
        PackageRef::new(
            string(field(value, "key")?, "package key")?,
            string(field(value, "version")?, "package version")?,
        ),
    )
}

fn requirement_name(value: FieldRequirement) -> &'static str {
    match value {
        FieldRequirement::Optional => "optional",
        FieldRequirement::Required => "required",
        FieldRequirement::Forbidden => "forbidden",
    }
}

fn decode_requirement(
    value: &ModelValue,
    name: &str,
) -> Result<FieldRequirement, ContextBridgeError> {
    match string(value, name)?.as_str() {
        "optional" => Ok(FieldRequirement::Optional),
        "required" => Ok(FieldRequirement::Required),
        "forbidden" => Ok(FieldRequirement::Forbidden),
        other => value_error(format!("unknown {name} requirement `{other}`")),
    }
}

fn temporal_mode_name(value: TemporalMode) -> &'static str {
    match value {
        TemporalMode::Meter => "meter",
        TemporalMode::Cycle => "cycle",
        TemporalMode::Free => "free",
        TemporalMode::LiveHorizon => "live_horizon",
    }
}

fn decode_temporal_mode(value: &ModelValue) -> Result<TemporalMode, ContextBridgeError> {
    match string(value, "temporal mode")?.as_str() {
        "meter" => Ok(TemporalMode::Meter),
        "cycle" => Ok(TemporalMode::Cycle),
        "free" => Ok(TemporalMode::Free),
        "live_horizon" => Ok(TemporalMode::LiveHorizon),
        other => value_error(format!("unknown temporal mode `{other}`")),
    }
}

fn encode_capabilities<'a>(values: impl IntoIterator<Item = &'a CapabilityName>) -> ModelValue {
    ModelValue::List(
        values
            .into_iter()
            .map(|value| ModelValue::Str(value.as_str().to_owned()))
            .collect(),
    )
}

fn decode_capabilities(
    value: &ModelValue,
    name: &'static str,
) -> Result<Vec<CapabilityName>, ContextBridgeError> {
    let mut seen = BTreeSet::new();
    let mut decoded = Vec::new();
    for item in list(value, name)? {
        let text = string(item, name)?;
        if !seen.insert(text.clone()) {
            return value_error(format!("{name} contains duplicate `{text}`"));
        }
        decoded.push(carrier(name, CapabilityName::new(text))?);
    }
    Ok(decoded)
}

/// Encode a model's context requirements without opaque serialization.
#[must_use]
pub fn encode_model_requirements(value: &ModelContextRequirements) -> ModelValue {
    record([
        (
            "tuning".to_owned(),
            ModelValue::Str(requirement_name(value.tuning()).to_owned()),
        ),
        (
            "analysis_frame".to_owned(),
            ModelValue::Str(requirement_name(value.analysis_frame()).to_owned()),
        ),
        (
            "selected_package".to_owned(),
            ModelValue::Str(requirement_name(value.selected_package()).to_owned()),
        ),
        (
            "temporal_modes".to_owned(),
            ModelValue::List(
                value
                    .supported_temporal_modes()
                    .iter()
                    .map(|mode| ModelValue::Str(temporal_mode_name(*mode).to_owned()))
                    .collect(),
            ),
        ),
        (
            "required_capabilities".to_owned(),
            encode_capabilities(value.required_capabilities()),
        ),
        (
            "forbidden_capabilities".to_owned(),
            encode_capabilities(value.forbidden_capabilities()),
        ),
    ])
}

/// Decode and validate model context requirements.
pub fn decode_model_requirements(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ModelContextRequirements, ContextBridgeError> {
    checked(schema, || decode_requirements_value(value))
}

pub(crate) fn decode_requirements_value(
    value: &ModelValue,
) -> Result<ModelContextRequirements, ContextBridgeError> {
    require_record(
        value,
        &[
            "tuning",
            "analysis_frame",
            "selected_package",
            "temporal_modes",
            "required_capabilities",
            "forbidden_capabilities",
        ],
        "model_requirements",
    )?;
    let modes = list(field(value, "temporal_modes")?, "temporal_modes")?;
    let mut unique_modes = BTreeSet::new();
    for mode in modes {
        if !unique_modes.insert(decode_temporal_mode(mode)?) {
            return value_error("temporal_modes contains a duplicate".to_owned());
        }
    }
    if unique_modes.len() == 4 {
        return value_error(
            "all temporal modes must use the canonical empty permissive set".to_owned(),
        );
    }
    let required = decode_capabilities(
        field(value, "required_capabilities")?,
        "required capabilities",
    )?;
    let forbidden = decode_capabilities(
        field(value, "forbidden_capabilities")?,
        "forbidden capabilities",
    )?;
    let mut requirements = ModelContextRequirements::new()
        .with_tuning(decode_requirement(field(value, "tuning")?, "tuning")?)
        .with_analysis_frame(decode_requirement(
            field(value, "analysis_frame")?,
            "analysis_frame",
        )?)
        .with_selected_package(decode_requirement(
            field(value, "selected_package")?,
            "selected_package",
        )?)
        .with_temporal_modes(unique_modes);
    for capability in required {
        requirements = carrier(
            "model requirements",
            requirements.require_capability(capability),
        )?;
    }
    for capability in forbidden {
        requirements = carrier(
            "model requirements",
            requirements.forbid_capability(capability),
        )?;
    }
    Ok(requirements)
}

/// Encode a stable model reference and all of its context requirements.
#[must_use]
pub fn encode_model_ref(value: &ModelRef) -> ModelValue {
    record([
        ("id".to_owned(), encode_identity(value.id())),
        ("theory_id".to_owned(), encode_identity(value.theory_id())),
        ("key".to_owned(), ModelValue::Str(value.key().to_owned())),
        (
            "revision".to_owned(),
            ModelValue::Str(value.revision().to_owned()),
        ),
        (
            "requirements".to_owned(),
            encode_model_requirements(value.requirements()),
        ),
    ])
}

/// Decode a model reference under its complete theory reference.
///
/// The separately encoded `theory_id` must match `theory`, and the model ID is
/// re-derived from all decoded semantic fields.
pub fn decode_model_ref(
    schema: &Schema,
    value: &ModelValue,
    theory: &TheoryRef,
) -> Result<ModelRef, ContextBridgeError> {
    checked(schema, || decode_model_value(value, theory))
}

fn decode_model_value(
    value: &ModelValue,
    theory: &TheoryRef,
) -> Result<ModelRef, ContextBridgeError> {
    require_record(
        value,
        &["id", "theory_id", "key", "revision", "requirements"],
        "model_ref",
    )?;
    let stored = decode_identity_value(field(value, "id")?)?;
    let theory_id = decode_identity_value::<TheoryId>(field(value, "theory_id")?)?;
    if theory_id != theory.id() {
        return Err(ContextBridgeError::IdentityMismatch("model theory"));
    }
    let decoded = carrier(
        "model reference",
        ModelRef::new(
            theory,
            string(field(value, "key")?, "model key")?,
            string(field(value, "revision")?, "model revision")?,
            decode_requirements_value(field(value, "requirements")?)?,
        ),
    )?;
    if decoded.id() != stored {
        return Err(ContextBridgeError::IdentityMismatch("model"));
    }
    Ok(decoded)
}

fn encode_ratio(value: TuningRatio) -> ModelValue {
    record([
        ("numerator".to_owned(), encode_u64(value.numerator())),
        ("denominator".to_owned(), encode_u64(value.denominator())),
    ])
}

fn decode_ratio(value: &ModelValue) -> Result<TuningRatio, ContextBridgeError> {
    require_record(value, &["numerator", "denominator"], "tuning_ratio")?;
    let numerator = u64_value(field(value, "numerator")?, "ratio numerator")?;
    let denominator = u64_value(field(value, "denominator")?, "ratio denominator")?;
    let ratio = carrier("tuning ratio", TuningRatio::new(numerator, denominator))?;
    if ratio.numerator() != numerator || ratio.denominator() != denominator {
        return value_error("tuning ratio must be reduced on the wire".to_owned());
    }
    Ok(ratio)
}

fn encode_frequency_reference(value: &FrequencyReference) -> ModelValue {
    record([
        (
            "label".to_owned(),
            ModelValue::Str(value.label().to_owned()),
        ),
        (
            "hz_bits".to_owned(),
            encode_u64(value.frequency().hz().to_bits()),
        ),
    ])
}

fn decode_frequency_reference(
    value: &ModelValue,
) -> Result<FrequencyReference, ContextBridgeError> {
    require_record(value, &["label", "hz_bits"], "frequency_reference")?;
    let hz = f64::from_bits(u64_value(field(value, "hz_bits")?, "frequency bits")?);
    let frequency = carrier("frequency", Frequency::new(hz))?;
    carrier(
        "frequency reference",
        FrequencyReference::new(
            string(field(value, "label")?, "frequency label")?,
            frequency,
        ),
    )
}

/// Encode every tuning-reference variant structurally.
#[must_use]
pub fn encode_tuning_reference(value: &TuningReference) -> ModelValue {
    match value {
        TuningReference::EqualDivision(tuning) => tagged(
            "equal_division",
            record([
                (
                    "divisions".to_owned(),
                    ModelValue::Int(i64::from(tuning.divisions())),
                ),
                ("period".to_owned(), encode_ratio(tuning.period())),
                (
                    "anchor".to_owned(),
                    tuning
                        .anchor()
                        .map_or(ModelValue::Null, encode_frequency_reference),
                ),
            ]),
        ),
        TuningReference::Ratios(tuning) => tagged(
            "ratios",
            record([
                (
                    "ratios".to_owned(),
                    ModelValue::List(
                        tuning
                            .ratios()
                            .iter()
                            .map(|ratio| encode_ratio(*ratio))
                            .collect(),
                    ),
                ),
                (
                    "period".to_owned(),
                    tuning.period().map_or(ModelValue::Null, encode_ratio),
                ),
            ]),
        ),
        TuningReference::Frequencies(tuning) => tagged(
            "frequencies",
            record([(
                "frequencies".to_owned(),
                ModelValue::List(
                    tuning
                        .frequencies()
                        .iter()
                        .map(encode_frequency_reference)
                        .collect(),
                ),
            )]),
        ),
        TuningReference::Named(tuning) => tagged(
            "named",
            record([
                ("key".to_owned(), ModelValue::Str(tuning.key().to_owned())),
                (
                    "revision".to_owned(),
                    ModelValue::Str(tuning.revision().to_owned()),
                ),
            ]),
        ),
    }
}

/// Decode every tuning-reference variant with constructor validation.
pub fn decode_tuning_reference(
    schema: &Schema,
    value: &ModelValue,
) -> Result<TuningReference, ContextBridgeError> {
    checked(schema, || decode_tuning_value(value))
}

fn decode_tuning_value(value: &ModelValue) -> Result<TuningReference, ContextBridgeError> {
    let (kind, payload) = decode_tagged(value, "tuning_reference")?;
    match kind.as_str() {
        "equal_division" => {
            require_record(
                payload,
                &["divisions", "period", "anchor"],
                "equal_division",
            )?;
            let anchor = option(field(payload, "anchor")?)
                .map(decode_frequency_reference)
                .transpose()?;
            carrier(
                "equal-division tuning",
                EqualDivisionTuning::new(
                    u32_value(field(payload, "divisions")?, "divisions")?,
                    decode_ratio(field(payload, "period")?)?,
                    anchor,
                ),
            )
            .map(TuningReference::EqualDivision)
        }
        "ratios" => {
            require_record(payload, &["ratios", "period"], "ratio tuning")?;
            let ratios = list(field(payload, "ratios")?, "ratios")?
                .iter()
                .map(decode_ratio)
                .collect::<Result<Vec<_>, _>>()?;
            let period = option(field(payload, "period")?)
                .map(decode_ratio)
                .transpose()?;
            carrier("ratio tuning", RatioTuning::new(ratios, period)).map(TuningReference::Ratios)
        }
        "frequencies" => {
            require_record(payload, &["frequencies"], "frequency tuning")?;
            let frequencies = list(field(payload, "frequencies")?, "frequencies")?
                .iter()
                .map(decode_frequency_reference)
                .collect::<Result<Vec<_>, _>>()?;
            carrier("frequency tuning", FrequencyTuning::new(frequencies))
                .map(TuningReference::Frequencies)
        }
        "named" => {
            require_record(payload, &["key", "revision"], "named tuning")?;
            carrier(
                "named tuning",
                NamedTuningRef::new(
                    string(field(payload, "key")?, "tuning key")?,
                    string(field(payload, "revision")?, "tuning revision")?,
                ),
            )
            .map(TuningReference::Named)
        }
        other => value_error(format!("unknown tuning variant `{other}`")),
    }
}

/// Encode every temporal-context variant, including open live horizons.
#[must_use]
pub fn encode_temporal_context(value: &TemporalContext) -> ModelValue {
    match value {
        TemporalContext::Meter(meter) => tagged(
            "meter",
            record([
                (
                    "beats_per_cycle".to_owned(),
                    ModelValue::Int(i64::from(meter.beats_per_cycle())),
                ),
                (
                    "beat_unit".to_owned(),
                    ModelValue::Int(i64::from(meter.beat_unit())),
                ),
            ]),
        ),
        TemporalContext::Cycle(cycle) => tagged(
            "cycle",
            record([
                (
                    "groups".to_owned(),
                    ModelValue::List(
                        cycle
                            .groups()
                            .iter()
                            .map(|group| ModelValue::Int(i64::from(*group)))
                            .collect(),
                    ),
                ),
                (
                    "anchor".to_owned(),
                    ModelValue::Int(i64::from(cycle.anchor())),
                ),
            ]),
        ),
        TemporalContext::Free => tagged("free", record([])),
        TemporalContext::LiveHorizon(horizon) => tagged(
            "live_horizon",
            record([
                ("starts_at".to_owned(), ModelValue::Int(horizon.starts_at())),
                (
                    "known_until".to_owned(),
                    horizon
                        .known_until()
                        .map_or(ModelValue::Null, ModelValue::Int),
                ),
            ]),
        ),
    }
}

/// Decode every temporal-context and live-horizon variant.
pub fn decode_temporal_context(
    schema: &Schema,
    value: &ModelValue,
) -> Result<TemporalContext, ContextBridgeError> {
    checked(schema, || decode_temporal_value(value))
}

fn decode_temporal_value(value: &ModelValue) -> Result<TemporalContext, ContextBridgeError> {
    let (kind, payload) = decode_tagged(value, "temporal_context")?;
    match kind.as_str() {
        "meter" => {
            require_record(payload, &["beats_per_cycle", "beat_unit"], "meter")?;
            carrier(
                "meter",
                MeterContext::new(
                    u32_value(field(payload, "beats_per_cycle")?, "beats_per_cycle")?,
                    u32_value(field(payload, "beat_unit")?, "beat_unit")?,
                ),
            )
            .map(TemporalContext::Meter)
        }
        "cycle" => {
            require_record(payload, &["groups", "anchor"], "cycle")?;
            let groups = list(field(payload, "groups")?, "cycle groups")?
                .iter()
                .map(|group| u32_value(group, "cycle group"))
                .collect::<Result<Vec<_>, _>>()?;
            carrier(
                "cycle",
                CycleContext::new(
                    groups,
                    u32_value(field(payload, "anchor")?, "cycle anchor")?,
                ),
            )
            .map(TemporalContext::Cycle)
        }
        "free" => {
            require_record(payload, &[], "free temporal context")?;
            Ok(TemporalContext::Free)
        }
        "live_horizon" => {
            require_record(payload, &["starts_at", "known_until"], "live horizon")?;
            let starts_at = integer(field(payload, "starts_at")?, "horizon start")?;
            let known_until = option(field(payload, "known_until")?)
                .map(|value| integer(value, "horizon end"))
                .transpose()?;
            carrier("live horizon", LiveHorizon::new(starts_at, known_until))
                .map(TemporalContext::LiveHorizon)
        }
        other => value_error(format!("unknown temporal variant `{other}`")),
    }
}

/// Encode deterministic root and semantic seed-path segments.
#[must_use]
pub fn encode_seed_path(value: &DeterministicSeedPath) -> ModelValue {
    record([
        ("root".to_owned(), encode_u64(value.root_seed())),
        (
            "segments".to_owned(),
            ModelValue::List(
                value
                    .segments()
                    .iter()
                    .map(|segment| match segment {
                        SeedPathSegment::Name(name) => {
                            tagged("name", ModelValue::Str(name.clone()))
                        }
                        SeedPathSegment::SemanticId(id) => {
                            tagged("semantic_id", encode_identity(*id))
                        }
                        SeedPathSegment::Iteration(iteration) => {
                            tagged("iteration", encode_u64(*iteration))
                        }
                    })
                    .collect(),
            ),
        ),
    ])
}

/// Decode a deterministic seed path without converting IDs to text.
pub fn decode_seed_path(
    schema: &Schema,
    value: &ModelValue,
) -> Result<DeterministicSeedPath, ContextBridgeError> {
    checked(schema, || decode_seed_value(value))
}

pub(crate) fn decode_seed_value(
    value: &ModelValue,
) -> Result<DeterministicSeedPath, ContextBridgeError> {
    require_record(value, &["root", "segments"], "seed_path")?;
    let mut path = DeterministicSeedPath::root(u64_value(field(value, "root")?, "seed root")?);
    for segment in list(field(value, "segments")?, "seed segments")? {
        let (kind, payload) = decode_tagged(segment, "seed segment")?;
        path = match kind.as_str() {
            "name" => carrier("seed path", path.child_name(string(payload, "seed name")?))?,
            "semantic_id" => path.child_id(decode_identity_value::<SemanticId>(payload)?),
            "iteration" => path.child_iteration(u64_value(payload, "seed iteration")?),
            other => return value_error(format!("unknown seed segment `{other}`")),
        };
    }
    Ok(path)
}

/// Encode a package-defined capability range structurally.
#[must_use]
pub fn encode_capability_range(value: &CapabilityRange) -> ModelValue {
    record([
        (
            "dimension".to_owned(),
            ModelValue::Str(value.dimension().as_str().to_owned()),
        ),
        (
            "unit".to_owned(),
            ModelValue::Str(value.unit().as_str().to_owned()),
        ),
        ("minimum".to_owned(), ModelValue::Int(value.minimum())),
        ("maximum".to_owned(), ModelValue::Int(value.maximum())),
    ])
}

/// Decode a package-defined capability range.
///
/// # Errors
///
/// Rejects schema changes, malformed fields, invalid names, and reversed
/// bounds.
pub fn decode_capability_range(
    schema: &Schema,
    value: &ModelValue,
) -> Result<CapabilityRange, ContextBridgeError> {
    checked(schema, || decode_capability_range_value(value))
}

fn decode_capability_range_value(
    value: &ModelValue,
) -> Result<CapabilityRange, ContextBridgeError> {
    require_record(
        value,
        &["dimension", "unit", "minimum", "maximum"],
        "capability_range",
    )?;
    carrier(
        "capability range",
        CapabilityRange::new(
            capability_name(field(value, "dimension")?, "capability range dimension")?,
            capability_name(field(value, "unit")?, "capability range unit")?,
            integer(field(value, "minimum")?, "capability range minimum")?,
            integer(field(value, "maximum")?, "capability range maximum")?,
        ),
    )
}

/// Encode one exact capability coordinate.
#[must_use]
pub fn encode_capability_coordinate(value: &CapabilityCoordinate) -> ModelValue {
    record([
        (
            "dimension".to_owned(),
            ModelValue::Str(value.dimension().as_str().to_owned()),
        ),
        (
            "unit".to_owned(),
            ModelValue::Str(value.unit().as_str().to_owned()),
        ),
        ("value".to_owned(), ModelValue::Int(value.value())),
    ])
}

/// Decode one exact capability coordinate.
///
/// # Errors
///
/// Rejects schema changes, malformed fields, and invalid names.
pub fn decode_capability_coordinate(
    schema: &Schema,
    value: &ModelValue,
) -> Result<CapabilityCoordinate, ContextBridgeError> {
    checked(schema, || decode_capability_coordinate_value(value))
}

fn decode_capability_coordinate_value(
    value: &ModelValue,
) -> Result<CapabilityCoordinate, ContextBridgeError> {
    require_record(
        value,
        &["dimension", "unit", "value"],
        "capability_coordinate",
    )?;
    Ok(CapabilityCoordinate::new(
        capability_name(
            field(value, "dimension")?,
            "capability coordinate dimension",
        )?,
        capability_name(field(value, "unit")?, "capability coordinate unit")?,
        integer(field(value, "value")?, "capability coordinate value")?,
    ))
}

/// Encode a backend-neutral instrument demand.
#[must_use]
pub fn encode_instrument_demand(value: &InstrumentDemand) -> ModelValue {
    record([
        (
            "sounding_coordinates".to_owned(),
            ModelValue::List(
                value
                    .sounding_coordinates()
                    .iter()
                    .map(encode_capability_coordinate)
                    .collect(),
            ),
        ),
        (
            "physical_positions".to_owned(),
            ModelValue::List(
                value
                    .physical_positions()
                    .iter()
                    .map(encode_capability_coordinate)
                    .collect(),
            ),
        ),
        (
            "simultaneous_entities".to_owned(),
            ModelValue::Int(i64::from(value.simultaneous_entities())),
        ),
        (
            "tuning_control".to_owned(),
            ModelValue::Str(tuning_control_name(value.tuning_control()).to_owned()),
        ),
        (
            "bend".to_owned(),
            value
                .bend()
                .map_or(ModelValue::Null, encode_capability_coordinate),
        ),
        (
            "divisi_parts".to_owned(),
            ModelValue::Int(i64::from(value.divisi_parts())),
        ),
        (
            "output".to_owned(),
            ModelValue::Str(output_capability_name(value.output()).to_owned()),
        ),
    ])
}

/// Decode a backend-neutral instrument demand.
///
/// # Errors
///
/// Rejects schema changes, malformed fields, duplicate dimensions, zero
/// counts, and unknown tuning/output modes.
pub fn decode_instrument_demand(
    schema: &Schema,
    value: &ModelValue,
) -> Result<InstrumentDemand, ContextBridgeError> {
    checked(schema, || decode_instrument_demand_value(value))
}

fn decode_instrument_demand_value(
    value: &ModelValue,
) -> Result<InstrumentDemand, ContextBridgeError> {
    require_record(
        value,
        &[
            "sounding_coordinates",
            "physical_positions",
            "simultaneous_entities",
            "tuning_control",
            "bend",
            "divisi_parts",
            "output",
        ],
        "instrument_demand",
    )?;
    let simultaneous = u32_value(
        field(value, "simultaneous_entities")?,
        "demand simultaneous entities",
    )?;
    if simultaneous == 0 {
        return value_error("demand simultaneous entities must be positive".to_owned());
    }
    let divisi = u32_value(field(value, "divisi_parts")?, "demand divisi parts")?;
    if divisi == 0 {
        return value_error("demand divisi parts must be positive".to_owned());
    }
    let mut demand = InstrumentDemand::new()
        .with_simultaneous_entities(simultaneous)
        .with_tuning_control(decode_tuning_control(field(value, "tuning_control")?)?)
        .with_divisi_parts(divisi)
        .with_output(decode_output_capability(field(value, "output")?)?);
    let mut sounding_dimensions = BTreeSet::new();
    for coordinate in list(
        field(value, "sounding_coordinates")?,
        "demand sounding coordinates",
    )? {
        let coordinate = decode_capability_coordinate_value(coordinate)?;
        if !sounding_dimensions.insert(coordinate.dimension().clone()) {
            return value_error(format!(
                "duplicate demand sounding dimension `{}`",
                coordinate.dimension().as_str()
            ));
        }
        demand = demand.with_sounding_coordinate(coordinate);
    }
    let mut position_dimensions = BTreeSet::new();
    for coordinate in list(
        field(value, "physical_positions")?,
        "demand physical positions",
    )? {
        let coordinate = decode_capability_coordinate_value(coordinate)?;
        if !position_dimensions.insert(coordinate.dimension().clone()) {
            return value_error(format!(
                "duplicate demand position dimension `{}`",
                coordinate.dimension().as_str()
            ));
        }
        demand = demand.with_physical_position(coordinate);
    }
    if let Some(bend) = option(field(value, "bend")?) {
        demand = demand.with_bend(decode_capability_coordinate_value(bend)?);
    }
    Ok(demand)
}

/// Encode a complete instrument capability profile.
#[must_use]
pub fn encode_instrument_capabilities(value: &InstrumentCapabilities) -> ModelValue {
    record([
        (
            "sounding_ranges".to_owned(),
            ModelValue::List(
                value
                    .sounding_ranges()
                    .values()
                    .map(encode_capability_range)
                    .collect(),
            ),
        ),
        (
            "physical_positions".to_owned(),
            ModelValue::List(
                value
                    .physical_positions()
                    .values()
                    .map(encode_capability_range)
                    .collect(),
            ),
        ),
        (
            "max_simultaneous_entities".to_owned(),
            ModelValue::Int(i64::from(value.max_simultaneous_entities())),
        ),
        (
            "tuning_control".to_owned(),
            ModelValue::Str(tuning_control_name(value.tuning_control()).to_owned()),
        ),
        (
            "bend_range".to_owned(),
            value
                .bend_range()
                .map_or(ModelValue::Null, encode_capability_range),
        ),
        (
            "max_divisi_parts".to_owned(),
            ModelValue::Int(i64::from(value.max_divisi_parts())),
        ),
        (
            "outputs".to_owned(),
            ModelValue::List(
                value
                    .outputs()
                    .iter()
                    .map(|output| ModelValue::Str(output_capability_name(*output).to_owned()))
                    .collect(),
            ),
        ),
    ])
}

/// Decode a complete instrument capability profile.
///
/// # Errors
///
/// Rejects schema changes, malformed fields, duplicate dimensions, zero
/// polyphony/divisi, unknown tuning or output modes, and empty output sets.
pub fn decode_instrument_capabilities(
    schema: &Schema,
    value: &ModelValue,
) -> Result<InstrumentCapabilities, ContextBridgeError> {
    checked(schema, || decode_instrument_capabilities_value(value))
}

fn decode_instrument_capabilities_value(
    value: &ModelValue,
) -> Result<InstrumentCapabilities, ContextBridgeError> {
    require_record(
        value,
        &[
            "sounding_ranges",
            "physical_positions",
            "max_simultaneous_entities",
            "tuning_control",
            "bend_range",
            "max_divisi_parts",
            "outputs",
        ],
        "instrument_capabilities",
    )?;
    let mut profile = carrier(
        "instrument capabilities",
        InstrumentCapabilities::new().with_max_simultaneous_entities(u32_value(
            field(value, "max_simultaneous_entities")?,
            "instrument maximum polyphony",
        )?),
    )?
    .with_tuning_control(decode_tuning_control(field(value, "tuning_control")?)?);
    profile = carrier(
        "instrument capabilities",
        profile.with_max_divisi_parts(u32_value(
            field(value, "max_divisi_parts")?,
            "instrument maximum divisi",
        )?),
    )?;
    let mut outputs = BTreeSet::new();
    for output in list(field(value, "outputs")?, "instrument outputs")? {
        let decoded = decode_output_capability(output)?;
        if !outputs.insert(decoded) {
            return value_error(format!(
                "duplicate instrument output `{}`",
                output_capability_name(decoded)
            ));
        }
    }
    profile = carrier("instrument capabilities", profile.with_outputs(outputs))?;
    for range in list(
        field(value, "sounding_ranges")?,
        "instrument sounding ranges",
    )? {
        profile = carrier(
            "instrument capabilities",
            profile.with_sounding_range(decode_capability_range_value(range)?),
        )?;
    }
    for range in list(
        field(value, "physical_positions")?,
        "instrument physical positions",
    )? {
        profile = carrier(
            "instrument capabilities",
            profile.with_physical_position(decode_capability_range_value(range)?),
        )?;
    }
    if let Some(range) = option(field(value, "bend_range")?) {
        profile = profile.with_bend_range(decode_capability_range_value(range)?);
    }
    Ok(profile)
}

const fn tuning_control_name(value: TuningControl) -> &'static str {
    match value {
        TuningControl::Fixed => "fixed",
        TuningControl::SharedStepwise => "shared_stepwise",
        TuningControl::PerEntityStepwise => "per_entity_stepwise",
        TuningControl::SharedContinuous => "shared_continuous",
        TuningControl::PerEntityContinuous => "per_entity_continuous",
    }
}

fn decode_tuning_control(value: &ModelValue) -> Result<TuningControl, ContextBridgeError> {
    match string(value, "tuning control")?.as_str() {
        "fixed" => Ok(TuningControl::Fixed),
        "shared_stepwise" => Ok(TuningControl::SharedStepwise),
        "per_entity_stepwise" => Ok(TuningControl::PerEntityStepwise),
        "shared_continuous" => Ok(TuningControl::SharedContinuous),
        "per_entity_continuous" => Ok(TuningControl::PerEntityContinuous),
        other => value_error(format!("unknown tuning control `{other}`")),
    }
}

const fn output_capability_name(value: OutputCapability) -> &'static str {
    match value {
        OutputCapability::DiscreteEvents => "discrete_events",
        OutputCapability::ContinuousSignals => "continuous_signals",
        OutputCapability::PerEntityControls => "per_entity_controls",
    }
}

fn decode_output_capability(value: &ModelValue) -> Result<OutputCapability, ContextBridgeError> {
    match string(value, "output capability")?.as_str() {
        "discrete_events" => Ok(OutputCapability::DiscreteEvents),
        "continuous_signals" => Ok(OutputCapability::ContinuousSignals),
        "per_entity_controls" => Ok(OutputCapability::PerEntityControls),
        other => value_error(format!("unknown output capability `{other}`")),
    }
}

fn capability_name(
    value: &ModelValue,
    name: &'static str,
) -> Result<CapabilityName, ContextBridgeError> {
    carrier(name, CapabilityName::new(string(value, name)?))
}

/// Encode ensemble capabilities in canonical sorted order.
#[must_use]
pub fn encode_ensemble_capabilities(value: &EnsembleCapabilities) -> ModelValue {
    record([
        ("capabilities".to_owned(), encode_capabilities(value.iter())),
        (
            "max_simultaneous_entities".to_owned(),
            value
                .max_simultaneous_entities()
                .map_or(ModelValue::Null, |maximum| {
                    ModelValue::Int(i64::from(maximum))
                }),
        ),
        (
            "instrument_profiles".to_owned(),
            ModelValue::List(
                value
                    .instrument_profiles()
                    .iter()
                    .map(|(name, profile)| {
                        record([
                            ("name".to_owned(), ModelValue::Str(name.as_str().to_owned())),
                            (
                                "profile".to_owned(),
                                encode_instrument_capabilities(profile),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

/// Decode ensemble capabilities, rejecting duplicates and zero polyphony.
pub fn decode_ensemble_capabilities(
    schema: &Schema,
    value: &ModelValue,
) -> Result<EnsembleCapabilities, ContextBridgeError> {
    checked(schema, || decode_ensemble_value(value))
}

fn decode_ensemble_value(value: &ModelValue) -> Result<EnsembleCapabilities, ContextBridgeError> {
    require_record(
        value,
        &[
            "capabilities",
            "max_simultaneous_entities",
            "instrument_profiles",
        ],
        "ensemble_capabilities",
    )?;
    let mut ensemble = EnsembleCapabilities::new();
    for capability in decode_capabilities(field(value, "capabilities")?, "ensemble capabilities")? {
        ensemble = ensemble.with_capability(capability);
    }
    if let Some(maximum) = option(field(value, "max_simultaneous_entities")?) {
        ensemble = carrier(
            "ensemble capabilities",
            ensemble.with_max_simultaneous_entities(u32_value(maximum, "maximum polyphony")?),
        )?;
    }
    for entry in list(
        field(value, "instrument_profiles")?,
        "ensemble instrument profiles",
    )? {
        require_record(entry, &["name", "profile"], "instrument profile entry")?;
        ensemble = carrier(
            "ensemble capabilities",
            ensemble.with_instrument_profile(
                capability_name(field(entry, "name")?, "instrument profile name")?,
                decode_instrument_capabilities_value(field(entry, "profile")?)?,
            ),
        )?;
    }
    Ok(ensemble)
}

/// Encode a complete musical context as nested structural Panproto values.
///
/// Every stable ID remains a typed identity value and every optional field,
/// sum variant, collection, integer, and floating-point bit pattern is
/// represented independently.
#[must_use]
pub fn encode_musical_context(value: &MusicalContext) -> ModelValue {
    record([
        ("id".to_owned(), encode_identity(value.id())),
        ("theory".to_owned(), encode_theory_ref(value.theory())),
        ("model".to_owned(), encode_model_ref(value.model())),
        (
            "tuning".to_owned(),
            value
                .tuning()
                .map_or(ModelValue::Null, encode_tuning_reference),
        ),
        (
            "temporal".to_owned(),
            encode_temporal_context(value.temporal()),
        ),
        (
            "ensemble".to_owned(),
            encode_ensemble_capabilities(value.ensemble()),
        ),
        (
            "analysis_frame".to_owned(),
            value
                .analysis_frame()
                .map_or(ModelValue::Null, encode_analysis_frame_ref),
        ),
        (
            "selected_package".to_owned(),
            value
                .selected_package()
                .map_or(ModelValue::Null, encode_package_ref),
        ),
        ("seed_path".to_owned(), encode_seed_path(value.seed_path())),
    ])
}

/// Decode a complete musical context and re-derive all nested and root IDs.
///
/// # Errors
///
/// Rejects schema changes, malformed or extra fields, invalid carrier data,
/// model/theory incompatibility, and any stored ID that does not equal the
/// canonical ID derived from decoded semantic fields.
pub fn decode_musical_context(
    schema: &Schema,
    value: &ModelValue,
) -> Result<MusicalContext, ContextBridgeError> {
    checked(schema, || {
        require_record(
            value,
            &[
                "id",
                "theory",
                "model",
                "tuning",
                "temporal",
                "ensemble",
                "analysis_frame",
                "selected_package",
                "seed_path",
            ],
            "musical_context",
        )?;
        let stored = decode_identity_value::<ContextId>(field(value, "id")?)?;
        let theory = decode_theory_ref_value(field(value, "theory")?)?;
        let model = decode_model_value(field(value, "model")?, &theory)?;
        let temporal = decode_temporal_value(field(value, "temporal")?)?;
        let seed_path = decode_seed_value(field(value, "seed_path")?)?;
        let mut builder = MusicalContext::builder(theory, model, temporal, seed_path)
            .with_ensemble(decode_ensemble_value(field(value, "ensemble")?)?);
        if let Some(tuning) = option(field(value, "tuning")?) {
            builder = builder.with_tuning(decode_tuning_value(tuning)?);
        }
        if let Some(frame) = option(field(value, "analysis_frame")?) {
            builder = builder.with_analysis_frame(decode_analysis_frame_value(frame)?);
        }
        if let Some(package) = option(field(value, "selected_package")?) {
            builder = builder.with_selected_package(decode_package_value(package)?);
        }
        let decoded = carrier("musical context", builder.build())?;
        if decoded.id() != stored {
            return Err(ContextBridgeError::IdentityMismatch("context"));
        }
        Ok(decoded)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::IdentityDomain;

    fn schema() -> Schema {
        context_schema().unwrap()
    }

    fn round_trip_context(context: &MusicalContext) {
        let schema = schema();
        let encoded = encode_musical_context(context);
        let decoded = decode_musical_context(&schema, &encoded).unwrap();
        assert_eq!(&decoded, context);
        assert_eq!(decoded.id(), context.id());
        assert_eq!(decoded.theory().id(), context.theory().id());
        assert_eq!(decoded.model().id(), context.model().id());
    }

    fn round_trip_tuning(tuning: &TuningReference) -> TuningReference {
        decode_tuning_reference(&schema(), &encode_tuning_reference(tuning)).unwrap()
    }

    fn capability(name: &str) -> CapabilityName {
        CapabilityName::new(name).unwrap()
    }

    fn semantic_draw_site() -> SemanticId {
        SemanticId::from_canonical_slice(
            IdentityDomain::new("neume.panproto.context-test.v1"),
            b"draw-site",
        )
    }

    fn field_mut<'a>(value: &'a mut ModelValue, name: &str) -> &'a mut ModelValue {
        let ModelValue::Map(fields) = value else {
            panic!("test expected record");
        };
        fields.get_mut(name).unwrap()
    }

    #[test]
    fn twelve_tet_complete_context_round_trips_every_reference() {
        let theory = TheoryRef::new("western.tonal", "1").unwrap();
        let requirements = ModelContextRequirements::new()
            .with_tuning(FieldRequirement::Required)
            .with_analysis_frame(FieldRequirement::Required)
            .with_selected_package(FieldRequirement::Required)
            .with_temporal_modes([TemporalMode::Meter])
            .require_capability(capability("polyphonic"))
            .unwrap()
            .forbid_capability(capability("fixed-pitch-only"))
            .unwrap();
        let model = ModelRef::new(&theory, "twelve-tet", "1", requirements).unwrap();
        let tuning = TuningReference::EqualDivision(
            EqualDivisionTuning::new(
                12,
                TuningRatio::new(2, 1).unwrap(),
                Some(FrequencyReference::new("concert-a", Frequency::new(440.0).unwrap()).unwrap()),
            )
            .unwrap(),
        );
        let ensemble = EnsembleCapabilities::new()
            .with_capability(capability("polyphonic"))
            .with_capability(capability("continuous-bend"))
            .with_max_simultaneous_entities(16)
            .unwrap();
        let seed = DeterministicSeedPath::root(u64::MAX)
            .child_name("movement-a")
            .unwrap()
            .child_id(semantic_draw_site())
            .child_iteration(u64::MAX - 1);
        let context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Meter(MeterContext::new(4, 4).unwrap()),
            seed,
        )
        .with_tuning(tuning)
        .with_ensemble(ensemble)
        .with_analysis_frame(AnalysisFrameRef::new("roman-function", "1").unwrap())
        .with_selected_package(PackageRef::new("western.tonal", "0.1.0").unwrap())
        .build()
        .unwrap();

        round_trip_context(&context);
        let encoded_seed = encode_seed_path(context.seed_path());
        assert_eq!(
            decode_seed_path(&schema(), &encoded_seed).unwrap(),
            *context.seed_path()
        );
        assert_eq!(
            decode_analysis_frame_ref(
                &schema(),
                &encode_analysis_frame_ref(context.analysis_frame().unwrap())
            )
            .unwrap(),
            *context.analysis_frame().unwrap()
        );
        assert_eq!(
            decode_package_ref(
                &schema(),
                &encode_package_ref(context.selected_package().unwrap())
            )
            .unwrap(),
            *context.selected_package().unwrap()
        );
    }

    #[test]
    fn nineteen_edo_and_open_live_horizon_round_trip() {
        let theory = TheoryRef::new("equal-division", "1").unwrap();
        let requirements = ModelContextRequirements::new()
            .with_tuning(FieldRequirement::Required)
            .with_temporal_modes([TemporalMode::LiveHorizon]);
        let model = ModelRef::new(&theory, "nineteen-edo", "1", requirements).unwrap();
        let tuning = TuningReference::EqualDivision(
            EqualDivisionTuning::new(
                19,
                TuningRatio::new(2, 1).unwrap(),
                Some(FrequencyReference::new("reference", Frequency::new(442.0).unwrap()).unwrap()),
            )
            .unwrap(),
        );
        let context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::LiveHorizon(LiveHorizon::open(-960)),
            DeterministicSeedPath::root(19),
        )
        .with_tuning(tuning)
        .build()
        .unwrap();

        round_trip_context(&context);
        assert!(matches!(
            decode_temporal_context(
                &schema(),
                &encode_temporal_context(context.temporal())
            )
            .unwrap(),
            TemporalContext::LiveHorizon(horizon)
                if horizon.starts_at() == -960 && horizon.is_open()
        ));
    }

    #[test]
    fn exact_ratios_frequency_tables_and_named_tunings_round_trip() {
        let ratios = TuningReference::Ratios(
            RatioTuning::new(
                [
                    TuningRatio::new(1, 1).unwrap(),
                    TuningRatio::new(5, 4).unwrap(),
                    TuningRatio::new(3, 2).unwrap(),
                ],
                Some(TuningRatio::new(2, 1).unwrap()),
            )
            .unwrap(),
        );
        assert_eq!(round_trip_tuning(&ratios), ratios);

        let frequencies = TuningReference::Frequencies(
            FrequencyTuning::new([
                FrequencyReference::new("partial-1", Frequency::new(110.125).unwrap()).unwrap(),
                FrequencyReference::new("partial-7", Frequency::new(770.875).unwrap()).unwrap(),
            ])
            .unwrap(),
        );
        let restored = round_trip_tuning(&frequencies);
        assert_eq!(restored, frequencies);
        let TuningReference::Frequencies(restored) = restored else {
            panic!("expected frequency tuning");
        };
        let TuningReference::Frequencies(original) = frequencies else {
            panic!("expected frequency tuning");
        };
        for (left, right) in restored.frequencies().iter().zip(original.frequencies()) {
            assert_eq!(
                left.frequency().hz().to_bits(),
                right.frequency().hz().to_bits()
            );
        }

        let named = TuningReference::Named(NamedTuningRef::new("catalog.pelog", "3").unwrap());
        assert_eq!(round_trip_tuning(&named), named);
    }

    #[test]
    fn non_pitched_cycle_context_needs_no_tuning() {
        let theory = TheoryRef::new("percussion-cycle", "1").unwrap();
        let requirements = ModelContextRequirements::new()
            .with_tuning(FieldRequirement::Forbidden)
            .with_temporal_modes([TemporalMode::Cycle])
            .require_capability(capability("unpitched"))
            .unwrap();
        let model = ModelRef::new(&theory, "stroke-model", "1", requirements).unwrap();
        let ensemble = EnsembleCapabilities::new().with_capability(capability("unpitched"));
        let context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Cycle(CycleContext::new([3, 2, 2], 1).unwrap()),
            DeterministicSeedPath::root(0),
        )
        .with_ensemble(ensemble)
        .build()
        .unwrap();

        assert!(context.tuning().is_none());
        round_trip_context(&context);
    }

    #[test]
    fn every_temporal_variant_round_trips() {
        let values = [
            TemporalContext::Meter(MeterContext::new(7, 8).unwrap()),
            TemporalContext::Cycle(CycleContext::new([2, 3, 2], 3).unwrap()),
            TemporalContext::Free,
            TemporalContext::LiveHorizon(LiveHorizon::new(10, Some(20)).unwrap()),
            TemporalContext::LiveHorizon(LiveHorizon::open(10)),
        ];
        for value in values {
            assert_eq!(
                decode_temporal_context(&schema(), &encode_temporal_context(&value)).unwrap(),
                value
            );
        }
    }

    #[test]
    fn requirements_model_and_capabilities_round_trip_strictly() {
        let theory = TheoryRef::new("requirements", "1").unwrap();
        let requirements = ModelContextRequirements::new()
            .with_tuning(FieldRequirement::Optional)
            .with_analysis_frame(FieldRequirement::Required)
            .with_selected_package(FieldRequirement::Forbidden)
            .with_temporal_modes([TemporalMode::Free, TemporalMode::LiveHorizon])
            .require_capability(capability("breath"))
            .unwrap()
            .forbid_capability(capability("fixed-grid"))
            .unwrap();
        let restored =
            decode_model_requirements(&schema(), &encode_model_requirements(&requirements))
                .unwrap();
        assert_eq!(restored, requirements);

        let model = ModelRef::new(&theory, "bounded", "2", requirements).unwrap();
        assert_eq!(
            decode_model_ref(&schema(), &encode_model_ref(&model), &theory).unwrap(),
            model
        );

        let sounding = CapabilityRange::new(
            capability("sounding.ratio-exponent"),
            capability("lattice-step"),
            -24,
            24,
        )
        .unwrap();
        assert_eq!(
            decode_capability_range(&schema(), &encode_capability_range(&sounding)).unwrap(),
            sounding
        );
        let profile = InstrumentCapabilities::new()
            .with_sounding_range(sounding)
            .unwrap()
            .with_physical_position(
                CapabilityRange::new(
                    capability("fingerboard.position"),
                    capability("micrometre"),
                    0,
                    900_000,
                )
                .unwrap(),
            )
            .unwrap()
            .with_max_simultaneous_entities(4)
            .unwrap()
            .with_tuning_control(TuningControl::PerEntityContinuous)
            .with_bend_range(
                CapabilityRange::new(
                    capability("pitch.offset"),
                    capability("millicent"),
                    -300_000,
                    300_000,
                )
                .unwrap(),
            )
            .with_max_divisi_parts(8)
            .unwrap()
            .with_outputs([
                OutputCapability::DiscreteEvents,
                OutputCapability::ContinuousSignals,
                OutputCapability::PerEntityControls,
            ])
            .unwrap();
        assert_eq!(
            decode_instrument_capabilities(&schema(), &encode_instrument_capabilities(&profile))
                .unwrap(),
            profile
        );
        let demand = InstrumentDemand::new()
            .with_sounding_coordinate(CapabilityCoordinate::new(
                capability("sounding.ratio-exponent"),
                capability("lattice-step"),
                7,
            ))
            .with_physical_position(CapabilityCoordinate::new(
                capability("fingerboard.position"),
                capability("micrometre"),
                400_000,
            ))
            .with_simultaneous_entities(4)
            .with_tuning_control(TuningControl::PerEntityContinuous)
            .with_bend(CapabilityCoordinate::new(
                capability("pitch.offset"),
                capability("millicent"),
                50_000,
            ))
            .with_divisi_parts(4)
            .with_output(OutputCapability::PerEntityControls);
        assert_eq!(
            decode_instrument_demand(&schema(), &encode_instrument_demand(&demand)).unwrap(),
            demand
        );
        profile.validate_demand(&demand).unwrap();
        let ensemble = EnsembleCapabilities::new()
            .with_capability(capability("breath"))
            .with_capability(capability("multiphonic"))
            .with_max_simultaneous_entities(3)
            .unwrap()
            .with_instrument_profile(capability("strings"), profile)
            .unwrap();
        assert_eq!(
            decode_ensemble_capabilities(&schema(), &encode_ensemble_capabilities(&ensemble))
                .unwrap(),
            ensemble
        );
    }

    #[test]
    fn schema_shape_changes_and_stale_indices_are_rejected() {
        let mut wrong_protocol = schema();
        wrong_protocol.protocol = "opaque".to_owned();
        assert!(matches!(
            validate_context_schema(&wrong_protocol),
            Err(ContextBridgeError::MalformedSchema(_))
        ));

        let mut missing_vertex = schema();
        missing_vertex.vertices.remove("musical_context.seed_path");
        assert!(matches!(
            validate_context_schema(&missing_vertex),
            Err(ContextBridgeError::MalformedSchema(_))
        ));

        let mut stale_indices = schema();
        stale_indices.outgoing.clear();
        assert!(matches!(
            validate_context_schema(&stale_indices),
            Err(ContextBridgeError::MalformedSchema(_))
        ));
    }

    #[test]
    fn extra_fields_invalid_variants_and_noncanonical_values_are_rejected() {
        let theory = TheoryRef::new("strict", "1").unwrap();
        let model = ModelRef::new(&theory, "strict", "1", ModelContextRequirements::new()).unwrap();
        let context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(1),
        )
        .build()
        .unwrap();
        let mut extra = encode_musical_context(&context);
        let ModelValue::Map(fields) = &mut extra else {
            panic!("context encoder must return a record");
        };
        fields.insert("extra".to_owned(), ModelValue::Null);
        assert!(matches!(
            decode_musical_context(&schema(), &extra),
            Err(ContextBridgeError::MalformedValue(_))
        ));

        let mut ratio = encode_tuning_reference(&TuningReference::Ratios(
            RatioTuning::new([TuningRatio::new(1, 1).unwrap()], None).unwrap(),
        ));
        let payload = field_mut(&mut ratio, "value");
        let ModelValue::List(ratios) = field_mut(payload, "ratios") else {
            panic!("ratios must be a list");
        };
        ratios[0] = record([
            ("numerator".to_owned(), encode_u64(2)),
            ("denominator".to_owned(), encode_u64(2)),
        ]);
        assert!(matches!(
            decode_tuning_reference(&schema(), &ratio),
            Err(ContextBridgeError::MalformedValue(_))
        ));

        let unknown = tagged("clockwork", record([]));
        assert!(matches!(
            decode_temporal_context(&schema(), &unknown),
            Err(ContextBridgeError::MalformedValue(_))
        ));

        let profile = InstrumentCapabilities::new();
        let mut unknown_control = encode_instrument_capabilities(&profile);
        *field_mut(&mut unknown_control, "tuning_control") =
            ModelValue::Str("automatic-western".to_owned());
        assert!(matches!(
            decode_instrument_capabilities(&schema(), &unknown_control),
            Err(ContextBridgeError::MalformedValue(_))
        ));

        let demand = InstrumentDemand::new();
        let mut zero_polyphony = encode_instrument_demand(&demand);
        *field_mut(&mut zero_polyphony, "simultaneous_entities") = ModelValue::Int(0);
        assert!(matches!(
            decode_instrument_demand(&schema(), &zero_polyphony),
            Err(ContextBridgeError::MalformedValue(_))
        ));
    }

    #[test]
    fn tampered_theory_model_and_context_ids_are_rejected() {
        let theory = TheoryRef::new("identity", "1").unwrap();
        let model =
            ModelRef::new(&theory, "identity", "1", ModelContextRequirements::new()).unwrap();

        let mut theory_wire = encode_theory_ref(&theory);
        *field_mut(&mut theory_wire, "id") =
            encode_identity(TheoryId::from_canonical_slice(b"tampered"));
        assert!(matches!(
            decode_theory_ref(&schema(), &theory_wire),
            Err(ContextBridgeError::IdentityMismatch("theory"))
        ));

        let mut model_wire = encode_model_ref(&model);
        *field_mut(&mut model_wire, "id") =
            encode_identity(neume_structure::ModelId::from_canonical_slice(b"tampered"));
        assert!(matches!(
            decode_model_ref(&schema(), &model_wire, &theory),
            Err(ContextBridgeError::IdentityMismatch("model"))
        ));
        assert!(matches!(
            decode_model_ref(
                &schema(),
                &encode_model_ref(&model),
                &TheoryRef::new("other-theory", "1").unwrap()
            ),
            Err(ContextBridgeError::IdentityMismatch("model theory"))
        ));

        let context = MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(0),
        )
        .build()
        .unwrap();
        let mut context_wire = encode_musical_context(&context);
        *field_mut(&mut context_wire, "id") =
            encode_identity(ContextId::from_canonical_slice(b"tampered"));
        assert!(matches!(
            decode_musical_context(&schema(), &context_wire),
            Err(ContextBridgeError::IdentityMismatch("context"))
        ));
    }

    #[test]
    fn incompatible_typed_ids_and_requirement_conflicts_are_rejected() {
        let theory = TheoryRef::new("kind-check", "1").unwrap();
        let mut theory_wire = encode_theory_ref(&theory);
        *field_mut(&mut theory_wire, "id") =
            encode_identity(AnalysisId::from_canonical_slice(b"wrong-kind"));
        assert!(matches!(
            decode_theory_ref(&schema(), &theory_wire),
            Err(ContextBridgeError::Identity(
                IdentityBridgeError::KindMismatch { .. }
            ))
        ));

        let mut requirements = encode_model_requirements(&ModelContextRequirements::new());
        *field_mut(&mut requirements, "required_capabilities") =
            ModelValue::List(vec![ModelValue::Str("same".to_owned())]);
        *field_mut(&mut requirements, "forbidden_capabilities") =
            ModelValue::List(vec![ModelValue::Str("same".to_owned())]);
        assert!(matches!(
            decode_model_requirements(&schema(), &requirements),
            Err(ContextBridgeError::InvalidCarrier { .. })
        ));
    }
}
