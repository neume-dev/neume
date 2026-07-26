//! Panproto schema and strict codecs for realization policy and correspondence carriers.

use neume_realize::{
    AssignmentRole, ConcreteEntityTrace, ConstraintViolation, CorrespondenceBranch,
    CorrespondenceRecord, DerivationStep, EntityAssignment, ExactCost, ExactQuantity,
    HardConstraint, HardConstraintKind, RealizationAnchor, RealizationPolicy, RealizationRequest,
    RealizationRequestSpec, RealizationResult, RejectedCandidate, SoftPolicyKind, SoftPolicyTerm,
    StructuralOperation, StructuralProvenance, TieBreakDiagnostic,
};
use neume_structure::{
    AnalysisOverlay, DerivationNodeId, DiagramId, EntityId, ModelId, ModelRef, MusicalContext,
    MusicalDiagram, MusicalRegion, RealizationId, TransformStepId,
};
use panproto_gat::ModelValue;
use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

use crate::analysis::{
    AnalysisBridgeError, decode_analysis_realization_request, encode_analysis_realization_request,
    encode_provenance_source, provenance_source_value, validate_analysis_schema,
};
use crate::context::{
    ContextBridgeError, context_schema, decode_ensemble_capabilities, decode_package_value,
    decode_seed_value, encode_ensemble_capabilities, encode_package_ref, encode_seed_path,
};
use crate::diagram::{
    DiagramBridgeError, decode_extension_payload_value, decode_musical_diagram,
    encode_diagram_scope, encode_extension_payload, encode_musical_diagram,
    validate_diagram_schema,
};
use crate::identity::{IdentityBridgeError, decode_identity_value, encode_identity};
use crate::transform::{
    TransformBridgeError, TransformCodec, encode_transform_term, encode_transform_trace_step,
};

const PROTOCOL_NAME: &str = "neume.realization.v1";
const SCHEMA_THEORY: &str = "ThNeumeRealization";
const INSTANCE_THEORY: &str = "ThNeumeRealizationInstance";

const ENTRIES: &[&str] = &[
    "exact_quantity",
    "exact_cost",
    "hard_constraint",
    "soft_policy_term",
    "realization_policy",
    "structural_provenance",
    "correspondence_branch",
    "correspondence_record",
    "entity_assignment",
    "constraint_violation",
    "tie_break_diagnostic",
    "rejected_candidate",
    "realization_anchor",
    "realization_request",
    "derivation_step",
    "concrete_entity_trace",
    "realization_result",
];

const VERTICES: &[(&str, &str)] = &[
    ("exact_quantity", "record"),
    ("exact_quantity.numerator", "u64"),
    ("exact_quantity.denominator", "u64"),
    ("exact_cost", "record"),
    ("exact_cost.quantity", "record"),
    ("hard_constraint", "record"),
    ("hard_constraint.kind", "string"),
    ("hard_constraint.parameters", "record"),
    ("soft_policy_term", "record"),
    ("soft_policy_term.kind", "string"),
    ("soft_policy_term.weight", "record"),
    ("soft_policy_term.parameters", "record"),
    ("realization_policy", "record"),
    ("realization_policy.hard_constraints", "list"),
    ("realization_policy.soft_terms", "list"),
    ("realization_policy.tie_break_order", "list"),
    ("structural_provenance", "record"),
    ("structural_provenance.package", "record"),
    ("structural_provenance.operation", "string"),
    ("structural_provenance.sources", "list"),
    ("structural_provenance.details", "record"),
    ("correspondence_branch", "record"),
    ("correspondence_branch.source", "identity"),
    ("correspondence_branch.target", "identity"),
    ("correspondence_branch.evidence", "record"),
    ("correspondence_record", "record"),
    ("correspondence_record.id", "identity"),
    ("correspondence_record.source_scope", "record"),
    ("correspondence_record.source_diagram_id", "identity"),
    ("correspondence_record.source_entities", "list"),
    ("correspondence_record.target_scope", "record"),
    ("correspondence_record.target_diagram_id", "identity"),
    ("correspondence_record.target_entities", "list"),
    ("correspondence_record.branches", "list"),
    ("correspondence_record.provenance", "record"),
    ("entity_assignment", "record"),
    ("entity_assignment.entity_id", "identity"),
    ("entity_assignment.role", "string"),
    ("entity_assignment.value", "record"),
    ("constraint_violation", "record"),
    ("constraint_violation.constraint", "string"),
    ("constraint_violation.entities", "list"),
    ("constraint_violation.evidence", "record"),
    ("tie_break_diagnostic", "record"),
    ("tie_break_diagnostic.rule", "string"),
    ("tie_break_diagnostic.compared_candidate", "record"),
    ("tie_break_diagnostic.outcome", "record"),
    ("rejected_candidate", "record"),
    ("rejected_candidate.request_id", "identity"),
    ("rejected_candidate.candidate", "record"),
    ("rejected_candidate.violations", "list"),
    ("rejected_candidate.tie_break_diagnostics", "list"),
    ("realization_anchor", "record"),
    ("realization_anchor.abstract_entity", "identity"),
    ("realization_anchor.concrete_entity", "identity"),
    ("realization_request", "record"),
    ("realization_request.id", "identity"),
    ("realization_request.analysis_request", "record"),
    ("realization_request.abstract_material", "record"),
    ("realization_request.target_model", "identity"),
    ("realization_request.capabilities", "record"),
    ("realization_request.transform", "record"),
    ("realization_request.policy", "record"),
    ("realization_request.seed_path", "record"),
    ("realization_request.anchors", "list"),
    ("realization_request.provenance", "record"),
    ("derivation_step", "record"),
    ("derivation_step.id", "identity"),
    ("derivation_step.request_id", "identity"),
    ("derivation_step.inputs", "list"),
    ("derivation_step.trace", "record"),
    ("derivation_step.decisions", "record"),
    ("derivation_step.provenance", "record"),
    ("concrete_entity_trace", "record"),
    ("concrete_entity_trace.concrete_entity_id", "identity"),
    ("concrete_entity_trace.abstract_sources", "list"),
    ("concrete_entity_trace.correspondence_id", "identity"),
    ("concrete_entity_trace.derivation_node_id", "identity"),
    ("concrete_entity_trace.transform_step_id", "identity"),
    ("realization_result", "record"),
    ("realization_result.id", "identity"),
    ("realization_result.request_id", "identity"),
    ("realization_result.context_id", "identity"),
    ("realization_result.concrete", "record"),
    ("realization_result.correspondence", "record"),
    ("realization_result.derivation", "list"),
    ("realization_result.traces", "list"),
    ("realization_result.assignments", "list"),
    ("realization_result.cost", "record"),
    ("realization_result.tie_break_diagnostics", "list"),
    ("realization_result.provenance", "record"),
];

