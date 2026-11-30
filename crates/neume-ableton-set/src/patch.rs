use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::bounds::{
    MAX_AUTOMATION_POINTS, MAX_DEVICE_PARAMETERS, MAX_DOCUMENT_BYTES, MAX_LOSSES,
    MAX_METER_CHANGES, MAX_MIDI_NOTES, MAX_MPE_POINTS_PER_NOTE, MAX_PATCH_OPERATIONS,
    MAX_REFERENCES_PER_RECORD, MAX_REQUIREMENTS, MAX_TEMPO_CHANGES, MAX_TUNING_ENTRIES,
    SchemaError, check_len,
};
use crate::model::{
    validate_accounting_bounds, validate_arrangement_placement_payload, validate_asset_payload,
    validate_automation_payload, validate_clip_payload, validate_device_payload,
    validate_meter_payload, validate_selection_payload, validate_tempo_payload, validate_tuning,
};
use crate::{
    ArrangementClipPlacement, ArrangementPlacementSourceId, AssetSourceId, AudioAssetReference,
    AutomationLane, AutomationLaneSourceId, ClipSourceId, DeviceReference, DeviceSourceId,
    LiveClip, LiveClipContent, LiveScene, LiveTrack, LossDisposition, MeterChange,
    SET_BOUNDARY_SCHEMA_VERSION, SceneSourceId, ScopeDigest, SelectedSetScope, SelectionProvenance,
    SessionClipPlacement, SetCapability, SetLoss, SetRequirement, SetRevisionDigest, TempoChange,
    TrackSourceId,
};

/// One exact, Live-specific mutation of a selected Set scope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum PatchOperation {
    /// Insert or replace one track by stable source identity.
    PutTrack {
        /// Complete replacement value.
        track: LiveTrack,
    },
    /// Remove one track by stable source identity.
    RemoveTrack {
        /// Track to remove.
        id: TrackSourceId,
    },
    /// Insert or replace one scene by stable source identity.
    PutScene {
        /// Complete replacement value.
        scene: LiveScene,
    },
    /// Remove one scene by stable source identity.
    RemoveScene {
        /// Scene to remove.
        id: SceneSourceId,
    },
    /// Insert or replace one clip by stable source identity.
    PutClip {
        /// Complete replacement value.
        clip: LiveClip,
    },
    /// Remove one clip by stable source identity.
    RemoveClip {
        /// Clip to remove.
        id: ClipSourceId,
    },
    /// Insert or replace one session cell placement.
    PutSessionPlacement {
        /// Complete placement value.
        placement: SessionClipPlacement,
    },
    /// Remove the clip occupying one session cell.
    RemoveSessionPlacement {
        /// Owning track.
        track_id: TrackSourceId,
        /// Owning scene.
        scene_id: SceneSourceId,
    },
    /// Insert or replace one arrangement placement by stable identity.
    PutArrangementPlacement {
        /// Complete placement value.
        placement: ArrangementClipPlacement,
    },
    /// Remove one arrangement placement by stable identity.
    RemoveArrangementPlacement {
        /// Placement to remove.
        id: ArrangementPlacementSourceId,
    },
    /// Replace the complete tempo map.
    ReplaceTempo {
        /// Canonically ordered tempo changes.
        changes: Vec<TempoChange>,
    },
    /// Replace the complete meter map.
    ReplaceMeter {
        /// Canonically ordered meter changes.
        changes: Vec<MeterChange>,
    },
    /// Replace or clear the selected tuning.
    ReplaceTuning {
        /// New tuning or `None` to clear it.
        tuning: Option<crate::LiveTuning>,
    },
    /// Insert or replace one automation lane by stable identity.
    PutAutomationLane {
        /// Complete lane value.
        lane: AutomationLane,
    },
    /// Remove one automation lane by stable identity.
    RemoveAutomationLane {
        /// Lane to remove.
        id: AutomationLaneSourceId,
    },
    /// Insert or replace one device by stable identity.
    PutDevice {
        /// Complete device and parameter reference value.
        device: DeviceReference,
    },
    /// Remove one device by stable identity.
    RemoveDevice {
        /// Device to remove.
        id: DeviceSourceId,
    },
    /// Insert or replace one audio asset reference by stable identity.
    PutAsset {
        /// Complete asset reference.
        asset: AudioAssetReference,
    },
    /// Remove one audio asset reference by stable identity.
    RemoveAsset {
        /// Asset to remove.
        id: AssetSourceId,
    },
    /// Replace selection provenance while preserving revision consistency.
    ReplaceSelection {
        /// Complete selection provenance.
        selection: SelectionProvenance,
    },
    /// Replace scope-level requirements.
    ReplaceScopeRequirements {
        /// Complete canonical requirement list.
        requirements: Vec<SetRequirement>,
    },
    /// Replace scope-level losses.
    ReplaceScopeLosses {
        /// Complete canonical loss list.
        losses: Vec<SetLoss>,
    },
}

