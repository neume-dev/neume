//! Revision-checked patch round-trip and atomicity tests.

use std::str::FromStr;

use neume_ableton_set::{
    AccountingCode, BoundaryCapabilityStatus, CapabilityGate, DetailText, LiveName,
    LiveSourceReference, LossDisposition, PatchError, PatchOperation, RequirementStatus,
    ScopeDigest, SelectedSetScope, SetCapability, SetLoss, SetPatch, SetRequirement,
    SetRevisionDigest, Sha256Digest,
};

const FIXTURE: &[u8] = include_bytes!("fixtures/selected-scope-v1.json");

fn fixture() -> SelectedSetScope {
    SelectedSetScope::from_json(FIXTURE).unwrap()
}

fn revision(last: char) -> SetRevisionDigest {
    let text = format!("{}{}", "0".repeat(63), last);
    SetRevisionDigest(Sha256Digest::from_str(&text).unwrap())
}

fn rename_patch(scope: &SelectedSetScope) -> SetPatch {
    let mut track = scope.tracks[0].clone();
    track.name = LiveName::new("Renamed lead").unwrap();
    SetPatch {
        schema_version: 1,
        expected_revision: scope.set_revision,
        expected_scope_digest: scope.scope_digest().unwrap(),
        result_revision: revision('2'),
        operations: vec![PatchOperation::PutTrack { track }],
        requirements: Vec::new(),
        losses: Vec::new(),
    }
}

#[test]
fn exact_patch_round_trips_and_applies_atomically() {
    let scope = fixture();
    let original = scope.clone();
    let patch = rename_patch(&scope);
    let encoded = patch.to_json().expect("patch must serialize");
    let decoded = SetPatch::from_json(&encoded).expect("patch must parse");
    assert_eq!(decoded, patch);

    let result = decoded.apply(&scope).expect("exact patch must apply");
    assert_eq!(scope, original, "borrowed input must remain untouched");
    assert_eq!(result.tracks[0].name.as_str(), "Renamed lead");
    assert_eq!(result.set_revision, revision('2'));
    assert_eq!(result.selection.captured_from_revision, revision('2'));
    result.validate().unwrap();
}

#[test]
fn stale_revision_and_scope_digest_are_rejected() {
    let scope = fixture();
    let mut stale = rename_patch(&scope);
    stale.expected_revision = revision('3');
    assert!(matches!(
        stale.apply(&scope),
        Err(PatchError::StaleRevision { .. })
    ));

    let mut wrong_digest = rename_patch(&scope);
    wrong_digest.expected_scope_digest = ScopeDigest(Sha256Digest::from_bytes([9; 32]));
    assert!(matches!(
        wrong_digest.apply(&scope),
        Err(PatchError::ScopeDigestMismatch { .. })
    ));
}

#[test]
fn invalid_candidate_publishes_no_partial_value() {
    let scope = fixture();
    let original = scope.clone();
    let mut patch = rename_patch(&scope);
    let mut track = scope.tracks[0].clone();
    track.parent_group_id = Some(neume_ableton_set::TrackSourceId::new("track:missing").unwrap());
    patch.operations = vec![PatchOperation::PutTrack { track }];

    assert!(matches!(patch.apply(&scope), Err(PatchError::Schema(_))));
    assert_eq!(scope, original);
}

