//! Structural schema and strict wire denotation for stable identities.

use neume_core::{ParseSemanticIdError, SemanticId};
use neume_structure::{
    AnalysisId, ContextId, CorrespondenceId, DerivationNodeId, DiagramId, EntityId, ModelId,
    RealizationId, RegionId, RelationId, TheoryId, TransformStepId,
};
use panproto_gat::ModelValue;
use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

const PROTOCOL_NAME: &str = "neume.structural-identity.v1";
const SCHEMA_THEORY: &str = "ThNeumeStructuralIdentity";
const INSTANCE_THEORY: &str = "ThNeumeStructuralIdentityInstance";
const ROOT: &str = "identity";
const VERSION_FIELD: &str = "identity.version";
const KIND_FIELD: &str = "identity.kind";
const DIGEST_FIELD: &str = "identity.digest";
const WIRE_VERSION: i64 = 1;
const SEMANTIC_PREFIX: &str = "sid1:";

/// The semantic kind carried beside a stable digest on the Panproto wire.
///
/// The discriminant is not part of the digest. It prevents a consumer from
/// silently interpreting an entity identity as a region identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IdentityKind {
    /// Untyped core semantic identity.
    Semantic,
    /// Musical theory identity.
    Theory,
    /// Concrete theory-model identity.
    Model,
    /// Interpretation-context identity.
    Context,
    /// Musical diagram identity.
    Diagram,
    /// Diagram entity identity.
    Entity,
    /// Diagram relation identity.
    Relation,
    /// Temporal or hierarchical region identity.
    Region,
    /// Contextual analysis identity.
    Analysis,
    /// Typed transformation-step identity.
    TransformStep,
    /// Realization lineage identity.
    Realization,
    /// Structural correspondence identity.
    Correspondence,
    /// Derivation graph-node identity.
    DerivationNode,
}

impl IdentityKind {
    /// Every identity kind accepted by the schema, in canonical order.
    pub const ALL: [Self; 13] = [
        Self::Semantic,
        Self::Theory,
        Self::Model,
        Self::Context,
        Self::Diagram,
        Self::Entity,
        Self::Relation,
        Self::Region,
        Self::Analysis,
        Self::TransformStep,
        Self::Realization,
        Self::Correspondence,
        Self::DerivationNode,
    ];

    /// Stable lower-case wire spelling.
    #[must_use]
    pub const fn wire_name(self) -> &'static str {
        match self {
            Self::Semantic => "semantic-id",
            Self::Theory => "theory-id",
            Self::Model => "model-id",
            Self::Context => "context-id",
            Self::Diagram => "diagram-id",
            Self::Entity => "entity-id",
            Self::Relation => "relation-id",
            Self::Region => "region-id",
            Self::Analysis => "analysis-id",
            Self::TransformStep => "transform-step-id",
            Self::Realization => "realization-id",
            Self::Correspondence => "correspondence-id",
            Self::DerivationNode => "derivation-node-id",
        }
    }

    fn from_wire_name(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.wire_name() == value)
    }

    fn vertex_name(self) -> String {
        format!("{KIND_FIELD}.{}", self.wire_name())
    }
}

/// A stable identity that can be denoted by the structural Panproto schema.
///
/// Implementations are provided for [`SemanticId`] and every typed identity
/// exported by `neume-structure`.
pub trait PanprotoIdentity: Copy + Sized {
    /// Wire discriminant for this Rust identity type.
    const KIND: IdentityKind;

    /// Erase only the Rust type wrapper, retaining the exact digest.
    fn semantic_id(self) -> SemanticId;

    /// Restore the Rust type wrapper without re-hashing the digest.
    fn from_semantic_id(id: SemanticId) -> Result<Self, IdentityBridgeError>;
}

impl PanprotoIdentity for SemanticId {
    const KIND: IdentityKind = IdentityKind::Semantic;

    fn semantic_id(self) -> SemanticId {
        self
    }

    fn from_semantic_id(id: SemanticId) -> Result<Self, IdentityBridgeError> {
        Ok(id)
    }
}

