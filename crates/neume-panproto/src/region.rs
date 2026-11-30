//! Structural schema and strict wire codecs for musical regions.

use neume_core::{CycleForm, StrokeClass, TickRange};
use neume_structure::{
    CyclicSupport, DiagramId, DiagramScope, DisjointSupport, EntityId, FiniteInterval,
    HierarchyNode, LiveHorizon, MusicalContext, MusicalDiagram, MusicalRegion, RegionId,
    RegionSupport, RelationId,
};
use panproto_gat::ModelValue;
use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

use crate::diagram::{DiagramBridgeError, decode_diagram_scope_value, encode_diagram_scope};
use crate::identity::{IdentityBridgeError, decode_identity_value, encode_identity};

const PROTOCOL_NAME: &str = "neume.musical-region.v1";
const SCHEMA_THEORY: &str = "ThNeumeMusicalRegion";
const INSTANCE_THEORY: &str = "ThNeumeMusicalRegionInstance";

const ENTRIES: &[&str] = &[
    "tick_range",
    "finite_interval",
    "stroke_class",
    "cycle_form",
    "cyclic_support",
    "hierarchy_node",
    "live_horizon",
    "disjoint_support",
    "region_support",
    "musical_region",
];

const VERTICES: &[(&str, &str)] = &[
    ("tick_range", "record"),
    ("tick_range.start", "integer"),
    ("tick_range.end", "integer"),
    ("finite_interval", "record"),
    ("finite_interval.range", "record"),
    ("stroke_class", "sum"),
    ("stroke.anchor", "record"),
    ("stroke.stressed", "record"),
    ("stroke.unstressed", "record"),
    ("stroke.khali", "record"),
    ("stroke.open", "string"),
    ("cycle_form", "record"),
    ("cycle_form.pulse_ticks", "integer"),
    ("cycle_form.groups", "list"),
    ("cycle_form.anchor", "integer"),
    ("cycle_form.group_labels", "list"),
    ("cyclic_support", "record"),
    ("cyclic_support.cycle", "record"),
    ("cyclic_support.phases", "list"),
    ("hierarchy_node", "record"),
    ("hierarchy_node.path", "list"),
    ("hierarchy_node.extent", "sum"),
    ("live_horizon", "record"),
    ("live_horizon.starts_at", "integer"),
    ("live_horizon.known_until", "optional"),
    ("disjoint_support", "record"),
    ("disjoint_support.parts", "list"),
    ("region_support", "sum"),
    ("support.point", "integer"),
    ("support.interval", "record"),
    ("support.cycle", "record"),
    ("support.hierarchy", "record"),
    ("support.live_horizon", "record"),
    ("support.disjoint", "record"),
    ("diagram_scope", "record"),
    ("diagram_scope.theory_id", "identity"),
    ("diagram_scope.model_id", "identity"),
    ("diagram_scope.context_id", "identity"),
    ("musical_region", "record"),
    ("musical_region.id", "identity"),
    ("musical_region.scope", "record"),
    ("musical_region.diagram_id", "identity"),
    ("musical_region.support", "sum"),
    ("musical_region.entities", "list"),
    ("musical_region.relations", "list"),
    ("region_entity_reference", "identity"),
    ("region_relation_reference", "identity"),
];

const EDGES: &[(&str, &str, &str, &str)] = &[
    ("tick_range", "tick_range.start", "prop", "start"),
    ("tick_range", "tick_range.end", "prop", "end"),
    ("finite_interval", "finite_interval.range", "prop", "range"),
    ("finite_interval.range", "tick_range", "type", "range"),
    ("stroke_class", "stroke.anchor", "variant", "anchor"),
    ("stroke_class", "stroke.stressed", "variant", "stressed"),
    ("stroke_class", "stroke.unstressed", "variant", "unstressed"),
    ("stroke_class", "stroke.khali", "variant", "khali"),
    ("stroke_class", "stroke.open", "variant", "open"),
    (
        "cycle_form",
        "cycle_form.pulse_ticks",
        "prop",
        "pulse_ticks",
    ),
    ("cycle_form", "cycle_form.groups", "prop", "groups"),
    ("cycle_form", "cycle_form.anchor", "prop", "anchor"),
    (
        "cycle_form",
        "cycle_form.group_labels",
        "prop",
        "group_labels",
    ),
    ("cycle_form.group_labels", "stroke_class", "item", "label"),
    ("cyclic_support", "cyclic_support.cycle", "prop", "cycle"),
    ("cyclic_support.cycle", "cycle_form", "type", "cycle"),
    ("cyclic_support", "cyclic_support.phases", "prop", "phases"),
    ("hierarchy_node", "hierarchy_node.path", "prop", "path"),
    ("hierarchy_node", "hierarchy_node.extent", "prop", "extent"),
    ("hierarchy_node.extent", "region_support", "type", "extent"),
    (
        "live_horizon",
        "live_horizon.starts_at",
        "prop",
        "starts_at",
    ),
    (
        "live_horizon",
        "live_horizon.known_until",
        "prop",
        "known_until",
    ),
    (
        "disjoint_support",
        "disjoint_support.parts",
        "prop",
        "parts",
    ),
    ("disjoint_support.parts", "region_support", "item", "part"),
    ("region_support", "support.point", "variant", "point"),
    ("region_support", "support.interval", "variant", "interval"),
    ("support.interval", "finite_interval", "type", "interval"),
    ("region_support", "support.cycle", "variant", "cycle"),
    ("support.cycle", "cyclic_support", "type", "cycle"),
    (
        "region_support",
        "support.hierarchy",
        "variant",
        "hierarchy",
    ),
    ("support.hierarchy", "hierarchy_node", "type", "hierarchy"),
    (
        "region_support",
        "support.live_horizon",
        "variant",
        "live_horizon",
    ),
    (
        "support.live_horizon",
        "live_horizon",
        "type",
        "live_horizon",
    ),
    ("region_support", "support.disjoint", "variant", "disjoint"),
    ("support.disjoint", "disjoint_support", "type", "disjoint"),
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
    ("musical_region", "musical_region.id", "prop", "id"),
    ("musical_region", "musical_region.scope", "prop", "scope"),
    ("musical_region.scope", "diagram_scope", "type", "scope"),
    (
        "musical_region",
        "musical_region.diagram_id",
        "prop",
        "diagram_id",
    ),
    (
        "musical_region",
        "musical_region.support",
        "prop",
        "support",
    ),
    (
        "musical_region.support",
        "region_support",
        "type",
        "support",
    ),
    (
        "musical_region",
        "musical_region.entities",
        "prop",
        "entities",
    ),
    (
        "musical_region",
        "musical_region.relations",
        "prop",
        "relations",
    ),
    (
        "musical_region.entities",
        "region_entity_reference",
        "item",
        "entity",
    ),
    (
        "musical_region.relations",
        "region_relation_reference",
        "item",
        "relation",
    ),
];

