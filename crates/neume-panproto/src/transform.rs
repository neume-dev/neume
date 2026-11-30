//! Panproto schema and strict codecs for typed transformation carriers.

use neume_cat::registration::StableKey;
use neume_stoch::{SeedLabel, SeedPath};
use neume_structure::{ContextId, EntityId, ModelId, ModelRef, TheoryId};
use neume_transform::{
    CategoryArrowDeclaration, FocusLawCertificate, FocusName, FocusRegistration,
    IterationDeclaration, IterationLawName, StochasticBinding, TransformClass, TransformExpression,
    TransformName, TransformProfile, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm, TransformTraceStep,
};
use panproto_gat::ModelValue;
use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

use crate::context::{
    ContextBridgeError, decode_package_value, decode_requirements_value, encode_model_requirements,
    encode_package_ref,
};
use crate::diagram::{
    DiagramBridgeError, decode_extension_payload_value, encode_extension_payload,
};
use crate::identity::{IdentityBridgeError, decode_identity_value, encode_identity};

const PROTOCOL_NAME: &str = "neume.transform.v1";
const SCHEMA_THEORY: &str = "ThNeumeTransform";
const INSTANCE_THEORY: &str = "ThNeumeTransformInstance";

const ENTRIES: &[&str] = &[
    "transform_sort_ref",
    "transform_sort",
    "transform_class",
    "transform_profile",
    "transform_signature",
    "stochastic_binding",
    "transform_expression",
    "transform_term",
    "transform_trace_step",
];

const VERTICES: &[(&str, &str)] = &[
    ("transform_sort_ref", "record"),
    ("transform_sort_ref.package", "record"),
    ("transform_sort_ref.theory_id", "identity"),
    ("transform_sort_ref.model_id", "identity"),
    ("transform_sort_ref.local_name", "string"),
    ("transform_sort", "sum"),
    ("sort.atom", "record"),
    ("sort.tensor", "list"),
    ("sort.focused", "record"),
    ("sort.focused.name", "string"),
    ("sort.focused.inner", "sum"),
    ("sort.focused.complement", "sum"),
    ("transform_class", "enum"),
    ("transform_profile", "list"),
    ("transform_signature", "record"),
    ("transform_signature.source", "sum"),
    ("transform_signature.target", "sum"),
    ("transform_signature.profile", "list"),
    ("transform_signature.context_requirements", "record"),
    ("transform_signature.category_registration", "optional"),
    ("stochastic_binding", "record"),
    ("stochastic_binding.root", "u64"),
    ("stochastic_binding.labels", "list"),
    ("seed_label", "sum"),
    ("seed_label.name", "string"),
    ("seed_label.index", "u64"),
    ("transform_expression", "sum"),
    ("expression.identity", "record"),
    ("expression.primitive", "record"),
    ("expression.primitive.operation", "string"),
    ("expression.primitive.arguments", "record"),
    ("expression.primitive.stochastic", "optional"),
    ("expression.sequential", "list"),
    ("expression.parallel", "list"),
    ("expression.focus", "record"),
    ("expression.focus.registration", "record"),
    ("focus_registration.name", "string"),
    ("focus_registration.registry_model", "string"),
    ("focus_registration.focus_sort", "sum"),
    ("focus_registration.complement", "sum"),
    ("focus_registration.certificate", "record"),
    ("focus_registration.certificate.subjects", "u64"),
    ("focus_registration.certificate.replacements", "u64"),
    ("focus_registration.certificate.assertions", "u64"),
    ("expression.focus.term", "record"),
    ("expression.substitution", "record"),
    ("expression.substitution.target", "identity"),
    ("expression.substitution.replacement", "record"),
    ("expression.choice", "record"),
    ("expression.choice.alternatives", "list"),
    ("expression.choice.selected", "u64"),
    ("expression.iteration", "record"),
    ("expression.iteration.term", "record"),
    ("expression.iteration.count", "u64"),
    ("expression.iteration.declaration", "record"),
    ("iteration_declaration.name", "string"),
    ("iteration_declaration.registry_model", "string"),
    ("iteration_declaration.identity", "string"),
    ("iteration_declaration.combine", "string"),
    ("transform_term", "record"),
    ("transform_term.signature", "record"),
    ("transform_term.expression", "sum"),
    ("transform_trace_step", "record"),
    ("transform_trace_step.id", "identity"),
    ("identity", "identity"),
    ("transform_trace_step.request_id", "identity"),
    ("transform_trace_step.context_id", "identity"),
    ("transform_trace_step.term", "record"),
    ("transform_trace_step.input_entities", "list"),
    ("transform_trace_step.output_entities", "list"),
    ("transform_trace_step.package", "record"),
    ("transform_trace_step.evidence", "record"),
];