macro_rules! impl_typed_identity {
    ($type:ty, $kind:ident) => {
        impl PanprotoIdentity for $type {
            const KIND: IdentityKind = IdentityKind::$kind;

            fn semantic_id(self) -> SemanticId {
                self.semantic_id()
            }

            fn from_semantic_id(id: SemanticId) -> Result<Self, IdentityBridgeError> {
                let semantic = id.to_string();
                let digest = semantic.strip_prefix(SEMANTIC_PREFIX).ok_or(
                    IdentityBridgeError::MalformedValue(
                        "SemanticId display did not use the sid1 wire prefix",
                    ),
                )?;
                format!("{}{digest}", <$type>::prefix())
                    .parse()
                    .map_err(|_| IdentityBridgeError::TypedIdentity(Self::KIND))
            }
        }
    };
}

impl_typed_identity!(TheoryId, Theory);
impl_typed_identity!(ModelId, Model);
impl_typed_identity!(ContextId, Context);
impl_typed_identity!(DiagramId, Diagram);
impl_typed_identity!(EntityId, Entity);
impl_typed_identity!(RelationId, Relation);
impl_typed_identity!(RegionId, Region);
impl_typed_identity!(AnalysisId, Analysis);
impl_typed_identity!(TransformStepId, TransformStep);
impl_typed_identity!(RealizationId, Realization);
impl_typed_identity!(CorrespondenceId, Correspondence);
impl_typed_identity!(DerivationNodeId, DerivationNode);

