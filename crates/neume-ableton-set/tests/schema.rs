//! Strict selected-scope schema, canonicalization, and bounds tests.

use std::collections::BTreeSet;

use neume_ableton_set::{
    BoundaryCapabilityStatus, CapabilityGate, DetailText, LiveSourceReference,
    MAX_ARRANGEMENT_PLACEMENTS, MAX_DEVICE_PARAMETERS, MAX_DOCUMENT_BYTES, MAX_SESSION_PLACEMENTS,
    RequirementStatus, SchemaError, SelectedSetScope, SetCapability, SetRequirement,
};

const FIXTURE: &[u8] = include_bytes!("fixtures/selected-scope-v1.json");

fn fixture() -> SelectedSetScope {
    SelectedSetScope::from_json(FIXTURE).expect("fixture must satisfy the strict schema")
}

#[test]
fn complete_fixture_round_trip_preserves_every_field() {
    let scope = fixture();
    let encoded = scope.to_json().expect("validated scope must serialize");
    let decoded = SelectedSetScope::from_json(&encoded).expect("serialized scope must parse");

    assert_eq!(decoded, scope);
    assert_eq!(scope.tracks.len(), 2);
    assert_eq!(scope.scenes.len(), 1);
    assert_eq!(scope.clips.len(), 2);
    assert_eq!(scope.session_placements.len(), 1);
    assert_eq!(scope.arrangement_placements.len(), 1);
    assert_eq!(scope.tempo.len(), 2);
    assert_eq!(scope.meter.len(), 1);
    assert!(scope.tuning.is_some());
    assert_eq!(scope.automation.len(), 1);
    assert_eq!(scope.devices[0].parameters.len(), 1);
    assert_eq!(scope.assets.len(), 1);
    assert_eq!(scope.requirements.len(), 1);
    assert_eq!(scope.losses.len(), 1);
}

#[test]
fn capability_matrix_has_exact_complete_coverage() {
    let scope = fixture();
    let expected: Vec<_> = SetCapability::ALL.into_iter().collect();
    let actual: Vec<_> = scope
        .capabilities
        .iter()
        .map(|gate| gate.capability)
        .collect();
    let unique: BTreeSet<_> = actual.iter().copied().collect();

    assert_eq!(SetCapability::ALL.len(), 12);
    assert_eq!(actual, expected);
    assert_eq!(unique.len(), SetCapability::ALL.len());
}

#[test]
fn canonical_digest_is_stable_and_field_sensitive() {
    let scope = fixture();
    let first = scope.scope_digest().expect("fixture digest");
    assert_eq!(
        first.0.to_string(),
        "1fb041077e47e3c17708af1fb6391c86281fe6e84cd761f3f2a624427aeae23c"
    );
    let second = fixture().scope_digest().expect("fixture digest");
    assert_eq!(first, second);

    let mut changed = scope;
    changed.tracks[0].name = neume_ableton_set::LiveName::new("Changed").unwrap();
    assert_ne!(first, changed.scope_digest().expect("changed digest"));
}

#[test]
fn unknown_fields_and_malformed_digests_are_rejected() {
    let mut top_level: serde_json::Value = serde_json::from_slice(FIXTURE).unwrap();
    top_level["transport"] = serde_json::json!("json_rpc");
    let error = SelectedSetScope::from_json(&serde_json::to_vec(&top_level).unwrap()).unwrap_err();
    assert!(error.to_string().contains("unknown field"));

    let mut nested: serde_json::Value = serde_json::from_slice(FIXTURE).unwrap();
    nested["tracks"][0]["sdk_handle"] = serde_json::json!(77);
    let error = SelectedSetScope::from_json(&serde_json::to_vec(&nested).unwrap()).unwrap_err();
    assert!(error.to_string().contains("unknown field"));

    let mut digest: serde_json::Value = serde_json::from_slice(FIXTURE).unwrap();
    digest["set_revision"] =
        serde_json::json!("000000000000000000000000000000000000000000000000000000000000000A");
    let error = SelectedSetScope::from_json(&serde_json::to_vec(&digest).unwrap()).unwrap_err();
    assert!(error.to_string().contains("lowercase hexadecimal"));
}