const EDGES: &[(&str, &str, &str, &str)] = &[
    (
        "transform_sort_ref",
        "transform_sort_ref.package",
        "prop",
        "package",
    ),
    (
        "transform_sort_ref",
        "transform_sort_ref.theory_id",
        "prop",
        "theory_id",
    ),
    (
        "transform_sort_ref",
        "transform_sort_ref.model_id",
        "prop",
        "model_id",
    ),
    (
        "transform_sort_ref",
        "transform_sort_ref.local_name",
        "prop",
        "local_name",
    ),
    ("transform_sort", "sort.atom", "variant", "atom"),
    ("transform_sort", "sort.tensor", "variant", "tensor"),
    ("transform_sort", "sort.focused", "variant", "focused"),
    ("sort.atom", "transform_sort_ref", "type", "reference"),
    ("sort.tensor", "transform_sort", "item", "sort"),
    ("sort.focused", "sort.focused.name", "prop", "name"),
    ("sort.focused", "sort.focused.inner", "prop", "inner"),
    ("sort.focused.inner", "transform_sort", "type", "sort"),
    (
        "sort.focused",
        "sort.focused.complement",
        "prop",
        "complement",
    ),
    ("sort.focused.complement", "transform_sort", "type", "sort"),
    ("transform_profile", "transform_class", "item", "class"),
    (
        "transform_signature",
        "transform_signature.source",
        "prop",
        "source",
    ),
    (
        "transform_signature.source",
        "transform_sort",
        "type",
        "sort",
    ),
    (
        "transform_signature",
        "transform_signature.target",
        "prop",
        "target",
    ),
    (
        "transform_signature.target",
        "transform_sort",
        "type",
        "sort",
    ),
    (
        "transform_signature",
        "transform_signature.profile",
        "prop",
        "profile",
    ),
    (
        "transform_signature.profile",
        "transform_profile",
        "type",
        "profile",
    ),
    (
        "transform_signature",
        "transform_signature.context_requirements",
        "prop",
        "context_requirements",
    ),
    (
        "transform_signature",
        "transform_signature.category_registration",
        "prop",
        "category_registration",
    ),
    (
        "stochastic_binding",
        "stochastic_binding.root",
        "prop",
        "root",
    ),
    (
        "stochastic_binding",
        "stochastic_binding.labels",
        "prop",
        "labels",
    ),
    ("stochastic_binding.labels", "seed_label", "item", "label"),
    ("seed_label", "seed_label.name", "variant", "name"),
    ("seed_label", "seed_label.index", "variant", "index"),
    (
        "transform_expression",
        "expression.identity",
        "variant",
        "identity",
    ),
    (
        "transform_expression",
        "expression.primitive",
        "variant",
        "primitive",
    ),
    (
        "transform_expression",
        "expression.sequential",
        "variant",
        "sequential",
    ),
    (
        "transform_expression",
        "expression.parallel",
        "variant",
        "parallel",
    ),
    (
        "transform_expression",
        "expression.focus",
        "variant",
        "focus",
    ),
    (
        "transform_expression",
        "expression.substitution",
        "variant",
        "substitution",
    ),
    (
        "transform_expression",
        "expression.choice",
        "variant",
        "choice",
    ),
    (
        "transform_expression",
        "expression.iteration",
        "variant",
        "iteration",
    ),
    (
        "expression.primitive",
        "expression.primitive.operation",
        "prop",
        "operation",
    ),
    (
        "expression.primitive",
        "expression.primitive.arguments",
        "prop",
        "arguments",
    ),
    (
        "expression.primitive",
        "expression.primitive.stochastic",
        "prop",
        "stochastic",
    ),
    ("expression.sequential", "transform_term", "item", "term"),
    ("expression.parallel", "transform_term", "item", "term"),
    (
        "expression.focus",
        "expression.focus.registration",
        "prop",
        "registration",
    ),
    (
        "expression.focus.registration",
        "focus_registration.name",
        "prop",
        "name",
    ),
    (
        "expression.focus.registration",
        "focus_registration.registry_model",
        "prop",
        "registry_model",
    ),
    (
        "expression.focus.registration",
        "focus_registration.focus_sort",
        "prop",
        "focus_sort",
    ),
    (
        "focus_registration.focus_sort",
        "transform_sort",
        "type",
        "sort",
    ),
    (
        "expression.focus.registration",
        "focus_registration.complement",
        "prop",
        "complement",
    ),
    (
        "focus_registration.complement",
        "transform_sort",
        "type",
        "sort",
    ),
    (
        "expression.focus.registration",
        "focus_registration.certificate",
        "prop",
        "certificate",
    ),
    (
        "focus_registration.certificate",
        "focus_registration.certificate.subjects",
        "prop",
        "subjects",
    ),
    (
        "focus_registration.certificate",
        "focus_registration.certificate.replacements",
        "prop",
        "replacements",
    ),
    (
        "focus_registration.certificate",
        "focus_registration.certificate.assertions",
        "prop",
        "assertions",
    ),
    ("expression.focus", "expression.focus.term", "prop", "term"),
    ("expression.focus.term", "transform_term", "type", "term"),
    (
        "expression.substitution",
        "expression.substitution.target",
        "prop",
        "target",
    ),
    (
        "expression.substitution",
        "expression.substitution.replacement",
        "prop",
        "replacement",
    ),
    (
        "expression.choice",
        "expression.choice.alternatives",
        "prop",
        "alternatives",
    ),
    (
        "expression.choice.alternatives",
        "transform_term",
        "item",
        "term",
    ),
    (
        "expression.choice",
        "expression.choice.selected",
        "prop",
        "selected",
    ),
    (
        "expression.iteration",
        "expression.iteration.term",
        "prop",
        "term",
    ),
    (
        "expression.iteration.term",
        "transform_term",
        "type",
        "term",
    ),
    (
        "expression.iteration",
        "expression.iteration.count",
        "prop",
        "count",
    ),
    (
        "expression.iteration",
        "expression.iteration.declaration",
        "prop",
        "declaration",
    ),
    (
        "expression.iteration.declaration",
        "iteration_declaration.name",
        "prop",
        "name",
    ),
    (
        "expression.iteration.declaration",
        "iteration_declaration.registry_model",
        "prop",
        "registry_model",
    ),
    (
        "expression.iteration.declaration",
        "iteration_declaration.identity",
        "prop",
        "identity",
    ),
    (
        "expression.iteration.declaration",
        "iteration_declaration.combine",
        "prop",
        "combine",
    ),
    (
        "transform_term",
        "transform_term.signature",
        "prop",
        "signature",
    ),
    (
        "transform_term.signature",
        "transform_signature",
        "type",
        "signature",
    ),
    (
        "transform_term",
        "transform_term.expression",
        "prop",
        "expression",
    ),
    (
        "transform_term.expression",
        "transform_expression",
        "type",
        "expression",
    ),
    (
        "transform_trace_step",
        "transform_trace_step.id",
        "prop",
        "id",
    ),
    (
        "transform_trace_step",
        "transform_trace_step.request_id",
        "prop",
        "request_id",
    ),
    (
        "transform_trace_step",
        "transform_trace_step.context_id",
        "prop",
        "context_id",
    ),
    (
        "transform_trace_step",
        "transform_trace_step.term",
        "prop",
        "term",
    ),
    (
        "transform_trace_step",
        "transform_trace_step.input_entities",
        "prop",
        "input_entities",
    ),
    (
        "transform_trace_step.input_entities",
        "identity",
        "item",
        "entity_id",
    ),
    (
        "transform_trace_step",
        "transform_trace_step.output_entities",
        "prop",
        "output_entities",
    ),
    (
        "transform_trace_step.output_entities",
        "identity",
        "item",
        "entity_id",
    ),
    (
        "transform_trace_step",
        "transform_trace_step.package",
        "prop",
        "package",
    ),
    (
        "transform_trace_step",
        "transform_trace_step.evidence",
        "prop",
        "evidence",
    ),
];