/// Failure to validate a region schema or decode a structural region value.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RegionBridgeError {
    /// The supplied Panproto schema differs from the canonical region schema.
    #[error("malformed musical-region schema: {0}")]
    MalformedSchema(String),
    /// A model value does not have the exact expected structural shape.
    #[error("malformed musical-region value: {0}")]
    MalformedValue(String),
    /// A nested stable identity was malformed or had the wrong typed kind.
    #[error(transparent)]
    Identity(#[from] IdentityBridgeError),
    /// Scope decoding through the shared diagram codec failed.
    #[error(transparent)]
    DiagramScope(#[from] DiagramBridgeError),
    /// A public core or structural constructor rejected decoded fields.
    #[error("invalid decoded {kind}: {message}")]
    InvalidCarrier {
        /// Carrier being reconstructed.
        kind: &'static str,
        /// Validation diagnostic from the authoritative constructor.
        message: String,
    },
    /// The supplied context and diagram do not have the same scope.
    #[error("the supplied context and diagram differ in {0} scope")]
    ContextDiagramMismatch(&'static str),
    /// The wire names another diagram than the one used for reconstruction.
    #[error("decoded region references a different diagram")]
    DiagramMismatch,
    /// A stored ID differs from the ID derived from decoded semantic fields.
    #[error("stored region ID does not match decoded semantic fields")]
    IdentityMismatch,
}

/// Panproto protocol for temporal and hierarchical musical regions.
#[must_use]
pub fn region_protocol() -> Protocol {
    Protocol {
        name: PROTOCOL_NAME.to_owned(),
        schema_theory: SCHEMA_THEORY.to_owned(),
        instance_theory: INSTANCE_THEORY.to_owned(),
        ..Protocol::default()
    }
}

/// Build the complete structural schema for regions and recursive supports.
///
/// # Errors
///
/// Returns [`SchemaError`] if Panproto rejects the hand-authored graph.
pub fn region_schema() -> Result<Schema, SchemaError> {
    let protocol = region_protocol();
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

/// Validate the exact region schema, including its adjacency indices.
///
/// # Errors
///
/// Rejects every missing, extra, or changed schema component.
pub fn validate_region_schema(schema: &Schema) -> Result<(), RegionBridgeError> {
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
        region_schema().map_err(|error| RegionBridgeError::MalformedSchema(error.to_string()))?;
    if schema.outgoing != canonical.outgoing
        || schema.incoming != canonical.incoming
        || schema.between != canonical.between
    {
        return schema_error("adjacency indices do not match structural edges".to_owned());
    }
    Ok(())
}

/// Reusable codec boundary for regions over one validated context and diagram.
#[derive(Clone, Copy, Debug)]
pub struct RegionCodec<'a> {
    schema: &'a Schema,
    context: &'a MusicalContext,
    diagram: &'a MusicalDiagram,
}

impl<'a> RegionCodec<'a> {
    /// Validate a schema and bind it to one context and source diagram.
    ///
    /// # Errors
    ///
    /// Rejects a noncanonical schema or a context/diagram scope mismatch.
    pub fn new(
        schema: &'a Schema,
        context: &'a MusicalContext,
        diagram: &'a MusicalDiagram,
    ) -> Result<Self, RegionBridgeError> {
        validate_region_schema(schema)?;
        validate_context_diagram(context, diagram)?;
        Ok(Self {
            schema,
            context,
            diagram,
        })
    }

    /// Return the exact schema validated by this harness.
    #[must_use]
    pub const fn schema(self) -> &'a Schema {
        self.schema
    }

    /// Return the reconstruction context.
    #[must_use]
    pub const fn context(self) -> &'a MusicalContext {
        self.context
    }

    /// Return the source diagram used to validate references.
    #[must_use]
    pub const fn diagram(self) -> &'a MusicalDiagram {
        self.diagram
    }

    /// Encode one complete region.
    #[must_use]
    pub fn encode_region(self, value: &MusicalRegion) -> ModelValue {
        encode_musical_region(value)
    }

    /// Decode one complete region through [`MusicalRegion::new`].
    ///
    /// # Errors
    ///
    /// Rejects malformed support, scope, references, or identity.
    pub fn decode_region(self, value: &ModelValue) -> Result<MusicalRegion, RegionBridgeError> {
        decode_musical_region_value(value, self.context, self.diagram)
    }

    /// Encode then decode a region while preserving every typed identity.
    ///
    /// # Errors
    ///
    /// Returns the strict diagnostics from [`Self::decode_region`].
    pub fn round_trip(self, value: &MusicalRegion) -> Result<MusicalRegion, RegionBridgeError> {
        self.decode_region(&self.encode_region(value))
    }
}

fn validate_context_diagram(
    context: &MusicalContext,
    diagram: &MusicalDiagram,
) -> Result<(), RegionBridgeError> {
    let expected = DiagramScope::from_context(context);
    let actual = diagram.scope();
    if expected.theory_id() != actual.theory_id() {
        return Err(RegionBridgeError::ContextDiagramMismatch("theory"));
    }
    if expected.model_id() != actual.model_id() {
        return Err(RegionBridgeError::ContextDiagramMismatch("model"));
    }
    if expected.context_id() != actual.context_id() {
        return Err(RegionBridgeError::ContextDiagramMismatch("context"));
    }
    Ok(())
}