impl PatchOperation {
    fn required_capabilities(&self, current: &SelectedSetScope) -> Vec<SetCapability> {
        match self {
            Self::PutTrack { .. } | Self::RemoveTrack { .. } => vec![SetCapability::Tracks],
            Self::PutScene { .. }
            | Self::RemoveScene { .. }
            | Self::PutSessionPlacement { .. }
            | Self::RemoveSessionPlacement { .. } => vec![SetCapability::SessionPlacement],
            Self::PutClip { clip } => match &clip.content {
                LiveClipContent::Midi { .. } => {
                    vec![SetCapability::Clips, SetCapability::MidiMpeNotes]
                }
                LiveClipContent::Audio { .. } => {
                    vec![SetCapability::Clips, SetCapability::AudioAssets]
                }
            },
            Self::RemoveClip { id } => {
                let content_capability =
                    current
                        .clips
                        .iter()
                        .find(|clip| &clip.id == id)
                        .map(|clip| match &clip.content {
                            LiveClipContent::Midi { .. } => SetCapability::MidiMpeNotes,
                            LiveClipContent::Audio { .. } => SetCapability::AudioAssets,
                        });
                let mut capabilities = vec![SetCapability::Clips];
                capabilities.extend(content_capability);
                capabilities
            }
            Self::PutArrangementPlacement { .. } | Self::RemoveArrangementPlacement { .. } => {
                vec![SetCapability::ArrangementPlacement]
            }
            Self::ReplaceTempo { .. } => vec![SetCapability::Tempo],
            Self::ReplaceMeter { .. } => vec![SetCapability::Meter],
            Self::ReplaceTuning { .. } => vec![SetCapability::Tuning],
            Self::PutAutomationLane { .. } | Self::RemoveAutomationLane { .. } => {
                vec![SetCapability::Automation]
            }
            Self::PutDevice { .. } | Self::RemoveDevice { .. } => {
                vec![SetCapability::DevicesParameters]
            }
            Self::PutAsset { .. } | Self::RemoveAsset { .. } => {
                vec![SetCapability::AudioAssets]
            }
            Self::ReplaceSelection { .. } => vec![SetCapability::SelectionProvenance],
            Self::ReplaceScopeRequirements { .. } | Self::ReplaceScopeLosses { .. } => Vec::new(),
        }
    }

    fn target_key(&self) -> (u8, String) {
        match self {
            Self::PutTrack { track } => (0, track.id.to_string()),
            Self::RemoveTrack { id } => (0, id.to_string()),
            Self::PutScene { scene } => (1, scene.id.to_string()),
            Self::RemoveScene { id } => (1, id.to_string()),
            Self::PutClip { clip } => (2, clip.id.to_string()),
            Self::RemoveClip { id } => (2, id.to_string()),
            Self::PutSessionPlacement { placement } => (
                3,
                format!("{}\u{0}{}", placement.track_id, placement.scene_id),
            ),
            Self::RemoveSessionPlacement { track_id, scene_id } => {
                (3, format!("{track_id}\u{0}{scene_id}"))
            }
            Self::PutArrangementPlacement { placement } => (4, placement.id.to_string()),
            Self::RemoveArrangementPlacement { id } => (4, id.to_string()),
            Self::ReplaceTempo { .. } => (5, String::new()),
            Self::ReplaceMeter { .. } => (6, String::new()),
            Self::ReplaceTuning { .. } => (7, String::new()),
            Self::PutAutomationLane { lane } => (8, lane.id.to_string()),
            Self::RemoveAutomationLane { id } => (8, id.to_string()),
            Self::PutDevice { device } => (9, device.id.to_string()),
            Self::RemoveDevice { id } => (9, id.to_string()),
            Self::PutAsset { asset } => (10, asset.id.to_string()),
            Self::RemoveAsset { id } => (10, id.to_string()),
            Self::ReplaceSelection { .. } => (11, String::new()),
            Self::ReplaceScopeRequirements { .. } => (12, String::new()),
            Self::ReplaceScopeLosses { .. } => (13, String::new()),
        }
    }
}