/// Transform schema or wire-codec diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TransformBridgeError {
    /// Schema differs from the canonical transform schema.
    #[error("malformed transform schema: {0}")]
    MalformedSchema(String),
    /// Value has the wrong exact structural shape.
    #[error("malformed transform value: {0}")]
    MalformedValue(String),
    /// Nested identity failed strict decoding.
    #[error(transparent)]
    Identity(#[from] IdentityBridgeError),
    /// Nested context value failed strict decoding.
    #[error(transparent)]
    Context(#[from] ContextBridgeError),
    /// Nested extension payload failed strict decoding.
    #[error(transparent)]
    Diagram(#[from] DiagramBridgeError),
    /// Native constructor rejected decoded fields.
    #[error("invalid decoded {kind}: {message}")]
    InvalidCarrier {
        /// Carrier family.
        kind: &'static str,
        /// Native diagnostic.
        message: String,
    },
    /// Resolver did not contain the qualified model.
    #[error("no ModelRef resolves theory {theory_id} and model {model_id}")]
    MissingModel {
        /// Theory identity.
        theory_id: TheoryId,
        /// Model identity.
        model_id: ModelId,
    },
    /// Stored identity differs from reconstructed content.
    #[error("stored {0} identity does not match reconstructed content")]
    IdentityMismatch(&'static str),
    /// Carrier currently lacks enough public native data for a faithful codec.
    #[error("{0} cannot yet be faithfully reconstructed through the public carrier API")]
    UnsupportedCarrier(&'static str),
}

/// Panproto protocol for typed transformation declarations and traces.
#[must_use]
pub fn transform_protocol() -> Protocol {
    Protocol {
        name: PROTOCOL_NAME.to_owned(),
        schema_theory: SCHEMA_THEORY.to_owned(),
        instance_theory: INSTANCE_THEORY.to_owned(),
        ..Protocol::default()
    }
}

/// Build the complete structural transform schema.
pub fn transform_schema() -> Result<Schema, SchemaError> {
    let mut builder = SchemaBuilder::new(&transform_protocol());
    for entry in ENTRIES {
        builder = builder.entry(entry);
    }
    for (id, kind) in VERTICES {
        builder = builder.vertex(id, kind, None)?;
    }
    for (source, target, kind, name) in EDGES {
        builder = builder.edge(source, target, kind, Some(name))?;
    }
    builder.build()
}

/// Validate exact protocol, vertices, edges, entries, and adjacency indices.
pub fn validate_transform_schema(schema: &Schema) -> Result<(), TransformBridgeError> {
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
        return Err(TransformBridgeError::MalformedSchema(
            "protocol, entry, vertex, or edge count changed".to_owned(),
        ));
    }
    for (id, kind) in VERTICES {
        let Some(vertex) = schema.vertices.get(*id) else {
            return Err(TransformBridgeError::MalformedSchema(format!(
                "missing vertex `{id}`"
            )));
        };
        if vertex.id.as_ref() != *id || vertex.kind.as_ref() != *kind || vertex.nsid.is_some() {
            return Err(TransformBridgeError::MalformedSchema(format!(
                "vertex `{id}` changed"
            )));
        }
    }
    for (source, target, kind, name) in EDGES {
        if !schema.edges.keys().any(|edge| {
            edge.src.as_ref() == *source
                && edge.tgt.as_ref() == *target
                && edge.kind.as_ref() == *kind
                && edge.name.as_ref().map(AsRef::as_ref) == Some(*name)
        }) {
            return Err(TransformBridgeError::MalformedSchema(format!(
                "missing `{source}` -{kind}:{name}-> `{target}`"
            )));
        }
    }
    let canonical = transform_schema()
        .map_err(|error| TransformBridgeError::MalformedSchema(error.to_string()))?;
    if schema.outgoing != canonical.outgoing
        || schema.incoming != canonical.incoming
        || schema.between != canonical.between
    {
        return Err(TransformBridgeError::MalformedSchema(
            "adjacency indices changed".to_owned(),
        ));
    }
    Ok(())
}

/// Strict transform codec with explicit qualified-model resolution.
#[derive(Clone, Copy, Debug)]
pub struct TransformCodec<'a> {
    schema: &'a Schema,
    models: &'a [ModelRef],
}

impl<'a> TransformCodec<'a> {
    /// Validate a schema and bind the model references used by qualified sorts.
    pub fn new(schema: &'a Schema, models: &'a [ModelRef]) -> Result<Self, TransformBridgeError> {
        validate_transform_schema(schema)?;
        Ok(Self { schema, models })
    }

    /// Return the validated schema.
    #[must_use]
    pub const fn schema(self) -> &'a Schema {
        self.schema
    }

    /// Decode a structurally typed sort.
    pub fn decode_sort(self, value: &ModelValue) -> Result<TransformSort, TransformBridgeError> {
        sort_value(value, self.models)
    }

    /// Identity-preserving round trip for the currently reconstructable term variants.
    pub fn round_trip_term(
        self,
        term: &TransformTerm,
    ) -> Result<TransformTerm, TransformBridgeError> {
        self.decode_term(&encode_transform_term(term)?)
    }

    /// Decode a transform term through native validating constructors.
    pub fn decode_term(self, value: &ModelValue) -> Result<TransformTerm, TransformBridgeError> {
        term_value(value, self.models)
    }

    /// Decode a tamper-evident transform trace.
    pub fn decode_trace(
        self,
        value: &ModelValue,
    ) -> Result<TransformTraceStep, TransformBridgeError> {
        trace_value(value, self.models)
    }
}

/// Encode a structurally typed sort.
#[must_use]
pub fn encode_transform_sort(sort: &TransformSort) -> ModelValue {
    match sort {
        TransformSort::Atom(reference) => tagged("atom", encode_sort_ref(reference)),
        TransformSort::Tensor(items) => tagged(
            "tensor",
            ModelValue::List(items.iter().map(encode_transform_sort).collect()),
        ),
        TransformSort::Focused {
            focus,
            inner,
            complement,
        } => tagged(
            "focused",
            record([
                ("name", ModelValue::Str(focus.as_str().to_owned())),
                ("inner", encode_transform_sort(inner)),
                ("complement", encode_transform_sort(complement)),
            ]),
        ),
    }
}

/// Decode a sort under an explicit set of model references.
pub fn decode_transform_sort(
    schema: &Schema,
    models: &[ModelRef],
    value: &ModelValue,
) -> Result<TransformSort, TransformBridgeError> {
    TransformCodec::new(schema, models)?.decode_sort(value)
}

/// Encode one transform signature, including any category registration key.
pub fn encode_transform_signature(
    signature: &TransformSignature,
) -> Result<ModelValue, TransformBridgeError> {
    Ok(record([
        ("source", encode_transform_sort(signature.source())),
        ("target", encode_transform_sort(signature.target())),
        ("profile", encode_profile(signature.profile())),
        (
            "context_requirements",
            encode_model_requirements(signature.context_requirements()),
        ),
        (
            "category_registration",
            signature
                .category_arrow()
                .map_or(ModelValue::Null, |arrow| {
                    ModelValue::Str(arrow.certified_model().as_str().to_owned())
                }),
        ),
    ]))
}

/// Encode a transform term without opaque fallback.
pub fn encode_transform_term(term: &TransformTerm) -> Result<ModelValue, TransformBridgeError> {
    Ok(record([
        ("signature", encode_transform_signature(term.signature())?),
        ("expression", encode_expression(term.expression())?),
    ]))
}

/// Decode a term using qualified model resolution.
pub fn decode_transform_term(
    schema: &Schema,
    models: &[ModelRef],
    value: &ModelValue,
) -> Result<TransformTerm, TransformBridgeError> {
    TransformCodec::new(schema, models)?.decode_term(value)
}

/// Encode a tamper-evident transform trace.
pub fn encode_transform_trace_step(
    trace: &TransformTraceStep,
) -> Result<ModelValue, TransformBridgeError> {
    Ok(record([
        ("id", encode_identity(trace.id())),
        ("request_id", encode_identity(trace.request_id())),
        ("context_id", encode_identity(trace.context_id())),
        ("term", encode_transform_term(trace.term())?),
        (
            "input_entities",
            ModelValue::List(
                trace
                    .input_entities()
                    .iter()
                    .copied()
                    .map(encode_identity)
                    .collect(),
            ),
        ),
        (
            "output_entities",
            ModelValue::List(
                trace
                    .output_entities()
                    .iter()
                    .copied()
                    .map(encode_identity)
                    .collect(),
            ),
        ),
        ("package", encode_package_ref(trace.package())),
        ("evidence", encode_extension_payload(trace.evidence())),
    ]))
}

fn encode_sort_ref(reference: &TransformSortRef) -> ModelValue {
    record([
        ("package", encode_package_ref(reference.package())),
        ("theory_id", encode_identity(reference.theory_id())),
        ("model_id", encode_identity(reference.model_id())),
        (
            "local_name",
            ModelValue::Str(reference.local_name().as_str().to_owned()),
        ),
    ])
}

fn encode_profile(profile: &TransformProfile) -> ModelValue {
    ModelValue::List(
        profile
            .iter()
            .map(|class| ModelValue::Str(class_name(class).to_owned()))
            .collect(),
    )
}

fn encode_binding(binding: &StochasticBinding) -> ModelValue {
    record([
        ("root", encode_u64(binding.seed_path().root_seed())),
        (
            "labels",
            ModelValue::List(
                binding
                    .seed_path()
                    .labels()
                    .iter()
                    .map(|label| match label {
                        SeedLabel::Name(name) => tagged("name", ModelValue::Str(name.clone())),
                        SeedLabel::Index(index) => tagged("index", encode_u64(*index)),
                    })
                    .collect(),
            ),
        ),
    ])
}

fn encode_focus_registration(registration: &FocusRegistration) -> ModelValue {
    record([
        (
            "name",
            ModelValue::Str(registration.name().as_str().to_owned()),
        ),
        (
            "registry_model",
            ModelValue::Str(registration.registry_model_key().as_str().to_owned()),
        ),
        (
            "focus_sort",
            encode_transform_sort(registration.focus_sort()),
        ),
        (
            "complement",
            encode_transform_sort(registration.complement()),
        ),
        (
            "certificate",
            record([
                (
                    "subjects",
                    encode_u64(registration.certificate().checked_subjects()),
                ),
                (
                    "replacements",
                    encode_u64(registration.certificate().checked_replacements()),
                ),
                (
                    "assertions",
                    encode_u64(registration.certificate().checked_assertions()),
                ),
            ]),
        ),
    ])
}

fn encode_iteration_declaration(declaration: &IterationDeclaration) -> ModelValue {
    record([
        (
            "name",
            ModelValue::Str(declaration.name().as_str().to_owned()),
        ),
        (
            "registry_model",
            ModelValue::Str(declaration.registry_model_key().as_str().to_owned()),
        ),
        (
            "identity",
            ModelValue::Str(declaration.identity().as_str().to_owned()),
        ),
        (
            "combine",
            ModelValue::Str(declaration.combine().as_str().to_owned()),
        ),
    ])
}

fn encode_expression(expression: &TransformExpression) -> Result<ModelValue, TransformBridgeError> {
    match expression {
        TransformExpression::Identity => Ok(tagged("identity", record([]))),
        TransformExpression::Primitive {
            operation,
            arguments,
            stochastic,
        } => Ok(tagged(
            "primitive",
            record([
                ("operation", ModelValue::Str(operation.as_str().to_owned())),
                ("arguments", encode_extension_payload(arguments)),
                (
                    "stochastic",
                    stochastic.as_ref().map_or(ModelValue::Null, encode_binding),
                ),
            ]),
        )),
        TransformExpression::Sequential(terms) => Ok(tagged(
            "sequential",
            ModelValue::List(
                terms
                    .iter()
                    .map(encode_transform_term)
                    .collect::<Result<_, _>>()?,
            ),
        )),
        TransformExpression::Parallel(terms) => Ok(tagged(
            "parallel",
            ModelValue::List(
                terms
                    .iter()
                    .map(encode_transform_term)
                    .collect::<Result<_, _>>()?,
            ),
        )),
        TransformExpression::Focus { focus, term } => Ok(tagged(
            "focus",
            record([
                ("registration", encode_focus_registration(focus)),
                ("term", encode_transform_term(term)?),
            ]),
        )),
        TransformExpression::Substitution {
            target,
            replacement,
        } => Ok(tagged(
            "substitution",
            record([
                ("target", encode_identity(*target)),
                ("replacement", encode_extension_payload(replacement)),
            ]),
        )),
        TransformExpression::Choice {
            alternatives,
            selected,
        } => Ok(tagged(
            "choice",
            record([
                (
                    "alternatives",
                    ModelValue::List(
                        alternatives
                            .iter()
                            .map(encode_transform_term)
                            .collect::<Result<_, _>>()?,
                    ),
                ),
                (
                    "selected",
                    encode_u64(u64::try_from(*selected).map_err(|_| {
                        TransformBridgeError::MalformedValue("choice index exceeds u64".to_owned())
                    })?),
                ),
            ]),
        )),
        TransformExpression::Iteration { term, count, law } => Ok(tagged(
            "iteration",
            record([
                ("term", encode_transform_term(term)?),
                ("count", encode_u64(*count)),
                ("declaration", encode_iteration_declaration(law)),
            ]),
        )),
    }
}

fn sort_value(
    value: &ModelValue,
    models: &[ModelRef],
) -> Result<TransformSort, TransformBridgeError> {
    let (kind, payload) = tagged_value(value, "transform sort")?;
    match kind.as_str() {
        "atom" => sort_ref_value(payload, models).map(TransformSort::atom),
        "tensor" => Ok(TransformSort::Tensor(
            list(payload, "tensor sort")?
                .iter()
                .map(|value| sort_value(value, models))
                .collect::<Result<_, _>>()?,
        )),
        "focused" => {
            require_record(payload, &["name", "inner", "complement"], "focused sort")?;
            Ok(TransformSort::Focused {
                focus: carrier(
                    "focus name",
                    neume_transform::FocusName::new(string(field(payload, "name")?, "focus name")?),
                )?,
                inner: Box::new(sort_value(field(payload, "inner")?, models)?),
                complement: Box::new(sort_value(field(payload, "complement")?, models)?),
            })
        }
        other => value_error(format!("unknown transform sort variant `{other}`")),
    }
}

fn sort_ref_value(
    value: &ModelValue,
    models: &[ModelRef],
) -> Result<TransformSortRef, TransformBridgeError> {
    require_record(
        value,
        &["package", "theory_id", "model_id", "local_name"],
        "transform sort reference",
    )?;
    let package = decode_package_value(field(value, "package")?)?;
    let theory_id = decode_identity_value(field(value, "theory_id")?)?;
    let model_id = decode_identity_value(field(value, "model_id")?)?;
    let model = models
        .iter()
        .find(|model| model.theory_id() == theory_id && model.id() == model_id)
        .ok_or(TransformBridgeError::MissingModel {
            theory_id,
            model_id,
        })?;
    let local_name = carrier(
        "transform sort name",
        TransformSortName::new(string(field(value, "local_name")?, "local name")?),
    )?;
    Ok(TransformSortRef::new(package, model, local_name))
}

fn profile_value(value: &ModelValue) -> Result<TransformProfile, TransformBridgeError> {
    carrier(
        "transform profile",
        TransformProfile::new(
            list(value, "transform profile")?
                .iter()
                .map(class_value)
                .collect::<Result<Vec<_>, _>>()?,
        ),
    )
}

fn signature_value(
    value: &ModelValue,
    models: &[ModelRef],
) -> Result<TransformSignature, TransformBridgeError> {
    require_record(
        value,
        &[
            "source",
            "target",
            "profile",
            "context_requirements",
            "category_registration",
        ],
        "transform signature",
    )?;
    let source = sort_value(field(value, "source")?, models)?;
    let target = sort_value(field(value, "target")?, models)?;
    let profile = profile_value(field(value, "profile")?)?;
    let first = profile
        .iter()
        .next()
        .ok_or_else(|| TransformBridgeError::MalformedValue("empty profile".to_owned()))?;
    let mut signature = TransformSignature::new(source, target, first)
        .with_profile(profile)
        .with_context_requirements(decode_requirements_value(field(
            value,
            "context_requirements",
        )?)?);
    if let value @ ModelValue::Str(_) = field(value, "category_registration")? {
        signature = signature.with_category_arrow(CategoryArrowDeclaration::from_registry_key(
            stable_key(value, "category registry key")?,
        ));
    } else if !matches!(field(value, "category_registration")?, ModelValue::Null) {
        return value_error("category registration must be null or a stable key".to_owned());
    }
    Ok(signature)
}

fn binding_value(value: &ModelValue) -> Result<StochasticBinding, TransformBridgeError> {
    require_record(value, &["root", "labels"], "stochastic binding")?;
    let mut path = SeedPath::root(u64_value(field(value, "root")?, "seed root")?);
    for label in list(field(value, "labels")?, "seed labels")? {
        let (kind, payload) = tagged_value(label, "seed label")?;
        path = path.child(match kind.as_str() {
            "name" => SeedLabel::Name(string(payload, "seed name")?),
            "index" => SeedLabel::Index(u64_value(payload, "seed index")?),
            other => return value_error(format!("unknown seed label `{other}`")),
        });
    }
    Ok(StochasticBinding::new(path))
}

fn focus_registration_value(
    value: &ModelValue,
    models: &[ModelRef],
) -> Result<FocusRegistration, TransformBridgeError> {
    require_record(
        value,
        &[
            "name",
            "registry_model",
            "focus_sort",
            "complement",
            "certificate",
        ],
        "focus registration",
    )?;
    require_record(
        field(value, "certificate")?,
        &["subjects", "replacements", "assertions"],
        "focus law certificate",
    )?;
    carrier(
        "focus registration",
        FocusRegistration::from_certified_parts(
            carrier(
                "focus name",
                FocusName::new(string(field(value, "name")?, "focus name")?),
            )?,
            stable_key(field(value, "registry_model")?, "focus registry model")?,
            sort_value(field(value, "focus_sort")?, models)?,
            sort_value(field(value, "complement")?, models)?,
            carrier(
                "focus law certificate",
                FocusLawCertificate::from_counts(
                    u64_value(
                        field(field(value, "certificate")?, "subjects")?,
                        "focus certificate subjects",
                    )?,
                    u64_value(
                        field(field(value, "certificate")?, "replacements")?,
                        "focus certificate replacements",
                    )?,
                    u64_value(
                        field(field(value, "certificate")?, "assertions")?,
                        "focus certificate assertions",
                    )?,
                ),
            )?,
        ),
    )
}

fn iteration_declaration_value(
    value: &ModelValue,
) -> Result<IterationDeclaration, TransformBridgeError> {
    require_record(
        value,
        &["name", "registry_model", "identity", "combine"],
        "iteration declaration",
    )?;
    Ok(IterationDeclaration::new(
        carrier(
            "iteration law name",
            IterationLawName::new(string(field(value, "name")?, "iteration name")?),
        )?,
        stable_key(field(value, "registry_model")?, "iteration registry model")?,
        carrier(
            "iteration identity",
            TransformName::new(string(field(value, "identity")?, "iteration identity")?),
        )?,
        carrier(
            "iteration combine",
            TransformName::new(string(field(value, "combine")?, "iteration combine")?),
        )?,
    ))
}

fn term_value(
    value: &ModelValue,
    models: &[ModelRef],
) -> Result<TransformTerm, TransformBridgeError> {
    require_record(value, &["signature", "expression"], "transform term")?;
    let signature = signature_value(field(value, "signature")?, models)?;
    let (kind, payload) = tagged_value(field(value, "expression")?, "transform expression")?;
    match kind.as_str() {
        "identity" => {
            require_record(payload, &[], "identity expression")?;
            let term = TransformTerm::identity(signature.source().clone());
            if term.signature() == &signature {
                Ok(term)
            } else {
                Err(TransformBridgeError::InvalidCarrier {
                    kind: "identity",
                    message: "signature is not the canonical identity signature".to_owned(),
                })
            }
        }
        "primitive" => {
            require_record(
                payload,
                &["operation", "arguments", "stochastic"],
                "primitive expression",
            )?;
            let stochastic = match field(payload, "stochastic")? {
                ModelValue::Null => None,
                value => Some(binding_value(value)?),
            };
            carrier(
                "primitive transform",
                TransformTerm::primitive(
                    signature,
                    carrier(
                        "transform name",
                        TransformName::new(string(field(payload, "operation")?, "operation")?),
                    )?,
                    decode_extension_payload_value(field(payload, "arguments")?)?,
                    stochastic,
                ),
            )
        }
        "sequential" => carrier(
            "sequential transform",
            TransformTerm::sequential(signature, term_list(payload, models, "sequential")?),
        ),
        "parallel" => carrier(
            "parallel transform",
            TransformTerm::parallel(signature, term_list(payload, models, "parallel")?),
        ),
        "substitution" => {
            require_record(
                payload,
                &["target", "replacement"],
                "substitution expression",
            )?;
            carrier(
                "substitution transform",
                TransformTerm::substitution(
                    signature,
                    decode_identity_value(field(payload, "target")?)?,
                    decode_extension_payload_value(field(payload, "replacement")?)?,
                ),
            )
        }
        "choice" => {
            require_record(payload, &["alternatives", "selected"], "choice expression")?;
            let alternatives = term_list(
                field(payload, "alternatives")?,
                models,
                "choice alternatives",
            )?;
            let selected =
                usize::try_from(u64_value(field(payload, "selected")?, "choice selection")?)
                    .map_err(|_| {
                        TransformBridgeError::MalformedValue(
                            "choice selection exceeds usize".to_owned(),
                        )
                    })?;
            carrier(
                "choice transform",
                TransformTerm::choice(signature, alternatives, selected),
            )
        }
        "focus" => {
            require_record(payload, &["registration", "term"], "focus expression")?;
            carrier(
                "focus transform",
                TransformTerm::focus(
                    signature,
                    focus_registration_value(field(payload, "registration")?, models)?,
                    term_value(field(payload, "term")?, models)?,
                ),
            )
        }
        "iteration" => {
            require_record(
                payload,
                &["term", "count", "declaration"],
                "iteration expression",
            )?;
            carrier(
                "iteration transform",
                TransformTerm::iteration(
                    signature,
                    term_value(field(payload, "term")?, models)?,
                    u64_value(field(payload, "count")?, "iteration count")?,
                    iteration_declaration_value(field(payload, "declaration")?)?,
                ),
            )
        }
        other => value_error(format!("unknown transform expression `{other}`")),
    }
}

fn trace_value(
    value: &ModelValue,
    models: &[ModelRef],
) -> Result<TransformTraceStep, TransformBridgeError> {
    require_record(
        value,
        &[
            "id",
            "request_id",
            "context_id",
            "term",
            "input_entities",
            "output_entities",
            "package",
            "evidence",
        ],
        "transform trace step",
    )?;
    let stored_id = decode_identity_value(field(value, "id")?)?;
    let trace = carrier(
        "transform trace",
        TransformTraceStep::new(
            decode_identity_value(field(value, "request_id")?)?,
            decode_identity_value::<ContextId>(field(value, "context_id")?)?,
            term_value(field(value, "term")?, models)?,
            identity_list(field(value, "input_entities")?, "trace inputs")?,
            identity_list(field(value, "output_entities")?, "trace outputs")?,
            decode_package_value(field(value, "package")?)?,
            decode_extension_payload_value(field(value, "evidence")?)?,
        ),
    )?;
    if trace.id() != stored_id {
        return Err(TransformBridgeError::IdentityMismatch("transform trace"));
    }
    Ok(trace)
}

fn identity_list(value: &ModelValue, name: &str) -> Result<Vec<EntityId>, TransformBridgeError> {
    list(value, name)?
        .iter()
        .map(|value| decode_identity_value(value).map_err(TransformBridgeError::from))
        .collect()
}

fn term_list(
    value: &ModelValue,
    models: &[ModelRef],
    name: &str,
) -> Result<Vec<TransformTerm>, TransformBridgeError> {
    list(value, name)?
        .iter()
        .map(|value| term_value(value, models))
        .collect()
}

fn class_name(class: TransformClass) -> &'static str {
    match class {
        TransformClass::TotalDeterministicPure => "total_deterministic_pure",
        TransformClass::Partial => "partial",
        TransformClass::Relational => "relational",
        TransformClass::Optimizing => "optimizing",
        TransformClass::Stochastic => "stochastic",
        TransformClass::Interactive => "interactive",
        TransformClass::Continuous => "continuous",
    }
}

