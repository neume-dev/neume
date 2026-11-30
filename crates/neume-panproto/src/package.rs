//! Strict Panproto schema and codecs for package-registry projections.
//!
//! This bridge carries only the implementation-free records exported by
//! `neume-package`. Its schema is a structural graph of records, properties,
//! list items, and referenced record types. It deliberately makes no category,
//! functor, equation, or path-equality claim.

use std::collections::{BTreeMap, BTreeSet};

use neume_core::{IdentityDomain, SemanticId};
use neume_package::{
    ComponentKind, ComponentProjection, ModelDependencyProjection, ModelEvidenceFingerprint,
    ModelProjection, PackageId, PackageProjection, RegistryId, RegistryProjection, StableKey,
};
use panproto_gat::ModelValue;
use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

const PROTOCOL_NAME: &str = "neume.package-registry-projection.v2";
const SCHEMA_THEORY: &str = "ThNeumePackageRegistryProjection";
const INSTANCE_THEORY: &str = "ThNeumePackageRegistryProjectionInstance";
const PACKAGE_ID_DOMAIN: IdentityDomain =
    IdentityDomain::new("neume.panproto.package-projection.v2");
const REGISTRY_ID_DOMAIN: IdentityDomain =
    IdentityDomain::new("neume.panproto.registry-projection.v2");

const ENTRIES: &[&str] = &[
    "model_evidence_fingerprint",
    "component_projection",
    "model_dependency_projection",
    "model_projection",
    "package_projection",
    "registry_projection",
];

const VERTICES: &[(&str, &str)] = &[
    ("model_evidence_fingerprint", "record"),
    ("model_evidence_fingerprint.words", "u64_words"),
    ("version", "record"),
    ("version.major", "u64_words"),
    ("version.minor", "u64_words"),
    ("version.patch", "u64_words"),
    ("component_projection", "record"),
    ("component_projection.key", "stable_key"),
    ("component_projection.kind", "component_kind"),
    ("component_projection.input_sort", "optional_stable_key"),
    ("component_projection.output_sort", "optional_stable_key"),
    ("component_projection.requires", "list"),
    ("component_projection.provides", "list"),
    ("component_projection.summary", "string"),
    ("component_projection.applicability", "string"),
    ("component_projection.remediation", "string"),
    ("model_dependency_projection", "record"),
    ("model_dependency_projection.theory", "stable_key"),
    ("model_dependency_projection.model", "stable_key"),
    ("model_dependency_projection.provider", "package_id"),
    ("model_dependency_projection.version", "record"),
    ("model_dependency_projection.required_capabilities", "list"),
    ("model_projection", "record"),
    ("model_projection.theory", "stable_key"),
    ("model_projection.model", "stable_key"),
    ("model_projection.evidence", "record"),
    ("model_projection.capabilities", "list"),
    ("package_dependency", "record"),
    ("package_dependency.id", "package_id"),
    ("package_dependency.version", "record"),
    ("theory_dependency", "record"),
    ("theory_dependency.theory", "stable_key"),
    ("theory_dependency.provider", "package_id"),
    ("theory_dependency.version", "record"),
    ("source_projection", "record"),
    ("source_projection.key", "stable_key"),
    ("source_projection.citation", "string"),
    ("source_projection.locator", "optional_string"),
    ("modeling_limit_projection", "record"),
    ("modeling_limit_projection.key", "stable_key"),
    ("modeling_limit_projection.description", "string"),
    ("package_projection", "record"),
    ("package_projection.projection_id", "semantic_id"),
    ("package_projection.id", "package_id"),
    ("package_projection.version", "record"),
    ("package_projection.dependencies", "list"),
    ("package_projection.theory_dependencies", "list"),
    ("package_projection.model_dependencies", "list"),
    ("package_projection.object_sorts", "list"),
    ("package_projection.components", "list"),
    ("package_projection.models", "list"),
    ("package_projection.sources", "list"),
    ("package_projection.modeling_limits", "list"),
    ("registry_projection", "record"),
    ("registry_projection.projection_id", "semantic_id"),
    ("registry_projection.registry", "registry_id"),
    ("registry_projection.revision", "u64_words"),
    ("registry_projection.packages", "list"),
    ("stable_key_item", "stable_key"),
];