/// Failure to validate the schema or decode an identity wire value.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IdentityBridgeError {
    /// The supplied schema is not the exact structural identity schema.
    #[error("malformed structural identity schema: {0}")]
    MalformedSchema(String),
    /// The supplied model value is not the exact identity record shape.
    #[error("malformed structural identity value: {0}")]
    MalformedValue(&'static str),
    /// The wire version is not supported.
    #[error("unsupported structural identity wire version {0}")]
    UnsupportedVersion(i64),
    /// The wire kind is unknown.
    #[error("unknown structural identity kind `{0}`")]
    UnknownKind(String),
    /// The wire carries a different identity kind than the requested Rust type.
    #[error("identity kind mismatch: expected {expected:?}, found {actual:?}")]
    KindMismatch {
        /// Kind required by the requested Rust type.
        expected: IdentityKind,
        /// Kind present on the wire.
        actual: IdentityKind,
    },
    /// The digest is not exactly 64 lower-case hexadecimal characters.
    #[error(transparent)]
    InvalidDigest(#[from] ParseSemanticIdError),
    /// A validated digest could not be wrapped as the requested typed ID.
    #[error("could not restore the {0:?} Rust identity wrapper")]
    TypedIdentity(IdentityKind),
}

/// Return the open Panproto protocol used by the structural identity schema.
#[must_use]
pub fn identity_protocol() -> Protocol {
    Protocol {
        name: PROTOCOL_NAME.to_owned(),
        schema_theory: SCHEMA_THEORY.to_owned(),
        instance_theory: INSTANCE_THEORY.to_owned(),
        ..Protocol::default()
    }
}

/// Build the canonical schema for all stable semantic and structural IDs.
///
/// The root record has a wire version, a closed kind discriminant, and a
/// lower-case 256-bit hexadecimal digest. Typed identity kinds are represented
/// as explicit variants rather than opaque strings.
///
/// # Errors
///
/// Returns [`SchemaError`] if Panproto rejects the hand-built schema.
pub fn identity_schema() -> Result<Schema, SchemaError> {
    let protocol = identity_protocol();
    let mut builder = SchemaBuilder::new(&protocol)
        .entry(ROOT)
        .vertex(ROOT, "record", None)?
        .vertex(VERSION_FIELD, "primitive", None)?
        .vertex(KIND_FIELD, "enum", None)?
        .vertex(DIGEST_FIELD, "primitive", None)?
        .edge(ROOT, VERSION_FIELD, "prop", Some("version"))?
        .edge(ROOT, KIND_FIELD, "prop", Some("kind"))?
        .edge(ROOT, DIGEST_FIELD, "prop", Some("digest"))?;

    for kind in IdentityKind::ALL {
        let vertex = kind.vertex_name();
        builder = builder.vertex(&vertex, "enum_variant", None)?.edge(
            KIND_FIELD,
            &vertex,
            "variant",
            Some(kind.wire_name()),
        )?;
    }

    builder.build()
}

/// Validate that `schema` is exactly the canonical identity schema.
///
/// Exact validation prevents a caller from denoting an ID under a schema that
/// drops the kind tag, changes the digest field, or introduces an unrecognized
/// identity kind.
///
/// # Errors
///
/// Returns [`IdentityBridgeError::MalformedSchema`] for any structural
/// mismatch.
pub fn validate_identity_schema(schema: &Schema) -> Result<(), IdentityBridgeError> {
    if schema.protocol != PROTOCOL_NAME {
        return schema_error(format!(
            "protocol must be `{PROTOCOL_NAME}`, found `{}`",
            schema.protocol
        ));
    }

    let expected_vertices = 4 + IdentityKind::ALL.len();
    if schema.vertices.len() != expected_vertices {
        return schema_error(format!(
            "expected {expected_vertices} vertices, found {}",
            schema.vertices.len()
        ));
    }
    let expected_edges = 3 + IdentityKind::ALL.len();
    if schema.edges.len() != expected_edges {
        return schema_error(format!(
            "expected {expected_edges} edges, found {}",
            schema.edges.len()
        ));
    }
    if schema.entries.len() != 1 || schema.entries[0].as_ref() != ROOT {
        return schema_error("the sole entry vertex must be `identity`".to_owned());
    }

    require_vertex(schema, ROOT, "record")?;
    require_vertex(schema, VERSION_FIELD, "primitive")?;
    require_vertex(schema, KIND_FIELD, "enum")?;
    require_vertex(schema, DIGEST_FIELD, "primitive")?;
    require_edge(schema, ROOT, VERSION_FIELD, "prop", Some("version"))?;
    require_edge(schema, ROOT, KIND_FIELD, "prop", Some("kind"))?;
    require_edge(schema, ROOT, DIGEST_FIELD, "prop", Some("digest"))?;

    for kind in IdentityKind::ALL {
        let vertex = kind.vertex_name();
        require_vertex(schema, &vertex, "enum_variant")?;
        require_edge(
            schema,
            KIND_FIELD,
            &vertex,
            "variant",
            Some(kind.wire_name()),
        )?;
    }

    Ok(())
}

/// Encode an identity as a Panproto [`ModelValue`] under
/// [`identity_schema`].
///
/// Encoding copies the existing digest. It never hashes or derives a new
/// identity.
#[must_use]
pub fn encode_identity<T: PanprotoIdentity>(id: T) -> ModelValue {
    let semantic = id.semantic_id().to_string();
    let digest = semantic
        .strip_prefix(SEMANTIC_PREFIX)
        .expect("SemanticId display is defined to use the sid1 prefix")
        .to_owned();
    ModelValue::Map(
        [
            ("version".to_owned(), ModelValue::Int(WIRE_VERSION)),
            (
                "kind".to_owned(),
                ModelValue::Str(T::KIND.wire_name().to_owned()),
            ),
            ("digest".to_owned(), ModelValue::Str(digest)),
        ]
        .into_iter()
        .collect(),
    )
}

/// Decode an identity from a Panproto model value under a validated schema.
///
/// # Errors
///
/// Rejects malformed schemas, extra or missing fields, wrong field types,
/// unsupported versions, kind confusion, and non-canonical digests.
pub fn decode_identity<T: PanprotoIdentity>(
    schema: &Schema,
    value: &ModelValue,
) -> Result<T, IdentityBridgeError> {
    validate_identity_schema(schema)?;
    decode_identity_value(value)
}

pub(crate) fn decode_identity_value<T: PanprotoIdentity>(
    value: &ModelValue,
) -> Result<T, IdentityBridgeError> {
    let ModelValue::Map(fields) = value else {
        return Err(IdentityBridgeError::MalformedValue(
            "identity must be a record",
        ));
    };
    if fields.len() != 3 {
        return Err(IdentityBridgeError::MalformedValue(
            "identity record must contain exactly version, kind, and digest",
        ));
    }

    let version = match fields.get("version") {
        Some(ModelValue::Int(version)) => *version,
        Some(_) => {
            return Err(IdentityBridgeError::MalformedValue(
                "version must be an integer",
            ));
        }
        None => {
            return Err(IdentityBridgeError::MalformedValue(
                "version field is required",
            ));
        }
    };
    if version != WIRE_VERSION {
        return Err(IdentityBridgeError::UnsupportedVersion(version));
    }

    let kind_name = match fields.get("kind") {
        Some(ModelValue::Str(kind)) => kind,
        Some(_) => {
            return Err(IdentityBridgeError::MalformedValue("kind must be a string"));
        }
        None => {
            return Err(IdentityBridgeError::MalformedValue(
                "kind field is required",
            ));
        }
    };
    let kind = IdentityKind::from_wire_name(kind_name)
        .ok_or_else(|| IdentityBridgeError::UnknownKind(kind_name.clone()))?;
    if kind != T::KIND {
        return Err(IdentityBridgeError::KindMismatch {
            expected: T::KIND,
            actual: kind,
        });
    }

    let digest = match fields.get("digest") {
        Some(ModelValue::Str(digest)) => digest,
        Some(_) => {
            return Err(IdentityBridgeError::MalformedValue(
                "digest must be a string",
            ));
        }
        None => {
            return Err(IdentityBridgeError::MalformedValue(
                "digest field is required",
            ));
        }
    };
    let semantic = SemanticId::from_hex(digest)?;
    T::from_semantic_id(semantic)
}

fn require_vertex(schema: &Schema, id: &str, kind: &str) -> Result<(), IdentityBridgeError> {
    let Some(vertex) = schema.vertices.get(id) else {
        return schema_error(format!("missing `{id}` vertex"));
    };
    if vertex.kind.as_ref() != kind {
        return schema_error(format!(
            "vertex `{id}` must have kind `{kind}`, found `{}`",
            vertex.kind
        ));
    }
    Ok(())
}

fn require_edge(
    schema: &Schema,
    src: &str,
    tgt: &str,
    kind: &str,
    name: Option<&str>,
) -> Result<(), IdentityBridgeError> {
    let found = schema.edges.keys().any(|edge| {
        edge.src.as_ref() == src
            && edge.tgt.as_ref() == tgt
            && edge.kind.as_ref() == kind
            && edge.name.as_ref().map(AsRef::as_ref) == name
    });
    if !found {
        return schema_error(format!(
            "missing edge {}",
            describe_edge(src, tgt, kind, name)
        ));
    }
    Ok(())
}

fn describe_edge(src: &str, tgt: &str, kind: &str, name: Option<&str>) -> String {
    match name {
        Some(name) => format!("`{src}` -{kind}:{name}-> `{tgt}`"),
        None => format!("`{src}` -{kind}-> `{tgt}`"),
    }
}

fn schema_error<T>(reason: String) -> Result<T, IdentityBridgeError> {
    Err(IdentityBridgeError::MalformedSchema(reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! assert_round_trip {
        ($type:ty, $kind:expr) => {{
            let schema = identity_schema().unwrap();
            let id = <$type>::from_canonical_slice(b"panproto-round-trip");
            let wire = encode_identity(id);
            let json = serde_json::to_string(&wire).unwrap();
            let restored_wire: ModelValue = serde_json::from_str(&json).unwrap();
            let restored = decode_identity::<$type>(&schema, &restored_wire).unwrap();
            assert_eq!(restored, id);
            assert_eq!(restored.semantic_id(), id.semantic_id());
            let ModelValue::Map(fields) = wire else {
                panic!("encoder must produce a map");
            };
            assert_eq!(
                fields.get("kind"),
                Some(&ModelValue::Str($kind.wire_name().to_owned()))
            );
        }};
    }

    #[test]
    fn semantic_id_round_trip_preserves_digest() {
        let schema = identity_schema().unwrap();
        let id = SemanticId::from_canonical_slice(
            neume_core::IdentityDomain::new("neume.test.panproto.v1"),
            b"stable",
        );
        let restored = decode_identity::<SemanticId>(&schema, &encode_identity(id)).unwrap();
        assert_eq!(restored, id);
        assert_eq!(restored.as_bytes(), id.as_bytes());
    }

    #[test]
    fn every_typed_structural_id_round_trips_without_renaming() {
        assert_round_trip!(TheoryId, IdentityKind::Theory);
        assert_round_trip!(ModelId, IdentityKind::Model);
        assert_round_trip!(ContextId, IdentityKind::Context);
        assert_round_trip!(DiagramId, IdentityKind::Diagram);
        assert_round_trip!(EntityId, IdentityKind::Entity);
        assert_round_trip!(RelationId, IdentityKind::Relation);
        assert_round_trip!(RegionId, IdentityKind::Region);
        assert_round_trip!(AnalysisId, IdentityKind::Analysis);
        assert_round_trip!(TransformStepId, IdentityKind::TransformStep);
        assert_round_trip!(RealizationId, IdentityKind::Realization);
        assert_round_trip!(CorrespondenceId, IdentityKind::Correspondence);
        assert_round_trip!(DerivationNodeId, IdentityKind::DerivationNode);
    }

    #[test]
    fn malformed_schemas_are_rejected_before_denotation() {
        let value = encode_identity(EntityId::from_canonical_slice(b"entity"));

        let mut wrong_protocol = identity_schema().unwrap();
        wrong_protocol.protocol = "opaque-json".to_owned();
        assert!(matches!(
            decode_identity::<EntityId>(&wrong_protocol, &value),
            Err(IdentityBridgeError::MalformedSchema(_))
        ));

        let mut missing_kind = identity_schema().unwrap();
        missing_kind.vertices.remove(KIND_FIELD);
        assert!(matches!(
            decode_identity::<EntityId>(&missing_kind, &value),
            Err(IdentityBridgeError::MalformedSchema(_))
        ));

        let mut missing_edge = identity_schema().unwrap();
        let edge = missing_edge
            .edges
            .keys()
            .find(|edge| {
                edge.src.as_ref() == ROOT && edge.name.as_ref().map(AsRef::as_ref) == Some("digest")
            })
            .cloned()
            .unwrap();
        missing_edge.edges.remove(&edge);
        assert!(matches!(
            decode_identity::<EntityId>(&missing_edge, &value),
            Err(IdentityBridgeError::MalformedSchema(_))
        ));
    }

    #[test]
    fn malformed_wire_values_and_kind_confusion_are_rejected() {
        let schema = identity_schema().unwrap();
        let entity = EntityId::from_canonical_slice(b"entity");
        let wire = encode_identity(entity);

        assert!(matches!(
            decode_identity::<RegionId>(&schema, &wire),
            Err(IdentityBridgeError::KindMismatch {
                expected: IdentityKind::Region,
                actual: IdentityKind::Entity
            })
        ));

        let ModelValue::Map(mut fields) = wire else {
            panic!("encoder must produce a map");
        };
        fields.insert("extra".to_owned(), ModelValue::Null);
        assert!(matches!(
            decode_identity::<EntityId>(&schema, &ModelValue::Map(fields.clone())),
            Err(IdentityBridgeError::MalformedValue(_))
        ));

        fields.remove("extra");
        fields.insert("digest".to_owned(), ModelValue::Str("ABCDEF".to_owned()));
        assert!(matches!(
            decode_identity::<EntityId>(&schema, &ModelValue::Map(fields)),
            Err(IdentityBridgeError::InvalidDigest(_))
        ));
    }

    #[test]
    fn canonical_schema_validates_and_names_every_kind() {
        let schema = identity_schema().unwrap();
        validate_identity_schema(&schema).unwrap();
        for kind in IdentityKind::ALL {
            assert!(schema.vertices.contains_key(kind.vertex_name().as_str()));
        }
    }

    #[test]
    fn schema_edge_shape_is_not_accepted_by_count_alone() {
        let mut schema = identity_schema().unwrap();
        let old = schema
            .edges
            .keys()
            .find(|edge| edge.name.as_ref().map(AsRef::as_ref) == Some("version"))
            .cloned()
            .unwrap();
        let edge_kind = schema.edges.remove(&old).unwrap();
        let malformed = panproto_schema::Edge {
            name: Some("revision".into()),
            ..old
        };
        schema.edges.insert(malformed, edge_kind);
        assert!(matches!(
            validate_identity_schema(&schema),
            Err(IdentityBridgeError::MalformedSchema(_))
        ));
    }
}