fn class_value(value: &ModelValue) -> Result<TransformClass, TransformBridgeError> {
    match string(value, "transform class")?.as_str() {
        "total_deterministic_pure" => Ok(TransformClass::TotalDeterministicPure),
        "partial" => Ok(TransformClass::Partial),
        "relational" => Ok(TransformClass::Relational),
        "optimizing" => Ok(TransformClass::Optimizing),
        "stochastic" => Ok(TransformClass::Stochastic),
        "interactive" => Ok(TransformClass::Interactive),
        "continuous" => Ok(TransformClass::Continuous),
        other => value_error(format!("unknown transform class `{other}`")),
    }
}

fn encode_u64(value: u64) -> ModelValue {
    ModelValue::List(vec![
        ModelValue::Int(i64::from((value >> 32) as u32)),
        ModelValue::Int(i64::from(value as u32)),
    ])
}

fn u64_value(value: &ModelValue, name: &str) -> Result<u64, TransformBridgeError> {
    let words = list(value, name)?;
    if words.len() != 2 {
        return value_error(format!("{name} must contain exactly two u32 words"));
    }
    let high = u32::try_from(integer(&words[0], name)?)
        .map_err(|_| TransformBridgeError::MalformedValue(format!("{name} high word invalid")))?;
    let low = u32::try_from(integer(&words[1], name)?)
        .map_err(|_| TransformBridgeError::MalformedValue(format!("{name} low word invalid")))?;
    Ok((u64::from(high) << 32) | u64::from(low))
}