const EDGES: &[(&str, &str, &str, &str)] = &[
    (
        "model_evidence_fingerprint",
        "model_evidence_fingerprint.words",
        "prop",
        "words",
    ),
    ("version", "version.major", "prop", "major"),
    ("version", "version.minor", "prop", "minor"),
    ("version", "version.patch", "prop", "patch"),
    (
        "component_projection",
        "component_projection.key",
        "prop",
        "key",
    ),
    (
        "component_projection",
        "component_projection.kind",
        "prop",
        "kind",
    ),
    (
        "component_projection",
        "component_projection.input_sort",
        "prop",
        "input_sort",
    ),
    (
        "component_projection",
        "component_projection.output_sort",
        "prop",
        "output_sort",
    ),
    (
        "component_projection",
        "component_projection.requires",
        "prop",
        "requires",
    ),
    (
        "component_projection.requires",
        "stable_key_item",
        "item",
        "capability",
    ),
    (
        "component_projection",
        "component_projection.provides",
        "prop",
        "provides",
    ),
    (
        "component_projection.provides",
        "stable_key_item",
        "item",
        "capability",
    ),
    (
        "component_projection",
        "component_projection.summary",
        "prop",
        "summary",
    ),
    (
        "component_projection",
        "component_projection.applicability",
        "prop",
        "applicability",
    ),
    (
        "component_projection",
        "component_projection.remediation",
        "prop",
        "remediation",
    ),
    (
        "model_dependency_projection",
        "model_dependency_projection.theory",
        "prop",
        "theory",
    ),
    (
        "model_dependency_projection",
        "model_dependency_projection.model",
        "prop",
        "model",
    ),
    (
        "model_dependency_projection",
        "model_dependency_projection.provider",
        "prop",
        "provider",
    ),
    (
        "model_dependency_projection",
        "model_dependency_projection.version",
        "prop",
        "version",
    ),
    (
        "model_dependency_projection.version",
        "version",
        "type",
        "version",
    ),
    (
        "model_dependency_projection",
        "model_dependency_projection.required_capabilities",
        "prop",
        "required_capabilities",
    ),
    (
        "model_dependency_projection.required_capabilities",
        "stable_key_item",
        "item",
        "capability",
    ),
    (
        "model_projection",
        "model_projection.theory",
        "prop",
        "theory",
    ),
    (
        "model_projection",
        "model_projection.model",
        "prop",
        "model",
    ),
    (
        "model_projection",
        "model_projection.evidence",
        "prop",
        "evidence",
    ),
    (
        "model_projection.evidence",
        "model_evidence_fingerprint",
        "type",
        "evidence",
    ),
    (
        "model_projection",
        "model_projection.capabilities",
        "prop",
        "capabilities",
    ),
    (
        "model_projection.capabilities",
        "stable_key_item",
        "item",
        "capability",
    ),
    ("package_dependency", "package_dependency.id", "prop", "id"),
    (
        "package_dependency",
        "package_dependency.version",
        "prop",
        "version",
    ),
    ("package_dependency.version", "version", "type", "version"),
    (
        "theory_dependency",
        "theory_dependency.theory",
        "prop",
        "theory",
    ),
    (
        "theory_dependency",
        "theory_dependency.provider",
        "prop",
        "provider",
    ),
    (
        "theory_dependency",
        "theory_dependency.version",
        "prop",
        "version",
    ),
    ("theory_dependency.version", "version", "type", "version"),
    ("source_projection", "source_projection.key", "prop", "key"),
    (
        "source_projection",
        "source_projection.citation",
        "prop",
        "citation",
    ),
    (
        "source_projection",
        "source_projection.locator",
        "prop",
        "locator",
    ),
    (
        "modeling_limit_projection",
        "modeling_limit_projection.key",
        "prop",
        "key",
    ),
    (
        "modeling_limit_projection",
        "modeling_limit_projection.description",
        "prop",
        "description",
    ),
    (
        "package_projection",
        "package_projection.projection_id",
        "prop",
        "projection_id",
    ),
    ("package_projection", "package_projection.id", "prop", "id"),
    (
        "package_projection",
        "package_projection.version",
        "prop",
        "version",
    ),
    ("package_projection.version", "version", "type", "version"),
    (
        "package_projection",
        "package_projection.dependencies",
        "prop",
        "dependencies",
    ),
    (
        "package_projection.dependencies",
        "package_dependency",
        "item",
        "dependency",
    ),
    (
        "package_projection",
        "package_projection.theory_dependencies",
        "prop",
        "theory_dependencies",
    ),
    (
        "package_projection.theory_dependencies",
        "theory_dependency",
        "item",
        "dependency",
    ),
    (
        "package_projection",
        "package_projection.model_dependencies",
        "prop",
        "model_dependencies",
    ),
    (
        "package_projection.model_dependencies",
        "model_dependency_projection",
        "item",
        "dependency",
    ),
    (
        "package_projection",
        "package_projection.object_sorts",
        "prop",
        "object_sorts",
    ),
    (
        "package_projection.object_sorts",
        "stable_key_item",
        "item",
        "sort",
    ),
    (
        "package_projection",
        "package_projection.components",
        "prop",
        "components",
    ),
    (
        "package_projection.components",
        "component_projection",
        "item",
        "component",
    ),
    (
        "package_projection",
        "package_projection.models",
        "prop",
        "models",
    ),
    (
        "package_projection.models",
        "model_projection",
        "item",
        "model",
    ),
    (
        "package_projection",
        "package_projection.sources",
        "prop",
        "sources",
    ),
    (
        "package_projection.sources",
        "source_projection",
        "item",
        "source",
    ),
    (
        "package_projection",
        "package_projection.modeling_limits",
        "prop",
        "modeling_limits",
    ),
    (
        "package_projection.modeling_limits",
        "modeling_limit_projection",
        "item",
        "limit",
    ),
    (
        "registry_projection",
        "registry_projection.projection_id",
        "prop",
        "projection_id",
    ),
    (
        "registry_projection",
        "registry_projection.registry",
        "prop",
        "registry",
    ),
    (
        "registry_projection",
        "registry_projection.revision",
        "prop",
        "revision",
    ),
    (
        "registry_projection",
        "registry_projection.packages",
        "prop",
        "packages",
    ),
    (
        "registry_projection.packages",
        "package_projection",
        "item",
        "package",
    ),
];

