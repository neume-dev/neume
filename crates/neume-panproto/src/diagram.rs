//! Structural schema and strict wire codecs for theory-indexed diagrams.

use neume_structure::{
    ContextId, DiagramId, DiagramScope, Entity, EntityId, EntityKey, EntityKind, ExtensionField,
    ExtensionKey, ExtensionPayload, ExtensionText, ExtensionValue, ModelId, MusicalContext,
    MusicalDiagram, Relation, RelationEndpoint, RelationId, RelationKey, RelationKind, TheoryId,
    TuningRatio,
};
use panproto_gat::ModelValue;
use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

use crate::identity::{IdentityBridgeError, decode_identity_value, encode_identity};

const PROTOCOL_NAME: &str = "neume.musical-diagram.v1";
const SCHEMA_THEORY: &str = "ThNeumeMusicalDiagram";
const INSTANCE_THEORY: &str = "ThNeumeMusicalDiagramInstance";

const ENTRIES: &[&str] = &[
    "diagram_scope",
    "entity_kind",
    "relation_kind",
    "entity_key",
    "relation_key",
    "extension_key",
    "extension_text",
    "extension_value",
    "extension_payload",
    "entity",
    "relation_endpoint",
    "relation",
    "musical_diagram",
];

const VERTICES: &[(&str, &str)] = &[
    ("diagram_scope", "record"),
    ("diagram_scope.theory_id", "identity"),
    ("diagram_scope.model_id", "identity"),
    ("diagram_scope.context_id", "identity"),
    ("entity_kind", "string"),
    ("relation_kind", "string"),
    ("entity_key", "string"),
    ("relation_key", "string"),
    ("extension_key", "string"),
    ("extension_text", "string"),
    ("extension_value", "sum"),
    ("extension.boolean", "boolean"),
    ("extension.integer", "integer"),
    ("extension.count", "u64"),
    ("extension.ratio", "record"),
    ("extension.ratio.numerator", "u64"),
    ("extension.ratio.denominator", "u64"),
    ("extension.text", "string"),
    ("extension.symbol", "string"),
    ("extension.sequence", "list"),
    ("extension.record", "record"),
    ("extension_field", "record"),
    ("extension_field.key", "string"),
    ("extension_field.value", "sum"),
    ("extension_payload", "record"),
    ("extension_payload.fields", "list"),
    ("entity", "record"),
    ("entity.id", "identity"),
    ("entity.scope", "record"),
    ("entity.key", "string"),
    ("entity.kind", "string"),
    ("entity.payload", "record"),
    ("relation_endpoint", "record"),
    ("relation_endpoint.role", "string"),
    ("relation_endpoint.entity_id", "identity"),
    ("relation", "record"),
    ("relation.id", "identity"),
    ("relation.scope", "record"),
    ("relation.key", "string"),
    ("relation.kind", "string"),
    ("relation.endpoints", "list"),
    ("relation.payload", "record"),
    ("musical_diagram", "record"),
    ("musical_diagram.id", "identity"),
    ("musical_diagram.scope", "record"),
    ("musical_diagram.entities", "list"),
    ("musical_diagram.relations", "list"),
];

const EDGES: &[(&str, &str, &str, &str)] = &[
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
    ("extension_value", "extension.boolean", "variant", "boolean"),
    ("extension_value", "extension.integer", "variant", "integer"),
    ("extension_value", "extension.count", "variant", "count"),
    ("extension_value", "extension.ratio", "variant", "ratio"),
    ("extension_value", "extension.text", "variant", "text"),
    ("extension_value", "extension.symbol", "variant", "symbol"),
    (
        "extension_value",
        "extension.sequence",
        "variant",
        "sequence",
    ),
    ("extension_value", "extension.record", "variant", "record"),
    (
        "extension.ratio",
        "extension.ratio.numerator",
        "prop",
        "numerator",
    ),
    (
        "extension.ratio",
        "extension.ratio.denominator",
        "prop",
        "denominator",
    ),
    ("extension.sequence", "extension_value", "item", "value"),
    ("extension.record", "extension_payload", "type", "payload"),
    ("extension_field", "extension_field.key", "prop", "key"),
    ("extension_field", "extension_field.value", "prop", "value"),
    ("extension_field.value", "extension_value", "type", "value"),
    (
        "extension_payload",
        "extension_payload.fields",
        "prop",
        "fields",
    ),
    (
        "extension_payload.fields",
        "extension_field",
        "item",
        "field",
    ),
    ("entity", "entity.id", "prop", "id"),
    ("entity", "entity.scope", "prop", "scope"),
    ("entity.scope", "diagram_scope", "type", "scope"),
    ("entity", "entity.key", "prop", "key"),
    ("entity.key", "entity_key", "type", "key"),
    ("entity", "entity.kind", "prop", "kind"),
    ("entity.kind", "entity_kind", "type", "kind"),
    ("entity", "entity.payload", "prop", "payload"),
    ("entity.payload", "extension_payload", "type", "payload"),
    (
        "relation_endpoint",
        "relation_endpoint.role",
        "prop",
        "role",
    ),
    ("relation_endpoint.role", "extension_key", "type", "role"),
    (
        "relation_endpoint",
        "relation_endpoint.entity_id",
        "prop",
        "entity_id",
    ),
    ("relation", "relation.id", "prop", "id"),
    ("relation", "relation.scope", "prop", "scope"),
    ("relation.scope", "diagram_scope", "type", "scope"),
    ("relation", "relation.key", "prop", "key"),
    ("relation.key", "relation_key", "type", "key"),
    ("relation", "relation.kind", "prop", "kind"),
    ("relation.kind", "relation_kind", "type", "kind"),
    ("relation", "relation.endpoints", "prop", "endpoints"),
    (
        "relation.endpoints",
        "relation_endpoint",
        "item",
        "endpoint",
    ),
    ("relation", "relation.payload", "prop", "payload"),
    ("relation.payload", "extension_payload", "type", "payload"),
    ("musical_diagram", "musical_diagram.id", "prop", "id"),
    ("musical_diagram", "musical_diagram.scope", "prop", "scope"),
    ("musical_diagram.scope", "diagram_scope", "type", "scope"),
    (
        "musical_diagram",
        "musical_diagram.entities",
        "prop",
        "entities",
    ),
    ("musical_diagram.entities", "entity", "item", "entity"),
    (
        "musical_diagram",
        "musical_diagram.relations",
        "prop",
        "relations",
    ),
    ("musical_diagram.relations", "relation", "item", "relation"),
];

