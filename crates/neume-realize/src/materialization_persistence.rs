//! Verified persistence for immutable event-bearing materialization plans.
//!
//! The native carrier retains the exact event payloads, continuous controls,
//! output fingerprints, structural provenance, and selected realization
//! evidence. Decoding reconstructs and validates a plan directly. It never
//! invokes a candidate generator, search engine, or materializer.

use std::marker::PhantomData;
use std::sync::Arc;

use neume_core::{Event, Pattern};
use panproto_schema::{EdgeRule, Protocol, Schema, SchemaBuilder, SchemaError};
use serde::{Deserialize, Serialize};

use crate::{
    ControlSignal, MaterializationDraft, MaterializationError, MaterializationPlan,
    MaterializationUse, OutputProvenance, RealizationResult,
};

const FORMAT_VERSION: u32 = 1;
const PROTOCOL_NAME: &str = "neume_materialization_plan_v1";

/// Native codec for one concrete event sort's immutable materialization plans.
#[derive(Clone, Copy, Debug, Default)]
pub struct MaterializationPlanCodec<E: Event>(PhantomData<fn() -> E>);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(bound(serialize = "E: Event", deserialize = "E: Event"))]
struct Envelope<E: Event> {
    protocol: String,
    format_version: u32,
    event_sort: String,
    plan_id: neume_structure::RealizationId,
    realization: RealizationResult,
    pattern: Pattern<E>,
    controls: Vec<ControlSignal>,
    provenance: Vec<OutputProvenance>,
}

/// A reference-counted materialization plan shared by all downstream uses.
///
/// Each call to [`Self::for_use`] clones only the `Arc`. Playback, export,
/// highlighting, rendering, and history therefore observe the same decoded
/// events and provenance object.
#[derive(Clone, Debug)]
pub struct SharedMaterializationPlan<E: Event> {
    plan: Arc<MaterializationPlan<E>>,
}

impl<E: Event> SharedMaterializationPlan<E> {
    /// Wrap one validated plan for shared downstream use.
    #[must_use]
    pub fn new(plan: MaterializationPlan<E>) -> Self {
        Self {
            plan: Arc::new(plan),
        }
    }

    /// Borrow the shared immutable plan.
    #[must_use]
    pub fn plan(&self) -> &MaterializationPlan<E> {
        self.plan.as_ref()
    }

    /// Clone the exact plan handle for one named downstream use.
    #[must_use]
    pub fn for_use(&self, usage: MaterializationUse) -> Arc<MaterializationPlan<E>> {
        let _ = self.plan.for_use(usage);
        Arc::clone(&self.plan)
    }
}

/// Invalid materialization-plan wire, event sort, or content identity.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MaterializationPlanCodecError {
    /// JSON syntax or carrier shape is invalid.
    #[error("invalid materialization-plan wire: {0}")]
    InvalidWire(String),
    /// The Panproto protocol identifier is not this codec's protocol.
    #[error("unexpected materialization protocol `{0}`")]
    UnexpectedProtocol(String),
    /// The wire revision is not supported.
    #[error("unsupported materialization-plan format revision {0}")]
    UnsupportedVersion(u32),
    /// The persisted concrete event sort does not match `E`.
    #[error("event sort mismatch: stored `{stored}`, expected `{expected}`")]
    EventSortMismatch {
        /// Event sort in the carrier.
        stored: String,
        /// Event sort requested by the decoder.
        expected: String,
    },
    /// The reconstructed plan identity differs from the stored identity.
    #[error("materialization-plan identity mismatch: stored `{stored}`, expected `{expected}`")]
    PlanIdentityMismatch {
        /// Identity in the carrier.
        stored: neume_structure::RealizationId,
        /// Identity derived from decoded content.
        expected: neume_structure::RealizationId,
    },
    /// Decoded outputs and provenance do not form a valid materialization.
    #[error(transparent)]
    InvalidMaterialization(#[from] MaterializationError),
}

impl<E: Event> MaterializationPlanCodec<E> {
    /// Encode a complete plan into deterministic canonical JSON bytes.
    ///
    /// The payload is the native instance carrier for
    /// [`materialization_plan_schema`]. Every event field and every
    /// provenance fingerprint is included.
    ///
    /// # Errors
    ///
    /// Returns [`MaterializationPlanCodecError::InvalidWire`] if a custom
    /// event serializer cannot produce JSON.
    pub fn encode(plan: &MaterializationPlan<E>) -> Result<Vec<u8>, MaterializationPlanCodecError> {
        let envelope = Envelope {
            protocol: PROTOCOL_NAME.to_owned(),
            format_version: FORMAT_VERSION,
            event_sort: E::event_sort_name().to_owned(),
            plan_id: plan.id(),
            realization: plan.realization().clone(),
            pattern: plan.pattern().clone(),
            controls: plan.controls().to_vec(),
            provenance: plan.provenance().to_vec(),
        };
        canonical_json_bytes(&envelope).map_err(MaterializationPlanCodecError::InvalidWire)
    }