/// Exact optimistic patch prepared from one selected Set revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SetPatch {
    /// Schema generation. Must equal [`SET_BOUNDARY_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Exact Set revision observed by the patch producer.
    pub expected_revision: SetRevisionDigest,
    /// Exact canonical selected-scope digest observed by the patch producer.
    pub expected_scope_digest: ScopeDigest,
    /// Revision the audited source must assign to the resulting Set state.
    pub result_revision: SetRevisionDigest,
    /// Canonically ordered, nonconflicting operations.
    pub operations: Vec<PatchOperation>,
    /// Patch-specific prerequisites that must all be satisfied before apply.
    pub requirements: Vec<SetRequirement>,
    /// Patch-specific losses that must not require rejection.
    pub losses: Vec<SetLoss>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UncheckedSetPatch {
    schema_version: u32,
    expected_revision: SetRevisionDigest,
    expected_scope_digest: ScopeDigest,
    result_revision: SetRevisionDigest,
    operations: Vec<PatchOperation>,
    requirements: Vec<SetRequirement>,
    losses: Vec<SetLoss>,
}

impl From<UncheckedSetPatch> for SetPatch {
    fn from(value: UncheckedSetPatch) -> Self {
        Self {
            schema_version: value.schema_version,
            expected_revision: value.expected_revision,
            expected_scope_digest: value.expected_scope_digest,
            result_revision: value.result_revision,
            operations: value.operations,
            requirements: value.requirements,
            losses: value.losses,
        }
    }
}

impl<'de> Deserialize<'de> for SetPatch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let patch = Self::from(UncheckedSetPatch::deserialize(deserializer)?);
        patch.validate().map_err(serde::de::Error::custom)?;
        Ok(patch)
    }
}

/// Failure to validate or atomically apply a Set patch.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PatchError {
    /// The current Set revision differs from the revision named by the patch.
    #[error("stale Set revision: patch expected {expected:?}, current is {actual:?}")]
    StaleRevision {
        /// Revision named by the patch.
        expected: SetRevisionDigest,
        /// Current revision.
        actual: SetRevisionDigest,
    },
    /// The Set revision matched but selected-scope content did not.
    #[error("selected-scope digest mismatch: patch expected {expected:?}, current is {actual:?}")]
    ScopeDigestMismatch {
        /// Digest named by the patch.
        expected: ScopeDigest,
        /// Current digest.
        actual: ScopeDigest,
    },
    /// An operation targets a surface explicitly rejected by the boundary.
    #[error("patch operation requires unsupported capability `{capability}`")]
    CapabilityUnavailable {
        /// Unsupported surface.
        capability: &'static str,
    },
    /// A patch requirement remains unresolved.
    #[error("patch requirement `{code}` is unsatisfied")]
    UnsatisfiedRequirement {
        /// Stable requirement code.
        code: String,
    },
    /// A declared loss requires rejecting application.
    #[error("patch loss `{code}` requires rejection")]
    RejectedLoss {
        /// Stable loss code.
        code: String,
    },
    /// The patch schema or resulting scope is invalid.
    #[error(transparent)]
    Schema(#[from] SchemaError),
}

impl SetPatch {
    /// Parse untrusted JSON with a preallocation size bound and full validation.
    pub fn from_json(input: &[u8]) -> Result<Self, PatchError> {
        check_len("Set patch document", input.len(), MAX_DOCUMENT_BYTES)?;
        serde_json::from_slice(input)
            .map_err(|error| SchemaError::Json(error.to_string()))
            .map_err(PatchError::from)
    }