/// Failure to validate a diagram schema or decode a structural diagram value.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DiagramBridgeError {
    /// The supplied Panproto schema differs from the canonical diagram schema.
    #[error("malformed musical-diagram schema: {0}")]
    MalformedSchema(String),
    /// A model value does not have the exact expected structural shape.
    #[error("malformed musical-diagram value: {0}")]
    MalformedValue(String),
    /// A nested stable identity was malformed or had the wrong typed kind.
    #[error(transparent)]
    Identity(#[from] IdentityBridgeError),
    /// A public structural constructor rejected decoded semantic fields.
    #[error("invalid decoded {kind}: {message}")]
    InvalidCarrier {
        /// Carrier being reconstructed.
        kind: &'static str,
        /// Validation diagnostic from `neume-structure`.
        message: String,
    },
    /// An encoded scope differs from the context used for reconstruction.
    #[error("decoded {field} scope does not match the supplied musical context")]
    ScopeMismatch {
        /// Scope component which failed comparison.
        field: &'static str,
    },
    /// A stored ID differs from the ID derived from decoded semantic fields.
    #[error("stored {0} ID does not match decoded semantic fields")]
    IdentityMismatch(&'static str),
}

/// Panproto protocol for structural musical diagrams.
#[must_use]
pub fn diagram_protocol() -> Protocol {
    Protocol {
        name: PROTOCOL_NAME.to_owned(),
        schema_theory: SCHEMA_THEORY.to_owned(),
        instance_theory: INSTANCE_THEORY.to_owned(),
        ..Protocol::default()
    }
}

/// Build the complete schema for scopes, recursive payloads, and hypergraphs.
///
/// # Errors
///
/// Returns [`SchemaError`] if Panproto rejects the hand-authored graph.
pub fn diagram_schema() -> Result<Schema, SchemaError> {
    let protocol = diagram_protocol();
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

/// Validate the exact diagram schema, including its adjacency indices.
///
/// # Errors
///
/// Returns [`DiagramBridgeError::MalformedSchema`] for any missing, extra, or
/// changed vertex, edge, entry, enrichment, or precomputed index.
pub fn validate_diagram_schema(schema: &Schema) -> Result<(), DiagramBridgeError> {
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
        diagram_schema().map_err(|error| DiagramBridgeError::MalformedSchema(error.to_string()))?;
    if schema.outgoing != canonical.outgoing
        || schema.incoming != canonical.incoming
        || schema.between != canonical.between
    {
        return schema_error("adjacency indices do not match structural edges".to_owned());
    }
    Ok(())
}

/// A validated, reusable codec boundary for multiple values in one context.
///
/// Constructing this harness validates the schema once. The methods then
/// provide the same strict codecs as the free functions without repeatedly
/// rebuilding or rechecking the schema, which makes it suitable for fixture
/// suites and later whole-workspace round-trip tests.
#[derive(Clone, Copy, Debug)]
pub struct DiagramCodec<'a> {
    schema: &'a Schema,
    context: &'a MusicalContext,
}

impl<'a> DiagramCodec<'a> {
    /// Validate `schema` and bind decoding to one reconstruction context.
    ///
    /// # Errors
    ///
    /// Returns a schema diagnostic when `schema` is not exactly canonical.
    pub fn new(
        schema: &'a Schema,
        context: &'a MusicalContext,
    ) -> Result<Self, DiagramBridgeError> {
        validate_diagram_schema(schema)?;
        Ok(Self { schema, context })
    }

    /// Return the exact schema validated by this harness.
    #[must_use]
    pub const fn schema(self) -> &'a Schema {
        self.schema
    }

    /// Return the context used to validate scopes and reconstruct identities.
    #[must_use]
    pub const fn context(self) -> &'a MusicalContext {
        self.context
    }

    /// Encode a complete diagram.
    #[must_use]
    pub fn encode_diagram(self, value: &MusicalDiagram) -> ModelValue {
        encode_musical_diagram(value)
    }

    /// Decode a complete diagram through validated public builders.
    ///
    /// # Errors
    ///
    /// Rejects malformed values, incompatible scope, invalid carriers,
    /// duplicate objects, dangling endpoints, and tampered identities.
    pub fn decode_diagram(self, value: &ModelValue) -> Result<MusicalDiagram, DiagramBridgeError> {
        decode_musical_diagram_value(value, self.context)
    }

    /// Encode then decode a diagram, preserving every typed identity.
    ///
    /// # Errors
    ///
    /// Returns the same strict diagnostics as [`Self::decode_diagram`].
    pub fn round_trip(self, value: &MusicalDiagram) -> Result<MusicalDiagram, DiagramBridgeError> {
        self.decode_diagram(&self.encode_diagram(value))
    }
}

fn checked<T>(
    schema: &Schema,
    decode: impl FnOnce() -> Result<T, DiagramBridgeError>,
) -> Result<T, DiagramBridgeError> {
    validate_diagram_schema(schema)?;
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
) -> Result<(), DiagramBridgeError> {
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

fn field<'a>(value: &'a ModelValue, name: &str) -> Result<&'a ModelValue, DiagramBridgeError> {
    let ModelValue::Map(fields) = value else {
        return value_error("field lookup requires a record".to_owned());
    };
    fields
        .get(name)
        .ok_or_else(|| DiagramBridgeError::MalformedValue(format!("missing field `{name}`")))
}

fn string(value: &ModelValue, name: &str) -> Result<String, DiagramBridgeError> {
    match value {
        ModelValue::Str(value) => Ok(value.clone()),
        _ => value_error(format!("{name} must be a string")),
    }
}

fn list<'a>(value: &'a ModelValue, name: &str) -> Result<&'a [ModelValue], DiagramBridgeError> {
    match value {
        ModelValue::List(values) => Ok(values),
        _ => value_error(format!("{name} must be a list")),
    }
}