const EDGES: &[(&str, &str, &str, &str)] = &[
    (
        "exact_quantity",
        "exact_quantity.numerator",
        "prop",
        "numerator",
    ),
    (
        "exact_quantity",
        "exact_quantity.denominator",
        "prop",
        "denominator",
    ),
    ("exact_cost", "exact_cost.quantity", "prop", "quantity"),
    ("exact_cost.quantity", "exact_quantity", "type", "quantity"),
    ("hard_constraint", "hard_constraint.kind", "prop", "kind"),
    (
        "hard_constraint",
        "hard_constraint.parameters",
        "prop",
        "parameters",
    ),
    ("soft_policy_term", "soft_policy_term.kind", "prop", "kind"),
    (
        "soft_policy_term",
        "soft_policy_term.weight",
        "prop",
        "weight",
    ),
    (
        "soft_policy_term.weight",
        "exact_quantity",
        "type",
        "weight",
    ),
    (
        "soft_policy_term",
        "soft_policy_term.parameters",
        "prop",
        "parameters",
    ),
    (
        "realization_policy",
        "realization_policy.hard_constraints",
        "prop",
        "hard_constraints",
    ),
    (
        "realization_policy.hard_constraints",
        "hard_constraint",
        "item",
        "constraint",
    ),
    (
        "realization_policy",
        "realization_policy.soft_terms",
        "prop",
        "soft_terms",
    ),
    (
        "realization_policy.soft_terms",
        "soft_policy_term",
        "item",
        "term",
    ),
    (
        "realization_policy",
        "realization_policy.tie_break_order",
        "prop",
        "tie_break_order",
    ),
    (
        "structural_provenance",
        "structural_provenance.package",
        "prop",
        "package",
    ),
    (
        "structural_provenance",
        "structural_provenance.operation",
        "prop",
        "operation",
    ),
    (
        "structural_provenance",
        "structural_provenance.sources",
        "prop",
        "sources",
    ),
    (
        "structural_provenance",
        "structural_provenance.details",
        "prop",
        "details",
    ),
    (
        "correspondence_branch",
        "correspondence_branch.source",
        "prop",
        "source",
    ),
    (
        "correspondence_branch",
        "correspondence_branch.target",
        "prop",
        "target",
    ),
    (
        "correspondence_branch",
        "correspondence_branch.evidence",
        "prop",
        "evidence",
    ),
    (
        "correspondence_record",
        "correspondence_record.id",
        "prop",
        "id",
    ),
    (
        "correspondence_record",
        "correspondence_record.source_scope",
        "prop",
        "source_scope",
    ),
    (
        "correspondence_record",
        "correspondence_record.source_diagram_id",
        "prop",
        "source_diagram_id",
    ),
    (
        "correspondence_record",
        "correspondence_record.source_entities",
        "prop",
        "source_entities",
    ),
    (
        "correspondence_record",
        "correspondence_record.target_scope",
        "prop",
        "target_scope",
    ),
    (
        "correspondence_record",
        "correspondence_record.target_diagram_id",
        "prop",
        "target_diagram_id",
    ),
    (
        "correspondence_record",
        "correspondence_record.target_entities",
        "prop",
        "target_entities",
    ),
    (
        "correspondence_record",
        "correspondence_record.branches",
        "prop",
        "branches",
    ),
    (
        "correspondence_record.branches",
        "correspondence_branch",
        "item",
        "branch",
    ),
    (
        "correspondence_record",
        "correspondence_record.provenance",
        "prop",
        "provenance",
    ),
    (
        "entity_assignment",
        "entity_assignment.entity_id",
        "prop",
        "entity_id",
    ),
    (
        "entity_assignment",
        "entity_assignment.role",
        "prop",
        "role",
    ),
    (
        "entity_assignment",
        "entity_assignment.value",
        "prop",
        "value",
    ),
    (
        "constraint_violation",
        "constraint_violation.constraint",
        "prop",
        "constraint",
    ),
    (
        "constraint_violation",
        "constraint_violation.entities",
        "prop",
        "entities",
    ),
    (
        "constraint_violation",
        "constraint_violation.evidence",
        "prop",
        "evidence",
    ),
    (
        "tie_break_diagnostic",
        "tie_break_diagnostic.rule",
        "prop",
        "rule",
    ),
    (
        "tie_break_diagnostic",
        "tie_break_diagnostic.compared_candidate",
        "prop",
        "compared_candidate",
    ),
    (
        "tie_break_diagnostic",
        "tie_break_diagnostic.outcome",
        "prop",
        "outcome",
    ),
    (
        "rejected_candidate",
        "rejected_candidate.request_id",
        "prop",
        "request_id",
    ),
    (
        "rejected_candidate",
        "rejected_candidate.candidate",
        "prop",
        "candidate",
    ),
    (
        "rejected_candidate",
        "rejected_candidate.violations",
        "prop",
        "violations",
    ),
    (
        "rejected_candidate.violations",
        "constraint_violation",
        "item",
        "violation",
    ),
    (
        "rejected_candidate",
        "rejected_candidate.tie_break_diagnostics",
        "prop",
        "tie_break_diagnostics",
    ),
    (
        "realization_anchor",
        "realization_anchor.abstract_entity",
        "prop",
        "abstract_entity",
    ),
    (
        "realization_anchor",
        "realization_anchor.concrete_entity",
        "prop",
        "concrete_entity",
    ),
    (
        "realization_request",
        "realization_request.id",
        "prop",
        "id",
    ),
    (
        "realization_request",
        "realization_request.analysis_request",
        "prop",
        "analysis_request",
    ),
    (
        "realization_request",
        "realization_request.abstract_material",
        "prop",
        "abstract_material",
    ),
    (
        "realization_request",
        "realization_request.target_model",
        "prop",
        "target_model",
    ),
    (
        "realization_request",
        "realization_request.capabilities",
        "prop",
        "capabilities",
    ),
    (
        "realization_request",
        "realization_request.transform",
        "prop",
        "transform",
    ),
    (
        "realization_request",
        "realization_request.policy",
        "prop",
        "policy",
    ),
    (
        "realization_request",
        "realization_request.seed_path",
        "prop",
        "seed_path",
    ),
    (
        "realization_request",
        "realization_request.anchors",
        "prop",
        "anchors",
    ),
    (
        "realization_request.anchors",
        "realization_anchor",
        "item",
        "anchor",
    ),
    (
        "realization_request",
        "realization_request.provenance",
        "prop",
        "provenance",
    ),
    (
        "realization_request.policy",
        "realization_policy",
        "type",
        "policy",
    ),
    (
        "realization_request.provenance",
        "structural_provenance",
        "type",
        "provenance",
    ),
    ("derivation_step", "derivation_step.id", "prop", "id"),
    (
        "derivation_step",
        "derivation_step.request_id",
        "prop",
        "request_id",
    ),
    (
        "derivation_step",
        "derivation_step.inputs",
        "prop",
        "inputs",
    ),
    ("derivation_step", "derivation_step.trace", "prop", "trace"),
    (
        "derivation_step",
        "derivation_step.decisions",
        "prop",
        "decisions",
    ),
    (
        "derivation_step",
        "derivation_step.provenance",
        "prop",
        "provenance",
    ),
    (
        "derivation_step.provenance",
        "structural_provenance",
        "type",
        "provenance",
    ),
    (
        "concrete_entity_trace",
        "concrete_entity_trace.concrete_entity_id",
        "prop",
        "concrete_entity_id",
    ),
    (
        "concrete_entity_trace",
        "concrete_entity_trace.abstract_sources",
        "prop",
        "abstract_sources",
    ),
    (
        "concrete_entity_trace",
        "concrete_entity_trace.correspondence_id",
        "prop",
        "correspondence_id",
    ),
    (
        "concrete_entity_trace",
        "concrete_entity_trace.derivation_node_id",
        "prop",
        "derivation_node_id",
    ),
    (
        "concrete_entity_trace",
        "concrete_entity_trace.transform_step_id",
        "prop",
        "transform_step_id",
    ),
    ("realization_result", "realization_result.id", "prop", "id"),
    (
        "realization_result",
        "realization_result.request_id",
        "prop",
        "request_id",
    ),
    (
        "realization_result",
        "realization_result.context_id",
        "prop",
        "context_id",
    ),
    (
        "realization_result",
        "realization_result.concrete",
        "prop",
        "concrete",
    ),
    (
        "realization_result",
        "realization_result.correspondence",
        "prop",
        "correspondence",
    ),
    (
        "realization_result.correspondence",
        "correspondence_record",
        "type",
        "correspondence",
    ),
    (
        "realization_result",
        "realization_result.derivation",
        "prop",
        "derivation",
    ),
    (
        "realization_result.derivation",
        "derivation_step",
        "item",
        "step",
    ),
    (
        "realization_result",
        "realization_result.traces",
        "prop",
        "traces",
    ),
    (
        "realization_result.traces",
        "concrete_entity_trace",
        "item",
        "trace",
    ),
    (
        "realization_result",
        "realization_result.assignments",
        "prop",
        "assignments",
    ),
    (
        "realization_result.assignments",
        "entity_assignment",
        "item",
        "assignment",
    ),
    (
        "realization_result",
        "realization_result.cost",
        "prop",
        "cost",
    ),
    ("realization_result.cost", "exact_cost", "type", "cost"),
    (
        "realization_result",
        "realization_result.tie_break_diagnostics",
        "prop",
        "tie_break_diagnostics",
    ),
    (
        "realization_result.tie_break_diagnostics",
        "tie_break_diagnostic",
        "item",
        "diagnostic",
    ),
    (
        "realization_result",
        "realization_result.provenance",
        "prop",
        "provenance",
    ),
    (
        "realization_result.provenance",
        "structural_provenance",
        "type",
        "provenance",
    ),
];