    /// Decode, revalidate, and identity-check a plan without realizing again.
    ///
    /// # Errors
    ///
    /// Rejects malformed data, another protocol or revision, another event
    /// sort, invalid realization evidence, incomplete output provenance, and
    /// any payload or fingerprint change that no longer matches `plan_id`.
    pub fn decode(bytes: &[u8]) -> Result<MaterializationPlan<E>, MaterializationPlanCodecError> {
        let envelope = serde_json::from_slice::<Envelope<E>>(bytes)
            .map_err(|error| MaterializationPlanCodecError::InvalidWire(error.to_string()))?;
        if envelope.protocol != PROTOCOL_NAME {
            return Err(MaterializationPlanCodecError::UnexpectedProtocol(
                envelope.protocol,
            ));
        }
        if envelope.format_version != FORMAT_VERSION {
            return Err(MaterializationPlanCodecError::UnsupportedVersion(
                envelope.format_version,
            ));
        }
        let expected_sort = E::event_sort_name();
        if envelope.event_sort != expected_sort {
            return Err(MaterializationPlanCodecError::EventSortMismatch {
                stored: envelope.event_sort,
                expected: expected_sort.to_owned(),
            });
        }
        let stored_id = envelope.plan_id;
        let plan = MaterializationPlan::new(
            &envelope.realization,
            MaterializationDraft {
                pattern: envelope.pattern,
                controls: envelope.controls,
                provenance: envelope.provenance,
            },
        )?;
        if plan.id() != stored_id {
            return Err(MaterializationPlanCodecError::PlanIdentityMismatch {
                stored: stored_id,
                expected: plan.id(),
            });
        }
        Ok(plan)
    }

    /// Decode directly into a reference-counted shared plan.
    ///
    /// # Errors
    ///
    /// Returns every error documented by [`Self::decode`].
    pub fn decode_shared(
        bytes: &[u8],
    ) -> Result<SharedMaterializationPlan<E>, MaterializationPlanCodecError> {
        Self::decode(bytes).map(SharedMaterializationPlan::new)
    }
}