fn checked<T>(
    schema: &Schema,
    decode: impl FnOnce() -> Result<T, RegionBridgeError>,
) -> Result<T, RegionBridgeError> {
    validate_region_schema(schema)?;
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
) -> Result<(), RegionBridgeError> {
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

fn field<'a>(value: &'a ModelValue, name: &str) -> Result<&'a ModelValue, RegionBridgeError> {
    let ModelValue::Map(fields) = value else {
        return value_error("field lookup requires a record".to_owned());
    };
    fields
        .get(name)
        .ok_or_else(|| RegionBridgeError::MalformedValue(format!("missing field `{name}`")))
}

fn string(value: &ModelValue, name: &str) -> Result<String, RegionBridgeError> {
    match value {
        ModelValue::Str(value) => Ok(value.clone()),
        _ => value_error(format!("{name} must be a string")),
    }
}

fn list<'a>(value: &'a ModelValue, name: &str) -> Result<&'a [ModelValue], RegionBridgeError> {
    match value {
        ModelValue::List(values) => Ok(values),
        _ => value_error(format!("{name} must be a list")),
    }
}

fn integer(value: &ModelValue, name: &str) -> Result<i64, RegionBridgeError> {
    match value {
        ModelValue::Int(value) => Ok(*value),
        _ => value_error(format!("{name} must be an integer")),
    }
}

fn u32_value(value: &ModelValue, name: &str) -> Result<u32, RegionBridgeError> {
    u32::try_from(integer(value, name)?)
        .map_err(|_| RegionBridgeError::MalformedValue(format!("{name} is outside u32")))
}

fn decode_tagged<'a>(
    value: &'a ModelValue,
    name: &str,
) -> Result<(String, &'a ModelValue), RegionBridgeError> {
    require_record(value, &["kind", "value"], name)?;
    Ok((
        string(field(value, "kind")?, "kind")?,
        field(value, "value")?,
    ))
}

fn carrier<T>(
    kind: &'static str,
    result: Result<T, impl std::fmt::Display>,
) -> Result<T, RegionBridgeError> {
    result.map_err(|error| RegionBridgeError::InvalidCarrier {
        kind,
        message: error.to_string(),
    })
}

fn schema_error<T>(message: String) -> Result<T, RegionBridgeError> {
    Err(RegionBridgeError::MalformedSchema(message))
}

fn value_error<T>(message: String) -> Result<T, RegionBridgeError> {
    Err(RegionBridgeError::MalformedValue(message))
}

/// Encode the authoritative shared core [`TickRange`] field by field.
#[must_use]
pub fn encode_tick_range(value: TickRange) -> ModelValue {
    record([
        ("start".to_owned(), ModelValue::Int(value.start)),
        ("end".to_owned(), ModelValue::Int(value.end)),
    ])
}

/// Decode a raw shared core [`TickRange`] without endpoint normalization.
///
/// # Errors
///
/// Rejects a changed schema or malformed/extra fields.
pub fn decode_tick_range(
    schema: &Schema,
    value: &ModelValue,
) -> Result<TickRange, RegionBridgeError> {
    checked(schema, || decode_tick_range_value(value))
}

fn decode_tick_range_value(value: &ModelValue) -> Result<TickRange, RegionBridgeError> {
    require_record(value, &["start", "end"], "tick range")?;
    Ok(TickRange {
        start: integer(field(value, "start")?, "range start")?,
        end: integer(field(value, "end")?, "range end")?,
    })
}

/// Encode a validated finite interval using its shared [`TickRange`].
#[must_use]
pub fn encode_finite_interval(value: FiniteInterval) -> ModelValue {
    record([("range".to_owned(), encode_tick_range(value.range()))])
}

/// Decode a finite interval through [`FiniteInterval::try_from`].
///
/// # Errors
///
/// Rejects a changed schema and empty or reversed tick ranges.
pub fn decode_finite_interval(
    schema: &Schema,
    value: &ModelValue,
) -> Result<FiniteInterval, RegionBridgeError> {
    checked(schema, || decode_finite_interval_value(value))
}

fn decode_finite_interval_value(value: &ModelValue) -> Result<FiniteInterval, RegionBridgeError> {
    require_record(value, &["range"], "finite interval")?;
    carrier(
        "finite interval",
        FiniteInterval::try_from(decode_tick_range_value(field(value, "range")?)?),
    )
}

/// Encode one authoritative core cycle stroke class.
#[must_use]
pub fn encode_stroke_class(value: &StrokeClass) -> ModelValue {
    match value {
        StrokeClass::Anchor => tagged("anchor", record([])),
        StrokeClass::Stressed => tagged("stressed", record([])),
        StrokeClass::Unstressed => tagged("unstressed", record([])),
        StrokeClass::Khali => tagged("khali", record([])),
        StrokeClass::Open(value) => tagged("open", ModelValue::Str(value.clone())),
    }
}

/// Decode one authoritative core cycle stroke class.
///
/// # Errors
///
/// Rejects a changed schema, malformed tag, or extra unit fields.
pub fn decode_stroke_class(
    schema: &Schema,
    value: &ModelValue,
) -> Result<StrokeClass, RegionBridgeError> {
    checked(schema, || decode_stroke_class_value(value))
}

fn decode_stroke_class_value(value: &ModelValue) -> Result<StrokeClass, RegionBridgeError> {
    let (kind, payload) = decode_tagged(value, "stroke class")?;
    match kind.as_str() {
        "anchor" => {
            require_record(payload, &[], "anchor stroke")?;
            Ok(StrokeClass::Anchor)
        }
        "stressed" => {
            require_record(payload, &[], "stressed stroke")?;
            Ok(StrokeClass::Stressed)
        }
        "unstressed" => {
            require_record(payload, &[], "unstressed stroke")?;
            Ok(StrokeClass::Unstressed)
        }
        "khali" => {
            require_record(payload, &[], "khali stroke")?;
            Ok(StrokeClass::Khali)
        }
        "open" => string(payload, "open stroke").map(StrokeClass::Open),
        other => value_error(format!("unknown stroke class `{other}`")),
    }
}