/// Realization schema or wire-codec diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RealizeBridgeError {
    /// Schema differs from the canonical realization schema.
    #[error("malformed realization schema: {0}")]
    MalformedSchema(String),
    /// Value has the wrong exact structure.
    #[error("malformed realization value: {0}")]
    MalformedValue(String),
    /// Nested identity error.
    #[error(transparent)]
    Identity(#[from] IdentityBridgeError),
    /// Nested context error.
    #[error(transparent)]
    Context(#[from] ContextBridgeError),
    /// Nested diagram/extension error.
    #[error(transparent)]
    Diagram(#[from] DiagramBridgeError),
    /// Nested analysis provenance error.
    #[error(transparent)]
    Analysis(#[from] AnalysisBridgeError),
    /// Nested transform error.
    #[error(transparent)]
    Transform(#[from] TransformBridgeError),
    /// Native constructor rejected decoded fields.
    #[error("invalid decoded {kind}: {message}")]
    InvalidCarrier {
        /// Carrier family.
        kind: &'static str,
        /// Native diagnostic.
        message: String,
    },
    /// Supplied diagrams do not match correspondence wire fields.
    #[error("correspondence subject mismatch: {0}")]
    SubjectMismatch(&'static str),
    /// Stored identity differs from reconstructed content.
    #[error("stored correspondence identity does not match reconstructed content")]
    IdentityMismatch,
    /// Stored identity differs from reconstructed semantic content.
    #[error("stored {0} identity does not match reconstructed content")]
    StoredIdentityMismatch(&'static str),
}

/// Panproto protocol for realization declarations and evidence.
#[must_use]
pub fn realization_protocol() -> Protocol {
    Protocol {
        name: PROTOCOL_NAME.to_owned(),
        schema_theory: SCHEMA_THEORY.to_owned(),
        instance_theory: INSTANCE_THEORY.to_owned(),
        ..Protocol::default()
    }
}

/// Build the structural realization schema.
pub fn realization_schema() -> Result<Schema, SchemaError> {
    let mut builder = SchemaBuilder::new(&realization_protocol());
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

/// Validate exact realization schema structure and adjacency indices.
pub fn validate_realization_schema(schema: &Schema) -> Result<(), RealizeBridgeError> {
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
        return Err(RealizeBridgeError::MalformedSchema(
            "protocol, entry, vertex, or edge count changed".to_owned(),
        ));
    }
    let canonical = realization_schema()
        .map_err(|error| RealizeBridgeError::MalformedSchema(error.to_string()))?;
    if schema.vertices != canonical.vertices
        || schema.edges != canonical.edges
        || schema.outgoing != canonical.outgoing
        || schema.incoming != canonical.incoming
        || schema.between != canonical.between
    {
        return Err(RealizeBridgeError::MalformedSchema(
            "vertices, edges, or adjacency indices changed".to_owned(),
        ));
    }
    Ok(())
}

macro_rules! realization_name_codec {
    ($encode:ident, $decode:ident, $ty:ty, $label:literal) => {
        #[doc = concat!("Encode a validated ", $label, ".")]
        #[must_use]
        pub fn $encode(value: &$ty) -> ModelValue {
            ModelValue::Str(value.as_str().to_owned())
        }

        #[doc = concat!("Decode and validate a ", $label, ".")]
        pub fn $decode(schema: &Schema, value: &ModelValue) -> Result<$ty, RealizeBridgeError> {
            validate_realization_schema(schema)?;
            carrier($label, <$ty>::new(string(value, $label)?))
        }
    };
}

realization_name_codec!(
    encode_hard_constraint_kind,
    decode_hard_constraint_kind,
    HardConstraintKind,
    "hard constraint kind"
);
realization_name_codec!(
    encode_soft_policy_kind,
    decode_soft_policy_kind,
    SoftPolicyKind,
    "soft policy kind"
);
realization_name_codec!(
    encode_assignment_role,
    decode_assignment_role,
    AssignmentRole,
    "assignment role"
);
realization_name_codec!(
    encode_structural_operation,
    decode_structural_operation,
    StructuralOperation,
    "structural operation"
);

/// Strict realization codec bound to the existing analysis, transform, and
/// diagram abstractions needed to reconstruct nested carriers.
#[derive(Clone, Copy, Debug)]
pub struct RealizationCodec<'a> {
    schema: &'a Schema,
    analysis_schema: &'a Schema,
    transform_schema: &'a Schema,
    diagram_schema: &'a Schema,
    context: &'a MusicalContext,
    abstract_diagram: &'a MusicalDiagram,
    region: &'a MusicalRegion,
    overlay: &'a AnalysisOverlay,
    models: &'a [ModelRef],
}

impl<'a> RealizationCodec<'a> {
    /// Validate every participating schema and bind immutable decode subjects.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        schema: &'a Schema,
        analysis_schema: &'a Schema,
        transform_schema: &'a Schema,
        diagram_schema: &'a Schema,
        context: &'a MusicalContext,
        abstract_diagram: &'a MusicalDiagram,
        region: &'a MusicalRegion,
        overlay: &'a AnalysisOverlay,
        models: &'a [ModelRef],
    ) -> Result<Self, RealizeBridgeError> {
        validate_realization_schema(schema)?;
        validate_analysis_schema(analysis_schema)?;
        crate::validate_transform_schema(transform_schema)?;
        validate_diagram_schema(diagram_schema)?;
        Ok(Self {
            schema,
            analysis_schema,
            transform_schema,
            diagram_schema,
            context,
            abstract_diagram,
            region,
            overlay,
            models,
        })
    }

    /// Return the canonical realization schema.
    #[must_use]
    pub const fn schema(self) -> &'a Schema {
        self.schema
    }

    /// Encode a complete request without erasing nested structural carriers.
    pub fn encode_request(
        self,
        value: &RealizationRequest,
    ) -> Result<ModelValue, RealizeBridgeError> {
        Ok(record([
            ("id", encode_identity(value.id())),
            (
                "analysis_request",
                encode_analysis_realization_request(value.analysis_request()),
            ),
            (
                "abstract_material",
                encode_musical_diagram(value.abstract_material()),
            ),
            ("target_model", encode_identity(value.target_model().id())),
            (
                "capabilities",
                encode_ensemble_capabilities(value.capabilities()),
            ),
            ("transform", encode_transform_term(value.transform())?),
            ("policy", encode_realization_policy(value.policy())),
            ("seed_path", encode_seed_path(value.seed_path())),
            (
                "anchors",
                ModelValue::List(value.anchors().iter().map(encode_anchor).collect()),
            ),
            (
                "provenance",
                encode_structural_provenance(value.provenance()),
            ),
        ]))
    }

    /// Decode a complete request through native analysis and transform codecs.
    pub fn decode_request(
        self,
        value: &ModelValue,
    ) -> Result<RealizationRequest, RealizeBridgeError> {
        require_record(
            value,
            &[
                "id",
                "analysis_request",
                "abstract_material",
                "target_model",
                "capabilities",
                "transform",
                "policy",
                "seed_path",
                "anchors",
                "provenance",
            ],
            "realization request",
        )?;
        let stored = decode_identity_value::<RealizationId>(field(value, "id")?)?;
        let target_model_id = decode_identity_value::<ModelId>(field(value, "target_model")?)?;
        let target_model = self
            .models
            .iter()
            .find(|model| model.id() == target_model_id)
            .cloned()
            .ok_or(RealizeBridgeError::SubjectMismatch(
                "registered target model",
            ))?;
        let context_schema = context_schema()
            .map_err(|error| RealizeBridgeError::MalformedSchema(error.to_string()))?;
        let request = carrier(
            "realization request",
            RealizationRequest::new(
                decode_analysis_realization_request(
                    self.analysis_schema,
                    field(value, "analysis_request")?,
                    self.context,
                    self.abstract_diagram,
                    self.region,
                    self.overlay,
                )?,
                RealizationRequestSpec::new(
                    decode_musical_diagram(
                        self.diagram_schema,
                        field(value, "abstract_material")?,
                        self.context,
                    )?,
                    target_model,
                    decode_ensemble_capabilities(&context_schema, field(value, "capabilities")?)?,
                    TransformCodec::new(self.transform_schema, self.models)?
                        .decode_term(field(value, "transform")?)?,
                    policy_value(field(value, "policy")?)?,
                    decode_seed_value(field(value, "seed_path")?)?,
                    structural_provenance_value(field(value, "provenance")?)?,
                )
                .with_anchors(
                    list(field(value, "anchors")?, "realization anchors")?
                        .iter()
                        .map(anchor_value)
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            ),
        )?;
        if request.id() != stored {
            return Err(RealizeBridgeError::StoredIdentityMismatch(
                "realization request",
            ));
        }
        Ok(request)
    }

    /// Decode a complete result and revalidate its evidence graph.
    pub fn decode_result(
        self,
        value: &ModelValue,
    ) -> Result<RealizationResult, RealizeBridgeError> {
        require_record(
            value,
            &[
                "id",
                "request_id",
                "context_id",
                "concrete",
                "correspondence",
                "derivation",
                "traces",
                "assignments",
                "cost",
                "tie_break_diagnostics",
                "provenance",
            ],
            "realization result",
        )?;
        let concrete =
            decode_musical_diagram(self.diagram_schema, field(value, "concrete")?, self.context)?;
        let correspondence =
            CorrespondenceCodec::new(self.schema, self.abstract_diagram, &concrete)?
                .decode(field(value, "correspondence")?)?;
        let transform = TransformCodec::new(self.transform_schema, self.models)?;
        let derivation = list(field(value, "derivation")?, "derivation steps")?
            .iter()
            .map(|value| derivation_step_value(value, transform))
            .collect::<Result<Vec<_>, _>>()?;
        let traces = list(field(value, "traces")?, "entity traces")?
            .iter()
            .map(concrete_entity_trace_value)
            .collect::<Result<Vec<_>, _>>()?;
        let assignments = list(field(value, "assignments")?, "entity assignments")?
            .iter()
            .map(entity_assignment_value)
            .collect::<Result<Vec<_>, _>>()?;
        let diagnostics = list(
            field(value, "tie_break_diagnostics")?,
            "tie break diagnostics",
        )?
        .iter()
        .map(tie_break_diagnostic_value)
        .collect::<Result<Vec<_>, _>>()?;
        carrier(
            "realization result",
            RealizationResult::from_stored_parts(
                decode_identity_value(field(value, "id")?)?,
                decode_identity_value(field(value, "request_id")?)?,
                decode_identity_value(field(value, "context_id")?)?,
                concrete,
                correspondence,
                derivation,
                traces,
                assignments,
                ExactCost::new(exact_quantity_value(field(
                    field(value, "cost")?,
                    "quantity",
                )?)?),
                diagnostics,
                structural_provenance_value(field(value, "provenance")?)?,
            ),
        )
    }

    /// Encode a complete result with explicit concrete diagram,
    /// correspondence, derivation, trace, assignment, and diagnostic fields.
    pub fn encode_result(
        self,
        value: &RealizationResult,
    ) -> Result<ModelValue, RealizeBridgeError> {
        Ok(record([
            ("id", encode_identity(value.id())),
            ("request_id", encode_identity(value.request_id())),
            ("context_id", encode_identity(value.context_id())),
            ("concrete", encode_musical_diagram(value.concrete())),
            (
                "correspondence",
                CorrespondenceCodec::new(self.schema, self.abstract_diagram, value.concrete())?
                    .encode(value.correspondence())?,
            ),
            (
                "derivation",
                ModelValue::List(
                    value
                        .derivation()
                        .iter()
                        .map(encode_derivation_step)
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            ),
            (
                "traces",
                ModelValue::List(
                    value
                        .traces()
                        .iter()
                        .map(encode_concrete_entity_trace)
                        .collect(),
                ),
            ),
            (
                "assignments",
                ModelValue::List(
                    value
                        .assignments()
                        .iter()
                        .map(encode_entity_assignment)
                        .collect(),
                ),
            ),
            ("cost", encode_exact_cost(*value.cost())),
            (
                "tie_break_diagnostics",
                ModelValue::List(
                    value
                        .tie_break_diagnostics()
                        .iter()
                        .map(encode_tie_break_diagnostic)
                        .collect(),
                ),
            ),
            (
                "provenance",
                encode_structural_provenance(value.provenance()),
            ),
        ]))
    }
}

/// Strict correspondence codec bound to its source and target diagrams.
#[derive(Clone, Copy, Debug)]
pub struct CorrespondenceCodec<'a> {
    schema: &'a Schema,
    source: &'a MusicalDiagram,
    target: &'a MusicalDiagram,
}

impl<'a> CorrespondenceCodec<'a> {
    /// Validate schema and bind immutable correspondence subjects.
    pub fn new(
        schema: &'a Schema,
        source: &'a MusicalDiagram,
        target: &'a MusicalDiagram,
    ) -> Result<Self, RealizeBridgeError> {
        validate_realization_schema(schema)?;
        Ok(Self {
            schema,
            source,
            target,
        })
    }

    /// Return validated schema.
    #[must_use]
    pub const fn schema(self) -> &'a Schema {
        self.schema
    }

    /// Encode a correspondence after checking its subjects.
    pub fn encode(self, value: &CorrespondenceRecord) -> Result<ModelValue, RealizeBridgeError> {
        if value.source_diagram_id() != self.source.id()
            || value.target_diagram_id() != self.target.id()
        {
            return Err(RealizeBridgeError::SubjectMismatch("diagram identity"));
        }
        Ok(record([
            ("id", encode_identity(value.id())),
            ("source_scope", encode_diagram_scope(self.source.scope())),
            ("source_diagram_id", encode_identity(self.source.id())),
            (
                "source_entities",
                ModelValue::List(
                    value
                        .source_entities()
                        .iter()
                        .copied()
                        .map(encode_identity)
                        .collect(),
                ),
            ),
            ("target_scope", encode_diagram_scope(self.target.scope())),
            ("target_diagram_id", encode_identity(self.target.id())),
            (
                "target_entities",
                ModelValue::List(
                    value
                        .target_entities()
                        .iter()
                        .copied()
                        .map(encode_identity)
                        .collect(),
                ),
            ),
            (
                "branches",
                ModelValue::List(
                    value
                        .branches()
                        .iter()
                        .map(encode_correspondence_branch)
                        .collect(),
                ),
            ),
            (
                "provenance",
                encode_structural_provenance(value.provenance()),
            ),
        ]))
    }

    /// Decode and reconstruct a correspondence with identity validation.
    pub fn decode(self, value: &ModelValue) -> Result<CorrespondenceRecord, RealizeBridgeError> {
        require_record(
            value,
            &[
                "id",
                "source_scope",
                "source_diagram_id",
                "source_entities",
                "target_scope",
                "target_diagram_id",
                "target_entities",
                "branches",
                "provenance",
            ],
            "correspondence record",
        )?;
        if field(value, "source_scope")? != &encode_diagram_scope(self.source.scope())
            || field(value, "target_scope")? != &encode_diagram_scope(self.target.scope())
            || decode_identity_value::<DiagramId>(field(value, "source_diagram_id")?)?
                != self.source.id()
            || decode_identity_value::<DiagramId>(field(value, "target_diagram_id")?)?
                != self.target.id()
        {
            return Err(RealizeBridgeError::SubjectMismatch(
                "scope or diagram identity",
            ));
        }
        let source_entities = identity_list(field(value, "source_entities")?, "source entities")?;
        let target_entities = identity_list(field(value, "target_entities")?, "target entities")?;
        if source_entities
            != self
                .source
                .entities()
                .map(neume_structure::Entity::id)
                .collect::<Vec<_>>()
            || target_entities
                != self
                    .target
                    .entities()
                    .map(neume_structure::Entity::id)
                    .collect::<Vec<_>>()
        {
            return Err(RealizeBridgeError::SubjectMismatch("entity carrier"));
        }
        let stored_id = decode_identity_value(field(value, "id")?)?;
        let correspondence = carrier(
            "correspondence",
            CorrespondenceRecord::new(
                self.source,
                self.target,
                list(field(value, "branches")?, "correspondence branches")?
                    .iter()
                    .map(correspondence_branch_value)
                    .collect::<Result<Vec<_>, _>>()?,
                structural_provenance_value(field(value, "provenance")?)?,
            ),
        )?;
        if correspondence.id() != stored_id {
            return Err(RealizeBridgeError::IdentityMismatch);
        }
        Ok(correspondence)
    }
}

/// Encode an exact quantity.
#[must_use]
pub fn encode_exact_quantity(value: ExactQuantity) -> ModelValue {
    record([
        ("numerator", encode_u64(value.numerator())),
        ("denominator", encode_u64(value.denominator())),
    ])
}

/// Decode a reduced exact quantity.
pub fn decode_exact_quantity(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ExactQuantity, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    exact_quantity_value(value)
}

/// Encode an always-finite exact cost.
#[must_use]
pub fn encode_exact_cost(value: ExactCost) -> ModelValue {
    record([("quantity", encode_exact_quantity(value.quantity()))])
}

/// Decode an always-finite exact cost.
pub fn decode_exact_cost(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ExactCost, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    exact_cost_value(value)
}

/// Encode hard/soft policy without conflating feasibility and cost.
#[must_use]
pub fn encode_realization_policy(value: &RealizationPolicy) -> ModelValue {
    record([
        (
            "hard_constraints",
            ModelValue::List(
                value
                    .hard_constraints()
                    .iter()
                    .map(encode_hard_constraint)
                    .collect(),
            ),
        ),
        (
            "soft_terms",
            ModelValue::List(
                value
                    .soft_terms()
                    .iter()
                    .map(encode_soft_policy_term)
                    .collect(),
            ),
        ),
        (
            "tie_break_order",
            ModelValue::List(
                value
                    .tie_break_order()
                    .iter()
                    .map(|kind| ModelValue::Str(kind.as_str().to_owned()))
                    .collect(),
            ),
        ),
    ])
}

/// Decode policy through native canonicalization and conflict validation.
pub fn decode_realization_policy(
    schema: &Schema,
    value: &ModelValue,
) -> Result<RealizationPolicy, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    policy_value(value)
}

/// Encode structural provenance with typed extension leaves.
#[must_use]
pub fn encode_structural_provenance(value: &StructuralProvenance) -> ModelValue {
    record([
        ("package", encode_package_ref(value.package())),
        (
            "operation",
            ModelValue::Str(value.operation().as_str().to_owned()),
        ),
        (
            "sources",
            ModelValue::List(
                value
                    .sources()
                    .iter()
                    .map(encode_provenance_source)
                    .collect(),
            ),
        ),
        ("details", encode_extension_payload(value.details())),
    ])
}

/// Encode one sparse labelled correspondence branch.
#[must_use]
pub fn encode_correspondence_branch(value: &CorrespondenceBranch) -> ModelValue {
    record([
        ("source", encode_identity(value.source())),
        ("target", encode_identity(value.target())),
        ("evidence", encode_extension_payload(value.evidence())),
    ])
}

/// Encode one concrete assignment.
#[must_use]
pub fn encode_entity_assignment(value: &EntityAssignment) -> ModelValue {
    record([
        ("entity_id", encode_identity(value.entity_id())),
        ("role", ModelValue::Str(value.role().as_str().to_owned())),
        ("value", encode_extension_payload(value.value())),
    ])
}

/// Decode one concrete assignment.
pub fn decode_entity_assignment(
    schema: &Schema,
    value: &ModelValue,
) -> Result<EntityAssignment, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    entity_assignment_value(value)
}

/// Encode one violated hard constraint.
#[must_use]
pub fn encode_constraint_violation(value: &ConstraintViolation) -> ModelValue {
    record([
        (
            "constraint",
            ModelValue::Str(value.constraint().as_str().to_owned()),
        ),
        (
            "entities",
            ModelValue::List(
                value
                    .entities()
                    .iter()
                    .copied()
                    .map(encode_identity)
                    .collect(),
            ),
        ),
        ("evidence", encode_extension_payload(value.evidence())),
    ])
}

fn encode_anchor(value: &RealizationAnchor) -> ModelValue {
    record([
        ("abstract_entity", encode_identity(value.abstract_entity())),
        ("concrete_entity", encode_identity(value.concrete_entity())),
    ])
}

/// Decode one violated hard constraint.
pub fn decode_constraint_violation(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ConstraintViolation, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    constraint_violation_value(value)
}

/// Encode one deterministic equal-cost comparison diagnostic.
#[must_use]
pub fn encode_tie_break_diagnostic(value: &TieBreakDiagnostic) -> ModelValue {
    record([
        ("rule", ModelValue::Str(value.rule().as_str().to_owned())),
        (
            "compared_candidate",
            encode_extension_payload(value.compared_candidate()),
        ),
        ("outcome", encode_extension_payload(value.outcome())),
    ])
}

/// Decode one deterministic equal-cost comparison diagnostic.
pub fn decode_tie_break_diagnostic(
    schema: &Schema,
    value: &ModelValue,
) -> Result<TieBreakDiagnostic, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    tie_break_diagnostic_value(value)
}

