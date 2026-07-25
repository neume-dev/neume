//! Panproto ownership boundary for Neume's generalized structural values.
//!
//! This crate owns Panproto schemas and wire adapters. Structural and runtime
//! crates remain Panproto-independent and expose only their native Rust
//! carriers.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod analysis;
mod context;
mod diagram;
mod identity;
mod region;
mod roundtrip;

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
    decode_ensemble_capabilities, decode_model_ref, decode_model_requirements,
    decode_musical_context, decode_package_ref, decode_seed_path, decode_temporal_context,
    decode_theory_ref, decode_tuning_reference, encode_analysis_frame_ref,
    encode_ensemble_capabilities, encode_model_ref, encode_model_requirements,
    encode_musical_context, encode_package_ref, encode_seed_path, encode_temporal_context,
    encode_theory_ref, encode_tuning_reference, validate_context_schema,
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