/// Encode a validated pointed and labelled core cycle form.
#[must_use]
pub fn encode_cycle_form(value: &CycleForm) -> ModelValue {
    record([
        (
            "pulse_ticks".to_owned(),
            ModelValue::Int(value.pulse_ticks()),
        ),
        (
            "groups".to_owned(),
            ModelValue::List(
                value
                    .groups()
                    .iter()
                    .map(|group| ModelValue::Int(i64::from(*group)))
                    .collect(),
            ),
        ),
        (
            "anchor".to_owned(),
            ModelValue::Int(i64::from(value.anchor())),
        ),
        (
            "group_labels".to_owned(),
            ModelValue::List(
                value
                    .group_labels()
                    .iter()
                    .map(encode_stroke_class)
                    .collect(),
            ),
        ),
    ])
}

/// Decode a cycle form through [`CycleForm::new`].
///
/// # Errors
///
/// Rejects a changed schema, malformed fields, nonpositive pulse length,
/// invalid groups/anchor, or mismatched labels.
pub fn decode_cycle_form(
    schema: &Schema,
    value: &ModelValue,
) -> Result<CycleForm, RegionBridgeError> {
    checked(schema, || decode_cycle_form_value(value))
}

fn decode_cycle_form_value(value: &ModelValue) -> Result<CycleForm, RegionBridgeError> {
    require_record(
        value,
        &["pulse_ticks", "groups", "anchor", "group_labels"],
        "cycle form",
    )?;
    let groups = list(field(value, "groups")?, "cycle groups")?
        .iter()
        .map(|group| u32_value(group, "cycle group"))
        .collect::<Result<Vec<_>, _>>()?;
    let labels = list(field(value, "group_labels")?, "cycle labels")?
        .iter()
        .map(decode_stroke_class_value)
        .collect::<Result<Vec<_>, _>>()?;
    carrier(
        "cycle form",
        CycleForm::new(
            integer(field(value, "pulse_ticks")?, "cycle pulse ticks")?,
            groups,
            u32_value(field(value, "anchor")?, "cycle anchor")?,
            labels,
        ),
    )
}

/// Encode recurring cycle phases in canonical order.
#[must_use]
pub fn encode_cyclic_support(value: &CyclicSupport) -> ModelValue {
    record([
        ("cycle".to_owned(), encode_cycle_form(value.cycle())),
        (
            "phases".to_owned(),
            ModelValue::List(
                value
                    .phases()
                    .map(|phase| ModelValue::Int(i64::from(phase)))
                    .collect(),
            ),
        ),
    ])
}

/// Decode recurring phases through [`CyclicSupport::new`].
///
/// # Errors
///
/// Rejects a changed schema, invalid cycle, empty/duplicate/out-of-range
/// phases, and noncanonical phase ordering.
pub fn decode_cyclic_support(
    schema: &Schema,
    value: &ModelValue,
) -> Result<CyclicSupport, RegionBridgeError> {
    checked(schema, || decode_cyclic_support_value(value))
}

fn decode_cyclic_support_value(value: &ModelValue) -> Result<CyclicSupport, RegionBridgeError> {
    require_record(value, &["cycle", "phases"], "cyclic support")?;
    let phases = list(field(value, "phases")?, "cycle phases")?
        .iter()
        .map(|phase| u32_value(phase, "cycle phase"))
        .collect::<Result<Vec<_>, _>>()?;
    if phases.windows(2).any(|pair| pair[0] >= pair[1]) {
        return value_error("cycle phases must be unique and strictly increasing".to_owned());
    }
    carrier(
        "cyclic support",
        CyclicSupport::new(decode_cycle_form_value(field(value, "cycle")?)?, phases),
    )
}

/// Encode a hierarchy node path and its recursive support extent.
#[must_use]
pub fn encode_hierarchy_node(value: &HierarchyNode) -> ModelValue {
    record([
        (
            "path".to_owned(),
            ModelValue::List(
                value
                    .path()
                    .iter()
                    .map(|label| ModelValue::Str(label.clone()))
                    .collect(),
            ),
        ),
        ("extent".to_owned(), encode_region_support(value.extent())),
    ])
}

/// Decode a hierarchy path through [`HierarchyNode::root`] and
/// [`HierarchyNode::child`].
///
/// # Errors
///
/// Rejects a changed schema, empty/invalid paths, hierarchy extents, or
/// extents which cannot lawfully form the decoded path.
pub fn decode_hierarchy_node(
    schema: &Schema,
    value: &ModelValue,
) -> Result<HierarchyNode, RegionBridgeError> {
    checked(schema, || decode_hierarchy_node_value(value))
}

fn decode_hierarchy_node_value(value: &ModelValue) -> Result<HierarchyNode, RegionBridgeError> {
    require_record(value, &["path", "extent"], "hierarchy node")?;
    let path = list(field(value, "path")?, "hierarchy path")?
        .iter()
        .map(|label| string(label, "hierarchy label"))
        .collect::<Result<Vec<_>, _>>()?;
    let Some(first) = path.first() else {
        return value_error("hierarchy path must be nonempty".to_owned());
    };
    let extent = decode_region_support_value(field(value, "extent")?)?;
    let mut node = carrier(
        "hierarchy node",
        HierarchyNode::root(first.clone(), extent.clone()),
    )?;
    for label in path.iter().skip(1) {
        node = carrier(
            "hierarchy node",
            HierarchyNode::child(&node, label.clone(), extent.clone()),
        )?;
    }
    Ok(node)
}

/// Encode a bounded or open live horizon.
#[must_use]
pub fn encode_live_horizon(value: LiveHorizon) -> ModelValue {
    record([
        ("starts_at".to_owned(), ModelValue::Int(value.starts_at())),
        (
            "known_until".to_owned(),
            value
                .known_until()
                .map_or(ModelValue::Null, ModelValue::Int),
        ),
    ])
}

/// Decode a live horizon through [`LiveHorizon::new`].
///
/// # Errors
///
/// Rejects a changed schema, malformed optional end, or nonpositive extent.
pub fn decode_live_horizon(
    schema: &Schema,
    value: &ModelValue,
) -> Result<LiveHorizon, RegionBridgeError> {
    checked(schema, || decode_live_horizon_value(value))
}