#[test]
fn live_13_step_sequencer_content_cannot_be_imported_as_a_midi_note_list() {
    let mut scope: serde_json::Value = serde_json::from_slice(FIXTURE).unwrap();
    scope["clips"][1]["content"] = serde_json::json!({ "kind": "step_sequencer" });
    let error = SelectedSetScope::from_json(&serde_json::to_vec(&scope).unwrap()).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unknown variant `step_sequencer`")
    );
}

#[test]
fn noncanonical_values_and_order_are_rejected() {
    let mut rational: serde_json::Value = serde_json::from_slice(FIXTURE).unwrap();
    rational["tempo"][0]["at"] = serde_json::json!({ "numerator": 2, "denominator": 2 });
    let error = SelectedSetScope::from_json(&serde_json::to_vec(&rational).unwrap()).unwrap_err();
    assert!(error.to_string().contains("reduced rational"));

    let mut scope = fixture();
    scope.tracks.swap(0, 1);
    assert!(matches!(
        scope.validate(),
        Err(SchemaError::NonCanonicalOrder { field: "tracks" })
    ));

    let mut pitch: serde_json::Value = serde_json::from_slice(FIXTURE).unwrap();
    pitch["clips"][1]["content"]["notes"][0]["pitch"] = serde_json::json!(128);
    let error = SelectedSetScope::from_json(&serde_json::to_vec(&pitch).unwrap()).unwrap_err();
    assert!(error.to_string().contains("MIDI note pitch"));
}

#[test]
fn unsupported_capabilities_require_explicit_accounting() {
    let mut scope = fixture();
    scope.capabilities[7] = CapabilityGate {
        capability: SetCapability::Tuning,
        status: BoundaryCapabilityStatus::Unsupported {
            reason: DetailText::new("Tuning access is not verified").unwrap(),
        },
    };
    scope.requirements.clear();
    scope.losses.clear();
    assert!(matches!(
        scope.validate(),
        Err(SchemaError::UnaccountedCapability {
            capability: "tuning"
        })
    ));

    scope.requirements.push(SetRequirement {
        code: neume_ableton_set::AccountingCode::new("tuning_support").unwrap(),
        capability: SetCapability::Tuning,
        status: RequirementStatus::Unsatisfied,
        detail: DetailText::new("A future SDK audit must verify tuning access").unwrap(),
        affected: vec![LiveSourceReference::Tuning {
            id: scope.tuning.as_ref().unwrap().id.clone(),
        }],
    });
    assert!(scope.validate().is_ok());
}

#[test]
fn accounting_references_must_resolve_inside_the_scope() {
    let mut scope = fixture();
    scope.requirements[0].affected = vec![LiveSourceReference::Track {
        id: neume_ableton_set::TrackSourceId::new("track:absent").unwrap(),
    }];
    assert!(matches!(
        scope.validate(),
        Err(SchemaError::MissingReference {
            field: "requirement or loss accounting",
            target: "track",
            ..
        })
    ));
}

#[test]
fn document_and_aggregate_collection_bounds_are_enforced() {
    let oversized_document = vec![b' '; MAX_DOCUMENT_BYTES + 1];
    assert!(matches!(
        SelectedSetScope::from_json(&oversized_document),
        Err(SchemaError::BoundExceeded {
            field: "Set boundary document",
            ..
        })
    ));

    let mut session = fixture();
    session.session_placements =
        vec![session.session_placements[0].clone(); MAX_SESSION_PLACEMENTS + 1];
    assert!(matches!(
        session.validate(),
        Err(SchemaError::BoundExceeded {
            field: "session placements",
            ..
        })
    ));

    let mut arrangement = fixture();
    arrangement.arrangement_placements =
        vec![arrangement.arrangement_placements[0].clone(); MAX_ARRANGEMENT_PLACEMENTS + 1];
    assert!(matches!(
        arrangement.validate(),
        Err(SchemaError::BoundExceeded {
            field: "arrangement placements",
            ..
        })
    ));

    let mut parameters = fixture();
    parameters.devices[0].parameters =
        vec![parameters.devices[0].parameters[0].clone(); MAX_DEVICE_PARAMETERS + 1];
    assert!(matches!(
        parameters.validate(),
        Err(SchemaError::BoundExceeded {
            field: "device parameters",
            ..
        })
    ));
}