/// Encode hard-constraint rejection evidence.
#[must_use]
pub fn encode_rejected_candidate(value: &RejectedCandidate) -> ModelValue {
    record([
        ("request_id", encode_identity(value.request_id())),
        ("candidate", encode_extension_payload(value.candidate())),
        (
            "violations",
            ModelValue::List(
                value
                    .violations()
                    .iter()
                    .map(encode_constraint_violation)
                    .collect(),
            ),
        ),
        (
            "tie_break_diagnostics",
            ModelValue::List(
                value
                    .tie_break_diagnostics()
                    .iter()
                    .map(encode_tie_break_diagnostic)
                    .collect(),
            ),
        ),
    ])
}

/// Decode and canonicalize hard-constraint rejection evidence.
pub fn decode_rejected_candidate(
    schema: &Schema,
    value: &ModelValue,
) -> Result<RejectedCandidate, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    rejected_candidate_value(value)
}

/// Encode one hard constraint.
#[must_use]
pub fn encode_hard_constraint(value: &HardConstraint) -> ModelValue {
    hard_constraint_model(value)
}

/// Decode one hard constraint.
pub fn decode_hard_constraint(
    schema: &Schema,
    value: &ModelValue,
) -> Result<HardConstraint, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    hard_constraint_value(value)
}