/// Failure to validate or decode a package projection.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PackageBridgeError {
    /// The supplied schema differs from the canonical package schema.
    #[error("malformed package-projection schema: {0}")]
    MalformedSchema(String),
    /// A wire value has the wrong exact shape or a noncanonical collection.
    #[error("malformed package-projection value: {0}")]
    MalformedValue(String),
    /// A public package constructor rejected a decoded identity or key.
    #[error("invalid decoded {kind}: {message}")]
    InvalidCarrier {
        /// Carrier being reconstructed.
        kind: &'static str,
        /// Constructor diagnostic.
        message: String,
    },
    /// A component used an unknown extension category.
    #[error("unknown package component kind `{0}`")]
    UnknownComponent(String),
    /// A stored projection identity no longer matches its decoded fields.
    #[error("stored {kind} projection ID does not match decoded fields")]
    StaleProjectionId {
        /// Projection carrier with stale identity.
        kind: &'static str,
    },
    /// A registry relationship references absent or incompatible state.
    #[error("invalid package-registry relationship: {0}")]
    InvalidRelationship(String),
}

/// Panproto protocol for implementation-free package projections.
#[must_use]
pub fn package_protocol() -> Protocol {
    Protocol {
        name: PROTOCOL_NAME.to_owned(),
        schema_theory: SCHEMA_THEORY.to_owned(),
        instance_theory: INSTANCE_THEORY.to_owned(),
        ..Protocol::default()
    }
}

/// Build the complete package/registry projection schema.
///
/// # Errors
///
/// Returns [`SchemaError`] if Panproto rejects the structural graph.
pub fn package_schema() -> Result<Schema, SchemaError> {
    let protocol = package_protocol();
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

/// Validate the exact package schema and all adjacency indices.
///
/// # Errors
///
/// Rejects missing, extra, changed, or stale structural state.
pub fn validate_package_schema(schema: &Schema) -> Result<(), PackageBridgeError> {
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
    let canonical =
        package_schema().map_err(|error| PackageBridgeError::MalformedSchema(error.to_string()))?;
    if schema.outgoing != canonical.outgoing
        || schema.incoming != canonical.incoming
        || schema.between != canonical.between
    {
        return schema_error("adjacency indices do not match structural edges".to_owned());
    }
    Ok(())
}

/// Reusable codec over one validated package schema.
#[derive(Clone, Copy, Debug)]
pub struct PackageProjectionCodec<'a> {
    schema: &'a Schema,
}

impl<'a> PackageProjectionCodec<'a> {
    /// Validate and bind the canonical package schema.
    ///
    /// # Errors
    ///
    /// Rejects any noncanonical schema.
    pub fn new(schema: &'a Schema) -> Result<Self, PackageBridgeError> {
        validate_package_schema(schema)?;
        Ok(Self { schema })
    }

    /// Validated schema.
    #[must_use]
    pub const fn schema(self) -> &'a Schema {
        self.schema
    }

    /// Encode one package projection.
    #[must_use]
    pub fn encode_package(self, value: &PackageProjection) -> ModelValue {
        encode_package_projection(value)
    }

    /// Decode one package projection.
    ///
    /// # Errors
    ///
    /// Rejects malformed fields, invalid stable keys, noncanonical ordering,
    /// unknown component kinds, or a stale projection ID.
    pub fn decode_package(
        self,
        value: &ModelValue,
    ) -> Result<PackageProjection, PackageBridgeError> {
        let _ = self.schema;
        decode_package_projection_value(value)
    }

    /// Encode one complete registry projection.
    #[must_use]
    pub fn encode_registry(self, value: &RegistryProjection) -> ModelValue {
        encode_registry_projection(value)
    }

    /// Decode and relationally validate one registry projection.
    ///
    /// # Errors
    ///
    /// Rejects malformed values, stale IDs, dependency/version mismatches,
    /// missing model capabilities, invisible sorts, or global key conflicts.
    pub fn decode_registry(
        self,
        value: &ModelValue,
    ) -> Result<RegistryProjection, PackageBridgeError> {
        let _ = self.schema;
        decode_registry_projection_value(value)
    }

    /// Round-trip a complete registry projection.
    ///
    /// # Errors
    ///
    /// Returns strict decoding and relationship diagnostics.
    pub fn round_trip_registry(
        self,
        value: &RegistryProjection,
    ) -> Result<RegistryProjection, PackageBridgeError> {
        self.decode_registry(&self.encode_registry(value))
    }
}

/// Encode categorical model-evidence fingerprint words.
#[must_use]
pub fn encode_model_evidence_fingerprint(value: ModelEvidenceFingerprint) -> ModelValue {
    record([("words", encode_u64(value.0))])
}