fn integer(value: &ModelValue, name: &str) -> Result<i64, DiagramBridgeError> {
    match value {
        ModelValue::Int(value) => Ok(*value),
        _ => value_error(format!("{name} must be an integer")),
    }
}

fn boolean(value: &ModelValue, name: &str) -> Result<bool, DiagramBridgeError> {
    match value {
        ModelValue::Bool(value) => Ok(*value),
        _ => value_error(format!("{name} must be a boolean")),
    }
}

fn encode_u64(value: u64) -> ModelValue {
    ModelValue::List(vec![
        ModelValue::Int(i64::from((value >> 32) as u32)),
        ModelValue::Int(i64::from(value as u32)),
    ])
}

fn u64_value(value: &ModelValue, name: &str) -> Result<u64, DiagramBridgeError> {
    let words = list(value, name)?;
    if words.len() != 2 {
        return value_error(format!("{name} must contain exactly two u32 words"));
    }
    let high = u32::try_from(integer(&words[0], name)?)
        .map_err(|_| DiagramBridgeError::MalformedValue(format!("{name} is outside u32")))?;
    let low = u32::try_from(integer(&words[1], name)?)
        .map_err(|_| DiagramBridgeError::MalformedValue(format!("{name} is outside u32")))?;
    Ok((u64::from(high) << 32) | u64::from(low))
}

fn decode_tagged<'a>(
    value: &'a ModelValue,
    name: &str,
) -> Result<(String, &'a ModelValue), DiagramBridgeError> {
    require_record(value, &["kind", "value"], name)?;
    Ok((
        string(field(value, "kind")?, "kind")?,
        field(value, "value")?,
    ))
}

fn carrier<T>(
    kind: &'static str,
    result: Result<T, impl std::fmt::Display>,
) -> Result<T, DiagramBridgeError> {
    result.map_err(|error| DiagramBridgeError::InvalidCarrier {
        kind,
        message: error.to_string(),
    })
}

fn schema_error<T>(message: String) -> Result<T, DiagramBridgeError> {
    Err(DiagramBridgeError::MalformedSchema(message))
}

fn value_error<T>(message: String) -> Result<T, DiagramBridgeError> {
    Err(DiagramBridgeError::MalformedValue(message))
}

macro_rules! stable_name_codec {
    (
        $encode:ident,
        $decode:ident,
        $decode_value:ident,
        $type:ty,
        $label:literal
    ) => {
        #[doc = concat!("Encode a validated ", $label, " as its stable string.")]
        #[must_use]
        pub fn $encode(value: &$type) -> ModelValue {
            ModelValue::Str(value.as_str().to_owned())
        }

        #[doc = concat!("Decode and validate a ", $label, ".")]
        ///
        /// # Errors
        ///
        /// Rejects a changed schema, non-string value, or invalid stable name.
        pub fn $decode(schema: &Schema, value: &ModelValue) -> Result<$type, DiagramBridgeError> {
            checked(schema, || $decode_value(value))
        }

        pub(crate) fn $decode_value(value: &ModelValue) -> Result<$type, DiagramBridgeError> {
            carrier($label, <$type>::new(string(value, $label)?))
        }
    };
}

stable_name_codec!(
    encode_entity_kind,
    decode_entity_kind,
    decode_entity_kind_value,
    EntityKind,
    "entity kind"
);
stable_name_codec!(
    encode_relation_kind,
    decode_relation_kind,
    decode_relation_kind_value,
    RelationKind,
    "relation kind"
);
stable_name_codec!(
    encode_entity_key,
    decode_entity_key,
    decode_entity_key_value,
    EntityKey,
    "entity key"
);
stable_name_codec!(
    encode_relation_key,
    decode_relation_key,
    decode_relation_key_value,
    RelationKey,
    "relation key"
);
stable_name_codec!(
    encode_extension_key,
    decode_extension_key,
    decode_extension_key_value,
    ExtensionKey,
    "extension key"
);

/// Encode validated human-readable extension text.
#[must_use]
pub fn encode_extension_text(value: &ExtensionText) -> ModelValue {
    ModelValue::Str(value.as_str().to_owned())
}