/// Encode one weighted soft-policy term.
#[must_use]
pub fn encode_soft_policy_term(value: &SoftPolicyTerm) -> ModelValue {
    soft_policy_model(value)
}

/// Decode one weighted soft-policy term.
pub fn decode_soft_policy_term(
    schema: &Schema,
    value: &ModelValue,
) -> Result<SoftPolicyTerm, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    soft_policy_value(value)
}

/// Decode structural provenance with strict package, source, and extension fields.
pub fn decode_structural_provenance(
    schema: &Schema,
    value: &ModelValue,
) -> Result<StructuralProvenance, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    structural_provenance_value(value)
}

/// Decode one sparse labelled correspondence branch.
pub fn decode_correspondence_branch(
    schema: &Schema,
    value: &ModelValue,
) -> Result<CorrespondenceBranch, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    correspondence_branch_value(value)
}

/// Encode one immutable derivation node.
pub fn encode_derivation_step(value: &DerivationStep) -> Result<ModelValue, RealizeBridgeError> {
    Ok(record([
        ("id", encode_identity(value.id())),
        ("request_id", encode_identity(value.request_id())),
        (
            "inputs",
            ModelValue::List(
                value
                    .inputs()
                    .iter()
                    .copied()
                    .map(encode_identity)
                    .collect(),
            ),
        ),
        ("trace", encode_transform_trace_step(value.trace())?),
        ("decisions", encode_extension_payload(value.decisions())),
        (
            "provenance",
            encode_structural_provenance(value.provenance()),
        ),
    ]))
}