    /// Serialize a validated patch and enforce the document size bound.
    pub fn to_json(&self) -> Result<Vec<u8>, PatchError> {
        self.validate()?;
        let bytes =
            serde_json::to_vec(self).map_err(|error| SchemaError::Json(error.to_string()))?;
        check_len("Set patch document", bytes.len(), MAX_DOCUMENT_BYTES)?;
        Ok(bytes)
    }

    /// Validate schema, bounds, canonical operation order, and accounting.
    pub fn validate(&self) -> Result<(), PatchError> {
        if self.schema_version != SET_BOUNDARY_SCHEMA_VERSION {
            return Err(SchemaError::SchemaVersion {
                expected: SET_BOUNDARY_SCHEMA_VERSION,
                actual: self.schema_version,
            }
            .into());
        }
        if self.expected_revision == self.result_revision {
            return Err(SchemaError::InvalidValue {
                field: "patch result revision",
                reason: "result revision must differ from expected revision",
            }
            .into());
        }
        check_len(
            "patch operations",
            self.operations.len(),
            MAX_PATCH_OPERATIONS,
        )?;
        check_len(
            "patch requirements",
            self.requirements.len(),
            MAX_REQUIREMENTS,
        )?;
        check_len("patch losses", self.losses.len(), MAX_LOSSES)?;
        if self
            .operations
            .windows(2)
            .any(|pair| pair[0].target_key() >= pair[1].target_key())
        {
            return Err(SchemaError::NonCanonicalOrder {
                field: "nonconflicting patch operations",
            }
            .into());
        }
        validate_operation_bounds(&self.operations)?;
        if self
            .requirements
            .windows(2)
            .any(|pair| (&pair[0].code, &pair[0].detail) >= (&pair[1].code, &pair[1].detail))
        {
            return Err(SchemaError::NonCanonicalOrder {
                field: "patch requirements",
            }
            .into());
        }
        if self.losses.windows(2).any(|pair| {
            (&pair[0].code, &pair[0].field_path) >= (&pair[1].code, &pair[1].field_path)
        }) {
            return Err(SchemaError::NonCanonicalOrder {
                field: "patch losses",
            }
            .into());
        }
        validate_accounting_bounds(&self.requirements, &self.losses)?;
        Ok(())
    }

    /// Apply the whole patch to a clone after exact revision and digest checks.
    ///
    /// The input is never mutated. Errors therefore publish no partial state.
    pub fn apply(&self, current: &SelectedSetScope) -> Result<SelectedSetScope, PatchError> {
        self.validate()?;
        current.validate()?;
        if current.set_revision != self.expected_revision {
            return Err(PatchError::StaleRevision {
                expected: self.expected_revision,
                actual: current.set_revision,
            });
        }
        let current_digest = current.scope_digest()?;
        if current_digest != self.expected_scope_digest {
            return Err(PatchError::ScopeDigestMismatch {
                expected: self.expected_scope_digest,
                actual: current_digest,
            });
        }
        for operation in &self.operations {
            for capability in operation.required_capabilities(current) {
                if !current.represents(capability) {
                    return Err(PatchError::CapabilityUnavailable {
                        capability: capability.label(),
                    });
                }
            }
        }
        if let Some(requirement) = self
            .requirements
            .iter()
            .find(|entry| entry.status == crate::RequirementStatus::Unsatisfied)
        {
            return Err(PatchError::UnsatisfiedRequirement {
                code: requirement.code.to_string(),
            });
        }
        if let Some(loss) = self
            .losses
            .iter()
            .find(|entry| entry.disposition == LossDisposition::Reject)
        {
            return Err(PatchError::RejectedLoss {
                code: loss.code.to_string(),
            });
        }
        let mut candidate = current.clone();
        for operation in &self.operations {
            apply_operation(&mut candidate, operation);
        }
        candidate.set_revision = self.result_revision;
        candidate.selection.captured_from_revision = self.result_revision;
        candidate.canonicalize();
        candidate.validate()?;
        candidate.to_json()?;
        Ok(candidate)
    }
}