fn record(fields: impl IntoIterator<Item = (&'static str, ModelValue)>) -> ModelValue {
    ModelValue::Map(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

fn tagged(kind: &str, value: ModelValue) -> ModelValue {
    record([("kind", ModelValue::Str(kind.to_owned())), ("value", value)])
}

fn tagged_value<'a>(
    value: &'a ModelValue,
    name: &str,
) -> Result<(String, &'a ModelValue), TransformBridgeError> {
    require_record(value, &["kind", "value"], name)?;
    Ok((string(field(value, "kind")?, name)?, field(value, "value")?))
}

fn require_record(
    value: &ModelValue,
    expected: &[&str],
    name: &str,
) -> Result<(), TransformBridgeError> {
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

fn field<'a>(value: &'a ModelValue, name: &str) -> Result<&'a ModelValue, TransformBridgeError> {
    let ModelValue::Map(fields) = value else {
        return value_error("field lookup requires a record".to_owned());
    };
    fields
        .get(name)
        .ok_or_else(|| TransformBridgeError::MalformedValue(format!("missing field `{name}`")))
}

fn string(value: &ModelValue, name: &str) -> Result<String, TransformBridgeError> {
    match value {
        ModelValue::Str(value) => Ok(value.clone()),
        _ => value_error(format!("{name} must be a string")),
    }
}

fn stable_key(value: &ModelValue, name: &str) -> Result<StableKey, TransformBridgeError> {
    carrier("stable registry key", StableKey::new(string(value, name)?))
}

fn integer(value: &ModelValue, name: &str) -> Result<i64, TransformBridgeError> {
    match value {
        ModelValue::Int(value) => Ok(*value),
        _ => value_error(format!("{name} must be an integer")),
    }
}

fn list<'a>(value: &'a ModelValue, name: &str) -> Result<&'a [ModelValue], TransformBridgeError> {
    match value {
        ModelValue::List(values) => Ok(values),
        _ => value_error(format!("{name} must be a list")),
    }
}