/// Strict Panproto schema for persisted event-bearing materialization plans.
///
/// The schema closes the carrier graph over ordered event, control, and
/// provenance collections. `event_payload` is the coproduct point at which a
/// concrete [`Event::event_sort_name`] schema is installed. Extension values
/// are recursive because package-owned output fingerprints and decisions may
/// contain nested records and sequences.
///
/// # Errors
///
/// Returns a Panproto schema validation error if this checked declaration is
/// internally inconsistent.
pub fn materialization_plan_schema() -> Result<Schema, SchemaError> {
    let kinds = vec![
        "record".to_owned(),
        "sequence".to_owned(),
        "sum".to_owned(),
        "scalar".to_owned(),
    ];
    let protocol = Protocol {
        name: PROTOCOL_NAME.to_owned(),
        schema_theory: "ThNeumeMaterializationPlan".to_owned(),
        instance_theory: "ThNeumeMaterializationPlanInstance".to_owned(),
        edge_rules: vec![
            EdgeRule {
                edge_kind: "field".to_owned(),
                src_kinds: vec!["record".to_owned(), "sum".to_owned()],
                tgt_kinds: kinds.clone(),
            },
            EdgeRule {
                edge_kind: "contains".to_owned(),
                src_kinds: vec!["sequence".to_owned()],
                tgt_kinds: kinds,
            },
        ],
        obj_kinds: vec!["record".to_owned(), "sequence".to_owned(), "sum".to_owned()],
        has_order: true,
        has_coproducts: true,
        has_recursion: true,
        nominal_identity: true,
        ..Protocol::default()
    };

    SchemaBuilder::new(&protocol)
        .entry("materialization_plan")
        .vertex("materialization_plan", "record", None)?
        .vertex("realization_result", "record", None)?
        .vertex("pattern", "record", None)?
        .vertex("events", "sequence", None)?
        .vertex("event_payload", "sum", None)?
        .vertex("controls", "sequence", None)?
        .vertex("control_signal", "record", None)?
        .vertex("control_points", "sequence", None)?
        .vertex("control_point", "record", None)?
        .vertex("provenance_rows", "sequence", None)?
        .vertex("output_provenance", "record", None)?
        .vertex("output_reference", "sum", None)?
        .vertex("abstract_entities", "sequence", None)?
        .vertex("extension_payload", "record", None)?
        .vertex("extension_fields", "sequence", None)?
        .vertex("extension_field", "record", None)?
        .vertex("extension_value", "sum", None)?
        .vertex("extension_sequence", "sequence", None)?
        .vertex("text", "scalar", None)?
        .vertex("integer", "scalar", None)?
        .vertex("count", "scalar", None)?
        .vertex("boolean", "scalar", None)?
        .vertex("ratio", "scalar", None)?
        .vertex("identity", "scalar", None)?
        .edge("materialization_plan", "text", "field", Some("protocol"))?
        .edge(
            "materialization_plan",
            "integer",
            "field",
            Some("format_version"),
        )?
        .edge("materialization_plan", "text", "field", Some("event_sort"))?
        .edge("materialization_plan", "identity", "field", Some("plan_id"))?
        .edge(
            "materialization_plan",
            "realization_result",
            "field",
            Some("realization"),
        )?
        .edge("materialization_plan", "pattern", "field", Some("pattern"))?
        .edge(
            "materialization_plan",
            "controls",
            "field",
            Some("controls"),
        )?
        .edge(
            "materialization_plan",
            "provenance_rows",
            "field",
            Some("provenance"),
        )?
        .edge("pattern", "text", "field", Some("name"))?
        .edge("pattern", "events", "field", Some("events"))?
        .edge("events", "event_payload", "contains", Some("event"))?
        .edge("controls", "control_signal", "contains", Some("control"))?
        .edge("control_signal", "text", "field", Some("control"))?
        .edge("control_signal", "control_points", "field", Some("points"))?
        .edge("control_points", "control_point", "contains", Some("point"))?
        .edge("control_point", "integer", "field", Some("tick"))?
        .edge("control_point", "extension_payload", "field", Some("value"))?
        .edge(
            "provenance_rows",
            "output_provenance",
            "contains",
            Some("row"),
        )?
        .edge(
            "output_provenance",
            "output_reference",
            "field",
            Some("output"),
        )?
        .edge("output_reference", "integer", "field", Some("event_index"))?
        .edge(
            "output_reference",
            "integer",
            "field",
            Some("control_index"),
        )?
        .edge(
            "output_provenance",
            "extension_payload",
            "field",
            Some("output_fingerprint"),
        )?
        .edge(
            "output_provenance",
            "abstract_entities",
            "field",
            Some("abstract_entities"),
        )?
        .edge("abstract_entities", "identity", "contains", Some("entity"))?
        .edge(
            "output_provenance",
            "identity",
            "field",
            Some("concrete_entity"),
        )?
        .edge(
            "output_provenance",
            "identity",
            "field",
            Some("transform_step_id"),
        )?
        .edge(
            "output_provenance",
            "identity",
            "field",
            Some("correspondence_id"),
        )?
        .edge(
            "output_provenance",
            "identity",
            "field",
            Some("derivation_node_id"),
        )?
        .edge("output_provenance", "identity", "field", Some("request_id"))?
        .edge("output_provenance", "identity", "field", Some("result_id"))?
        .edge(
            "output_provenance",
            "extension_payload",
            "field",
            Some("decisions"),
        )?
        .edge(
            "extension_payload",
            "extension_fields",
            "field",
            Some("fields"),
        )?
        .edge(
            "extension_fields",
            "extension_field",
            "contains",
            Some("field"),
        )?
        .edge("extension_field", "text", "field", Some("key"))?
        .edge("extension_field", "extension_value", "field", Some("value"))?
        .edge(
            "extension_value",
            "extension_payload",
            "field",
            Some("record"),
        )?
        .edge("extension_value", "boolean", "field", Some("boolean"))?
        .edge("extension_value", "integer", "field", Some("integer"))?
        .edge("extension_value", "count", "field", Some("count"))?
        .edge("extension_value", "ratio", "field", Some("ratio"))?
        .edge("extension_value", "text", "field", Some("text"))?
        .edge("extension_value", "text", "field", Some("symbol"))?
        .edge(
            "extension_value",
            "extension_sequence",
            "field",
            Some("sequence"),
        )?
        .edge(
            "extension_sequence",
            "extension_value",
            "contains",
            Some("value"),
        )?
        .build()
}

pub(crate) fn canonical_json_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let value = serde_json::to_value(value).map_err(|error| error.to_string())?;
    let mut output = Vec::new();
    write_canonical_json(&value, &mut output)?;
    Ok(output)
}

fn write_canonical_json(value: &serde_json::Value, output: &mut Vec<u8>) -> Result<(), String> {
    match value {
        serde_json::Value::Null => output.extend_from_slice(b"null"),
        serde_json::Value::Bool(value) => {
            output.extend_from_slice(if *value { b"true" } else { b"false" });
        }
        serde_json::Value::Number(value) => output.extend_from_slice(value.to_string().as_bytes()),
        serde_json::Value::String(value) => {
            output.extend_from_slice(
                serde_json::to_string(value)
                    .map_err(|error| error.to_string())?
                    .as_bytes(),
            );
        }
        serde_json::Value::Array(values) => {
            output.push(b'[');
            for (index, value) in values.iter().enumerate() {
                if index != 0 {
                    output.push(b',');
                }
                write_canonical_json(value, output)?;
            }
            output.push(b']');
        }
        serde_json::Value::Object(values) => {
            output.push(b'{');
            let mut keys = values.keys().collect::<Vec<_>>();
            keys.sort_unstable();
            for (index, key) in keys.into_iter().enumerate() {
                if index != 0 {
                    output.push(b',');
                }
                output.extend_from_slice(
                    serde_json::to_string(key)
                        .map_err(|error| error.to_string())?
                        .as_bytes(),
                );
                output.push(b':');
                write_canonical_json(&values[key], output)?;
            }
            output.push(b'}');
        }
    }
    Ok(())
}