fn validate_operation_bounds(operations: &[PatchOperation]) -> Result<(), SchemaError> {
    let mut midi_notes = 0_usize;
    let mut automation_points = 0_usize;
    let mut device_parameters = 0_usize;
    for operation in operations {
        match operation {
            PatchOperation::PutClip { clip } => {
                validate_clip_payload(clip)?;
                if let LiveClipContent::Midi { notes } = &clip.content {
                    midi_notes =
                        midi_notes
                            .checked_add(notes.len())
                            .ok_or(SchemaError::BoundExceeded {
                                field: "patch MIDI notes",
                                limit: MAX_MIDI_NOTES,
                                actual: usize::MAX,
                            })?;
                    for note in notes {
                        if let Some(mpe) = &note.mpe {
                            check_len(
                                "patch MPE pitch points",
                                mpe.pitch_bend.len(),
                                MAX_MPE_POINTS_PER_NOTE,
                            )?;
                            check_len(
                                "patch MPE pressure points",
                                mpe.pressure.len(),
                                MAX_MPE_POINTS_PER_NOTE,
                            )?;
                            check_len(
                                "patch MPE timbre points",
                                mpe.timbre.len(),
                                MAX_MPE_POINTS_PER_NOTE,
                            )?;
                        }
                    }
                }
            }
            PatchOperation::PutAutomationLane { lane } => {
                validate_automation_payload(lane)?;
                automation_points = automation_points.checked_add(lane.points.len()).ok_or(
                    SchemaError::BoundExceeded {
                        field: "patch automation points",
                        limit: MAX_AUTOMATION_POINTS,
                        actual: usize::MAX,
                    },
                )?;
            }
            PatchOperation::PutDevice { device } => {
                validate_device_payload(device)?;
                device_parameters = device_parameters
                    .checked_add(device.parameters.len())
                    .ok_or(SchemaError::BoundExceeded {
                        field: "patch device parameters",
                        limit: MAX_DEVICE_PARAMETERS,
                        actual: usize::MAX,
                    })?;
            }
            PatchOperation::ReplaceSelection { selection } => {
                validate_selection_payload(selection)?;
                check_len(
                    "patch selection track references",
                    selection.track_ids.len(),
                    MAX_REFERENCES_PER_RECORD,
                )?;
                check_len(
                    "patch selection scene references",
                    selection.scene_ids.len(),
                    MAX_REFERENCES_PER_RECORD,
                )?;
                check_len(
                    "patch selection clip references",
                    selection.clip_ids.len(),
                    MAX_REFERENCES_PER_RECORD,
                )?;
            }
            PatchOperation::ReplaceTuning {
                tuning: Some(tuning),
            } => {
                validate_tuning(tuning)?;
                match &tuning.values {
                    crate::TuningValues::Periodic {
                        degree_microcents, ..
                    } => check_len(
                        "patch tuning degrees",
                        degree_microcents.len(),
                        MAX_TUNING_ENTRIES,
                    )?,
                    crate::TuningValues::MidiFrequencyTable {
                        frequencies_millihertz,
                    } => check_len(
                        "patch tuning frequency table",
                        frequencies_millihertz.len(),
                        128,
                    )?,
                }
            }
            PatchOperation::PutArrangementPlacement { placement } => {
                validate_arrangement_placement_payload(placement)?;
            }
            PatchOperation::PutAsset { asset } => validate_asset_payload(asset)?,
            PatchOperation::ReplaceTempo { changes } => {
                check_len("replacement tempo map", changes.len(), MAX_TEMPO_CHANGES)?;
                validate_tempo_payload(changes)?;
            }
            PatchOperation::ReplaceMeter { changes } => {
                check_len("replacement meter map", changes.len(), MAX_METER_CHANGES)?;
                validate_meter_payload(changes)?;
            }
            PatchOperation::ReplaceScopeRequirements { requirements } => {
                check_len(
                    "replacement requirements",
                    requirements.len(),
                    MAX_REQUIREMENTS,
                )?;
                if requirements.windows(2).any(|pair| {
                    (&pair[0].code, &pair[0].detail) >= (&pair[1].code, &pair[1].detail)
                }) {
                    return Err(SchemaError::NonCanonicalOrder {
                        field: "replacement requirements",
                    });
                }
                validate_accounting_bounds(requirements, &[])?;
            }
            PatchOperation::ReplaceScopeLosses { losses } => {
                check_len("replacement losses", losses.len(), MAX_LOSSES)?;
                if losses.windows(2).any(|pair| {
                    (&pair[0].code, &pair[0].field_path) >= (&pair[1].code, &pair[1].field_path)
                }) {
                    return Err(SchemaError::NonCanonicalOrder {
                        field: "replacement losses",
                    });
                }
                validate_accounting_bounds(&[], losses)?;
            }
            _ => {}
        }
    }
    check_len("patch MIDI notes", midi_notes, MAX_MIDI_NOTES)?;
    check_len(
        "patch automation points",
        automation_points,
        MAX_AUTOMATION_POINTS,
    )?;
    check_len(
        "patch device parameters",
        device_parameters,
        MAX_DEVICE_PARAMETERS,
    )?;
    Ok(())
}