fn decode_live_horizon_value(value: &ModelValue) -> Result<LiveHorizon, RegionBridgeError> {
    require_record(value, &["starts_at", "known_until"], "live horizon")?;
    let known_until = match field(value, "known_until")? {
        ModelValue::Null => None,
        value => Some(integer(value, "live horizon end")?),
    };
    carrier(
        "live horizon",
        LiveHorizon::new(
            integer(field(value, "starts_at")?, "live horizon start")?,
            known_until,
        ),
    )
}

/// Encode pairwise-disjoint supports in canonical support order.
#[must_use]
pub fn encode_disjoint_support(value: &DisjointSupport) -> ModelValue {
    record([(
        "parts".to_owned(),
        ModelValue::List(value.parts().iter().map(encode_region_support).collect()),
    )])
}

/// Decode a support union through [`DisjointSupport::new`].
///
/// # Errors
///
/// Rejects a changed schema, fewer than two parts, overlaps, indeterminate
/// disjointness, nested disjoint values, and noncanonical ordering.
pub fn decode_disjoint_support(
    schema: &Schema,
    value: &ModelValue,
) -> Result<DisjointSupport, RegionBridgeError> {
    checked(schema, || decode_disjoint_support_value(value))
}

fn decode_disjoint_support_value(value: &ModelValue) -> Result<DisjointSupport, RegionBridgeError> {
    require_record(value, &["parts"], "disjoint support")?;
    let parts = list(field(value, "parts")?, "disjoint support parts")?
        .iter()
        .map(decode_region_support_value)
        .collect::<Result<Vec<_>, _>>()?;
    let canonical = carrier("disjoint support", DisjointSupport::new(parts.clone()))?;
    if canonical.parts() != parts {
        return value_error(
            "disjoint support must be flat and in canonical support order".to_owned(),
        );
    }
    Ok(canonical)
}

/// Encode every recursive region-support variant structurally.
#[must_use]
pub fn encode_region_support(value: &RegionSupport) -> ModelValue {
    match value {
        RegionSupport::Point(tick) => tagged("point", ModelValue::Int(*tick)),
        RegionSupport::Interval(interval) => tagged("interval", encode_finite_interval(*interval)),
        RegionSupport::Cycle(cycle) => tagged("cycle", encode_cyclic_support(cycle)),
        RegionSupport::Hierarchy(node) => tagged("hierarchy", encode_hierarchy_node(node)),
        RegionSupport::LiveHorizon(horizon) => {
            tagged("live_horizon", encode_live_horizon(*horizon))
        }
        RegionSupport::Disjoint(disjoint) => tagged("disjoint", encode_disjoint_support(disjoint)),
    }
}

/// Decode every recursive region-support variant through validated APIs.
///
/// # Errors
///
/// Rejects a changed schema, malformed tags, invalid support data, and
/// noncanonical cyclic or disjoint collections.
pub fn decode_region_support(
    schema: &Schema,
    value: &ModelValue,
) -> Result<RegionSupport, RegionBridgeError> {
    checked(schema, || decode_region_support_value(value))
}

fn decode_region_support_value(value: &ModelValue) -> Result<RegionSupport, RegionBridgeError> {
    let (kind, payload) = decode_tagged(value, "region support")?;
    match kind.as_str() {
        "point" => integer(payload, "support point").map(RegionSupport::Point),
        "interval" => decode_finite_interval_value(payload).map(RegionSupport::Interval),
        "cycle" => decode_cyclic_support_value(payload).map(RegionSupport::Cycle),
        "hierarchy" => decode_hierarchy_node_value(payload).map(RegionSupport::Hierarchy),
        "live_horizon" => decode_live_horizon_value(payload).map(RegionSupport::LiveHorizon),
        "disjoint" => decode_disjoint_support_value(payload).map(RegionSupport::Disjoint),
        other => value_error(format!("unknown region support `{other}`")),
    }
}

/// Encode a complete region, including canonical entity/relation references.
#[must_use]
pub fn encode_musical_region(value: &MusicalRegion) -> ModelValue {
    record([
        ("id".to_owned(), encode_identity(value.id())),
        ("scope".to_owned(), encode_diagram_scope(value.scope())),
        ("diagram_id".to_owned(), encode_identity(value.diagram_id())),
        ("support".to_owned(), encode_region_support(value.support())),
        (
            "entities".to_owned(),
            ModelValue::List(value.entities().map(encode_identity).collect()),
        ),
        (
            "relations".to_owned(),
            ModelValue::List(value.relations().map(encode_identity).collect()),
        ),
    ])
}

/// Decode a complete region through the supplied context and source diagram.
///
/// # Errors
///
/// Rejects changed schemas, extra fields, invalid/noncanonical support, scope
/// or diagram mismatches, duplicate/noncanonical/dangling references,
/// non-closed relation endpoints, and a tampered region ID.
pub fn decode_musical_region(
    schema: &Schema,
    value: &ModelValue,
    context: &MusicalContext,
    diagram: &MusicalDiagram,
) -> Result<MusicalRegion, RegionBridgeError> {
    checked(schema, || {
        validate_context_diagram(context, diagram)?;
        decode_musical_region_value(value, context, diagram)
    })
}

fn decode_musical_region_value(
    value: &ModelValue,
    context: &MusicalContext,
    diagram: &MusicalDiagram,
) -> Result<MusicalRegion, RegionBridgeError> {
    require_record(
        value,
        &[
            "id",
            "scope",
            "diagram_id",
            "support",
            "entities",
            "relations",
        ],
        "musical region",
    )?;
    let stored = decode_identity_value::<RegionId>(field(value, "id")?)?;
    let scope = decode_diagram_scope_value(field(value, "scope")?, context)?;
    if scope != diagram.scope() {
        return Err(RegionBridgeError::ContextDiagramMismatch("diagram"));
    }
    if decode_identity_value::<DiagramId>(field(value, "diagram_id")?)? != diagram.id() {
        return Err(RegionBridgeError::DiagramMismatch);
    }
    let support = decode_region_support_value(field(value, "support")?)?;
    let entities =
        decode_canonical_ids::<EntityId>(field(value, "entities")?, "region entity references")?;
    let relations = decode_canonical_ids::<RelationId>(
        field(value, "relations")?,
        "region relation references",
    )?;
    let decoded = carrier(
        "musical region",
        MusicalRegion::new(diagram, support, entities, relations),
    )?;
    if decoded.id() != stored {
        return Err(RegionBridgeError::IdentityMismatch);
    }
    Ok(decoded)
}