/// Decode one immutable derivation node using qualified model resolution.
pub fn decode_derivation_step(
    schema: &Schema,
    transform_schema: &Schema,
    models: &[ModelRef],
    value: &ModelValue,
) -> Result<DerivationStep, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    derivation_step_value(value, TransformCodec::new(transform_schema, models)?)
}

/// Encode one complete concrete-entity origin trace.
#[must_use]
pub fn encode_concrete_entity_trace(value: &ConcreteEntityTrace) -> ModelValue {
    record([
        (
            "concrete_entity_id",
            encode_identity(value.concrete_entity_id()),
        ),
        (
            "abstract_sources",
            ModelValue::List(
                value
                    .abstract_sources()
                    .iter()
                    .copied()
                    .map(encode_identity)
                    .collect(),
            ),
        ),
        (
            "correspondence_id",
            encode_identity(value.correspondence_id()),
        ),
        (
            "derivation_node_id",
            encode_identity(value.derivation_node_id()),
        ),
        (
            "transform_step_id",
            encode_identity(value.transform_step_id()),
        ),
    ])
}

/// Decode one complete concrete-entity origin trace.
pub fn decode_concrete_entity_trace(
    schema: &Schema,
    value: &ModelValue,
) -> Result<ConcreteEntityTrace, RealizeBridgeError> {
    validate_realization_schema(schema)?;
    concrete_entity_trace_value(value)
}

fn hard_constraint_model(value: &HardConstraint) -> ModelValue {
    record([
        ("kind", ModelValue::Str(value.kind().as_str().to_owned())),
        ("parameters", encode_extension_payload(value.parameters())),
    ])
}

fn soft_policy_model(value: &SoftPolicyTerm) -> ModelValue {
    record([
        ("kind", ModelValue::Str(value.kind().as_str().to_owned())),
        ("weight", encode_exact_quantity(value.weight())),
        ("parameters", encode_extension_payload(value.parameters())),
    ])
}

fn exact_quantity_value(value: &ModelValue) -> Result<ExactQuantity, RealizeBridgeError> {
    require_record(value, &["numerator", "denominator"], "exact quantity")?;
    carrier(
        "exact quantity",
        ExactQuantity::new(
            u64_value(field(value, "numerator")?, "quantity numerator")?,
            u64_value(field(value, "denominator")?, "quantity denominator")?,
        ),
    )
}

fn exact_cost_value(value: &ModelValue) -> Result<ExactCost, RealizeBridgeError> {
    require_record(value, &["quantity"], "exact cost")?;
    Ok(ExactCost::new(exact_quantity_value(field(
        value, "quantity",
    )?)?))
}

fn hard_constraint_value(value: &ModelValue) -> Result<HardConstraint, RealizeBridgeError> {
    require_record(value, &["kind", "parameters"], "hard constraint")?;
    Ok(HardConstraint::new(
        carrier(
            "hard constraint kind",
            HardConstraintKind::new(string(field(value, "kind")?, "hard kind")?),
        )?,
        decode_extension_payload_value(field(value, "parameters")?)?,
    ))
}

fn soft_policy_value(value: &ModelValue) -> Result<SoftPolicyTerm, RealizeBridgeError> {
    require_record(value, &["kind", "weight", "parameters"], "soft term")?;
    Ok(SoftPolicyTerm::new(
        carrier(
            "soft policy kind",
            SoftPolicyKind::new(string(field(value, "kind")?, "soft kind")?),
        )?,
        exact_quantity_value(field(value, "weight")?)?,
        decode_extension_payload_value(field(value, "parameters")?)?,
    ))
}