/// Decode validated human-readable extension text.
///
/// # Errors
///
/// Rejects a changed schema, non-string value, or text containing controls.
pub fn decode_extension_text(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ExtensionText, DiagramBridgeError> {
    checked(schema, || decode_extension_text_value(value))
}

fn decode_extension_text_value(value: &ModelValue) -> Result<ExtensionText, DiagramBridgeError> {
    carrier(
        "extension text",
        ExtensionText::new(string(value, "extension text")?),
    )
}

/// Encode a scope as three independently typed identities.
#[must_use]
pub fn encode_diagram_scope(value: DiagramScope) -> ModelValue {
    record([
        ("theory_id".to_owned(), encode_identity(value.theory_id())),
        ("model_id".to_owned(), encode_identity(value.model_id())),
        ("context_id".to_owned(), encode_identity(value.context_id())),
    ])
}

/// Decode a scope and require it to equal the supplied context's scope.
///
/// # Errors
///
/// Rejects a changed schema, malformed typed identities, or any scope
/// component which differs from `context`.
pub fn decode_diagram_scope(
    schema: &Schema,
    value: &ModelValue,
    context: &MusicalContext,
) -> Result<DiagramScope, DiagramBridgeError> {
    checked(schema, || decode_diagram_scope_value(value, context))
}

pub(crate) fn decode_diagram_scope_value(
    value: &ModelValue,
    context: &MusicalContext,
) -> Result<DiagramScope, DiagramBridgeError> {
    require_record(
        value,
        &["theory_id", "model_id", "context_id"],
        "diagram scope",
    )?;
    let theory = decode_identity_value::<TheoryId>(field(value, "theory_id")?)?;
    let model = decode_identity_value::<ModelId>(field(value, "model_id")?)?;
    let context_id = decode_identity_value::<ContextId>(field(value, "context_id")?)?;
    let expected = DiagramScope::from_context(context);
    if theory != expected.theory_id() {
        return Err(DiagramBridgeError::ScopeMismatch { field: "theory" });
    }
    if model != expected.model_id() {
        return Err(DiagramBridgeError::ScopeMismatch { field: "model" });
    }
    if context_id != expected.context_id() {
        return Err(DiagramBridgeError::ScopeMismatch { field: "context" });
    }
    Ok(expected)
}

/// Encode every recursive extension-value variant structurally.
#[must_use]
pub fn encode_extension_value(value: &ExtensionValue) -> ModelValue {
    match value {
        ExtensionValue::Boolean(value) => tagged("boolean", ModelValue::Bool(*value)),
        ExtensionValue::Integer(value) => tagged("integer", ModelValue::Int(*value)),
        ExtensionValue::Count(value) => tagged("count", encode_u64(*value)),
        ExtensionValue::Ratio(value) => tagged(
            "ratio",
            record([
                ("numerator".to_owned(), encode_u64(value.numerator())),
                ("denominator".to_owned(), encode_u64(value.denominator())),
            ]),
        ),
        ExtensionValue::Text(value) => tagged("text", encode_extension_text(value)),
        ExtensionValue::Symbol(value) => tagged("symbol", encode_extension_key(value)),
        ExtensionValue::Sequence(values) => tagged(
            "sequence",
            ModelValue::List(values.iter().map(encode_extension_value).collect()),
        ),
        ExtensionValue::Record(value) => tagged("record", encode_extension_payload(value)),
    }
}

/// Decode every recursive extension-value variant through validated types.
///
/// # Errors
///
/// Rejects changed schemas, malformed tags or payloads, invalid ratios,
/// invalid names/text, duplicate record keys, and non-canonical records.
pub fn decode_extension_value(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ExtensionValue, DiagramBridgeError> {
    checked(schema, || decode_extension_value_value(value))
}

fn decode_extension_value_value(value: &ModelValue) -> Result<ExtensionValue, DiagramBridgeError> {
    let (kind, payload) = decode_tagged(value, "extension value")?;
    match kind.as_str() {
        "boolean" => boolean(payload, "extension boolean").map(ExtensionValue::Boolean),
        "integer" => integer(payload, "extension integer").map(ExtensionValue::Integer),
        "count" => u64_value(payload, "extension count").map(ExtensionValue::Count),
        "ratio" => {
            require_record(payload, &["numerator", "denominator"], "extension ratio")?;
            let numerator = u64_value(field(payload, "numerator")?, "ratio numerator")?;
            let denominator = u64_value(field(payload, "denominator")?, "ratio denominator")?;
            let ratio = carrier("extension ratio", TuningRatio::new(numerator, denominator))?;
            if ratio.numerator() != numerator || ratio.denominator() != denominator {
                return value_error("extension ratio must already be reduced".to_owned());
            }
            Ok(ExtensionValue::Ratio(ratio))
        }
        "text" => decode_extension_text_value(payload).map(ExtensionValue::Text),
        "symbol" => decode_extension_key_value(payload).map(ExtensionValue::Symbol),
        "sequence" => list(payload, "extension sequence")?
            .iter()
            .map(decode_extension_value_value)
            .collect::<Result<Vec<_>, _>>()
            .map(ExtensionValue::Sequence),
        "record" => decode_extension_payload_value(payload).map(ExtensionValue::Record),
        other => value_error(format!("unknown extension variant `{other}`")),
    }
}

fn encode_extension_field(key: &ExtensionKey, value: &ExtensionValue) -> ModelValue {
    record([
        ("key".to_owned(), encode_extension_key(key)),
        ("value".to_owned(), encode_extension_value(value)),
    ])
}

fn decode_extension_field(value: &ModelValue) -> Result<ExtensionField, DiagramBridgeError> {
    require_record(value, &["key", "value"], "extension field")?;
    Ok(ExtensionField::new(
        decode_extension_key_value(field(value, "key")?)?,
        decode_extension_value_value(field(value, "value")?)?,
    ))
}

/// Encode a key-unique payload in canonical key order.
#[must_use]
pub fn encode_extension_payload(value: &ExtensionPayload) -> ModelValue {
    record([(
        "fields".to_owned(),
        ModelValue::List(
            value
                .iter()
                .map(|(key, value)| encode_extension_field(key, value))
                .collect(),
        ),
    )])
}

/// Decode a key-unique payload and require canonical field order.
///
/// # Errors
///
/// Rejects changed schemas, malformed or extra fields, duplicate keys,
/// out-of-order keys, and invalid recursive values.
pub fn decode_extension_payload(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ExtensionPayload, DiagramBridgeError> {
    checked(schema, || decode_extension_payload_value(value))
}

pub(crate) fn decode_extension_payload_value(
    value: &ModelValue,
) -> Result<ExtensionPayload, DiagramBridgeError> {
    require_record(value, &["fields"], "extension payload")?;
    let mut previous: Option<ExtensionKey> = None;
    let mut fields = Vec::new();
    for value in list(field(value, "fields")?, "extension fields")? {
        let decoded = decode_extension_field(value)?;
        if previous.as_ref().is_some_and(|key| key >= decoded.key()) {
            return value_error(
                "extension payload fields must have unique, strictly increasing keys".to_owned(),
            );
        }
        previous = Some(decoded.key().clone());
        fields.push(decoded);
    }
    carrier("extension payload", ExtensionPayload::from_fields(fields))
}

/// Encode one entity, preserving its stored typed identity.
#[must_use]
pub fn encode_entity(value: &Entity) -> ModelValue {
    record([
        ("id".to_owned(), encode_identity(value.id())),
        ("scope".to_owned(), encode_diagram_scope(value.scope())),
        ("key".to_owned(), encode_entity_key(value.key())),
        ("kind".to_owned(), encode_entity_kind(value.kind())),
        (
            "payload".to_owned(),
            encode_extension_payload(value.payload()),
        ),
    ])
}

/// Decode an entity and re-derive its identity through [`Entity::new`].
///
/// # Errors
///
/// Rejects changed schemas, malformed fields, scope mismatches, invalid
/// names/payloads, and a tampered entity ID.
pub fn decode_entity(
    schema: &Schema,
    value: &ModelValue,
    context: &MusicalContext,
) -> Result<Entity, DiagramBridgeError> {
    checked(schema, || decode_entity_value(value, context))
}

fn decode_entity_value(
    value: &ModelValue,
    context: &MusicalContext,
) -> Result<Entity, DiagramBridgeError> {
    require_record(value, &["id", "scope", "key", "kind", "payload"], "entity")?;
    let stored = decode_identity_value::<EntityId>(field(value, "id")?)?;
    decode_diagram_scope_value(field(value, "scope")?, context)?;
    let decoded = Entity::new(
        context,
        decode_entity_key_value(field(value, "key")?)?,
        decode_entity_kind_value(field(value, "kind")?)?,
        decode_extension_payload_value(field(value, "payload")?)?,
    );
    if decoded.id() != stored {
        return Err(DiagramBridgeError::IdentityMismatch("entity"));
    }
    Ok(decoded)
}

/// Encode one ordered, role-labelled relation endpoint.
#[must_use]
pub fn encode_relation_endpoint(value: &RelationEndpoint) -> ModelValue {
    record([
        ("role".to_owned(), encode_extension_key(value.role())),
        ("entity_id".to_owned(), encode_identity(value.entity_id())),
    ])
}

/// Decode one relation endpoint while retaining its exact typed entity ID.
///
/// Endpoint existence is intentionally checked only by complete diagram
/// reconstruction.
///
/// # Errors
///
/// Rejects a changed schema, malformed or extra fields, invalid roles, and
/// malformed or incorrectly typed entity IDs.
pub fn decode_relation_endpoint(
    schema: &Schema,
    value: &ModelValue,
) -> Result<RelationEndpoint, DiagramBridgeError> {
    checked(schema, || decode_relation_endpoint_value(value))
}

fn decode_relation_endpoint_value(
    value: &ModelValue,
) -> Result<RelationEndpoint, DiagramBridgeError> {
    require_record(value, &["role", "entity_id"], "relation endpoint")?;
    Ok(RelationEndpoint::new(
        decode_extension_key_value(field(value, "role")?)?,
        decode_identity_value::<EntityId>(field(value, "entity_id")?)?,
    ))
}

/// Encode one ordered hyper-relation, including every endpoint role.
#[must_use]
pub fn encode_relation(value: &Relation) -> ModelValue {
    record([
        ("id".to_owned(), encode_identity(value.id())),
        ("scope".to_owned(), encode_diagram_scope(value.scope())),
        ("key".to_owned(), encode_relation_key(value.key())),
        ("kind".to_owned(), encode_relation_kind(value.kind())),
        (
            "endpoints".to_owned(),
            ModelValue::List(
                value
                    .endpoints()
                    .iter()
                    .map(encode_relation_endpoint)
                    .collect(),
            ),
        ),
        (
            "payload".to_owned(),
            encode_extension_payload(value.payload()),
        ),
    ])
}

/// Decode a relation and re-derive its identity through [`Relation::new`].
///
/// # Errors
///
/// Rejects changed schemas, malformed fields, scope mismatches, empty
/// endpoints, invalid names/payloads, and a tampered relation ID.
pub fn decode_relation(
    schema: &Schema,
    value: &ModelValue,
    context: &MusicalContext,
) -> Result<Relation, DiagramBridgeError> {
    checked(schema, || decode_relation_value(value, context))
}

fn decode_relation_value(
    value: &ModelValue,
    context: &MusicalContext,
) -> Result<Relation, DiagramBridgeError> {
    require_record(
        value,
        &["id", "scope", "key", "kind", "endpoints", "payload"],
        "relation",
    )?;
    let stored = decode_identity_value::<RelationId>(field(value, "id")?)?;
    decode_diagram_scope_value(field(value, "scope")?, context)?;
    let endpoints = list(field(value, "endpoints")?, "relation endpoints")?
        .iter()
        .map(decode_relation_endpoint_value)
        .collect::<Result<Vec<_>, _>>()?;
    let decoded = carrier(
        "relation",
        Relation::new(
            context,
            decode_relation_key_value(field(value, "key")?)?,
            decode_relation_kind_value(field(value, "kind")?)?,
            endpoints,
            decode_extension_payload_value(field(value, "payload")?)?,
        ),
    )?;
    if decoded.id() != stored {
        return Err(DiagramBridgeError::IdentityMismatch("relation"));
    }
    Ok(decoded)
}

/// Encode a complete diagram as a structural value without source blobs.
///
/// Entities and relations are emitted in canonical typed-identity order.
#[must_use]
pub fn encode_musical_diagram(value: &MusicalDiagram) -> ModelValue {
    record([
        ("id".to_owned(), encode_identity(value.id())),
        ("scope".to_owned(), encode_diagram_scope(value.scope())),
        (
            "entities".to_owned(),
            ModelValue::List(value.entities().map(encode_entity).collect()),
        ),
        (
            "relations".to_owned(),
            ModelValue::List(value.relations().map(encode_relation).collect()),
        ),
    ])
}

/// Decode a complete diagram through validated public structural APIs.
///
/// # Errors
///
/// Rejects changed schemas, malformed or extra fields, duplicate or
/// non-canonical entities/relations, dangling endpoints, scope mismatches,
/// invalid names/text, and tampered entity, relation, or diagram identities.
pub fn decode_musical_diagram(
    schema: &Schema,
    value: &ModelValue,
    context: &MusicalContext,
) -> Result<MusicalDiagram, DiagramBridgeError> {
    checked(schema, || decode_musical_diagram_value(value, context))
}

fn decode_musical_diagram_value(
    value: &ModelValue,
    context: &MusicalContext,
) -> Result<MusicalDiagram, DiagramBridgeError> {
    require_record(
        value,
        &["id", "scope", "entities", "relations"],
        "musical diagram",
    )?;
    let stored = decode_identity_value::<DiagramId>(field(value, "id")?)?;
    decode_diagram_scope_value(field(value, "scope")?, context)?;
    let mut builder = MusicalDiagram::builder(context);

    let mut previous_entity: Option<EntityId> = None;
    for encoded in list(field(value, "entities")?, "diagram entities")? {
        let entity = decode_entity_value(encoded, context)?;
        if previous_entity.is_some_and(|id| id >= entity.id()) {
            return value_error(
                "diagram entities must have unique, strictly increasing IDs".to_owned(),
            );
        }
        previous_entity = Some(entity.id());
        carrier("musical diagram", builder.add_entity(entity))?;
    }

    let mut previous_relation: Option<RelationId> = None;
    for encoded in list(field(value, "relations")?, "diagram relations")? {
        let relation = decode_relation_value(encoded, context)?;
        if previous_relation.is_some_and(|id| id >= relation.id()) {
            return value_error(
                "diagram relations must have unique, strictly increasing IDs".to_owned(),
            );
        }
        previous_relation = Some(relation.id());
        carrier("musical diagram", builder.add_relation(relation))?;
    }

    let decoded = carrier("musical diagram", builder.build())?;
    if decoded.id() != stored {
        return Err(DiagramBridgeError::IdentityMismatch("diagram"));
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_structure::{
        DeterministicSeedPath, ModelContextRequirements, ModelRef, TemporalContext, TheoryRef,
    };

    fn schema() -> Schema {
        diagram_schema().unwrap()
    }

    fn context(theory: &str, model: &str, seed: u64) -> MusicalContext {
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

    fn extension_key(value: &str) -> ExtensionKey {
        ExtensionKey::new(value).unwrap()
    }

    fn entity_key(value: &str) -> EntityKey {
        EntityKey::new(value).unwrap()
    }

    fn entity_kind(value: &str) -> EntityKind {
        EntityKind::new(value).unwrap()
    }

    fn relation_key(value: &str) -> RelationKey {
        RelationKey::new(value).unwrap()
    }

    fn relation_kind(value: &str) -> RelationKind {
        RelationKind::new(value).unwrap()
    }

    fn text(value: &str) -> ExtensionValue {
        ExtensionValue::Text(ExtensionText::new(value).unwrap())
    }

    fn symbol(value: &str) -> ExtensionValue {
        ExtensionValue::Symbol(extension_key(value))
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

    fn entity(
        context: &MusicalContext,
        key: &str,
        kind: &str,
        payload: ExtensionPayload,
    ) -> Entity {
        Entity::new(context, entity_key(key), entity_kind(kind), payload)
    }

    fn endpoint(role: &str, entity: &Entity) -> RelationEndpoint {
        RelationEndpoint::new(extension_key(role), entity.id())
    }

    fn relation(
        context: &MusicalContext,
        key: &str,
        kind: &str,
        endpoints: impl Into<Vec<RelationEndpoint>>,
        payload: ExtensionPayload,
    ) -> Relation {
        Relation::new(
            context,
            relation_key(key),
            relation_kind(kind),
            endpoints,
            payload,
        )
        .unwrap()
    }

    fn diagram(
        context: &MusicalContext,
        entities: impl IntoIterator<Item = Entity>,
        relations: impl IntoIterator<Item = Relation>,
    ) -> MusicalDiagram {
        let mut builder = MusicalDiagram::builder(context);
        for entity in entities {
            builder.add_entity(entity).unwrap();
        }
        for relation in relations {
            builder.add_relation(relation).unwrap();
        }
        builder.build().unwrap()
    }

    fn tonal_sonority() -> (MusicalContext, MusicalDiagram, EntityId, EntityId) {
        let context = context("western-tonal", "functional-harmony", 11);
        let sonority = entity(
            &context,
            "opening-sonority",
            "tonal-sonority",
            payload([
                ("inversion", ExtensionValue::Count(1)),
                ("major", ExtensionValue::Boolean(true)),
                ("quality", symbol("dominant-seventh")),
                ("root", symbol("g")),
            ]),
        );
        let set = entity(
            &context,
            "opening-pitch-classes",
            "pitch-class-set",
            payload([
                ("cardinality-offset", ExtensionValue::Integer(-4)),
                (
                    "members",
                    ExtensionValue::Sequence(
                        [7_u64, 11, 2, 5]
                            .into_iter()
                            .map(ExtensionValue::Count)
                            .collect(),
                    ),
                ),
            ]),
        );
        let sonority_id = sonority.id();
        let set_id = set.id();
        let analysis = relation(
            &context,
            "opening-analysis",
            "realizes-content",
            vec![endpoint("whole", &sonority), endpoint("content", &set)],
            payload([(
                "confidence",
                ExtensionValue::Ratio(TuningRatio::new(3, 4).unwrap()),
            )]),
        );
        (
            context.clone(),
            diagram(&context, [set, sonority], [analysis]),
            sonority_id,
            set_id,
        )
    }

    fn pitch_class_set() -> (MusicalContext, MusicalDiagram) {
        let context = context("post-tonal", "pitch-class-set", 22);
        let set = entity(
            &context,
            "forte-4-z15",
            "pitch-class-set",
            payload([(
                "members",
                ExtensionValue::Sequence(
                    [0_u64, 1, 4, 6]
                        .into_iter()
                        .map(ExtensionValue::Count)
                        .collect(),
                ),
            )]),
        );
        let diagram = diagram(&context, [set], []);
        (context, diagram)
    }

    fn ratio_aggregate() -> (MusicalContext, MusicalDiagram) {
        let context = context("just-intonation", "exact-ratios", 33);
        let aggregate = entity(
            &context,
            "otonal-aggregate",
            "ratio-aggregate",
            payload([
                (
                    "metadata",
                    ExtensionValue::Record(payload([
                        ("description", text("a five-limit otonality")),
                        ("normalized", ExtensionValue::Boolean(true)),
                    ])),
                ),
                (
                    "ratios",
                    ExtensionValue::Sequence(
                        [(1, 1), (5, 4), (3, 2), (7, 4)]
                            .into_iter()
                            .map(|(n, d)| ExtensionValue::Ratio(TuningRatio::new(n, d).unwrap()))
                            .collect(),
                    ),
                ),
            ]),
        );
        let diagram = diagram(&context, [aggregate], []);
        (context, diagram)
    }

    fn rhythmic_cycle() -> (MusicalContext, MusicalDiagram) {
        let context = context("south-indian-rhythm", "adi-tala", 44);
        let cycle = entity(
            &context,
            "adi-tala-cycle",
            "rhythmic-cycle",
            payload([
                ("anchor", ExtensionValue::Count(0)),
                (
                    "groups",
                    ExtensionValue::Sequence(
                        [4_u64, 2, 2]
                            .into_iter()
                            .map(ExtensionValue::Count)
                            .collect(),
                    ),
                ),
            ]),
        );
        let diagram = diagram(&context, [cycle], []);
        (context, diagram)
    }

    fn unpitched_role() -> (MusicalContext, MusicalDiagram) {
        let context = context("electroacoustic", "spectromorphology", 55);
        let gesture = entity(
            &context,
            "opening-impact",
            "unpitched-role",
            payload([
                ("description", text("dry metal impact, then granular decay")),
                ("function", symbol("initiating-gesture")),
            ]),
        );
        let diagram = diagram(&context, [gesture], []);
        (context, diagram)
    }

    fn field_mut<'a>(value: &'a mut ModelValue, name: &str) -> &'a mut ModelValue {
        let ModelValue::Map(fields) = value else {
            panic!("test expected a record");
        };
        fields.get_mut(name).unwrap()
    }

    fn list_mut(value: &mut ModelValue) -> &mut Vec<ModelValue> {
        let ModelValue::List(values) = value else {
            panic!("test expected a list");
        };
        values
    }

    fn first_entity_mut(value: &mut ModelValue) -> &mut ModelValue {
        list_mut(field_mut(value, "entities")).first_mut().unwrap()
    }

    fn first_relation_mut(value: &mut ModelValue) -> &mut ModelValue {
        list_mut(field_mut(value, "relations")).first_mut().unwrap()
    }

    fn assert_exact_round_trip(context: &MusicalContext, diagram: &MusicalDiagram) {
        let schema = schema();
        let codec = DiagramCodec::new(&schema, context).unwrap();
        let decoded = codec.round_trip(diagram).unwrap();
        assert_eq!(&decoded, diagram);
        assert_eq!(decoded.id(), diagram.id());
        assert_eq!(
            decoded.entities().map(Entity::id).collect::<Vec<_>>(),
            diagram.entities().map(Entity::id).collect::<Vec<_>>()
        );
        assert_eq!(
            decoded.relations().map(Relation::id).collect::<Vec<_>>(),
            diagram.relations().map(Relation::id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn five_contrasting_musical_diagrams_round_trip_exactly() {
        let (tonal_context, tonal, _, _) = tonal_sonority();
        let cases = [
            (tonal_context, tonal),
            pitch_class_set(),
            ratio_aggregate(),
            rhythmic_cycle(),
            unpitched_role(),
        ];
        for (context, diagram) in &cases {
            assert_exact_round_trip(context, diagram);
        }
    }

    #[test]
    fn recursive_payload_codec_covers_every_value_variant() {
        let value = ExtensionValue::Record(payload([
            ("boolean", ExtensionValue::Boolean(false)),
            ("count", ExtensionValue::Count(u64::MAX)),
            ("integer", ExtensionValue::Integer(i64::MIN)),
            (
                "ratio",
                ExtensionValue::Ratio(TuningRatio::new(81, 80).unwrap()),
            ),
            (
                "sequence",
                ExtensionValue::Sequence(vec![
                    symbol("commatic"),
                    text("nested value"),
                    ExtensionValue::Record(payload([("leaf", ExtensionValue::Count(9))])),
                ]),
            ),
            ("symbol", symbol("stable-symbol")),
            ("text", text("human readable")),
        ]));
        assert_eq!(
            decode_extension_value(&schema(), &encode_extension_value(&value)).unwrap(),
            value
        );
    }

    #[test]
    fn relation_endpoint_roles_and_traversal_survive_round_trip() {
        let (context, original, sonority_id, set_id) = tonal_sonority();
        let schema = schema();
        let decoded = DiagramCodec::new(&schema, &context)
            .unwrap()
            .round_trip(&original)
            .unwrap();
        let relation = decoded.relations().next().unwrap();
        assert_eq!(
            relation
                .endpoints()
                .iter()
                .map(|endpoint| endpoint.role().as_str())
                .collect::<Vec<_>>(),
            ["whole", "content"]
        );
        assert_eq!(
            relation
                .endpoints()
                .iter()
                .map(RelationEndpoint::entity_id)
                .collect::<Vec<_>>(),
            [sonority_id, set_id]
        );
        assert_eq!(decoded.neighbors(sonority_id).unwrap(), [set_id]);
        assert_eq!(
            decoded.traverse_from(sonority_id).unwrap(),
            [sonority_id, set_id]
        );
    }

    #[test]
    fn all_public_leaf_and_component_codecs_round_trip() {
        let (context, diagram, _, _) = tonal_sonority();
        let schema = schema();
        let entity = diagram.entities().next().unwrap();
        let relation = diagram.relations().next().unwrap();
        let endpoint = relation.endpoints().first().unwrap();

        assert_eq!(
            decode_diagram_scope(&schema, &encode_diagram_scope(diagram.scope()), &context)
                .unwrap(),
            diagram.scope()
        );
        assert_eq!(
            decode_entity_kind(&schema, &encode_entity_kind(entity.kind())).unwrap(),
            *entity.kind()
        );
        assert_eq!(
            decode_relation_kind(&schema, &encode_relation_kind(relation.kind())).unwrap(),
            *relation.kind()
        );
        assert_eq!(
            decode_entity_key(&schema, &encode_entity_key(entity.key())).unwrap(),
            *entity.key()
        );
        assert_eq!(
            decode_relation_key(&schema, &encode_relation_key(relation.key())).unwrap(),
            *relation.key()
        );
        assert_eq!(
            decode_extension_key(&schema, &encode_extension_key(endpoint.role())).unwrap(),
            *endpoint.role()
        );
        assert_eq!(
            decode_entity(&schema, &encode_entity(entity), &context).unwrap(),
            *entity
        );
        assert_eq!(
            decode_relation_endpoint(&schema, &encode_relation_endpoint(endpoint)).unwrap(),
            *endpoint
        );
        assert_eq!(
            decode_relation(&schema, &encode_relation(relation), &context).unwrap(),
            *relation
        );
    }

    #[test]
    fn malformed_extra_fields_and_noncanonical_collections_fail() {
        let (context, diagram, _, _) = tonal_sonority();
        let schema = schema();

        let mut extra = encode_musical_diagram(&diagram);
        let ModelValue::Map(fields) = &mut extra else {
            unreachable!();
        };
        fields.insert("source".to_owned(), ModelValue::Str("forbidden".to_owned()));
        assert!(matches!(
            decode_musical_diagram(&schema, &extra, &context),
            Err(DiagramBridgeError::MalformedValue(_))
        ));

        let mut duplicate_entity = encode_musical_diagram(&diagram);
        let entities = list_mut(field_mut(&mut duplicate_entity, "entities"));
        entities.push(entities[0].clone());
        assert!(decode_musical_diagram(&schema, &duplicate_entity, &context).is_err());

        let mut duplicate_relation = encode_musical_diagram(&diagram);
        let relations = list_mut(field_mut(&mut duplicate_relation, "relations"));
        relations.push(relations[0].clone());
        assert!(decode_musical_diagram(&schema, &duplicate_relation, &context).is_err());

        let mut duplicate_payload_key = encode_musical_diagram(&diagram);
        let entity = first_entity_mut(&mut duplicate_payload_key);
        let fields = list_mut(field_mut(field_mut(entity, "payload"), "fields"));
        fields.push(fields[0].clone());
        assert!(decode_musical_diagram(&schema, &duplicate_payload_key, &context).is_err());

        let mut reversed_entities = encode_musical_diagram(&diagram);
        list_mut(field_mut(&mut reversed_entities, "entities")).reverse();
        assert!(matches!(
            decode_musical_diagram(&schema, &reversed_entities, &context),
            Err(DiagramBridgeError::MalformedValue(_))
        ));
    }

    #[test]
    fn dangling_endpoints_scope_mismatches_and_invalid_carriers_fail() {
        let (musical_context, diagram) = pitch_class_set();
        let schema = schema();

        let missing = EntityId::from_canonical_slice(b"not-in-the-diagram");
        let dangling = relation(
            &musical_context,
            "dangling",
            "association",
            vec![RelationEndpoint::new(extension_key("target"), missing)],
            ExtensionPayload::new(),
        );
        let mut dangling_wire = encode_musical_diagram(&diagram);
        *field_mut(&mut dangling_wire, "relations") =
            ModelValue::List(vec![encode_relation(&dangling)]);
        assert!(matches!(
            decode_musical_diagram(&schema, &dangling_wire, &musical_context),
            Err(DiagramBridgeError::InvalidCarrier {
                kind: "musical diagram",
                ..
            })
        ));

        let other_context = context("post-tonal", "other-model", 23);
        let mut wrong_scope = encode_musical_diagram(&diagram);
        *field_mut(&mut wrong_scope, "scope") =
            encode_diagram_scope(DiagramScope::from_context(&other_context));
        assert!(matches!(
            decode_musical_diagram(&schema, &wrong_scope, &musical_context),
            Err(DiagramBridgeError::ScopeMismatch { .. })
        ));

        let mut invalid_name = encode_musical_diagram(&diagram);
        *field_mut(first_entity_mut(&mut invalid_name), "key") =
            ModelValue::Str("human hostile key".to_owned());
        assert!(matches!(
            decode_musical_diagram(&schema, &invalid_name, &musical_context),
            Err(DiagramBridgeError::InvalidCarrier {
                kind: "entity key",
                ..
            })
        ));

        assert!(matches!(
            decode_extension_text(
                &schema,
                &ModelValue::Str("control\u{0000}character".to_owned())
            ),
            Err(DiagramBridgeError::InvalidCarrier {
                kind: "extension text",
                ..
            })
        ));

        let (tonal_context, tonal, _, _) = tonal_sonority();
        let mut empty_relation = encode_musical_diagram(&tonal);
        *field_mut(first_relation_mut(&mut empty_relation), "endpoints") =
            ModelValue::List(Vec::new());
        assert!(matches!(
            decode_musical_diagram(&schema, &empty_relation, &tonal_context),
            Err(DiagramBridgeError::InvalidCarrier {
                kind: "relation",
                ..
            })
        ));
    }

    #[test]
    fn tampered_entity_relation_and_diagram_ids_fail_independently() {
        let (context, diagram, _, _) = tonal_sonority();
        let schema = schema();

        let mut entity_id = encode_musical_diagram(&diagram);
        *field_mut(first_entity_mut(&mut entity_id), "id") =
            encode_identity(EntityId::from_canonical_slice(b"tampered-entity"));
        assert!(matches!(
            decode_musical_diagram(&schema, &entity_id, &context),
            Err(DiagramBridgeError::IdentityMismatch("entity"))
        ));

        let mut relation_id = encode_musical_diagram(&diagram);
        *field_mut(first_relation_mut(&mut relation_id), "id") =
            encode_identity(RelationId::from_canonical_slice(b"tampered-relation"));
        assert!(matches!(
            decode_musical_diagram(&schema, &relation_id, &context),
            Err(DiagramBridgeError::IdentityMismatch("relation"))
        ));

        let mut diagram_id = encode_musical_diagram(&diagram);
        *field_mut(&mut diagram_id, "id") =
            encode_identity(DiagramId::from_canonical_slice(b"tampered-diagram"));
        assert!(matches!(
            decode_musical_diagram(&schema, &diagram_id, &context),
            Err(DiagramBridgeError::IdentityMismatch("diagram"))
        ));
    }

    #[test]
    fn malformed_schema_and_noncanonical_ratio_fail() {
        let mut malformed = schema();
        malformed.entries.push("source_blob".into());
        assert!(matches!(
            validate_diagram_schema(&malformed),
            Err(DiagramBridgeError::MalformedSchema(_))
        ));

        let unreduced = tagged(
            "ratio",
            record([
                ("numerator".to_owned(), encode_u64(6)),
                ("denominator".to_owned(), encode_u64(4)),
            ]),
        );
        assert!(matches!(
            decode_extension_value(&schema(), &unreduced),
            Err(DiagramBridgeError::MalformedValue(_))
        ));
    }
}