fn decode_canonical_ids<T>(value: &ModelValue, name: &str) -> Result<Vec<T>, RegionBridgeError>
where
    T: crate::identity::PanprotoIdentity + Ord,
{
    let ids = list(value, name)?
        .iter()
        .map(decode_identity_value::<T>)
        .collect::<Result<Vec<_>, _>>()?;
    if ids.windows(2).any(|pair| pair[0] >= pair[1]) {
        return value_error(format!("{name} must be unique and strictly increasing"));
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::EIGHTH;
    use neume_structure::{
        DeterministicSeedPath, Entity, EntityKey, EntityKind, ExtensionKey, ExtensionPayload,
        ModelContextRequirements, ModelRef, Relation, RelationEndpoint, RelationKey, RelationKind,
        TemporalContext, TheoryRef,
    };

    fn schema() -> Schema {
        region_schema().unwrap()
    }

    fn make_context(theory: &str, model: &str, seed: u64) -> MusicalContext {
        let theory = TheoryRef::new(theory, "1").unwrap();
        let model =
            ModelRef::new(&theory, model, "1", ModelContextRequirements::default()).unwrap();
        MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(seed),
        )
        .build()
        .unwrap()
    }

    fn entity(context: &MusicalContext, key: &str) -> Entity {
        Entity::new(
            context,
            EntityKey::new(key).unwrap(),
            EntityKind::new("region-node").unwrap(),
            ExtensionPayload::new(),
        )
    }

    fn relation(context: &MusicalContext, key: &str, left: &Entity, right: &Entity) -> Relation {
        Relation::new(
            context,
            RelationKey::new(key).unwrap(),
            RelationKind::new("region-edge").unwrap(),
            vec![
                RelationEndpoint::new(ExtensionKey::new("from").unwrap(), left.id()),
                RelationEndpoint::new(ExtensionKey::new("to").unwrap(), right.id()),
            ],
            ExtensionPayload::new(),
        )
        .unwrap()
    }

    fn graph() -> (MusicalContext, MusicalDiagram, [Entity; 3], [Relation; 2]) {
        let context = make_context("region-theory", "region-model", 70);
        let a = entity(&context, "a");
        let b = entity(&context, "b");
        let c = entity(&context, "c");
        let ab = relation(&context, "ab", &a, &b);
        let bc = relation(&context, "bc", &b, &c);
        let mut builder = MusicalDiagram::builder(&context);
        for entity in [&c, &a, &b] {
            builder.add_entity(entity.clone()).unwrap();
        }
        for relation in [&bc, &ab] {
            builder.add_relation(relation.clone()).unwrap();
        }
        (context, builder.build().unwrap(), [a, b, c], [ab, bc])
    }

    fn cycle() -> CycleForm {
        CycleForm::new(
            EIGHTH,
            vec![1, 1, 1, 1, 3],
            0,
            vec![
                StrokeClass::Anchor,
                StrokeClass::Stressed,
                StrokeClass::Unstressed,
                StrokeClass::Khali,
                StrokeClass::Open("tihai-entry".to_owned()),
            ],
        )
        .unwrap()
    }

    fn hierarchy() -> HierarchyNode {
        let extent = RegionSupport::Interval(FiniteInterval::new(100, 900).unwrap());
        let root = HierarchyNode::root("movement", extent.clone()).unwrap();
        let section = HierarchyNode::child(&root, "development", extent.clone()).unwrap();
        HierarchyNode::child(&section, "transition", extent).unwrap()
    }

    fn all_references(diagram: &MusicalDiagram) -> (Vec<EntityId>, Vec<RelationId>) {
        (
            diagram.entities().map(Entity::id).collect(),
            diagram.relations().map(Relation::id).collect(),
        )
    }

    fn region(diagram: &MusicalDiagram, support: RegionSupport) -> MusicalRegion {
        let (entities, relations) = all_references(diagram);
        MusicalRegion::new(diagram, support, entities, relations).unwrap()
    }

    fn field_mut<'a>(value: &'a mut ModelValue, name: &str) -> &'a mut ModelValue {
        let ModelValue::Map(fields) = value else {
            panic!("test expected record");
        };
        fields.get_mut(name).unwrap()
    }

    fn list_mut(value: &mut ModelValue) -> &mut Vec<ModelValue> {
        let ModelValue::List(values) = value else {
            panic!("test expected list");
        };
        values
    }

    fn encoded_region_with_support(diagram: &MusicalDiagram, support: RegionSupport) -> ModelValue {
        encode_musical_region(&region(diagram, support))
    }

    #[test]
    fn every_support_form_round_trips_with_exact_region_identity() {
        let (context, diagram, _, _) = graph();
        let disjoint = RegionSupport::Disjoint(
            DisjointSupport::new([
                RegionSupport::Interval(FiniteInterval::new(-20, -10).unwrap()),
                RegionSupport::Point(0),
                RegionSupport::Interval(FiniteInterval::new(10, 20).unwrap()),
            ])
            .unwrap(),
        );
        let supports = [
            RegionSupport::Point(-1),
            RegionSupport::Interval(FiniteInterval::new(10, 40).unwrap()),
            RegionSupport::Cycle(CyclicSupport::new(cycle(), [0, 2, 6]).unwrap()),
            RegionSupport::Hierarchy(hierarchy()),
            RegionSupport::LiveHorizon(LiveHorizon::new(50, Some(500)).unwrap()),
            RegionSupport::LiveHorizon(LiveHorizon::open(50)),
            disjoint,
        ];
        let schema = schema();
        let codec = RegionCodec::new(&schema, &context, &diagram).unwrap();
        for support in supports {
            let original = region(&diagram, support);
            let decoded = codec.round_trip(&original).unwrap();
            assert_eq!(decoded, original);
            assert_eq!(decoded.id(), original.id());
            assert_eq!(decoded.diagram_id(), diagram.id());
            assert_eq!(decoded.scope(), diagram.scope());
            assert_eq!(
                decoded.entities().collect::<Vec<_>>(),
                original.entities().collect::<Vec<_>>()
            );
            assert_eq!(
                decoded.relations().collect::<Vec<_>>(),
                original.relations().collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn shared_leaf_and_recursive_component_codecs_round_trip() {
        let schema = schema();
        let range = TickRange {
            start: -100,
            end: 400,
        };
        assert_eq!(
            decode_tick_range(&schema, &encode_tick_range(range)).unwrap(),
            range
        );
        let interval = FiniteInterval::try_from(range).unwrap();
        assert_eq!(
            decode_finite_interval(&schema, &encode_finite_interval(interval)).unwrap(),
            interval
        );
        for stroke in [
            StrokeClass::Anchor,
            StrokeClass::Stressed,
            StrokeClass::Unstressed,
            StrokeClass::Khali,
            StrokeClass::Open("dha-ge".to_owned()),
        ] {
            assert_eq!(
                decode_stroke_class(&schema, &encode_stroke_class(&stroke)).unwrap(),
                stroke
            );
        }
        let cycle = cycle();
        assert_eq!(
            decode_cycle_form(&schema, &encode_cycle_form(&cycle)).unwrap(),
            cycle
        );
        let cyclic = CyclicSupport::new(cycle, [0, 3, 6]).unwrap();
        assert_eq!(
            decode_cyclic_support(&schema, &encode_cyclic_support(&cyclic)).unwrap(),
            cyclic
        );
        let hierarchy = hierarchy();
        assert_eq!(
            decode_hierarchy_node(&schema, &encode_hierarchy_node(&hierarchy)).unwrap(),
            hierarchy
        );
        let horizon = LiveHorizon::open(i64::MIN);
        assert_eq!(
            decode_live_horizon(&schema, &encode_live_horizon(horizon)).unwrap(),
            horizon
        );
        let disjoint =
            DisjointSupport::new([RegionSupport::Point(0), RegionSupport::Point(10)]).unwrap();
        assert_eq!(
            decode_disjoint_support(&schema, &encode_disjoint_support(&disjoint)).unwrap(),
            disjoint
        );
    }

    #[test]
    fn restricted_region_round_trips_against_restricted_diagram() {
        let (context, full, entities, relations) = graph();
        let whole = region(
            &full,
            RegionSupport::Interval(FiniteInterval::new(0, 1_920).unwrap()),
        );
        let restricted_diagram = full.restrict([entities[0].id(), entities[1].id()]).unwrap();
        let restricted = whole.restrict(&restricted_diagram).unwrap();
        assert_eq!(restricted.support(), whole.support());
        assert_eq!(
            restricted.relations().collect::<Vec<_>>(),
            [relations[0].id()]
        );
        let schema = schema();
        assert_eq!(
            RegionCodec::new(&schema, &context, &restricted_diagram)
                .unwrap()
                .round_trip(&restricted)
                .unwrap(),
            restricted
        );
    }

    #[test]
    fn malformed_records_ranges_cycles_hierarchies_and_horizons_fail() {
        let (context, diagram, _, _) = graph();
        let schema = schema();
        let mut extra = encoded_region_with_support(&diagram, RegionSupport::Point(0));
        let ModelValue::Map(fields) = &mut extra else {
            unreachable!();
        };
        fields.insert("restriction".to_owned(), ModelValue::Null);
        assert!(matches!(
            decode_musical_region(&schema, &extra, &context, &diagram),
            Err(RegionBridgeError::MalformedValue(_))
        ));

        let reversed = record([(
            "range".to_owned(),
            encode_tick_range(TickRange { start: 20, end: 5 }),
        )]);
        assert!(matches!(
            decode_finite_interval(&schema, &reversed),
            Err(RegionBridgeError::InvalidCarrier {
                kind: "finite interval",
                ..
            })
        ));

        let mut bad_cycle = encode_cyclic_support(&CyclicSupport::new(cycle(), [0, 2, 6]).unwrap());
        *field_mut(&mut bad_cycle, "phases") =
            ModelValue::List(vec![ModelValue::Int(2), ModelValue::Int(0)]);
        assert!(matches!(
            decode_cyclic_support(&schema, &bad_cycle),
            Err(RegionBridgeError::MalformedValue(_))
        ));
        *field_mut(&mut bad_cycle, "phases") = ModelValue::List(vec![ModelValue::Int(7)]);
        assert!(matches!(
            decode_cyclic_support(&schema, &bad_cycle),
            Err(RegionBridgeError::InvalidCarrier {
                kind: "cyclic support",
                ..
            })
        ));

        let mut bad_form = encode_cycle_form(&cycle());
        list_mut(field_mut(&mut bad_form, "group_labels")).pop();
        assert!(matches!(
            decode_cycle_form(&schema, &bad_form),
            Err(RegionBridgeError::InvalidCarrier {
                kind: "cycle form",
                ..
            })
        ));

        let mut empty_path = encode_hierarchy_node(&hierarchy());
        *field_mut(&mut empty_path, "path") = ModelValue::List(Vec::new());
        assert!(matches!(
            decode_hierarchy_node(&schema, &empty_path),
            Err(RegionBridgeError::MalformedValue(_))
        ));
        let mut invalid_label = encode_hierarchy_node(&hierarchy());
        list_mut(field_mut(&mut invalid_label, "path"))[0] =
            ModelValue::Str("invalid label".to_owned());
        assert!(matches!(
            decode_hierarchy_node(&schema, &invalid_label),
            Err(RegionBridgeError::InvalidCarrier {
                kind: "hierarchy node",
                ..
            })
        ));

        let invalid_horizon = record([
            ("starts_at".to_owned(), ModelValue::Int(10)),
            ("known_until".to_owned(), ModelValue::Int(10)),
        ]);
        assert!(matches!(
            decode_live_horizon(&schema, &invalid_horizon),
            Err(RegionBridgeError::InvalidCarrier {
                kind: "live horizon",
                ..
            })
        ));
    }

    #[test]
    fn overlapping_nested_and_noncanonical_disjoint_supports_fail() {
        let schema = schema();
        let overlapping = tagged(
            "disjoint",
            record([(
                "parts".to_owned(),
                ModelValue::List(vec![
                    encode_region_support(&RegionSupport::Interval(
                        FiniteInterval::new(0, 20).unwrap(),
                    )),
                    encode_region_support(&RegionSupport::Interval(
                        FiniteInterval::new(10, 30).unwrap(),
                    )),
                ]),
            )]),
        );
        assert!(matches!(
            decode_region_support(&schema, &overlapping),
            Err(RegionBridgeError::InvalidCarrier {
                kind: "disjoint support",
                ..
            })
        ));

        let canonical =
            DisjointSupport::new([RegionSupport::Point(-10), RegionSupport::Point(10)]).unwrap();
        let mut reversed = encode_disjoint_support(&canonical);
        list_mut(field_mut(&mut reversed, "parts")).reverse();
        assert!(matches!(
            decode_disjoint_support(&schema, &reversed),
            Err(RegionBridgeError::MalformedValue(_))
        ));

        let nested = record([(
            "parts".to_owned(),
            ModelValue::List(vec![
                encode_region_support(&RegionSupport::Disjoint(canonical)),
                encode_region_support(&RegionSupport::Point(30)),
            ]),
        )]);
        assert!(matches!(
            decode_disjoint_support(&schema, &nested),
            Err(RegionBridgeError::MalformedValue(_))
        ));
    }

    #[test]
    fn scope_diagram_and_reference_validation_is_strict() {
        let (context, diagram, entities, relations) = graph();
        let schema = schema();
        let valid = MusicalRegion::new(
            &diagram,
            RegionSupport::Point(0),
            [entities[0].id(), entities[1].id()],
            [relations[0].id()],
        )
        .unwrap();

        let foreign_context = make_context("region-theory", "foreign-model", 71);
        let mut wrong_scope = encode_musical_region(&valid);
        *field_mut(&mut wrong_scope, "scope") =
            encode_diagram_scope(DiagramScope::from_context(&foreign_context));
        assert!(decode_musical_region(&schema, &wrong_scope, &context, &diagram).is_err());

        let mut wrong_diagram = encode_musical_region(&valid);
        *field_mut(&mut wrong_diagram, "diagram_id") =
            encode_identity(DiagramId::from_canonical_slice(b"other-diagram"));
        assert!(matches!(
            decode_musical_region(&schema, &wrong_diagram, &context, &diagram),
            Err(RegionBridgeError::DiagramMismatch)
        ));

        let missing_entity = EntityId::from_canonical_slice(b"missing-entity");
        let mut dangling_entity = encode_musical_region(&valid);
        *field_mut(&mut dangling_entity, "entities") =
            ModelValue::List(vec![encode_identity(missing_entity)]);
        assert!(matches!(
            decode_musical_region(&schema, &dangling_entity, &context, &diagram),
            Err(RegionBridgeError::InvalidCarrier {
                kind: "musical region",
                ..
            })
        ));

        let mut dangling_relation = encode_musical_region(&valid);
        *field_mut(&mut dangling_relation, "relations") = ModelValue::List(vec![encode_identity(
            RelationId::from_canonical_slice(b"missing-relation"),
        )]);
        assert!(matches!(
            decode_musical_region(&schema, &dangling_relation, &context, &diagram),
            Err(RegionBridgeError::InvalidCarrier {
                kind: "musical region",
                ..
            })
        ));

        let mut open_relation = encode_musical_region(&valid);
        *field_mut(&mut open_relation, "entities") =
            ModelValue::List(vec![encode_identity(entities[0].id())]);
        assert!(matches!(
            decode_musical_region(&schema, &open_relation, &context, &diagram),
            Err(RegionBridgeError::InvalidCarrier {
                kind: "musical region",
                ..
            })
        ));

        let other_diagram = diagram.restrict([entities[0].id()]).unwrap();
        assert!(matches!(
            RegionCodec::new(&schema, &foreign_context, &other_diagram),
            Err(RegionBridgeError::ContextDiagramMismatch(_))
        ));
    }

    #[test]
    fn duplicate_noncanonical_references_and_tampered_ids_fail() {
        let (context, diagram, entities, relations) = graph();
        let schema = schema();
        let original = MusicalRegion::new(
            &diagram,
            RegionSupport::Point(0),
            [entities[0].id(), entities[1].id()],
            [relations[0].id()],
        )
        .unwrap();

        let mut duplicate = encode_musical_region(&original);
        let ids = list_mut(field_mut(&mut duplicate, "entities"));
        ids.push(ids[0].clone());
        assert!(matches!(
            decode_musical_region(&schema, &duplicate, &context, &diagram),
            Err(RegionBridgeError::MalformedValue(_))
        ));

        let mut duplicate_relation = encode_musical_region(&original);
        let relation_ids = list_mut(field_mut(&mut duplicate_relation, "relations"));
        relation_ids.push(relation_ids[0].clone());
        assert!(matches!(
            decode_musical_region(&schema, &duplicate_relation, &context, &diagram),
            Err(RegionBridgeError::MalformedValue(_))
        ));

        let mut reversed = encode_musical_region(&original);
        list_mut(field_mut(&mut reversed, "entities")).reverse();
        assert!(matches!(
            decode_musical_region(&schema, &reversed, &context, &diagram),
            Err(RegionBridgeError::MalformedValue(_))
        ));

        let mut tampered = encode_musical_region(&original);
        *field_mut(&mut tampered, "id") =
            encode_identity(RegionId::from_canonical_slice(b"tampered-region"));
        assert!(matches!(
            decode_musical_region(&schema, &tampered, &context, &diagram),
            Err(RegionBridgeError::IdentityMismatch)
        ));
    }

    #[test]
    fn schema_shape_is_exact_and_support_tags_are_closed() {
        let mut malformed = schema();
        malformed.entries.push("source_blob".into());
        assert!(matches!(
            validate_region_schema(&malformed),
            Err(RegionBridgeError::MalformedSchema(_))
        ));
        assert!(matches!(
            decode_region_support(&schema(), &tagged("unknown", ModelValue::Null)),
            Err(RegionBridgeError::MalformedValue(_))
        ));
    }
}