fn apply_operation(scope: &mut SelectedSetScope, operation: &PatchOperation) {
    match operation {
        PatchOperation::PutTrack { track } => {
            put(
                &mut scope.tracks,
                track.clone(),
                |value| &value.id,
                &track.id,
            );
        }
        PatchOperation::RemoveTrack { id } => scope.tracks.retain(|value| &value.id != id),
        PatchOperation::PutScene { scene } => {
            put(
                &mut scope.scenes,
                scene.clone(),
                |value| &value.id,
                &scene.id,
            );
        }
        PatchOperation::RemoveScene { id } => scope.scenes.retain(|value| &value.id != id),
        PatchOperation::PutClip { clip } => {
            put(&mut scope.clips, clip.clone(), |value| &value.id, &clip.id);
        }
        PatchOperation::RemoveClip { id } => scope.clips.retain(|value| &value.id != id),
        PatchOperation::PutSessionPlacement { placement } => {
            if let Some(existing) = scope.session_placements.iter_mut().find(|value| {
                value.track_id == placement.track_id && value.scene_id == placement.scene_id
            }) {
                *existing = placement.clone();
            } else {
                scope.session_placements.push(placement.clone());
            }
        }
        PatchOperation::RemoveSessionPlacement { track_id, scene_id } => {
            scope
                .session_placements
                .retain(|value| &value.track_id != track_id || &value.scene_id != scene_id);
        }
        PatchOperation::PutArrangementPlacement { placement } => {
            put(
                &mut scope.arrangement_placements,
                placement.clone(),
                |value| &value.id,
                &placement.id,
            );
        }
        PatchOperation::RemoveArrangementPlacement { id } => {
            scope.arrangement_placements.retain(|value| &value.id != id);
        }
        PatchOperation::ReplaceTempo { changes } => scope.tempo.clone_from(changes),
        PatchOperation::ReplaceMeter { changes } => scope.meter.clone_from(changes),
        PatchOperation::ReplaceTuning { tuning } => scope.tuning.clone_from(tuning),
        PatchOperation::PutAutomationLane { lane } => {
            put(
                &mut scope.automation,
                lane.clone(),
                |value| &value.id,
                &lane.id,
            );
        }
        PatchOperation::RemoveAutomationLane { id } => {
            scope.automation.retain(|value| &value.id != id);
        }
        PatchOperation::PutDevice { device } => {
            put(
                &mut scope.devices,
                device.clone(),
                |value| &value.id,
                &device.id,
            );
        }
        PatchOperation::RemoveDevice { id } => scope.devices.retain(|value| &value.id != id),
        PatchOperation::PutAsset { asset } => {
            put(
                &mut scope.assets,
                asset.clone(),
                |value| &value.id,
                &asset.id,
            );
        }
        PatchOperation::RemoveAsset { id } => scope.assets.retain(|value| &value.id != id),
        PatchOperation::ReplaceSelection { selection } => {
            scope.selection.clone_from(selection);
        }
        PatchOperation::ReplaceScopeRequirements { requirements } => {
            scope.requirements.clone_from(requirements);
        }
        PatchOperation::ReplaceScopeLosses { losses } => scope.losses.clone_from(losses),
    }
}

fn put<T, K: PartialEq>(
    values: &mut Vec<T>,
    replacement: T,
    key: impl Fn(&T) -> &K,
    replacement_key: &K,
) {
    if let Some(value) = values
        .iter_mut()
        .find(|value| key(value) == replacement_key)
    {
        *value = replacement;
    } else {
        values.push(replacement);
    }
}
