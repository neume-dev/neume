//! Panproto ownership boundary for Neume's generalized structural values.
//!
//! This crate owns schemas and wire adapters for the generalized identity,
//! context, diagram, region, analysis, transform, realization, and package
//! families. Other crates retain purpose-specific Panproto integrations for
//! core event schemas, denotation, history, foreign languages, effects, and
//! ologs. Runtime semantic carriers remain native Rust values, and no Panproto
//! work runs in the audio callback.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod analysis;
mod context;
mod diagram;
mod identity;
mod package;
mod realize;
mod region;
mod roundtrip;
mod transform;

pub use analysis::{
    AnalysisBridgeError, AnalysisCodec, analysis_protocol, analysis_schema, decode_analysis,
    decode_analysis_authority, decode_analysis_derivation_edge, decode_analysis_kind,
    decode_analysis_method, decode_analysis_overlay, decode_analysis_provenance,
    decode_analysis_realization_request, decode_analysis_spec, decode_analysis_status,
    decode_confidence, decode_provenance_source, decode_realization_kind, decode_source_reference,
    decode_source_span, encode_analysis, encode_analysis_authority,
    encode_analysis_derivation_edge, encode_analysis_kind, encode_analysis_method,
    encode_analysis_overlay, encode_analysis_provenance, encode_analysis_realization_request,
    encode_analysis_spec, encode_analysis_status, encode_confidence, encode_provenance_source,
    encode_realization_kind, encode_source_reference, encode_source_span, validate_analysis_schema,
};
pub use context::{
    ContextBridgeError, context_protocol, context_schema, decode_analysis_frame_ref,
    decode_capability_coordinate, decode_capability_range, decode_ensemble_capabilities,
    decode_instrument_capabilities, decode_instrument_demand, decode_model_ref,
    decode_model_requirements, decode_musical_context, decode_package_ref, decode_seed_path,
    decode_temporal_context, decode_theory_ref, decode_tuning_reference, encode_analysis_frame_ref,
    encode_capability_coordinate, encode_capability_range, encode_ensemble_capabilities,
    encode_instrument_capabilities, encode_instrument_demand, encode_model_ref,
    encode_model_requirements, encode_musical_context, encode_package_ref, encode_seed_path,
    encode_temporal_context, encode_theory_ref, encode_tuning_reference, validate_context_schema,
};
pub use diagram::{
    DiagramBridgeError, DiagramCodec, decode_diagram_scope, decode_entity, decode_entity_key,
    decode_entity_kind, decode_extension_key, decode_extension_payload, decode_extension_text,
    decode_extension_value, decode_musical_diagram, decode_relation, decode_relation_endpoint,
    decode_relation_key, decode_relation_kind, diagram_protocol, diagram_schema,
    encode_diagram_scope, encode_entity, encode_entity_key, encode_entity_kind,
    encode_extension_key, encode_extension_payload, encode_extension_text, encode_extension_value,
    encode_musical_diagram, encode_relation, encode_relation_endpoint, encode_relation_key,
    encode_relation_kind, validate_diagram_schema,
};
pub use identity::{
    IdentityBridgeError, IdentityKind, PanprotoIdentity, decode_identity, encode_identity,
    identity_protocol, identity_schema, validate_identity_schema,
};
pub use package::{
    PackageBridgeError, PackageProjectionCodec, decode_component_projection,
    decode_model_dependency_projection, decode_model_evidence_fingerprint, decode_model_projection,
    decode_package_projection, decode_registry_projection, encode_component_projection,
    encode_model_dependency_projection, encode_model_evidence_fingerprint, encode_model_projection,
    encode_package_projection, encode_registry_projection, package_protocol, package_schema,
    validate_package_schema,
};
pub use realize::{
    CorrespondenceCodec, RealizationCodec, RealizeBridgeError, decode_assignment_role,
    decode_concrete_entity_trace, decode_constraint_violation, decode_correspondence_branch,
    decode_derivation_step, decode_entity_assignment, decode_exact_cost, decode_exact_quantity,
    decode_hard_constraint, decode_hard_constraint_kind, decode_realization_policy,
    decode_rejected_candidate, decode_soft_policy_kind, decode_soft_policy_term,
    decode_structural_operation, decode_structural_provenance, decode_tie_break_diagnostic,
    encode_assignment_role, encode_concrete_entity_trace, encode_constraint_violation,
    encode_correspondence_branch, encode_derivation_step, encode_entity_assignment,
    encode_exact_cost, encode_exact_quantity, encode_hard_constraint, encode_hard_constraint_kind,
    encode_realization_policy, encode_rejected_candidate, encode_soft_policy_kind,
    encode_soft_policy_term, encode_structural_operation, encode_structural_provenance,
    encode_tie_break_diagnostic, realization_protocol, realization_schema,
    validate_realization_schema,
};
pub use region::{
    RegionBridgeError, RegionCodec, decode_cycle_form, decode_cyclic_support,
    decode_disjoint_support, decode_finite_interval, decode_hierarchy_node, decode_live_horizon,
    decode_musical_region, decode_region_support, decode_stroke_class, decode_tick_range,
    encode_cycle_form, encode_cyclic_support, encode_disjoint_support, encode_finite_interval,
    encode_hierarchy_node, encode_live_horizon, encode_musical_region, encode_region_support,
    encode_stroke_class, encode_tick_range, region_protocol, region_schema, validate_region_schema,
};
pub use roundtrip::{
    CoverageClass, STRUCTURAL_COVERAGE, StructuralCoverage, StructuralHarnessError,
    StructuralRoundTripHarness, UnknownExtensionBehavior, round_trip_context,
    structural_coverage_inventory,
};
pub use transform::{
    TransformBridgeError, TransformCodec, decode_transform_sort, decode_transform_term,
    encode_transform_signature, encode_transform_sort, encode_transform_term,
    encode_transform_trace_step, transform_protocol, transform_schema, validate_transform_schema,
};