#[test]
fn blocked_patch_round_trips_but_apply_rejects_before_change() {
    let scope = fixture();
    let mut patch = rename_patch(&scope);
    patch.requirements.push(SetRequirement {
        code: AccountingCode::new("user_confirmation").unwrap(),
        capability: SetCapability::Tracks,
        status: RequirementStatus::Unsatisfied,
        detail: DetailText::new("The user has not approved this rename").unwrap(),
        affected: Vec::new(),
    });
    let encoded = patch.to_json().expect("blocked proposal must serialize");
    let decoded = SetPatch::from_json(&encoded).expect("blocked proposal must parse");
    assert_eq!(decoded, patch);
    assert!(matches!(
        decoded.apply(&scope),
        Err(PatchError::UnsatisfiedRequirement { .. })
    ));

    let mut rejected_loss = rename_patch(&scope);
    rejected_loss.losses.push(SetLoss {
        code: AccountingCode::new("cannot_preserve_routing").unwrap(),
        capability: SetCapability::Tracks,
        field_path: DetailText::new("/tracks/0/routing").unwrap(),
        disposition: LossDisposition::Reject,
        detail: DetailText::new("Routing cannot be preserved by this proposal").unwrap(),
        affected: Vec::new(),
    });
    let encoded = rejected_loss
        .to_json()
        .expect("rejected proposal must serialize");
    let decoded = SetPatch::from_json(&encoded).expect("rejected proposal must parse");
    assert!(matches!(
        decoded.apply(&scope),
        Err(PatchError::RejectedLoss { .. })
    ));
    assert_eq!(scope, fixture());
}

#[test]
fn conflicting_or_noncanonical_operations_are_rejected() {
    let scope = fixture();
    let mut patch = rename_patch(&scope);
    let track = scope.tracks[0].clone();
    patch.operations = vec![
        PatchOperation::PutTrack {
            track: track.clone(),
        },
        PatchOperation::RemoveTrack { id: track.id },
    ];
    assert!(matches!(patch.validate(), Err(PatchError::Schema(_))));
}

#[test]
fn patch_schema_rejects_transport_and_sdk_fields() {
    let scope = fixture();
    let patch = rename_patch(&scope);
    let mut json = serde_json::to_value(patch).unwrap();
    json["json_rpc_method"] = serde_json::json!("set.apply");
    let error = SetPatch::from_json(&serde_json::to_vec(&json).unwrap()).unwrap_err();
    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn clip_patch_checks_its_content_specific_capability() {
    let mut scope = fixture();
    scope.capabilities[4] = CapabilityGate {
        capability: SetCapability::MidiMpeNotes,
        status: BoundaryCapabilityStatus::Unsupported {
            reason: DetailText::new("MIDI and MPE access is not verified").unwrap(),
        },
    };
    scope.losses.push(SetLoss {
        code: AccountingCode::new("midi_mpe_unavailable").unwrap(),
        capability: SetCapability::MidiMpeNotes,
        field_path: DetailText::new("/clips/1/content").unwrap(),
        disposition: LossDisposition::RetainAsReference,
        detail: DetailText::new("MIDI content remains source-owned").unwrap(),
        affected: vec![LiveSourceReference::Clip {
            id: scope.clips[1].id.clone(),
        }],
    });
    scope.validate().unwrap();
    let patch = SetPatch {
        schema_version: 1,
        expected_revision: scope.set_revision,
        expected_scope_digest: scope.scope_digest().unwrap(),
        result_revision: revision('2'),
        operations: vec![PatchOperation::PutClip {
            clip: scope.clips[1].clone(),
        }],
        requirements: Vec::new(),
        losses: Vec::new(),
    };

    assert!(matches!(
        patch.apply(&scope),
        Err(PatchError::CapabilityUnavailable {
            capability: "midi_mpe_notes"
        })
    ));
}

#[test]
fn malformed_nested_operation_is_rejected_during_patch_validation() {
    let scope = fixture();
    let mut clip = scope.clips[1].clone();
    let neume_ableton_set::LiveClipContent::Midi { notes } = &mut clip.content else {
        panic!("fixture clip must be MIDI");
    };
    notes[0].pitch = 128;
    let patch = SetPatch {
        schema_version: 1,
        expected_revision: scope.set_revision,
        expected_scope_digest: scope.scope_digest().unwrap(),
        result_revision: revision('2'),
        operations: vec![PatchOperation::PutClip { clip }],
        requirements: Vec::new(),
        losses: Vec::new(),
    };

    assert!(matches!(patch.validate(), Err(PatchError::Schema(_))));
    assert_eq!(scope, fixture());
}