/// Strictly decode categorical model-evidence fingerprint words.
///
/// # Errors
///
/// Rejects a noncanonical schema or malformed two-word value.
pub fn decode_model_evidence_fingerprint(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ModelEvidenceFingerprint, PackageBridgeError> {
    validate_package_schema(schema)?;
    decode_model_evidence_fingerprint_value(value)
}

/// Encode one component projection.
#[must_use]
pub fn encode_component_projection(value: &ComponentProjection) -> ModelValue {
    record([
        ("key", ModelValue::Str(value.key.clone())),
        ("kind", ModelValue::Str(value.kind.clone())),
        (
            "input_sort",
            encode_option_string(value.input_sort.as_ref()),
        ),
        (
            "output_sort",
            encode_option_string(value.output_sort.as_ref()),
        ),
        ("requires", encode_strings(&value.requires)),
        ("provides", encode_strings(&value.provides)),
        ("summary", ModelValue::Str(value.summary.clone())),
        (
            "applicability",
            ModelValue::Str(value.applicability.clone()),
        ),
        ("remediation", ModelValue::Str(value.remediation.clone())),
    ])
}

/// Strictly decode one component projection.
///
/// # Errors
///
/// Rejects malformed fields, invalid keys, noncanonical capabilities, or an
/// unknown component kind.
pub fn decode_component_projection(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ComponentProjection, PackageBridgeError> {
    validate_package_schema(schema)?;
    decode_component_projection_value(value)
}

/// Encode one exact model dependency.
#[must_use]
pub fn encode_model_dependency_projection(value: &ModelDependencyProjection) -> ModelValue {
    record([
        ("theory", ModelValue::Str(value.theory.clone())),
        ("model", ModelValue::Str(value.model.clone())),
        ("provider", ModelValue::Str(value.provider.clone())),
        ("version", encode_version(value.version)),
        (
            "required_capabilities",
            encode_strings(&value.required_capabilities),
        ),
    ])
}

/// Strictly decode one exact model dependency.
///
/// # Errors
///
/// Rejects malformed identities, versions, or capability ordering.
pub fn decode_model_dependency_projection(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ModelDependencyProjection, PackageBridgeError> {
    validate_package_schema(schema)?;
    decode_model_dependency_projection_value(value)
}

/// Encode one certified-model projection.
#[must_use]
pub fn encode_model_projection(value: &ModelProjection) -> ModelValue {
    record([
        ("theory", ModelValue::Str(value.theory.clone())),
        ("model", ModelValue::Str(value.model.clone())),
        (
            "evidence",
            encode_model_evidence_fingerprint(value.evidence),
        ),
        ("capabilities", encode_strings(&value.capabilities)),
    ])
}

/// Strictly decode one certified-model projection.
///
/// # Errors
///
/// Rejects malformed model keys, evidence, or capability ordering.
pub fn decode_model_projection(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ModelProjection, PackageBridgeError> {
    validate_package_schema(schema)?;
    decode_model_projection_value(value)
}

/// Encode one complete package projection with a content-derived wire ID.
#[must_use]
pub fn encode_package_projection(value: &PackageProjection) -> ModelValue {
    encode_package_projection_with_id(value, package_projection_id(value))
}

/// Strictly decode one complete package projection.
///
/// # Errors
///
/// Rejects malformed fields, noncanonical collections, invalid identities,
/// unknown component kinds, or a stale content-derived ID.
pub fn decode_package_projection(
    schema: &Schema,
    value: &ModelValue,
) -> Result<PackageProjection, PackageBridgeError> {
    validate_package_schema(schema)?;
    decode_package_projection_value(value)
}

/// Encode one complete registry projection with content-derived registry and
/// nested package wire IDs.
#[must_use]
pub fn encode_registry_projection(value: &RegistryProjection) -> ModelValue {
    record([
        (
            "projection_id",
            ModelValue::Str(registry_projection_id(value).to_string()),
        ),
        ("registry", ModelValue::Str(value.registry.clone())),
        ("revision", encode_u64(value.revision)),
        (
            "packages",
            ModelValue::List(
                value
                    .packages
                    .iter()
                    .map(encode_package_projection)
                    .collect(),
            ),
        ),
    ])
}

/// Strictly decode and relationally validate one registry projection.
///
/// # Errors
///
/// Rejects malformed values, stale IDs, or invalid package relationships.
pub fn decode_registry_projection(
    schema: &Schema,
    value: &ModelValue,
) -> Result<RegistryProjection, PackageBridgeError> {
    validate_package_schema(schema)?;
    decode_registry_projection_value(value)
}

fn decode_model_evidence_fingerprint_value(
    value: &ModelValue,
) -> Result<ModelEvidenceFingerprint, PackageBridgeError> {
    require_record(value, &["words"], "model evidence fingerprint")?;
    Ok(ModelEvidenceFingerprint(u64_value(
        field(value, "words")?,
        "model evidence fingerprint words",
    )?))
}

fn decode_component_projection_value(
    value: &ModelValue,
) -> Result<ComponentProjection, PackageBridgeError> {
    require_record(
        value,
        &[
            "key",
            "kind",
            "input_sort",
            "output_sort",
            "requires",
            "provides",
            "summary",
            "applicability",
            "remediation",
        ],
        "component projection",
    )?;
    let key = stable_key_text(field(value, "key")?, "component key")?;
    let kind = string(field(value, "kind")?, "component kind")?;
    if !component_kinds().contains(&kind.as_str()) {
        return Err(PackageBridgeError::UnknownComponent(kind));
    }
    let input_sort = optional_stable_key(field(value, "input_sort")?, "input sort")?;
    let output_sort = optional_stable_key(field(value, "output_sort")?, "output sort")?;
    let requires = stable_key_list(field(value, "requires")?, "required capabilities")?;
    let provides = stable_key_list(field(value, "provides")?, "provided capabilities")?;
    let summary = nonempty_string(field(value, "summary")?, "component summary")?;
    let applicability = nonempty_string(field(value, "applicability")?, "component applicability")?;
    let remediation = nonempty_string(field(value, "remediation")?, "component remediation")?;
    Ok(ComponentProjection {
        key,
        kind,
        input_sort,
        output_sort,
        requires,
        provides,
        summary,
        applicability,
        remediation,
    })
}

fn decode_model_dependency_projection_value(
    value: &ModelValue,
) -> Result<ModelDependencyProjection, PackageBridgeError> {
    require_record(
        value,
        &[
            "theory",
            "model",
            "provider",
            "version",
            "required_capabilities",
        ],
        "model dependency projection",
    )?;
    Ok(ModelDependencyProjection {
        theory: stable_key_text(field(value, "theory")?, "model dependency theory")?,
        model: stable_key_text(field(value, "model")?, "model dependency model")?,
        provider: package_id_text(field(value, "provider")?, "model dependency provider")?,
        version: decode_version(field(value, "version")?)?,
        required_capabilities: stable_key_list(
            field(value, "required_capabilities")?,
            "required model capabilities",
        )?,
    })
}

fn decode_model_projection_value(
    value: &ModelValue,
) -> Result<ModelProjection, PackageBridgeError> {
    require_record(
        value,
        &["theory", "model", "evidence", "capabilities"],
        "model projection",
    )?;
    Ok(ModelProjection {
        theory: stable_key_text(field(value, "theory")?, "model theory")?,
        model: stable_key_text(field(value, "model")?, "model key")?,
        evidence: decode_model_evidence_fingerprint_value(field(value, "evidence")?)?,
        capabilities: stable_key_values(field(value, "capabilities")?, "model capabilities")?,
    })
}

fn encode_package_projection_with_id(value: &PackageProjection, id: SemanticId) -> ModelValue {
    record([
        ("projection_id", ModelValue::Str(id.to_string())),
        ("id", ModelValue::Str(value.id.clone())),
        ("version", encode_version(value.version)),
        (
            "dependencies",
            ModelValue::List(
                value
                    .dependencies
                    .iter()
                    .map(|(id, major, minor, patch)| {
                        record([
                            ("id", ModelValue::Str(id.clone())),
                            ("version", encode_version((*major, *minor, *patch))),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "theory_dependencies",
            ModelValue::List(
                value
                    .theory_dependencies
                    .iter()
                    .map(|(theory, provider, major, minor, patch)| {
                        record([
                            ("theory", ModelValue::Str(theory.clone())),
                            ("provider", ModelValue::Str(provider.clone())),
                            ("version", encode_version((*major, *minor, *patch))),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "model_dependencies",
            ModelValue::List(
                value
                    .model_dependencies
                    .iter()
                    .map(encode_model_dependency_projection)
                    .collect(),
            ),
        ),
        ("object_sorts", encode_strings(&value.object_sorts)),
        (
            "components",
            ModelValue::List(
                value
                    .components
                    .iter()
                    .map(encode_component_projection)
                    .collect(),
            ),
        ),
        (
            "models",
            ModelValue::List(value.models.iter().map(encode_model_projection).collect()),
        ),
        (
            "sources",
            ModelValue::List(
                value
                    .sources
                    .iter()
                    .map(|(key, citation, locator)| {
                        record([
                            ("key", ModelValue::Str(key.clone())),
                            ("citation", ModelValue::Str(citation.clone())),
                            ("locator", encode_option_string(locator.as_ref())),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "modeling_limits",
            ModelValue::List(
                value
                    .modeling_limits
                    .iter()
                    .map(|(key, description)| {
                        record([
                            ("key", ModelValue::Str(key.clone())),
                            ("description", ModelValue::Str(description.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn decode_package_projection_value(
    value: &ModelValue,
) -> Result<PackageProjection, PackageBridgeError> {
    require_record(
        value,
        &[
            "projection_id",
            "id",
            "version",
            "dependencies",
            "theory_dependencies",
            "model_dependencies",
            "object_sorts",
            "components",
            "models",
            "sources",
            "modeling_limits",
        ],
        "package projection",
    )?;
    let stored_id = semantic_id(field(value, "projection_id")?, "package projection ID")?;
    let dependencies = list(field(value, "dependencies")?, "package dependencies")?
        .iter()
        .map(decode_package_dependency)
        .collect::<Result<Vec<_>, _>>()?;
    ensure_sorted_unique(&dependencies, "package dependencies")?;
    let theory_dependencies = list(field(value, "theory_dependencies")?, "theory dependencies")?
        .iter()
        .map(decode_theory_dependency)
        .collect::<Result<Vec<_>, _>>()?;
    ensure_sorted_unique(&theory_dependencies, "theory dependencies")?;
    let model_dependencies = list(field(value, "model_dependencies")?, "model dependencies")?
        .iter()
        .map(decode_model_dependency_projection_value)
        .collect::<Result<Vec<_>, _>>()?;
    ensure_strict_order(
        &model_dependencies,
        |left, right| {
            (&left.theory, &left.model, &left.provider)
                >= (&right.theory, &right.model, &right.provider)
        },
        "model dependencies",
    )?;
    let object_sorts = stable_key_list(field(value, "object_sorts")?, "object sorts")?;
    let components = list(field(value, "components")?, "components")?
        .iter()
        .map(decode_component_projection_value)
        .collect::<Result<Vec<_>, _>>()?;
    ensure_strict_order(
        &components,
        |left, right| left.key >= right.key,
        "components",
    )?;
    let models = list(field(value, "models")?, "models")?
        .iter()
        .map(decode_model_projection_value)
        .collect::<Result<Vec<_>, _>>()?;
    ensure_strict_order(
        &models,
        |left, right| (&left.theory, &left.model) >= (&right.theory, &right.model),
        "models",
    )?;
    let sources = list(field(value, "sources")?, "sources")?
        .iter()
        .map(decode_source)
        .collect::<Result<Vec<_>, _>>()?;
    ensure_sorted(&sources, "sources")?;
    let modeling_limits = list(field(value, "modeling_limits")?, "modeling limits")?
        .iter()
        .map(decode_modeling_limit)
        .collect::<Result<Vec<_>, _>>()?;
    ensure_sorted(&modeling_limits, "modeling limits")?;
    let projection = PackageProjection {
        id: package_id_text(field(value, "id")?, "package id")?,
        version: decode_version(field(value, "version")?)?,
        dependencies,
        theory_dependencies,
        model_dependencies,
        object_sorts,
        components,
        models,
        sources,
        modeling_limits,
    };
    if stored_id != package_projection_id(&projection) {
        return Err(PackageBridgeError::StaleProjectionId { kind: "package" });
    }
    Ok(projection)
}

fn decode_registry_projection_value(
    value: &ModelValue,
) -> Result<RegistryProjection, PackageBridgeError> {
    require_record(
        value,
        &["projection_id", "registry", "revision", "packages"],
        "registry projection",
    )?;
    let stored_id = semantic_id(field(value, "projection_id")?, "registry projection ID")?;
    let packages = list(field(value, "packages")?, "registry packages")?
        .iter()
        .map(decode_package_projection_value)
        .collect::<Result<Vec<_>, _>>()?;
    ensure_strict_order(
        &packages,
        |left, right| left.id >= right.id,
        "registry packages",
    )?;
    let projection = RegistryProjection {
        registry: registry_id_text(field(value, "registry")?, "registry id")?,
        revision: u64_value(field(value, "revision")?, "registry revision")?,
        packages,
    };
    validate_registry_relationships(&projection)?;
    if stored_id != registry_projection_id(&projection) {
        return Err(PackageBridgeError::StaleProjectionId { kind: "registry" });
    }
    Ok(projection)
}

fn validate_registry_relationships(
    registry: &RegistryProjection,
) -> Result<(), PackageBridgeError> {
    let package_count = u64::try_from(registry.packages.len())
        .map_err(|_| relationship("package count exceeds u64"))?;
    if registry.revision != package_count {
        return relationship_error(format!(
            "revision {} does not equal installed package count {package_count}",
            registry.revision
        ));
    }
    let packages = registry
        .packages
        .iter()
        .map(|package| (package.id.as_str(), package))
        .collect::<BTreeMap<_, _>>();
    let mut global_components = BTreeSet::new();
    let mut global_sorts = BTreeSet::new();
    for package in &registry.packages {
        for sort in &package.object_sorts {
            if !global_sorts.insert(sort.as_str()) {
                return relationship_error(format!("object sort `{sort}` is globally duplicated"));
            }
        }
        for component in &package.components {
            if !global_components.insert(component.key.as_str()) {
                return relationship_error(format!(
                    "component `{}` is globally duplicated",
                    component.key
                ));
            }
        }
        validate_package_relationships(package, &packages)?;
    }
    Ok(())
}

fn validate_package_relationships(
    package: &PackageProjection,
    packages: &BTreeMap<&str, &PackageProjection>,
) -> Result<(), PackageBridgeError> {
    let dependencies = package
        .dependencies
        .iter()
        .map(|(id, major, minor, patch)| (id.as_str(), (*major, *minor, *patch)))
        .collect::<BTreeMap<_, _>>();
    for (id, version) in &dependencies {
        let provider = packages
            .get(id)
            .ok_or_else(|| relationship(format!("dependency `{id}` is not installed")))?;
        if provider.version != *version {
            return relationship_error(format!(
                "dependency `{id}` requires {version:?}, installed {:?}",
                provider.version
            ));
        }
    }
    for (theory, provider, major, minor, patch) in &package.theory_dependencies {
        require_dependency_version(
            &dependencies,
            provider,
            (*major, *minor, *patch),
            "theory dependency",
        )?;
        let provider_package = packages
            .get(provider.as_str())
            .expect("ordinary dependency was validated");
        if !provider_package
            .models
            .iter()
            .any(|model| model.theory == *theory)
        {
            return relationship_error(format!(
                "provider `{provider}` does not project theory `{theory}`"
            ));
        }
    }
    for dependency in &package.model_dependencies {
        require_dependency_version(
            &dependencies,
            &dependency.provider,
            dependency.version,
            "model dependency",
        )?;
        let provider = packages
            .get(dependency.provider.as_str())
            .expect("ordinary dependency was validated");
        let model = provider
            .models
            .iter()
            .find(|model| model.theory == dependency.theory && model.model == dependency.model)
            .ok_or_else(|| {
                relationship(format!(
                    "provider `{}` lacks model `{}` in theory `{}`",
                    dependency.provider, dependency.model, dependency.theory
                ))
            })?;
        for capability in &dependency.required_capabilities {
            if !model
                .capabilities
                .iter()
                .any(|provided| provided == capability)
            {
                return relationship_error(format!(
                    "model `{}` lacks capability `{capability}`",
                    dependency.model
                ));
            }
        }
    }
    let mut visible_sorts = package
        .object_sorts
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    for dependency in dependencies.keys() {
        visible_sorts.extend(
            packages
                .get(dependency)
                .expect("dependency was validated")
                .object_sorts
                .iter()
                .map(String::as_str),
        );
    }
    for component in &package.components {
        for sort in [
            component.input_sort.as_deref(),
            component.output_sort.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            if !visible_sorts.contains(sort) {
                return relationship_error(format!(
                    "component `{}` references invisible sort `{sort}`",
                    component.key
                ));
            }
        }
    }
    Ok(())
}

fn require_dependency_version(
    dependencies: &BTreeMap<&str, (u64, u64, u64)>,
    provider: &str,
    version: (u64, u64, u64),
    kind: &str,
) -> Result<(), PackageBridgeError> {
    match dependencies.get(provider) {
        Some(actual) if *actual == version => Ok(()),
        Some(actual) => relationship_error(format!(
            "{kind} provider `{provider}` version {version:?} differs from ordinary dependency {actual:?}"
        )),
        None => relationship_error(format!(
            "{kind} provider `{provider}` is not an ordinary dependency"
        )),
    }
}

fn decode_package_dependency(
    value: &ModelValue,
) -> Result<(String, u64, u64, u64), PackageBridgeError> {
    require_record(value, &["id", "version"], "package dependency")?;
    let id = package_id_text(field(value, "id")?, "dependency id")?;
    let (major, minor, patch) = decode_version(field(value, "version")?)?;
    Ok((id, major, minor, patch))
}

fn decode_theory_dependency(
    value: &ModelValue,
) -> Result<(String, String, u64, u64, u64), PackageBridgeError> {
    require_record(
        value,
        &["theory", "provider", "version"],
        "theory dependency",
    )?;
    let theory = stable_key_text(field(value, "theory")?, "dependency theory")?;
    let provider = package_id_text(field(value, "provider")?, "theory provider")?;
    let (major, minor, patch) = decode_version(field(value, "version")?)?;
    Ok((theory, provider, major, minor, patch))
}

fn decode_source(
    value: &ModelValue,
) -> Result<(String, String, Option<String>), PackageBridgeError> {
    require_record(value, &["key", "citation", "locator"], "source projection")?;
    Ok((
        stable_key_text(field(value, "key")?, "source key")?,
        string(field(value, "citation")?, "source citation")?,
        optional_string(field(value, "locator")?, "source locator")?,
    ))
}

fn decode_modeling_limit(value: &ModelValue) -> Result<(String, String), PackageBridgeError> {
    require_record(value, &["key", "description"], "modeling limit projection")?;
    Ok((
        stable_key_text(field(value, "key")?, "modeling limit key")?,
        string(field(value, "description")?, "modeling limit description")?,
    ))
}

fn encode_version(version: (u64, u64, u64)) -> ModelValue {
    record([
        ("major", encode_u64(version.0)),
        ("minor", encode_u64(version.1)),
        ("patch", encode_u64(version.2)),
    ])
}

fn decode_version(value: &ModelValue) -> Result<(u64, u64, u64), PackageBridgeError> {
    require_record(value, &["major", "minor", "patch"], "package version")?;
    Ok((
        u64_value(field(value, "major")?, "major version")?,
        u64_value(field(value, "minor")?, "minor version")?,
        u64_value(field(value, "patch")?, "patch version")?,
    ))
}

fn package_projection_id(value: &PackageProjection) -> SemanticId {
    SemanticId::from_canonical_slice(PACKAGE_ID_DOMAIN, format!("{value:?}").as_bytes())
}

fn registry_projection_id(value: &RegistryProjection) -> SemanticId {
    SemanticId::from_canonical_slice(REGISTRY_ID_DOMAIN, format!("{value:?}").as_bytes())
}

fn component_kinds() -> [&'static str; 8] {
    [
        ComponentKind::Constructor.as_str(),
        ComponentKind::Notation.as_str(),
        ComponentKind::TypedTransform.as_str(),
        ComponentKind::Analysis.as_str(),
        ComponentKind::Constraint.as_str(),
        ComponentKind::Policy.as_str(),
        ComponentKind::Realizer.as_str(),
        ComponentKind::Diagnostic.as_str(),
    ]
}

fn record(fields: impl IntoIterator<Item = (&'static str, ModelValue)>) -> ModelValue {
    ModelValue::Map(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn encode_strings(values: &[String]) -> ModelValue {
    ModelValue::List(
        values
            .iter()
            .map(|value| ModelValue::Str(value.clone()))
            .collect(),
    )
}

fn encode_option_string(value: Option<&String>) -> ModelValue {
    value.map_or(ModelValue::Null, |value| ModelValue::Str(value.clone()))
}

fn encode_u64(value: u64) -> ModelValue {
    ModelValue::List(vec![
        ModelValue::Int(i64::from((value >> 32) as u32)),
        ModelValue::Int(i64::from(value as u32)),
    ])
}

fn require_record(
    value: &ModelValue,
    expected: &[&str],
    name: &str,
) -> Result<(), PackageBridgeError> {
    let ModelValue::Map(fields) = value else {
        return value_error(format!("{name} must be a record"));
    };
    if fields.len() != expected.len() || !expected.iter().all(|key| fields.contains_key(*key)) {
        return value_error(format!(
            "{name} must contain exactly {}",
            expected.join(", ")
        ));
    }
    Ok(())
}

fn field<'a>(value: &'a ModelValue, name: &str) -> Result<&'a ModelValue, PackageBridgeError> {
    let ModelValue::Map(fields) = value else {
        return value_error("field lookup requires a record".to_owned());
    };
    fields
        .get(name)
        .ok_or_else(|| PackageBridgeError::MalformedValue(format!("missing field `{name}`")))
}

fn string(value: &ModelValue, name: &str) -> Result<String, PackageBridgeError> {
    match value {
        ModelValue::Str(value) => Ok(value.clone()),
        _ => value_error(format!("{name} must be a string")),
    }
}

fn nonempty_string(value: &ModelValue, name: &str) -> Result<String, PackageBridgeError> {
    let value = string(value, name)?;
    if value.trim().is_empty() {
        return value_error(format!("{name} must not be empty"));
    }
    Ok(value)
}

fn list<'a>(value: &'a ModelValue, name: &str) -> Result<&'a [ModelValue], PackageBridgeError> {
    match value {
        ModelValue::List(values) => Ok(values),
        _ => value_error(format!("{name} must be a list")),
    }
}

fn u32_value(value: &ModelValue, name: &str) -> Result<u32, PackageBridgeError> {
    let ModelValue::Int(value) = value else {
        return value_error(format!("{name} word must be an integer"));
    };
    u32::try_from(*value).map_err(|_| {
        PackageBridgeError::MalformedValue(format!("{name} word is outside unsigned 32-bit range"))
    })
}

fn u64_value(value: &ModelValue, name: &str) -> Result<u64, PackageBridgeError> {
    let words = list(value, name)?;
    if words.len() != 2 {
        return value_error(format!("{name} must contain exactly two u32 words"));
    }
    let high = u32_value(&words[0], name)?;
    let low = u32_value(&words[1], name)?;
    Ok((u64::from(high) << 32) | u64::from(low))
}

fn semantic_id(value: &ModelValue, name: &str) -> Result<SemanticId, PackageBridgeError> {
    string(value, name)?
        .parse::<SemanticId>()
        .map_err(|error| PackageBridgeError::InvalidCarrier {
            kind: "SemanticId",
            message: error.to_string(),
        })
}

fn stable_key_text(value: &ModelValue, name: &str) -> Result<String, PackageBridgeError> {
    let value = string(value, name)?;
    StableKey::new(value.clone())
        .map(|_| value)
        .map_err(|error| PackageBridgeError::InvalidCarrier {
            kind: "StableKey",
            message: error.to_string(),
        })
}

fn package_id_text(value: &ModelValue, name: &str) -> Result<String, PackageBridgeError> {
    let value = string(value, name)?;
    PackageId::new(value.clone())
        .map(|_| value)
        .map_err(|error| PackageBridgeError::InvalidCarrier {
            kind: "PackageId",
            message: error.to_string(),
        })
}

fn registry_id_text(value: &ModelValue, name: &str) -> Result<String, PackageBridgeError> {
    let value = string(value, name)?;
    RegistryId::new(value.clone())
        .map(|_| value)
        .map_err(|error| PackageBridgeError::InvalidCarrier {
            kind: "RegistryId",
            message: error.to_string(),
        })
}

fn optional_string(value: &ModelValue, name: &str) -> Result<Option<String>, PackageBridgeError> {
    match value {
        ModelValue::Null => Ok(None),
        ModelValue::Str(value) => Ok(Some(value.clone())),
        _ => value_error(format!("{name} must be null or a string")),
    }
}

fn optional_stable_key(
    value: &ModelValue,
    name: &str,
) -> Result<Option<String>, PackageBridgeError> {
    match value {
        ModelValue::Null => Ok(None),
        _ => stable_key_text(value, name).map(Some),
    }
}

fn stable_key_list(value: &ModelValue, name: &str) -> Result<Vec<String>, PackageBridgeError> {
    let values = list(value, name)?
        .iter()
        .map(|value| stable_key_text(value, name))
        .collect::<Result<Vec<_>, _>>()?;
    ensure_sorted_unique(&values, name)?;
    Ok(values)
}

fn stable_key_values(value: &ModelValue, name: &str) -> Result<Vec<String>, PackageBridgeError> {
    list(value, name)?
        .iter()
        .map(|value| stable_key_text(value, name))
        .collect()
}

fn ensure_sorted_unique<T: Ord>(values: &[T], name: &str) -> Result<(), PackageBridgeError> {
    if values.windows(2).any(|pair| pair[0] >= pair[1]) {
        return value_error(format!("{name} must be strictly sorted and unique"));
    }
    Ok(())
}

fn ensure_sorted<T: Ord>(values: &[T], name: &str) -> Result<(), PackageBridgeError> {
    if values.windows(2).any(|pair| pair[0] > pair[1]) {
        return value_error(format!("{name} must be sorted"));
    }
    Ok(())
}

fn ensure_strict_order<T>(
    values: &[T],
    out_of_order: impl Fn(&T, &T) -> bool,
    name: &str,
) -> Result<(), PackageBridgeError> {
    if values
        .windows(2)
        .any(|pair| out_of_order(&pair[0], &pair[1]))
    {
        return value_error(format!("{name} must be strictly sorted and unique"));
    }
    Ok(())
}

fn schema_error<T>(message: String) -> Result<T, PackageBridgeError> {
    Err(PackageBridgeError::MalformedSchema(message))
}

fn value_error<T>(message: String) -> Result<T, PackageBridgeError> {
    Err(PackageBridgeError::MalformedValue(message))
}

fn relationship(message: impl Into<String>) -> PackageBridgeError {
    PackageBridgeError::InvalidRelationship(message.into())
}

fn relationship_error<T>(message: impl Into<String>) -> Result<T, PackageBridgeError> {
    Err(relationship(message))
}
