#![no_main]

use libfuzzer_sys::fuzz_target;
use neume_core::SemanticId;
use neume_panproto::{
    analysis_schema, context_schema, decode_analysis_spec, decode_exact_cost,
    decode_extension_value, decode_identity, decode_package_projection, decode_region_support,
    decode_transform_sort, decode_tuning_reference, diagram_schema, identity_schema,
    package_schema, realization_schema, region_schema, transform_schema,
};

fuzz_target!(|data: &[u8]| {
    let Ok(value) = serde_json::from_slice(data) else {
        return;
    };

    if let Ok(schema) = identity_schema() {
        let _ = decode_identity::<SemanticId>(&schema, &value);
    }
    if let Ok(schema) = context_schema() {
        let _ = decode_tuning_reference(&schema, &value);
    }
    if let Ok(schema) = diagram_schema() {
        let _ = decode_extension_value(&schema, &value);
    }
    if let Ok(schema) = region_schema() {
        let _ = decode_region_support(&schema, &value);
    }
    if let Ok(schema) = analysis_schema() {
        let _ = decode_analysis_spec(&schema, &value);
    }
    if let Ok(schema) = package_schema() {
        let _ = decode_package_projection(&schema, &value);
    }
    if let Ok(schema) = realization_schema() {
        let _ = decode_exact_cost(&schema, &value);
    }
    if let Ok(schema) = transform_schema() {
        let _ = decode_transform_sort(&schema, &[], &value);
    }
});