fn policy_value(value: &ModelValue) -> Result<RealizationPolicy, RealizeBridgeError> {
    require_record(
        value,
        &["hard_constraints", "soft_terms", "tie_break_order"],
        "realization policy",
    )?;
    let hard = list(field(value, "hard_constraints")?, "hard constraints")?
        .iter()
        .map(hard_constraint_value)
        .collect::<Result<Vec<_>, RealizeBridgeError>>()?;
    let soft = list(field(value, "soft_terms")?, "soft terms")?
        .iter()
        .map(soft_policy_value)
        .collect::<Result<Vec<_>, RealizeBridgeError>>()?;
    let order = list(field(value, "tie_break_order")?, "tie break order")?
        .iter()
        .map(|value| {
            carrier(
                "tie break kind",
                SoftPolicyKind::new(string(value, "tie break kind")?),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    carrier(
        "realization policy",
        RealizationPolicy::new(hard, soft).and_then(|policy| policy.with_tie_break_order(order)),
    )
}

fn structural_provenance_value(
    value: &ModelValue,
) -> Result<StructuralProvenance, RealizeBridgeError> {
    require_record(
        value,
        &["package", "operation", "sources", "details"],
        "structural provenance",
    )?;
    carrier(
        "structural provenance",
        StructuralProvenance::new(
            decode_package_value(field(value, "package")?)?,
            carrier(
                "structural operation",
                StructuralOperation::new(string(
                    field(value, "operation")?,
                    "structural operation",
                )?),
            )?,
            list(field(value, "sources")?, "provenance sources")?
                .iter()
                .map(provenance_source_value)
                .collect::<Result<Vec<_>, _>>()?,
            decode_extension_payload_value(field(value, "details")?)?,
        ),
    )
}

fn correspondence_branch_value(
    value: &ModelValue,
) -> Result<CorrespondenceBranch, RealizeBridgeError> {
    require_record(
        value,
        &["source", "target", "evidence"],
        "correspondence branch",
    )?;
    Ok(CorrespondenceBranch::new(
        decode_identity_value(field(value, "source")?)?,
        decode_identity_value(field(value, "target")?)?,
        decode_extension_payload_value(field(value, "evidence")?)?,
    ))
}

fn constraint_violation_value(
    value: &ModelValue,
) -> Result<ConstraintViolation, RealizeBridgeError> {
    require_record(
        value,
        &["constraint", "entities", "evidence"],
        "constraint violation",
    )?;
    carrier(
        "constraint violation",
        ConstraintViolation::new(
            carrier(
                "hard constraint kind",
                HardConstraintKind::new(string(
                    field(value, "constraint")?,
                    "violated constraint",
                )?),
            )?,
            list(field(value, "entities")?, "constraint entities")?
                .iter()
                .map(decode_identity_value)
                .collect::<Result<Vec<EntityId>, _>>()?,
            decode_extension_payload_value(field(value, "evidence")?)?,
        ),
    )
}

fn anchor_value(value: &ModelValue) -> Result<RealizationAnchor, RealizeBridgeError> {
    require_record(
        value,
        &["abstract_entity", "concrete_entity"],
        "realization anchor",
    )?;
    Ok(RealizationAnchor::new(
        decode_identity_value(field(value, "abstract_entity")?)?,
        decode_identity_value(field(value, "concrete_entity")?)?,
    ))
}

fn tie_break_diagnostic_value(
    value: &ModelValue,
) -> Result<TieBreakDiagnostic, RealizeBridgeError> {
    require_record(
        value,
        &["rule", "compared_candidate", "outcome"],
        "tie break diagnostic",
    )?;
    Ok(TieBreakDiagnostic::new(
        carrier(
            "soft policy kind",
            SoftPolicyKind::new(string(field(value, "rule")?, "tie break rule")?),
        )?,
        decode_extension_payload_value(field(value, "compared_candidate")?)?,
        decode_extension_payload_value(field(value, "outcome")?)?,
    ))
}

fn rejected_candidate_value(value: &ModelValue) -> Result<RejectedCandidate, RealizeBridgeError> {
    require_record(
        value,
        &[
            "request_id",
            "candidate",
            "violations",
            "tie_break_diagnostics",
        ],
        "rejected candidate",
    )?;
    carrier(
        "rejected candidate",
        RejectedCandidate::new(
            decode_identity_value(field(value, "request_id")?)?,
            decode_extension_payload_value(field(value, "candidate")?)?,
            list(field(value, "violations")?, "constraint violations")?
                .iter()
                .map(constraint_violation_value)
                .collect::<Result<Vec<_>, _>>()?,
            list(
                field(value, "tie_break_diagnostics")?,
                "tie break diagnostics",
            )?
            .iter()
            .map(tie_break_diagnostic_value)
            .collect::<Result<Vec<_>, _>>()?,
        ),
    )
}

fn entity_assignment_value(value: &ModelValue) -> Result<EntityAssignment, RealizeBridgeError> {
    require_record(value, &["entity_id", "role", "value"], "entity assignment")?;
    Ok(EntityAssignment::new(
        decode_identity_value(field(value, "entity_id")?)?,
        carrier(
            "assignment role",
            AssignmentRole::new(string(field(value, "role")?, "assignment role")?),
        )?,
        decode_extension_payload_value(field(value, "value")?)?,
    ))
}

fn derivation_step_value(
    value: &ModelValue,
    transform: TransformCodec<'_>,
) -> Result<DerivationStep, RealizeBridgeError> {
    require_record(
        value,
        &[
            "id",
            "request_id",
            "inputs",
            "trace",
            "decisions",
            "provenance",
        ],
        "derivation step",
    )?;
    let stored = decode_identity_value::<DerivationNodeId>(field(value, "id")?)?;
    let step = carrier(
        "derivation step",
        DerivationStep::new(
            decode_identity_value(field(value, "request_id")?)?,
            list(field(value, "inputs")?, "derivation inputs")?
                .iter()
                .map(decode_identity_value)
                .collect::<Result<Vec<DerivationNodeId>, _>>()?,
            transform.decode_trace(field(value, "trace")?)?,
            decode_extension_payload_value(field(value, "decisions")?)?,
            structural_provenance_value(field(value, "provenance")?)?,
        ),
    )?;
    if step.id() != stored {
        return Err(RealizeBridgeError::StoredIdentityMismatch(
            "derivation step",
        ));
    }
    Ok(step)
}

fn concrete_entity_trace_value(
    value: &ModelValue,
) -> Result<ConcreteEntityTrace, RealizeBridgeError> {
    require_record(
        value,
        &[
            "concrete_entity_id",
            "abstract_sources",
            "correspondence_id",
            "derivation_node_id",
            "transform_step_id",
        ],
        "concrete entity trace",
    )?;
    carrier(
        "concrete entity trace",
        ConcreteEntityTrace::new(
            decode_identity_value(field(value, "concrete_entity_id")?)?,
            identity_list(field(value, "abstract_sources")?, "abstract sources")?,
            decode_identity_value(field(value, "correspondence_id")?)?,
            decode_identity_value(field(value, "derivation_node_id")?)?,
            decode_identity_value::<TransformStepId>(field(value, "transform_step_id")?)?,
        ),
    )
}

fn identity_list(value: &ModelValue, name: &str) -> Result<Vec<EntityId>, RealizeBridgeError> {
    list(value, name)?
        .iter()
        .map(|value| decode_identity_value(value).map_err(RealizeBridgeError::from))
        .collect()
}

fn encode_u64(value: u64) -> ModelValue {
    ModelValue::List(vec![
        ModelValue::Int(i64::from((value >> 32) as u32)),
        ModelValue::Int(i64::from(value as u32)),
    ])
}

fn u64_value(value: &ModelValue, name: &str) -> Result<u64, RealizeBridgeError> {
    let words = list(value, name)?;
    if words.len() != 2 {
        return value_error(format!("{name} must contain exactly two u32 words"));
    }
    let high = u32::try_from(integer(&words[0], name)?)
        .map_err(|_| RealizeBridgeError::MalformedValue(format!("{name} high word invalid")))?;
    let low = u32::try_from(integer(&words[1], name)?)
        .map_err(|_| RealizeBridgeError::MalformedValue(format!("{name} low word invalid")))?;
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

fn require_record(
    value: &ModelValue,
    expected: &[&str],
    name: &str,
) -> Result<(), RealizeBridgeError> {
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

fn field<'a>(value: &'a ModelValue, name: &str) -> Result<&'a ModelValue, RealizeBridgeError> {
    let ModelValue::Map(fields) = value else {
        return value_error("field lookup requires a record".to_owned());
    };
    fields
        .get(name)
        .ok_or_else(|| RealizeBridgeError::MalformedValue(format!("missing field `{name}`")))
}

fn string(value: &ModelValue, name: &str) -> Result<String, RealizeBridgeError> {
    match value {
        ModelValue::Str(value) => Ok(value.clone()),
        _ => value_error(format!("{name} must be a string")),
    }
}

fn integer(value: &ModelValue, name: &str) -> Result<i64, RealizeBridgeError> {
    match value {
        ModelValue::Int(value) => Ok(*value),
        _ => value_error(format!("{name} must be an integer")),
    }
}

fn list<'a>(value: &'a ModelValue, name: &str) -> Result<&'a [ModelValue], RealizeBridgeError> {
    match value {
        ModelValue::List(values) => Ok(values),
        _ => value_error(format!("{name} must be a list")),
    }
}

fn carrier<T, E: std::fmt::Display>(
    kind: &'static str,
    result: Result<T, E>,
) -> Result<T, RealizeBridgeError> {
    result.map_err(|error| RealizeBridgeError::InvalidCarrier {
        kind,
        message: error.to_string(),
    })
}

fn value_error<T>(message: String) -> Result<T, RealizeBridgeError> {
    Err(RealizeBridgeError::MalformedValue(message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::CanonicalBytes;
    use neume_realize::{ConstraintViolation, RejectedCandidate, TieBreakDiagnostic};
    use neume_structure::{
        Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod,
        AnalysisProvenance, AnalysisSpec, AnalysisStatus, ContextId, DeterministicSeedPath, Entity,
        EntityKey, EntityKind, ExtensionPayload, FiniteInterval, ModelContextRequirements,
        ModelRef, MusicalContext, MusicalRegion, PackageRef, ProvenanceSource, RealizationKind,
        RegionSupport, SourceReference, TemporalContext, TheoryRef,
    };
    use neume_transform::{TransformSort, TransformSortName, TransformSortRef, TransformTerm};

    fn context() -> MusicalContext {
        let theory = TheoryRef::new("realize.bridge", "1").unwrap();
        let model = ModelRef::new(
            &theory,
            "bridge.model",
            "1",
            ModelContextRequirements::new(),
        )
        .unwrap();
        MusicalContext::builder(
            theory,
            model,
            TemporalContext::Free,
            DeterministicSeedPath::root(1),
        )
        .build()
        .unwrap()
    }

    fn diagram(context: &MusicalContext, key: &str) -> (MusicalDiagram, EntityId) {
        let entity = Entity::new(
            context,
            EntityKey::new(key).unwrap(),
            EntityKind::new("bridge.entity").unwrap(),
            ExtensionPayload::new(),
        );
        let id = entity.id();
        let mut builder = MusicalDiagram::builder(context);
        builder.add_entity(entity).unwrap();
        (builder.build().unwrap(), id)
    }

    fn provenance() -> StructuralProvenance {
        StructuralProvenance::new(
            PackageRef::new("bridge.package", "1").unwrap(),
            StructuralOperation::new("correspond").unwrap(),
            [ProvenanceSource::whole(
                SourceReference::new("bridge.source").unwrap(),
            )],
            ExtensionPayload::new(),
        )
        .unwrap()
    }

    fn realization_fixture() -> (
        MusicalContext,
        MusicalDiagram,
        EntityId,
        MusicalRegion,
        AnalysisOverlay,
        neume_structure::AnalysisRealizationRequest,
        TransformTerm,
    ) {
        let context = context();
        let (diagram, entity_id) = diagram(&context, "abstract");
        let region = MusicalRegion::new(
            &diagram,
            RegionSupport::Interval(FiniteInterval::new(0, 1).unwrap()),
            [entity_id],
            [],
        )
        .unwrap();
        let analysis = Analysis::new(
            &context,
            &region,
            AnalysisSpec::new(
                AnalysisFrameRef::new("realize.frame", "1").unwrap(),
                AnalysisKind::new("realize.plan").unwrap(),
                ExtensionPayload::new(),
                AnalysisProvenance::new(
                    AnalysisMethod::new("authored").unwrap(),
                    PackageRef::new("bridge.package", "1").unwrap(),
                    [ProvenanceSource::whole(
                        SourceReference::new("bridge.source").unwrap(),
                    )],
                    ExtensionPayload::new(),
                )
                .unwrap(),
                AnalysisAuthority::Authored,
                AnalysisStatus::Prescriptive,
            ),
        )
        .unwrap();
        let mut overlay = AnalysisOverlay::new(&region);
        overlay.add(analysis.clone()).unwrap();
        let request = overlay
            .select_for_realization(
                analysis.id(),
                RealizationKind::new("render").unwrap(),
                ExtensionPayload::new(),
            )
            .unwrap();
        let sort = TransformSort::atom(TransformSortRef::new(
            PackageRef::new("bridge.package", "1").unwrap(),
            context.model(),
            TransformSortName::new("material").unwrap(),
        ));
        (
            context,
            diagram,
            entity_id,
            region,
            overlay,
            request,
            TransformTerm::identity(sort),
        )
    }

    #[test]
    fn finite_cost_policy_and_malformed_values_are_strict() {
        let schema = realization_schema().unwrap();
        validate_realization_schema(&schema).unwrap();
        let policy = RealizationPolicy::new(
            vec![HardConstraint::new(
                HardConstraintKind::new("range").unwrap(),
                ExtensionPayload::new(),
            )],
            vec![SoftPolicyTerm::new(
                SoftPolicyKind::new("motion").unwrap(),
                ExactQuantity::new(3, 2).unwrap(),
                ExtensionPayload::new(),
            )],
        )
        .unwrap()
        .with_tie_break_order(vec![SoftPolicyKind::new("motion").unwrap()])
        .unwrap();
        assert_eq!(
            decode_realization_policy(&schema, &encode_realization_policy(&policy)).unwrap(),
            policy
        );
        assert_eq!(
            decode_exact_cost(
                &schema,
                &encode_exact_cost(ExactCost::new(ExactQuantity::new(u64::MAX, 7).unwrap())),
            )
            .unwrap(),
            ExactCost::new(ExactQuantity::new(u64::MAX, 7).unwrap())
        );
        assert!(
            decode_exact_quantity(
                &schema,
                &record([("numerator", encode_u64(1)), ("denominator", encode_u64(0)),])
            )
            .is_err()
        );
    }

    #[test]
    fn correspondence_round_trip_preserves_scope_carriers_and_identity() {
        let schema = realization_schema().unwrap();
        let context = context();
        let (source, source_id) = diagram(&context, "source");
        let (target, target_id) = diagram(&context, "target");
        let correspondence = CorrespondenceRecord::new(
            &source,
            &target,
            [CorrespondenceBranch::new(
                source_id,
                target_id,
                ExtensionPayload::new(),
            )],
            provenance(),
        )
        .unwrap();
        let codec = CorrespondenceCodec::new(&schema, &source, &target).unwrap();
        let encoded = codec.encode(&correspondence).unwrap();
        assert_eq!(codec.decode(&encoded).unwrap(), correspondence);

        let mut tampered = encoded;
        let ModelValue::Map(fields) = &mut tampered else {
            unreachable!()
        };
        fields.insert(
            "id".to_owned(),
            encode_identity(neume_structure::CorrespondenceId::from_canonical_slice(
                b"tampered",
            )),
        );
        assert!(matches!(
            codec.decode(&tampered),
            Err(RealizeBridgeError::IdentityMismatch)
        ));
    }

    #[test]
    fn rejection_round_trip_preserves_violations_and_diagnostics() {
        let schema = realization_schema().unwrap();
        let request_id = RealizationId::from_canonical_slice(b"request");
        let rejected = RejectedCandidate::new(
            request_id,
            ExtensionPayload::new(),
            vec![
                ConstraintViolation::new(
                    HardConstraintKind::new("range").unwrap(),
                    [],
                    ExtensionPayload::new(),
                )
                .unwrap(),
            ],
            vec![TieBreakDiagnostic::new(
                SoftPolicyKind::new("spacing").unwrap(),
                ExtensionPayload::new(),
                ExtensionPayload::new(),
            )],
        )
        .unwrap();
        assert_eq!(
            decode_rejected_candidate(&schema, &encode_rejected_candidate(&rejected)).unwrap(),
            rejected
        );
    }

    #[test]
    fn request_and_full_result_round_trip_through_existing_codecs() {
        let (context, abstract_diagram, abstract_id, region, overlay, analysis_request, transform) =
            realization_fixture();
        let request = RealizationRequest::new(
            analysis_request,
            RealizationRequestSpec::new(
                abstract_diagram.clone(),
                context.model().clone(),
                context.ensemble().clone(),
                transform,
                RealizationPolicy::default(),
                DeterministicSeedPath::root(42),
                provenance(),
            ),
        )
        .unwrap();
        let realization = realization_schema().unwrap();
        let analysis = crate::analysis_schema().unwrap();
        let transform_schema = crate::transform_schema().unwrap();
        let diagram_schema = crate::diagram_schema().unwrap();
        let models = [context.model().clone()];
        let codec = RealizationCodec::new(
            &realization,
            &analysis,
            &transform_schema,
            &diagram_schema,
            &context,
            &abstract_diagram,
            &region,
            &overlay,
            &models,
        )
        .unwrap();
        let encoded_request = codec.encode_request(&request).unwrap();
        assert_eq!(codec.decode_request(&encoded_request).unwrap(), request);
        let mut tampered_request = encoded_request;
        let ModelValue::Map(fields) = &mut tampered_request else {
            unreachable!()
        };
        fields.insert(
            "id".to_owned(),
            encode_identity(RealizationId::from_canonical_slice(b"tampered-request")),
        );
        assert!(matches!(
            codec.decode_request(&tampered_request),
            Err(RealizeBridgeError::StoredIdentityMismatch(
                "realization request"
            ))
        ));

        let (concrete, concrete_id) = diagram(&context, "concrete");
        let correspondence = CorrespondenceRecord::new(
            &abstract_diagram,
            &concrete,
            [CorrespondenceBranch::new(
                abstract_id,
                concrete_id,
                ExtensionPayload::new(),
            )],
            provenance(),
        )
        .unwrap();
        let trace_step = neume_transform::TransformTraceStep::new(
            request.id(),
            context.id(),
            request.transform().clone(),
            [abstract_id],
            [concrete_id],
            PackageRef::new("bridge.package", "1").unwrap(),
            ExtensionPayload::new(),
        )
        .unwrap();
        let derivation = DerivationStep::new(
            request.id(),
            [],
            trace_step.clone(),
            ExtensionPayload::new(),
            provenance(),
        )
        .unwrap();
        let trace = ConcreteEntityTrace::new(
            concrete_id,
            [abstract_id],
            correspondence.id(),
            derivation.id(),
            trace_step.id(),
        )
        .unwrap();
        let result = RealizationResult::new(
            &request,
            &abstract_diagram,
            concrete,
            correspondence,
            [derivation],
            [trace],
            [EntityAssignment::new(
                concrete_id,
                AssignmentRole::new("instrument").unwrap(),
                ExtensionPayload::new(),
            )],
            ExactCost::new(ExactQuantity::new(3, 2).unwrap()),
            [TieBreakDiagnostic::new(
                SoftPolicyKind::new("stable-order").unwrap(),
                ExtensionPayload::new(),
                ExtensionPayload::new(),
            )],
            provenance(),
        )
        .unwrap();
        let encoded_result = codec.encode_result(&result).unwrap();
        assert_eq!(codec.decode_result(&encoded_result).unwrap(), result);
        let mut tampered_result = encoded_result;
        let ModelValue::Map(fields) = &mut tampered_result else {
            unreachable!()
        };
        fields.insert(
            "request_id".to_owned(),
            encode_identity(RealizationId::from_canonical_slice(b"wrong-request")),
        );
        assert!(codec.decode_result(&tampered_result).is_err());

        let mut tampered_context = codec.encode_result(&result).unwrap();
        let ModelValue::Map(fields) = &mut tampered_context else {
            unreachable!()
        };
        fields.insert(
            "context_id".to_owned(),
            encode_identity(ContextId::from_parent(context.id(), &CanonicalBytes::new())),
        );
        assert!(matches!(
            codec.decode_result(&tampered_context),
            Err(RealizeBridgeError::InvalidCarrier {
                kind: "realization result",
                ..
            })
        ));
    }
}