fn carrier<T, E: std::fmt::Display>(
    kind: &'static str,
    result: Result<T, E>,
) -> Result<T, TransformBridgeError> {
    result.map_err(|error| TransformBridgeError::InvalidCarrier {
        kind,
        message: error.to_string(),
    })
}

fn value_error<T>(message: String) -> Result<T, TransformBridgeError> {
    Err(TransformBridgeError::MalformedValue(message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::CanonicalBytes;
    use neume_structure::TransformStepId;
    use neume_structure::{
        DeterministicSeedPath, ExtensionPayload, ModelContextRequirements, MusicalContext,
        PackageRef, TemporalContext, TheoryRef,
    };

    fn model() -> ModelRef {
        let theory = TheoryRef::new("bridge.theory", "1").unwrap();
        ModelRef::new(
            &theory,
            "bridge.model",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap()
    }

    fn sort(model: &ModelRef, name: &str) -> TransformSort {
        TransformSort::atom(TransformSortRef::new(
            PackageRef::new("bridge.package", "1").unwrap(),
            model,
            TransformSortName::new(name).unwrap(),
        ))
    }

    fn primitive(model: &ModelRef) -> TransformTerm {
        TransformTerm::primitive(
            TransformSignature::new(
                sort(model, "abstract"),
                sort(model, "concrete"),
                TransformClass::TotalDeterministicPure,
            ),
            TransformName::new("realize").unwrap(),
            neume_structure::ExtensionPayload::new(),
            None,
        )
        .unwrap()
    }

    #[test]
    fn schema_and_term_round_trip_are_strict() {
        let schema = transform_schema().unwrap();
        validate_transform_schema(&schema).unwrap();
        let model = model();
        let models = [model.clone()];
        let codec = TransformCodec::new(&schema, &models).unwrap();
        let term = primitive(&model);
        assert_eq!(codec.round_trip_term(&term).unwrap(), term);

        let mut malformed = encode_transform_term(&term).unwrap();
        let ModelValue::Map(fields) = &mut malformed else {
            unreachable!()
        };
        fields.insert("extra".to_owned(), ModelValue::Null);
        assert!(matches!(
            codec.decode_term(&malformed),
            Err(TransformBridgeError::MalformedValue(_))
        ));
    }

    #[test]
    fn trace_round_trip_preserves_identity_and_rejects_tampering() {
        let schema = transform_schema().unwrap();
        let model = model();
        let models = [model.clone()];
        let codec = TransformCodec::new(&schema, &models).unwrap();
        let context = {
            let theory = TheoryRef::new("bridge.theory", "1").unwrap();
            MusicalContext::builder(
                theory,
                model,
                TemporalContext::Free,
                DeterministicSeedPath::root(1),
            )
            .build()
            .unwrap()
        };
        let request =
            neume_structure::RealizationId::from_parent(context.id(), &CanonicalBytes::new());
        let trace = TransformTraceStep::new(
            request,
            context.id(),
            primitive(&models[0]),
            [EntityId::from_canonical_slice(b"input")],
            [EntityId::from_canonical_slice(b"output")],
            PackageRef::new("bridge.package", "1").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();
        let encoded = encode_transform_trace_step(&trace).unwrap();
        assert_eq!(codec.decode_trace(&encoded).unwrap(), trace);

        let mut tampered = encoded;
        let ModelValue::Map(fields) = &mut tampered else {
            unreachable!()
        };
        fields.insert(
            "id".to_owned(),
            encode_identity(TransformStepId::from_canonical_slice(b"tampered")),
        );
        assert!(matches!(
            codec.decode_trace(&tampered),
            Err(TransformBridgeError::IdentityMismatch("transform trace"))
        ));

        let mut tampered_context = encode_transform_trace_step(&trace).unwrap();
        let ModelValue::Map(fields) = &mut tampered_context else {
            unreachable!()
        };
        fields.insert(
            "context_id".to_owned(),
            encode_identity(ContextId::from_parent(context.id(), &CanonicalBytes::new())),
        );
        assert!(matches!(
            codec.decode_trace(&tampered_context),
            Err(TransformBridgeError::IdentityMismatch("transform trace"))
        ));
    }

    #[test]
    fn unknown_models_and_unresolved_registration_variants_are_not_opaque() {
        let schema = transform_schema().unwrap();
        let model = model();
        let term = primitive(&model);
        let encoded = encode_transform_term(&term).unwrap();
        let empty = [];
        assert!(matches!(
            decode_transform_term(&schema, &empty, &encoded),
            Err(TransformBridgeError::MissingModel { .. })
        ));
    }

    #[test]
    fn focus_iteration_and_category_registry_structure_round_trip() {
        let schema = transform_schema().unwrap();
        let model = model();
        let models = [model.clone()];
        let codec = TransformCodec::new(&schema, &models).unwrap();
        let registry = StableKey::new("bridge.registry").unwrap();

        let focus = FocusRegistration::from_certified_parts(
            FocusName::new("voice").unwrap(),
            registry.clone(),
            sort(&model, "abstract"),
            sort(&model, "complement"),
            FocusLawCertificate::from_counts(2, 2, 14).unwrap(),
        )
        .unwrap();
        let base = TransformTerm::identity(focus.focus_sort().clone());
        let focused_signature = TransformSignature::new(
            TransformSort::focused(&focus),
            TransformSort::focused(&focus),
            TransformClass::TotalDeterministicPure,
        );
        let focused = TransformTerm::focus(focused_signature, focus, base).unwrap();
        assert_eq!(codec.round_trip_term(&focused).unwrap(), focused);

        let endomorphism = TransformTerm::primitive(
            TransformSignature::new(
                sort(&model, "cycle"),
                sort(&model, "cycle"),
                TransformClass::TotalDeterministicPure,
            )
            .with_category_arrow(CategoryArrowDeclaration::from_registry_key(
                registry.clone(),
            )),
            TransformName::new("rotate").unwrap(),
            ExtensionPayload::new(),
            None,
        )
        .unwrap();
        let iterated = TransformTerm::iteration(
            endomorphism.signature().clone(),
            endomorphism,
            3,
            IterationDeclaration::new(
                IterationLawName::new("monoid").unwrap(),
                registry,
                TransformName::new("identity").unwrap(),
                TransformName::new("compose").unwrap(),
            ),
        )
        .unwrap();
        assert_eq!(codec.round_trip_term(&iterated).unwrap(), iterated);
    }
}
