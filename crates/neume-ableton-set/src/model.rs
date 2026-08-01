use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

use crate::bounds::{
    MAX_ARRANGEMENT_PLACEMENTS, MAX_ASSETS, MAX_AUTOMATION_LANES, MAX_AUTOMATION_POINTS,
    MAX_CAPABILITIES, MAX_CLIPS, MAX_CODE_BYTES, MAX_DEVICE_PARAMETERS, MAX_DEVICES,
    MAX_DOCUMENT_BYTES, MAX_ID_BYTES, MAX_LOCATOR_BYTES, MAX_LOSSES, MAX_METER_CHANGES,
    MAX_MIDI_NOTES, MAX_MPE_POINTS_PER_NOTE, MAX_NAME_BYTES, MAX_REFERENCES_PER_RECORD,
    MAX_REQUIREMENTS, MAX_SCENES, MAX_SESSION_PLACEMENTS, MAX_TEMPO_CHANGES, MAX_TEXT_BYTES,
    MAX_TRACKS, MAX_TUNING_ENTRIES, MAX_UNIT_BYTES, SchemaError, check_len, check_text,
    check_unique,
};
use crate::{SET_BOUNDARY_SCHEMA_VERSION, ScopeDigest, SetRevisionDigest, Sha256Digest};

macro_rules! bounded_text {
    ($name:ident, $limit:expr, $field:literal, $docs:literal) => {
        #[doc = $docs]
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// Construct a validated value.
            pub fn new(value: impl Into<String>) -> Result<Self, SchemaError> {
                let value = value.into();
                check_text($field, &value, $limit)?;
                Ok(Self(value))
            }

            /// Borrow the validated text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl TryFrom<String> for $name {
            type Error = SchemaError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

bounded_text!(
    LiveName,
    MAX_NAME_BYTES,
    "name",
    "A bounded user-visible name copied from a Live Set."
);
bounded_text!(
    DetailText,
    MAX_TEXT_BYTES,
    "detail",
    "A bounded diagnostic, provenance, or evidence detail."
);
bounded_text!(
    AccountingCode,
    MAX_CODE_BYTES,
    "accounting code",
    "A stable machine-readable requirement or loss code."
);
bounded_text!(
    UnitLabel,
    MAX_UNIT_BYTES,
    "unit label",
    "A bounded Live parameter unit label."
);
bounded_text!(
    AssetLocator,
    MAX_LOCATOR_BYTES,
    "asset locator",
    "A bounded asset locator as exposed by a future audited source."
);
bounded_text!(
    LiveClassIdentifier,
    MAX_ID_BYTES,
    "Live class identifier",
    "A stable Live device or parameter class identifier."
);

macro_rules! source_id {
    ($name:ident, $field:literal, $docs:literal) => {
        #[doc = $docs]
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// Construct an opaque, stable source identity.
            pub fn new(value: impl Into<String>) -> Result<Self, SchemaError> {
                let value = value.into();
                check_text($field, &value, MAX_ID_BYTES)?;
                Ok(Self(value))
            }

            /// Borrow the exact source identity.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl TryFrom<String> for $name {
            type Error = SchemaError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

source_id!(
    SelectionSourceId,
    "selection source identity",
    "Stable identity for one captured Live selection."
);
source_id!(
    TrackSourceId,
    "track source identity",
    "Stable source identity for one Live track."
);
source_id!(
    SceneSourceId,
    "scene source identity",
    "Stable source identity for one Live scene."
);
source_id!(
    ClipSourceId,
    "clip source identity",
    "Stable source identity for one Live clip."
);
source_id!(
    NoteSourceId,
    "note source identity",
    "Stable source identity for one Live MIDI note."
);
source_id!(
    ArrangementPlacementSourceId,
    "arrangement placement source identity",
    "Stable source identity for one arrangement placement."
);
source_id!(
    AutomationLaneSourceId,
    "automation lane source identity",
    "Stable source identity for one Live automation lane."
);
source_id!(
    DeviceSourceId,
    "device source identity",
    "Stable source identity for one Live device."
);
source_id!(
    ParameterSourceId,
    "parameter source identity",
    "Stable source identity for one Live parameter."
);
source_id!(
    AssetSourceId,
    "asset source identity",
    "Stable source identity for one Live audio asset reference."
);
source_id!(
    TuningSourceId,
    "tuning source identity",
    "Stable source identity for one Live tuning description."
);

/// Exact rational beat position or duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeatTime {
    /// Signed numerator.
    pub numerator: i64,
    /// Positive denominator.
    pub denominator: u32,
}

impl Ord for BeatTime {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        compare_rational(*self, *other)
    }
}

impl PartialOrd for BeatTime {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl BeatTime {
    /// Construct a reduced rational beat value.
    pub fn new(numerator: i64, denominator: u32) -> Result<Self, SchemaError> {
        if denominator == 0 {
            return Err(SchemaError::InvalidValue {
                field: "beat time",
                reason: "denominator must be positive",
            });
        }
        let divisor = gcd(numerator.unsigned_abs(), u64::from(denominator));
        let reduced_denominator =
            u32::try_from(u64::from(denominator) / divisor).map_err(|_| {
                SchemaError::InvalidValue {
                    field: "beat time",
                    reason: "reduced denominator does not fit u32",
                }
            })?;
        let divisor_i64 = i64::try_from(divisor).map_err(|_| SchemaError::InvalidValue {
            field: "beat time",
            reason: "rational divisor does not fit i64",
        })?;
        Ok(Self {
            numerator: numerator / divisor_i64,
            denominator: reduced_denominator,
        })
    }

    /// Zero beats.
    #[must_use]
    pub const fn zero() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }

    pub(crate) fn validate(self, field: &'static str) -> Result<(), SchemaError> {
        if self.denominator == 0
            || gcd(self.numerator.unsigned_abs(), u64::from(self.denominator)) != 1
        {
            return Err(SchemaError::InvalidValue {
                field,
                reason: "value must be a reduced rational with a positive denominator",
            });
        }
        Ok(())
    }

    pub(crate) fn is_positive(self) -> bool {
        self.numerator > 0
    }

    pub(crate) fn is_nonnegative(self) -> bool {
        self.numerator >= 0
    }
}

const fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    if left == 0 { 1 } else { left }
}

/// A positive span on the Live beat timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeatRange {
    /// Start position.
    pub start: BeatTime,
    /// Positive length.
    pub length: BeatTime,
}

impl BeatRange {
    fn validate(self, field: &'static str) -> Result<(), SchemaError> {
        self.start.validate(field)?;
        self.length.validate(field)?;
        if !self.length.is_positive() {
            return Err(SchemaError::InvalidValue {
                field,
                reason: "range length must be positive",
            });
        }
        Ok(())
    }
}

/// Fixed-point value in the closed interval from zero to one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnitInterval(pub u32);

impl UnitInterval {
    /// One represented in millionths.
    pub const ONE: u32 = 1_000_000;

    fn validate(self, field: &'static str) -> Result<(), SchemaError> {
        if self.0 > Self::ONE {
            return Err(SchemaError::InvalidValue {
                field,
                reason: "value must be between 0 and 1000000 millionths",
            });
        }
        Ok(())
    }
}

/// Live-specific schema surface that may be represented or rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetCapability {
    /// Track metadata and order.
    Tracks,
    /// Session scenes and placements.
    SessionPlacement,
    /// Arrangement placements.
    ArrangementPlacement,
    /// Clip metadata and loop boundaries.
    Clips,
    /// MIDI notes and MPE expressions.
    MidiMpeNotes,
    /// Tempo map.
    Tempo,
    /// Meter map.
    Meter,
    /// Tuning description.
    Tuning,
    /// Automation envelopes.
    Automation,
    /// Device and parameter references.
    DevicesParameters,
    /// Audio asset references.
    AudioAssets,
    /// Selection provenance.
    SelectionProvenance,
}

impl SetCapability {
    /// All schema surfaces in canonical order.
    pub const ALL: [Self; MAX_CAPABILITIES] = [
        Self::Tracks,
        Self::SessionPlacement,
        Self::ArrangementPlacement,
        Self::Clips,
        Self::MidiMpeNotes,
        Self::Tempo,
        Self::Meter,
        Self::Tuning,
        Self::Automation,
        Self::DevicesParameters,
        Self::AudioAssets,
        Self::SelectionProvenance,
    ];

    /// Stable schema label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tracks => "tracks",
            Self::SessionPlacement => "session_placement",
            Self::ArrangementPlacement => "arrangement_placement",
            Self::Clips => "clips",
            Self::MidiMpeNotes => "midi_mpe_notes",
            Self::Tempo => "tempo",
            Self::Meter => "meter",
            Self::Tuning => "tuning",
            Self::Automation => "automation",
            Self::DevicesParameters => "devices_parameters",
            Self::AudioAssets => "audio_assets",
            Self::SelectionProvenance => "selection_provenance",
        }
    }
}

/// Whether this boundary can preserve a Live-specific surface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum BoundaryCapabilityStatus {
    /// The versioned boundary represents this surface without claiming SDK access.
    Represented,
    /// This boundary cannot preserve the surface and accounting is required.
    Unsupported {
        /// Stable reason visible before patch application.
        reason: DetailText,
    },
}

/// One explicit gate in the complete boundary capability matrix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityGate {
    /// Gated surface.
    pub capability: SetCapability,
    /// Boundary support status.
    pub status: BoundaryCapabilityStatus,
}

/// Repository knowledge about the installed SDK and Live build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum SdkSupportVerification {
    /// No compatible installed SDK has supplied call-level evidence.
    UnknownUnverified {
        /// Repository blocker without guessed API details.
        blocker: DetailText,
    },
    /// Reserved for evidence produced by the future licensed SDK audit.
    VerifiedByAudit {
        /// Exact Live build audited by a maintainer.
        live_build: LiveClassIdentifier,
        /// Exact SDK version audited by a maintainer.
        sdk_version: LiveClassIdentifier,
        /// Digest of distributable audit evidence, not restricted SDK material.
        evidence_sha256: Sha256Digest,
    },
}

/// Kind of Live selection that produced this scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionKind {
    /// One or more session cells or scenes.
    Session,
    /// An arrangement time span.
    Arrangement,
    /// One or more clips independent of placement.
    Clips,
    /// A selection spanning several supported kinds.
    Mixed,
}

/// Stable provenance for the selected source scope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectionProvenance {
    /// Stable identity for this source selection.
    pub id: SelectionSourceId,
    /// Set revision observed when selection data was captured.
    pub captured_from_revision: SetRevisionDigest,
    /// Selection kind exposed by the source.
    pub kind: SelectionKind,
    /// Selected tracks in source order.
    pub track_ids: Vec<TrackSourceId>,
    /// Selected scenes in source order.
    pub scene_ids: Vec<SceneSourceId>,
    /// Selected clips in stable source order.
    pub clip_ids: Vec<ClipSourceId>,
    /// Arrangement span when the selection has one.
    pub arrangement_range: Option<BeatRange>,
    /// Bounded source-facing provenance note.
    pub detail: DetailText,
}

/// Live track kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveTrackKind {
    /// MIDI track.
    Midi,
    /// Audio track.
    Audio,
    /// Group track.
    Group,
    /// Return track.
    Return,
    /// Master track.
    Master,
}

/// One selected Live track.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveTrack {
    /// Stable source identity.
    pub id: TrackSourceId,
    /// Source-visible name.
    pub name: LiveName,
    /// Live track kind.
    pub kind: LiveTrackKind,
    /// Stable source order.
    pub source_order: u32,
    /// Parent group, if the source reports one.
    pub parent_group_id: Option<TrackSourceId>,
}

/// One selected Live scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveScene {
    /// Stable source identity.
    pub id: SceneSourceId,
    /// Source-visible name.
    pub name: LiveName,
    /// Stable source order.
    pub source_order: u32,
}

/// Loop boundaries stored on a Live clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipLoop {
    /// Whether loop playback is enabled.
    pub enabled: bool,
    /// Exact loop span.
    pub range: BeatRange,
}

/// One fixed-point MPE expression sample relative to note start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MpeExpressionPoint {
    /// Nonnegative offset from note start.
    pub offset: BeatTime,
    /// Dimension-specific value in millionths.
    pub value_millionths: i64,
}

/// Per-note MPE expression envelopes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MpeExpression {
    /// Pitch bend in millionths of a semitone, bounded to plus or minus 96 semitones.
    pub pitch_bend: Vec<MpeExpressionPoint>,
    /// Pressure in unit-interval millionths.
    pub pressure: Vec<MpeExpressionPoint>,
    /// Timbre or slide in unit-interval millionths.
    pub timbre: Vec<MpeExpressionPoint>,
}

/// One selected MIDI note with optional MPE expression.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveMidiNote {
    /// Stable source identity.
    pub id: NoteSourceId,
    /// MIDI note number from 0 through 127.
    pub pitch: u8,
    /// Exact note start in clip beats.
    pub start: BeatTime,
    /// Positive note duration.
    pub duration: BeatTime,
    /// Note-on velocity in unit-interval millionths.
    pub velocity: UnitInterval,
    /// Note-off velocity in unit-interval millionths.
    pub release_velocity: UnitInterval,
    /// Playback probability in unit-interval millionths.
    pub probability: UnitInterval,
    /// Optional one-based MIDI channel.
    pub channel: Option<u8>,
    /// Whether the note is enabled.
    pub enabled: bool,
    /// Per-note MPE expression envelopes.
    pub mpe: Option<MpeExpression>,
}

/// Content owned by one Live clip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveClipContent {
    /// MIDI notes in canonical start and identity order.
    Midi {
        /// Selected notes.
        notes: Vec<LiveMidiNote>,
    },
    /// Reference to an audio asset plus its source offset.
    Audio {
        /// Stable audio asset reference.
        asset_id: AssetSourceId,
        /// Nonnegative offset into the asset in beats as exposed by the source.
        source_offset: BeatTime,
    },
}

/// One selected Live clip independent of its placements.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveClip {
    /// Stable source identity.
    pub id: ClipSourceId,
    /// Source-visible name.
    pub name: LiveName,
    /// Loop state and exact boundaries, when present.
    pub loop_boundary: Option<ClipLoop>,
    /// MIDI or audio content.
    pub content: LiveClipContent,
}

/// One clip placement in Live's session grid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionClipPlacement {
    /// Owning track.
    pub track_id: TrackSourceId,
    /// Owning scene.
    pub scene_id: SceneSourceId,
    /// Placed clip.
    pub clip_id: ClipSourceId,
}

/// One clip placement on Live's arrangement timeline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangementClipPlacement {
    /// Stable placement identity distinct from the reusable clip identity.
    pub id: ArrangementPlacementSourceId,
    /// Owning track.
    pub track_id: TrackSourceId,
    /// Placed clip.
    pub clip_id: ClipSourceId,
    /// Arrangement span occupied by the placement.
    pub range: BeatRange,
    /// Nonnegative offset into clip content.
    pub clip_offset: BeatTime,
}

/// One tempo change on the Set timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TempoChange {
    /// Beat position.
    pub at: BeatTime,
    /// Beats per minute in millionths.
    pub micro_bpm: u64,
}

/// One meter change on the Set timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeterChange {
    /// Beat position.
    pub at: BeatTime,
    /// Positive numerator.
    pub numerator: u16,
    /// Power-of-two denominator no greater than 256.
    pub denominator: u16,
}

/// Tuning representation retained by the boundary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TuningValues {
    /// Periodic scale degrees in millionths of a cent from the period origin.
    Periodic {
        /// Period size in millionths of a cent.
        period_microcents: u64,
        /// Canonically increasing pitch offsets including the origin.
        degree_microcents: Vec<u64>,
    },
    /// Exact nonperiodic frequency table indexed by MIDI note number.
    MidiFrequencyTable {
        /// Exactly 128 positive frequencies in millihertz.
        frequencies_millihertz: Vec<u64>,
    },
}

/// Live tuning captured for the selected scope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveTuning {
    /// Stable source identity.
    pub id: TuningSourceId,
    /// Source-visible name.
    pub name: LiveName,
    /// MIDI reference note from 0 through 127.
    pub reference_midi_note: u8,
    /// Positive reference frequency in millihertz.
    pub reference_frequency_millihertz: u64,
    /// Periodic or full-table pitch values.
    pub values: TuningValues,
}

/// One referenced Live device parameter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParameterReference {
    /// Stable parameter identity within its device.
    pub id: ParameterSourceId,
    /// Source-visible name.
    pub name: LiveName,
    /// Source class identifier when exposed.
    pub class_identifier: Option<LiveClassIdentifier>,
    /// Display unit when exposed.
    pub unit: Option<UnitLabel>,
    /// Minimum source value in fixed-point millionths.
    pub minimum_millionths: i64,
    /// Maximum source value in fixed-point millionths.
    pub maximum_millionths: i64,
    /// Default source value in fixed-point millionths.
    pub default_millionths: i64,
}

/// One selected Live device and its referenced parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceReference {
    /// Stable device identity.
    pub id: DeviceSourceId,
    /// Owning track.
    pub track_id: TrackSourceId,
    /// Stable order within the track.
    pub source_order: u32,
    /// Source-visible name.
    pub name: LiveName,
    /// Source class identifier when exposed.
    pub class_identifier: Option<LiveClassIdentifier>,
    /// Parameters in stable source order.
    pub parameters: Vec<ParameterReference>,
}

/// Mixer parameter named by an automation target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "parameter", rename_all = "snake_case", deny_unknown_fields)]
pub enum MixerParameter {
    /// Main track volume.
    Volume,
    /// Track pan.
    Pan,
    /// Track mute state.
    Mute,
    /// Send amount targeting another track.
    Send {
        /// Return or destination track identity.
        target_track_id: TrackSourceId,
    },
}

/// Destination of one automation lane.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AutomationTarget {
    /// Track mixer parameter.
    Mixer {
        /// Owning track.
        track_id: TrackSourceId,
        /// Mixer parameter.
        parameter: MixerParameter,
    },
    /// Parameter on a referenced device.
    DeviceParameter {
        /// Owning device.
        device_id: DeviceSourceId,
        /// Parameter within the device.
        parameter_id: ParameterSourceId,
    },
}

/// Shape of the segment leaving one automation point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AutomationSegment {
    /// Hold the value until the next point.
    Hold,
    /// Linear interpolation.
    Linear,
    /// Cubic shape with explicit fixed-point tangent values.
    Cubic {
        /// Outgoing tangent in millionths.
        outgoing_tangent_millionths: i64,
        /// Incoming tangent at the next point in millionths.
        next_incoming_tangent_millionths: i64,
    },
}

/// One exact fixed-point automation point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationPoint {
    /// Beat position.
    pub at: BeatTime,
    /// Value in parameter-space millionths.
    pub value_millionths: i64,
    /// Segment leaving this point.
    pub segment: AutomationSegment,
}

/// One selected Live automation lane.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationLane {
    /// Stable lane identity.
    pub id: AutomationLaneSourceId,
    /// Automation destination.
    pub target: AutomationTarget,
    /// Points in increasing timeline order.
    pub points: Vec<AutomationPoint>,
}

/// Metadata for one referenced audio asset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioAssetReference {
    /// Stable source identity.
    pub id: AssetSourceId,
    /// Locator exactly as exposed by the audited source.
    pub locator: AssetLocator,
    /// Content digest when the source permits reading bytes.
    pub content_sha256: Option<Sha256Digest>,
    /// Positive sample rate when exposed.
    pub sample_rate_hz: Option<u32>,
    /// Positive channel count when exposed.
    pub channels: Option<u16>,
    /// Frame count when exposed.
    pub frame_count: Option<u64>,
}

/// Stable Live source reference used by requirement and loss records.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveSourceReference {
    /// Track reference.
    Track {
        /// Stable track identity.
        id: TrackSourceId,
    },
    /// Scene reference.
    Scene {
        /// Stable scene identity.
        id: SceneSourceId,
    },
    /// Clip reference.
    Clip {
        /// Stable clip identity.
        id: ClipSourceId,
    },
    /// Note reference.
    Note {
        /// Stable note identity.
        id: NoteSourceId,
    },
    /// Arrangement placement reference.
    ArrangementPlacement {
        /// Stable arrangement placement identity.
        id: ArrangementPlacementSourceId,
    },
    /// Automation lane reference.
    AutomationLane {
        /// Stable automation lane identity.
        id: AutomationLaneSourceId,
    },
    /// Device reference.
    Device {
        /// Stable device identity.
        id: DeviceSourceId,
    },
    /// Parameter reference.
    Parameter {
        /// Stable parameter identity.
        id: ParameterSourceId,
    },
    /// Audio asset reference.
    Asset {
        /// Stable audio asset identity.
        id: AssetSourceId,
    },
    /// Tuning reference.
    Tuning {
        /// Stable tuning identity.
        id: TuningSourceId,
    },
}

impl LiveSourceReference {
    fn kind_and_id(&self) -> (&'static str, &str) {
        match self {
            Self::Track { id } => ("track", id.as_str()),
            Self::Scene { id } => ("scene", id.as_str()),
            Self::Clip { id } => ("clip", id.as_str()),
            Self::Note { id } => ("note", id.as_str()),
            Self::ArrangementPlacement { id } => ("arrangement placement", id.as_str()),
            Self::AutomationLane { id } => ("automation lane", id.as_str()),
            Self::Device { id } => ("device", id.as_str()),
            Self::Parameter { id } => ("parameter", id.as_str()),
            Self::Asset { id } => ("asset", id.as_str()),
            Self::Tuning { id } => ("tuning", id.as_str()),
        }
    }
}

/// Whether a declared requirement has been satisfied before application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequirementStatus {
    /// Requirement remains unresolved.
    Unsatisfied,
    /// The caller records that the requirement was satisfied.
    Satisfied,
}

/// Explicit prerequisite associated with a supported or unsupported surface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetRequirement {
    /// Stable machine-readable code.
    pub code: AccountingCode,
    /// Surface that creates the requirement.
    pub capability: SetCapability,
    /// Resolution state.
    pub status: RequirementStatus,
    /// Human-readable detail.
    pub detail: DetailText,
    /// Stable affected source identities.
    pub affected: Vec<LiveSourceReference>,
}

/// Treatment of data that cannot be preserved exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LossDisposition {
    /// Application must be rejected.
    Reject,
    /// Data is explicitly omitted after preview and approval.
    Omit,
    /// Data is represented by an explicit approximation.
    Approximate,
    /// Exact source identity remains but content stays external.
    RetainAsReference,
}

/// Explicit loss associated with a boundary surface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetLoss {
    /// Stable machine-readable code.
    pub code: AccountingCode,
    /// Surface that creates the loss.
    pub capability: SetCapability,
    /// JSON-style field path or source field label.
    pub field_path: DetailText,
    /// Required treatment.
    pub disposition: LossDisposition,
    /// Human-readable detail.
    pub detail: DetailText,
    /// Stable affected source identities.
    pub affected: Vec<LiveSourceReference>,
}

/// Complete validated selected scope exchanged at the Ableton boundary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SelectedSetScope {
    /// Schema generation. Must equal [`SET_BOUNDARY_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Exact source Set revision.
    pub set_revision: SetRevisionDigest,
    /// Stable selection provenance.
    pub selection: SelectionProvenance,
    /// What is known about the currently audited Live and SDK pair.
    pub sdk_support: SdkSupportVerification,
    /// Complete capability matrix in [`SetCapability::ALL`] order.
    pub capabilities: Vec<CapabilityGate>,
    /// Selected tracks in canonical source order.
    pub tracks: Vec<LiveTrack>,
    /// Selected scenes in canonical source order.
    pub scenes: Vec<LiveScene>,
    /// Selected clips in canonical identity order.
    pub clips: Vec<LiveClip>,
    /// Session placements ordered by track, scene, then clip identity.
    pub session_placements: Vec<SessionClipPlacement>,
    /// Arrangement placements ordered by timeline and source identity.
    pub arrangement_placements: Vec<ArrangementClipPlacement>,
    /// Tempo map ordered by beat position.
    pub tempo: Vec<TempoChange>,
    /// Meter map ordered by beat position.
    pub meter: Vec<MeterChange>,
    /// Selected tuning, when exposed.
    pub tuning: Option<LiveTuning>,
    /// Automation lanes ordered by source identity.
    pub automation: Vec<AutomationLane>,
    /// Devices ordered by track, source order, and source identity.
    pub devices: Vec<DeviceReference>,
    /// Audio assets ordered by source identity.
    pub assets: Vec<AudioAssetReference>,
    /// Explicit requirements ordered by code and detail.
    pub requirements: Vec<SetRequirement>,
    /// Explicit losses ordered by code and field path.
    pub losses: Vec<SetLoss>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UncheckedSelectedSetScope {
    schema_version: u32,
    set_revision: SetRevisionDigest,
    selection: SelectionProvenance,
    sdk_support: SdkSupportVerification,
    capabilities: Vec<CapabilityGate>,
    tracks: Vec<LiveTrack>,
    scenes: Vec<LiveScene>,
    clips: Vec<LiveClip>,
    session_placements: Vec<SessionClipPlacement>,
    arrangement_placements: Vec<ArrangementClipPlacement>,
    tempo: Vec<TempoChange>,
    meter: Vec<MeterChange>,
    tuning: Option<LiveTuning>,
    automation: Vec<AutomationLane>,
    devices: Vec<DeviceReference>,
    assets: Vec<AudioAssetReference>,
    requirements: Vec<SetRequirement>,
    losses: Vec<SetLoss>,
}

impl From<UncheckedSelectedSetScope> for SelectedSetScope {
    fn from(value: UncheckedSelectedSetScope) -> Self {
        Self {
            schema_version: value.schema_version,
            set_revision: value.set_revision,
            selection: value.selection,
            sdk_support: value.sdk_support,
            capabilities: value.capabilities,
            tracks: value.tracks,
            scenes: value.scenes,
            clips: value.clips,
            session_placements: value.session_placements,
            arrangement_placements: value.arrangement_placements,
            tempo: value.tempo,
            meter: value.meter,
            tuning: value.tuning,
            automation: value.automation,
            devices: value.devices,
            assets: value.assets,
            requirements: value.requirements,
            losses: value.losses,
        }
    }
}

impl<'de> Deserialize<'de> for SelectedSetScope {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let scope = Self::from(UncheckedSelectedSetScope::deserialize(deserializer)?);
        scope.validate().map_err(serde::de::Error::custom)?;
        Ok(scope)
    }
}

impl SelectedSetScope {
    /// Parse an untrusted JSON document with a preallocation size bound.
    pub fn from_json(input: &[u8]) -> Result<Self, SchemaError> {
        check_len("Set boundary document", input.len(), MAX_DOCUMENT_BYTES)?;
        serde_json::from_slice(input).map_err(|error| SchemaError::Json(error.to_string()))
    }

    /// Serialize a validated document and enforce the same payload bound.
    pub fn to_json(&self) -> Result<Vec<u8>, SchemaError> {
        self.validate()?;
        let bytes =
            serde_json::to_vec(self).map_err(|error| SchemaError::Json(error.to_string()))?;
        check_len("Set boundary document", bytes.len(), MAX_DOCUMENT_BYTES)?;
        Ok(bytes)
    }

    /// Compute the deterministic digest of the strict canonical JSON value.
    pub fn scope_digest(&self) -> Result<ScopeDigest, SchemaError> {
        let bytes = self.to_json()?;
        let mut hasher = Sha256::new();
        hasher.update(b"neume.ableton.selected-set-scope.v1");
        hasher.update(u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_be_bytes());
        hasher.update(bytes);
        Ok(ScopeDigest(Sha256Digest::from_bytes(
            hasher.finalize().into(),
        )))
    }

    /// Validate all bounds, ordering, referential integrity, and accounting.
    pub fn validate(&self) -> Result<(), SchemaError> {
        self.validate_header_and_bounds()?;
        self.validate_capabilities()?;
        self.validate_order_and_identity()?;
        self.validate_values()?;
        self.validate_references()?;
        self.validate_accounting()?;
        Ok(())
    }

    /// Return true when the schema explicitly represents a capability.
    #[must_use]
    pub fn represents(&self, capability: SetCapability) -> bool {
        self.capabilities.iter().any(|gate| {
            gate.capability == capability
                && matches!(gate.status, BoundaryCapabilityStatus::Represented)
        })
    }

    pub(crate) fn canonicalize(&mut self) {
        self.capabilities.sort_by_key(|gate| gate.capability);
        self.tracks.sort_by(|left, right| {
            (left.source_order, &left.id).cmp(&(right.source_order, &right.id))
        });
        self.scenes.sort_by(|left, right| {
            (left.source_order, &left.id).cmp(&(right.source_order, &right.id))
        });
        self.clips.sort_by(|left, right| left.id.cmp(&right.id));
        let track_order: BTreeMap<_, _> = self
            .tracks
            .iter()
            .map(|track| (track.id.clone(), track.source_order))
            .collect();
        self.selection.track_ids.sort_by(|left, right| {
            (track_order.get(left).copied().unwrap_or(u32::MAX), left)
                .cmp(&(track_order.get(right).copied().unwrap_or(u32::MAX), right))
        });
        let scene_order: BTreeMap<_, _> = self
            .scenes
            .iter()
            .map(|scene| (scene.id.clone(), scene.source_order))
            .collect();
        self.selection.scene_ids.sort_by(|left, right| {
            (scene_order.get(left).copied().unwrap_or(u32::MAX), left)
                .cmp(&(scene_order.get(right).copied().unwrap_or(u32::MAX), right))
        });
        self.selection.clip_ids.sort();
        for clip in &mut self.clips {
            if let LiveClipContent::Midi { notes } = &mut clip.content {
                notes.sort_by(|left, right| (left.start, &left.id).cmp(&(right.start, &right.id)));
                for note in notes {
                    if let Some(mpe) = &mut note.mpe {
                        mpe.pitch_bend.sort_by_key(|point| point.offset);
                        mpe.pressure.sort_by_key(|point| point.offset);
                        mpe.timbre.sort_by_key(|point| point.offset);
                    }
                }
            }
        }
        self.session_placements.sort_by(|left, right| {
            (&left.track_id, &left.scene_id, &left.clip_id).cmp(&(
                &right.track_id,
                &right.scene_id,
                &right.clip_id,
            ))
        });
        self.arrangement_placements.sort_by(|left, right| {
            (left.range.start, &left.id).cmp(&(right.range.start, &right.id))
        });
        self.tempo.sort_by_key(|change| change.at);
        self.meter.sort_by_key(|change| change.at);
        self.automation
            .sort_by(|left, right| left.id.cmp(&right.id));
        for lane in &mut self.automation {
            lane.points.sort_by_key(|point| point.at);
        }
        self.devices.sort_by(|left, right| {
            (&left.track_id, left.source_order, &left.id).cmp(&(
                &right.track_id,
                right.source_order,
                &right.id,
            ))
        });
        for device in &mut self.devices {
            device
                .parameters
                .sort_by(|left, right| left.id.cmp(&right.id));
        }
        self.assets.sort_by(|left, right| left.id.cmp(&right.id));
        self.requirements
            .sort_by(|left, right| (&left.code, &left.detail).cmp(&(&right.code, &right.detail)));
        for requirement in &mut self.requirements {
            requirement.affected.sort();
        }
        self.losses.sort_by(|left, right| {
            (&left.code, &left.field_path).cmp(&(&right.code, &right.field_path))
        });
        for loss in &mut self.losses {
            loss.affected.sort();
        }
    }

    fn validate_header_and_bounds(&self) -> Result<(), SchemaError> {
        if self.schema_version != SET_BOUNDARY_SCHEMA_VERSION {
            return Err(SchemaError::SchemaVersion {
                expected: SET_BOUNDARY_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        if self.selection.captured_from_revision != self.set_revision {
            return Err(SchemaError::SelectionRevisionMismatch);
        }
        check_len("capabilities", self.capabilities.len(), MAX_CAPABILITIES)?;
        check_len("tracks", self.tracks.len(), MAX_TRACKS)?;
        check_len("scenes", self.scenes.len(), MAX_SCENES)?;
        check_len("clips", self.clips.len(), MAX_CLIPS)?;
        check_len(
            "session placements",
            self.session_placements.len(),
            MAX_SESSION_PLACEMENTS,
        )?;
        check_len(
            "arrangement placements",
            self.arrangement_placements.len(),
            MAX_ARRANGEMENT_PLACEMENTS,
        )?;
        check_len("tempo", self.tempo.len(), MAX_TEMPO_CHANGES)?;
        check_len("meter", self.meter.len(), MAX_METER_CHANGES)?;
        check_len("automation", self.automation.len(), MAX_AUTOMATION_LANES)?;
        check_len("devices", self.devices.len(), MAX_DEVICES)?;
        check_len("assets", self.assets.len(), MAX_ASSETS)?;
        check_len("requirements", self.requirements.len(), MAX_REQUIREMENTS)?;
        check_len("losses", self.losses.len(), MAX_LOSSES)?;
        check_len(
            "selection track references",
            self.selection.track_ids.len(),
            MAX_REFERENCES_PER_RECORD,
        )?;
        check_len(
            "selection scene references",
            self.selection.scene_ids.len(),
            MAX_REFERENCES_PER_RECORD,
        )?;
        check_len(
            "selection clip references",
            self.selection.clip_ids.len(),
            MAX_REFERENCES_PER_RECORD,
        )?;
        let note_count = self
            .clips
            .iter()
            .filter_map(|clip| match &clip.content {
                LiveClipContent::Midi { notes } => Some(notes.len()),
                LiveClipContent::Audio { .. } => None,
            })
            .try_fold(0_usize, usize::checked_add)
            .ok_or(SchemaError::BoundExceeded {
                field: "MIDI notes",
                limit: MAX_MIDI_NOTES,
                actual: usize::MAX,
            })?;
        check_len("MIDI notes", note_count, MAX_MIDI_NOTES)?;
        let point_count = self
            .automation
            .iter()
            .map(|lane| lane.points.len())
            .try_fold(0_usize, usize::checked_add)
            .ok_or(SchemaError::BoundExceeded {
                field: "automation points",
                limit: MAX_AUTOMATION_POINTS,
                actual: usize::MAX,
            })?;
        check_len("automation points", point_count, MAX_AUTOMATION_POINTS)?;
        let parameter_count = self
            .devices
            .iter()
            .map(|device| device.parameters.len())
            .try_fold(0_usize, usize::checked_add)
            .ok_or(SchemaError::BoundExceeded {
                field: "device parameters",
                limit: MAX_DEVICE_PARAMETERS,
                actual: usize::MAX,
            })?;
        check_len("device parameters", parameter_count, MAX_DEVICE_PARAMETERS)?;
        Ok(())
    }

    fn validate_capabilities(&self) -> Result<(), SchemaError> {
        if self.capabilities.len() != SetCapability::ALL.len()
            || self
                .capabilities
                .iter()
                .map(|gate| gate.capability)
                .ne(SetCapability::ALL)
        {
            return Err(SchemaError::NonCanonicalOrder {
                field: "complete capability matrix",
            });
        }
        Ok(())
    }

    fn validate_order_and_identity(&self) -> Result<(), SchemaError> {
        require_sorted(
            "tracks",
            self.tracks.windows(2).all(|pair| {
                (pair[0].source_order, &pair[0].id) < (pair[1].source_order, &pair[1].id)
            }),
        )?;
        require_sorted(
            "scenes",
            self.scenes.windows(2).all(|pair| {
                (pair[0].source_order, &pair[0].id) < (pair[1].source_order, &pair[1].id)
            }),
        )?;
        require_sorted(
            "clips",
            strictly_sorted(self.clips.iter().map(|clip| &clip.id)),
        )?;
        require_sorted(
            "session placements",
            self.session_placements.windows(2).all(|pair| {
                (&pair[0].track_id, &pair[0].scene_id) < (&pair[1].track_id, &pair[1].scene_id)
            }),
        )?;
        require_sorted(
            "arrangement placements",
            self.arrangement_placements.windows(2).all(|pair| {
                (pair[0].range.start, &pair[0].id) < (pair[1].range.start, &pair[1].id)
            }),
        )?;
        require_sorted(
            "tempo",
            self.tempo.windows(2).all(|pair| pair[0].at < pair[1].at),
        )?;
        require_sorted(
            "meter",
            self.meter.windows(2).all(|pair| pair[0].at < pair[1].at),
        )?;
        require_sorted(
            "automation",
            strictly_sorted(self.automation.iter().map(|lane| &lane.id)),
        )?;
        require_sorted(
            "devices",
            self.devices.windows(2).all(|pair| {
                (&pair[0].track_id, pair[0].source_order, &pair[0].id)
                    < (&pair[1].track_id, pair[1].source_order, &pair[1].id)
            }),
        )?;
        require_sorted(
            "assets",
            strictly_sorted(self.assets.iter().map(|asset| &asset.id)),
        )?;
        require_sorted(
            "requirements",
            self.requirements
                .windows(2)
                .all(|pair| (&pair[0].code, &pair[0].detail) < (&pair[1].code, &pair[1].detail)),
        )?;
        require_sorted(
            "losses",
            self.losses.windows(2).all(|pair| {
                (&pair[0].code, &pair[0].field_path) < (&pair[1].code, &pair[1].field_path)
            }),
        )?;
        let track_order: BTreeMap<_, _> = self
            .tracks
            .iter()
            .map(|track| (&track.id, track.source_order))
            .collect();
        require_sorted(
            "selection track references",
            self.selection.track_ids.windows(2).all(|pair| {
                (
                    track_order.get(&pair[0]).copied().unwrap_or(u32::MAX),
                    &pair[0],
                ) < (
                    track_order.get(&pair[1]).copied().unwrap_or(u32::MAX),
                    &pair[1],
                )
            }),
        )?;
        let scene_order: BTreeMap<_, _> = self
            .scenes
            .iter()
            .map(|scene| (&scene.id, scene.source_order))
            .collect();
        require_sorted(
            "selection scene references",
            self.selection.scene_ids.windows(2).all(|pair| {
                (
                    scene_order.get(&pair[0]).copied().unwrap_or(u32::MAX),
                    &pair[0],
                ) < (
                    scene_order.get(&pair[1]).copied().unwrap_or(u32::MAX),
                    &pair[1],
                )
            }),
        )?;
        require_sorted(
            "selection clip references",
            strictly_sorted(self.selection.clip_ids.iter()),
        )?;
        check_unique("tracks", self.tracks.iter().map(|track| track.id.as_str()))?;
        check_unique("scenes", self.scenes.iter().map(|scene| scene.id.as_str()))?;
        check_unique("clips", self.clips.iter().map(|clip| clip.id.as_str()))?;
        check_unique(
            "arrangement placements",
            self.arrangement_placements
                .iter()
                .map(|placement| placement.id.as_str()),
        )?;
        check_unique(
            "automation lanes",
            self.automation.iter().map(|lane| lane.id.as_str()),
        )?;
        check_unique(
            "devices",
            self.devices.iter().map(|device| device.id.as_str()),
        )?;
        check_unique("assets", self.assets.iter().map(|asset| asset.id.as_str()))?;
        check_unique(
            "selection track references",
            self.selection.track_ids.iter().map(TrackSourceId::as_str),
        )?;
        check_unique(
            "selection scene references",
            self.selection.scene_ids.iter().map(SceneSourceId::as_str),
        )?;
        check_unique(
            "selection clip references",
            self.selection.clip_ids.iter().map(ClipSourceId::as_str),
        )?;
        let mut note_ids = BTreeSet::new();
        for clip in &self.clips {
            if let LiveClipContent::Midi { notes } = &clip.content {
                require_sorted(
                    "MIDI notes",
                    notes
                        .windows(2)
                        .all(|pair| (pair[0].start, &pair[0].id) < (pair[1].start, &pair[1].id)),
                )?;
                for note in notes {
                    if !note_ids.insert(note.id.as_str()) {
                        return Err(SchemaError::DuplicateIdentity {
                            field: "MIDI notes",
                            id: note.id.to_string(),
                        });
                    }
                }
            }
        }
        let mut parameter_ids = BTreeSet::new();
        for device in &self.devices {
            require_sorted(
                "device parameters",
                strictly_sorted(device.parameters.iter().map(|parameter| &parameter.id)),
            )?;
            for parameter in &device.parameters {
                if !parameter_ids.insert(parameter.id.as_str()) {
                    return Err(SchemaError::DuplicateIdentity {
                        field: "device parameters",
                        id: parameter.id.to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    fn validate_values(&self) -> Result<(), SchemaError> {
        if matches!(self.selection.kind, SelectionKind::Arrangement)
            && self.selection.arrangement_range.is_none()
        {
            return Err(SchemaError::InvalidValue {
                field: "selection arrangement range",
                reason: "an arrangement selection must include a range",
            });
        }
        if let Some(range) = self.selection.arrangement_range {
            range.validate("selection arrangement range")?;
        }
        for clip in &self.clips {
            if let Some(loop_boundary) = clip.loop_boundary {
                loop_boundary.range.validate("clip loop boundary")?;
            }
            match &clip.content {
                LiveClipContent::Midi { notes } => {
                    for note in notes {
                        if note.pitch > 127 {
                            return Err(SchemaError::InvalidValue {
                                field: "MIDI note pitch",
                                reason: "pitch must be from 0 through 127",
                            });
                        }
                        note.start.validate("MIDI note start")?;
                        note.duration.validate("MIDI note duration")?;
                        if !note.duration.is_positive() {
                            return Err(SchemaError::InvalidValue {
                                field: "MIDI note duration",
                                reason: "duration must be positive",
                            });
                        }
                        note.velocity.validate("MIDI note velocity")?;
                        note.release_velocity
                            .validate("MIDI note release velocity")?;
                        note.probability.validate("MIDI note probability")?;
                        if note
                            .channel
                            .is_some_and(|channel| !(1..=16).contains(&channel))
                        {
                            return Err(SchemaError::InvalidValue {
                                field: "MIDI note channel",
                                reason: "channel must be from 1 through 16",
                            });
                        }
                        if let Some(mpe) = &note.mpe {
                            validate_mpe(mpe, note.duration)?;
                        }
                    }
                }
                LiveClipContent::Audio { source_offset, .. } => {
                    source_offset.validate("audio clip source offset")?;
                    if !source_offset.is_nonnegative() {
                        return Err(SchemaError::InvalidValue {
                            field: "audio clip source offset",
                            reason: "offset must be nonnegative",
                        });
                    }
                }
            }
        }
        for placement in &self.arrangement_placements {
            placement.range.validate("arrangement placement range")?;
            placement.clip_offset.validate("arrangement clip offset")?;
            if !placement.clip_offset.is_nonnegative() {
                return Err(SchemaError::InvalidValue {
                    field: "arrangement clip offset",
                    reason: "offset must be nonnegative",
                });
            }
        }
        for change in &self.tempo {
            change.at.validate("tempo position")?;
            if change.micro_bpm == 0 || change.micro_bpm > 2_000_000_000 {
                return Err(SchemaError::InvalidValue {
                    field: "tempo",
                    reason: "tempo must be positive and no greater than 2000 BPM",
                });
            }
        }
        for change in &self.meter {
            change.at.validate("meter position")?;
            if change.numerator == 0
                || change.denominator == 0
                || change.denominator > 256
                || !change.denominator.is_power_of_two()
            {
                return Err(SchemaError::InvalidValue {
                    field: "meter",
                    reason: "numerator must be positive and denominator a power of two through 256",
                });
            }
        }
        if let Some(tuning) = &self.tuning {
            validate_tuning(tuning)?;
        }
        for lane in &self.automation {
            require_sorted(
                "automation points",
                lane.points.windows(2).all(|pair| pair[0].at < pair[1].at),
            )?;
            for point in &lane.points {
                point.at.validate("automation position")?;
            }
        }
        for device in &self.devices {
            check_len(
                "device parameters",
                device.parameters.len(),
                MAX_REFERENCES_PER_RECORD,
            )?;
            for parameter in &device.parameters {
                if parameter.minimum_millionths > parameter.maximum_millionths
                    || !(parameter.minimum_millionths..=parameter.maximum_millionths)
                        .contains(&parameter.default_millionths)
                {
                    return Err(SchemaError::InvalidValue {
                        field: "device parameter range",
                        reason: "minimum, default, and maximum must be ordered",
                    });
                }
            }
        }
        for asset in &self.assets {
            if asset.sample_rate_hz == Some(0) || asset.channels == Some(0) {
                return Err(SchemaError::InvalidValue {
                    field: "audio asset metadata",
                    reason: "present sample rate and channel count must be positive",
                });
            }
        }
        validate_accounting_bounds(&self.requirements, &self.losses)?;
        Ok(())
    }

    fn validate_references(&self) -> Result<(), SchemaError> {
        let tracks: BTreeSet<_> = self.tracks.iter().map(|value| &value.id).collect();
        let scenes: BTreeSet<_> = self.scenes.iter().map(|value| &value.id).collect();
        let clips: BTreeSet<_> = self.clips.iter().map(|value| &value.id).collect();
        let assets: BTreeSet<_> = self.assets.iter().map(|value| &value.id).collect();
        let devices: BTreeMap<_, _> = self
            .devices
            .iter()
            .map(|value| (&value.id, value))
            .collect();
        let notes: BTreeSet<_> = self
            .clips
            .iter()
            .filter_map(|clip| match &clip.content {
                LiveClipContent::Midi { notes } => Some(notes.iter()),
                LiveClipContent::Audio { .. } => None,
            })
            .flatten()
            .map(|note| note.id.as_str())
            .collect();
        let arrangement_placements: BTreeSet<_> = self
            .arrangement_placements
            .iter()
            .map(|placement| placement.id.as_str())
            .collect();
        let automation_lanes: BTreeSet<_> = self
            .automation
            .iter()
            .map(|lane| lane.id.as_str())
            .collect();
        let device_ids: BTreeSet<_> = self
            .devices
            .iter()
            .map(|device| device.id.as_str())
            .collect();
        let parameter_ids: BTreeSet<_> = self
            .devices
            .iter()
            .flat_map(|device| device.parameters.iter())
            .map(|parameter| parameter.id.as_str())
            .collect();
        let tuning_id = self.tuning.as_ref().map(|tuning| tuning.id.as_str());
        for track in &self.tracks {
            if let Some(parent) = &track.parent_group_id {
                require_ref("track parent group", "track", parent, &tracks)?;
                let parent_track = self.tracks.iter().find(|candidate| &candidate.id == parent);
                if !parent_track.is_some_and(|candidate| candidate.kind == LiveTrackKind::Group) {
                    return Err(SchemaError::InvalidValue {
                        field: "track parent group",
                        reason: "parent must reference a group track",
                    });
                }
            }
        }
        for track in &self.selection.track_ids {
            require_ref("selection", "track", track, &tracks)?;
        }
        for scene in &self.selection.scene_ids {
            require_ref("selection", "scene", scene, &scenes)?;
        }
        for clip in &self.selection.clip_ids {
            require_ref("selection", "clip", clip, &clips)?;
        }
        for placement in &self.session_placements {
            require_ref("session placement", "track", &placement.track_id, &tracks)?;
            require_ref("session placement", "scene", &placement.scene_id, &scenes)?;
            require_ref("session placement", "clip", &placement.clip_id, &clips)?;
        }
        for placement in &self.arrangement_placements {
            require_ref(
                "arrangement placement",
                "track",
                &placement.track_id,
                &tracks,
            )?;
            require_ref("arrangement placement", "clip", &placement.clip_id, &clips)?;
        }
        for clip in &self.clips {
            if let LiveClipContent::Audio { asset_id, .. } = &clip.content {
                require_ref("audio clip", "asset", asset_id, &assets)?;
            }
        }
        for device in &self.devices {
            require_ref("device", "track", &device.track_id, &tracks)?;
        }
        for lane in &self.automation {
            match &lane.target {
                AutomationTarget::Mixer {
                    track_id,
                    parameter,
                } => {
                    require_ref("automation target", "track", track_id, &tracks)?;
                    if let MixerParameter::Send { target_track_id } = parameter {
                        require_ref("automation send target", "track", target_track_id, &tracks)?;
                    }
                }
                AutomationTarget::DeviceParameter {
                    device_id,
                    parameter_id,
                } => {
                    let device =
                        devices
                            .get(device_id)
                            .ok_or_else(|| SchemaError::MissingReference {
                                field: "automation target",
                                target: "device",
                                id: device_id.to_string(),
                            })?;
                    if !device
                        .parameters
                        .iter()
                        .any(|parameter| &parameter.id == parameter_id)
                    {
                        return Err(SchemaError::MissingReference {
                            field: "automation target",
                            target: "parameter",
                            id: parameter_id.to_string(),
                        });
                    }
                }
            }
        }
        for reference in self
            .requirements
            .iter()
            .flat_map(|requirement| &requirement.affected)
            .chain(self.losses.iter().flat_map(|loss| &loss.affected))
        {
            let exists = match reference {
                LiveSourceReference::Track { id } => tracks.contains(id),
                LiveSourceReference::Scene { id } => scenes.contains(id),
                LiveSourceReference::Clip { id } => clips.contains(id),
                LiveSourceReference::Note { id } => notes.contains(id.as_str()),
                LiveSourceReference::ArrangementPlacement { id } => {
                    arrangement_placements.contains(id.as_str())
                }
                LiveSourceReference::AutomationLane { id } => {
                    automation_lanes.contains(id.as_str())
                }
                LiveSourceReference::Device { id } => device_ids.contains(id.as_str()),
                LiveSourceReference::Parameter { id } => parameter_ids.contains(id.as_str()),
                LiveSourceReference::Asset { id } => assets.contains(id),
                LiveSourceReference::Tuning { id } => tuning_id == Some(id.as_str()),
            };
            if !exists {
                let (target, id) = reference.kind_and_id();
                return Err(SchemaError::MissingReference {
                    field: "requirement or loss accounting",
                    target,
                    id: id.to_owned(),
                });
            }
        }
        Ok(())
    }

    fn validate_accounting(&self) -> Result<(), SchemaError> {
        for gate in &self.capabilities {
            if matches!(gate.status, BoundaryCapabilityStatus::Unsupported { .. })
                && !self
                    .requirements
                    .iter()
                    .any(|entry| entry.capability == gate.capability)
                && !self
                    .losses
                    .iter()
                    .any(|entry| entry.capability == gate.capability)
            {
                return Err(SchemaError::UnaccountedCapability {
                    capability: gate.capability.label(),
                });
            }
        }
        Ok(())
    }
}

pub(crate) fn validate_accounting_bounds(
    requirements: &[SetRequirement],
    losses: &[SetLoss],
) -> Result<(), SchemaError> {
    for requirement in requirements {
        check_len(
            "requirement affected references",
            requirement.affected.len(),
            MAX_REFERENCES_PER_RECORD,
        )?;
        require_sorted(
            "requirement affected references",
            strictly_sorted(requirement.affected.iter()),
        )?;
    }
    for loss in losses {
        check_len(
            "loss affected references",
            loss.affected.len(),
            MAX_REFERENCES_PER_RECORD,
        )?;
        require_sorted(
            "loss affected references",
            strictly_sorted(loss.affected.iter()),
        )?;
    }
    Ok(())
}

pub(crate) fn validate_selection_payload(
    selection: &SelectionProvenance,
) -> Result<(), SchemaError> {
    check_len(
        "selection track references",
        selection.track_ids.len(),
        MAX_REFERENCES_PER_RECORD,
    )?;
    check_len(
        "selection scene references",
        selection.scene_ids.len(),
        MAX_REFERENCES_PER_RECORD,
    )?;
    check_len(
        "selection clip references",
        selection.clip_ids.len(),
        MAX_REFERENCES_PER_RECORD,
    )?;
    if matches!(selection.kind, SelectionKind::Arrangement) && selection.arrangement_range.is_none()
    {
        return Err(SchemaError::InvalidValue {
            field: "selection arrangement range",
            reason: "an arrangement selection must include a range",
        });
    }
    if let Some(range) = selection.arrangement_range {
        range.validate("selection arrangement range")?;
    }
    Ok(())
}

pub(crate) fn validate_clip_payload(clip: &LiveClip) -> Result<(), SchemaError> {
    if let Some(loop_boundary) = clip.loop_boundary {
        loop_boundary.range.validate("clip loop boundary")?;
    }
    match &clip.content {
        LiveClipContent::Midi { notes } => {
            check_len("MIDI notes", notes.len(), MAX_MIDI_NOTES)?;
            require_sorted(
                "MIDI notes",
                notes
                    .windows(2)
                    .all(|pair| (pair[0].start, &pair[0].id) < (pair[1].start, &pair[1].id)),
            )?;
            check_unique("MIDI notes", notes.iter().map(|note| note.id.as_str()))?;
            for note in notes {
                if note.pitch > 127 {
                    return Err(SchemaError::InvalidValue {
                        field: "MIDI note pitch",
                        reason: "pitch must be from 0 through 127",
                    });
                }
                note.start.validate("MIDI note start")?;
                note.duration.validate("MIDI note duration")?;
                if !note.duration.is_positive() {
                    return Err(SchemaError::InvalidValue {
                        field: "MIDI note duration",
                        reason: "duration must be positive",
                    });
                }
                note.velocity.validate("MIDI note velocity")?;
                note.release_velocity
                    .validate("MIDI note release velocity")?;
                note.probability.validate("MIDI note probability")?;
                if note
                    .channel
                    .is_some_and(|channel| !(1..=16).contains(&channel))
                {
                    return Err(SchemaError::InvalidValue {
                        field: "MIDI note channel",
                        reason: "channel must be from 1 through 16",
                    });
                }
                if let Some(mpe) = &note.mpe {
                    validate_mpe(mpe, note.duration)?;
                }
            }
        }
        LiveClipContent::Audio { source_offset, .. } => {
            source_offset.validate("audio clip source offset")?;
            if !source_offset.is_nonnegative() {
                return Err(SchemaError::InvalidValue {
                    field: "audio clip source offset",
                    reason: "offset must be nonnegative",
                });
            }
        }
    }
    Ok(())
}

pub(crate) fn validate_arrangement_placement_payload(
    placement: &ArrangementClipPlacement,
) -> Result<(), SchemaError> {
    placement.range.validate("arrangement placement range")?;
    placement.clip_offset.validate("arrangement clip offset")?;
    if !placement.clip_offset.is_nonnegative() {
        return Err(SchemaError::InvalidValue {
            field: "arrangement clip offset",
            reason: "offset must be nonnegative",
        });
    }
    Ok(())
}

pub(crate) fn validate_tempo_payload(changes: &[TempoChange]) -> Result<(), SchemaError> {
    check_len("tempo", changes.len(), MAX_TEMPO_CHANGES)?;
    require_sorted(
        "tempo",
        changes.windows(2).all(|pair| pair[0].at < pair[1].at),
    )?;
    for change in changes {
        change.at.validate("tempo position")?;
        if change.micro_bpm == 0 || change.micro_bpm > 2_000_000_000 {
            return Err(SchemaError::InvalidValue {
                field: "tempo",
                reason: "tempo must be positive and no greater than 2000 BPM",
            });
        }
    }
    Ok(())
}

pub(crate) fn validate_meter_payload(changes: &[MeterChange]) -> Result<(), SchemaError> {
    check_len("meter", changes.len(), MAX_METER_CHANGES)?;
    require_sorted(
        "meter",
        changes.windows(2).all(|pair| pair[0].at < pair[1].at),
    )?;
    for change in changes {
        change.at.validate("meter position")?;
        if change.numerator == 0
            || change.denominator == 0
            || change.denominator > 256
            || !change.denominator.is_power_of_two()
        {
            return Err(SchemaError::InvalidValue {
                field: "meter",
                reason: "numerator must be positive and denominator a power of two through 256",
            });
        }
    }
    Ok(())
}

pub(crate) fn validate_automation_payload(lane: &AutomationLane) -> Result<(), SchemaError> {
    check_len(
        "automation points",
        lane.points.len(),
        MAX_AUTOMATION_POINTS,
    )?;
    require_sorted(
        "automation points",
        lane.points.windows(2).all(|pair| pair[0].at < pair[1].at),
    )?;
    for point in &lane.points {
        point.at.validate("automation position")?;
    }
    Ok(())
}

pub(crate) fn validate_device_payload(device: &DeviceReference) -> Result<(), SchemaError> {
    check_len(
        "device parameters",
        device.parameters.len(),
        MAX_REFERENCES_PER_RECORD,
    )?;
    require_sorted(
        "device parameters",
        strictly_sorted(device.parameters.iter().map(|parameter| &parameter.id)),
    )?;
    for parameter in &device.parameters {
        if parameter.minimum_millionths > parameter.maximum_millionths
            || !(parameter.minimum_millionths..=parameter.maximum_millionths)
                .contains(&parameter.default_millionths)
        {
            return Err(SchemaError::InvalidValue {
                field: "device parameter range",
                reason: "minimum, default, and maximum must be ordered",
            });
        }
    }
    Ok(())
}

pub(crate) fn validate_asset_payload(asset: &AudioAssetReference) -> Result<(), SchemaError> {
    if asset.sample_rate_hz == Some(0) || asset.channels == Some(0) {
        return Err(SchemaError::InvalidValue {
            field: "audio asset metadata",
            reason: "present sample rate and channel count must be positive",
        });
    }
    Ok(())
}

fn validate_mpe(mpe: &MpeExpression, duration: BeatTime) -> Result<(), SchemaError> {
    for (field, points, minimum, maximum) in [
        (
            "MPE pitch bend",
            &mpe.pitch_bend,
            -96_000_000_i64,
            96_000_000_i64,
        ),
        ("MPE pressure", &mpe.pressure, 0_i64, 1_000_000_i64),
        ("MPE timbre", &mpe.timbre, 0_i64, 1_000_000_i64),
    ] {
        check_len(field, points.len(), MAX_MPE_POINTS_PER_NOTE)?;
        require_sorted(
            field,
            points
                .windows(2)
                .all(|pair| pair[0].offset < pair[1].offset),
        )?;
        for point in points {
            point.offset.validate(field)?;
            if !point.offset.is_nonnegative() || compare_rational(point.offset, duration).is_gt() {
                return Err(SchemaError::InvalidValue {
                    field,
                    reason: "expression offset must lie within note duration",
                });
            }
            if !(minimum..=maximum).contains(&point.value_millionths) {
                return Err(SchemaError::InvalidValue {
                    field,
                    reason: "expression value is outside its fixed-point domain",
                });
            }
        }
    }
    Ok(())
}

fn compare_rational(left: BeatTime, right: BeatTime) -> std::cmp::Ordering {
    i128::from(left.numerator)
        .saturating_mul(i128::from(right.denominator))
        .cmp(&i128::from(right.numerator).saturating_mul(i128::from(left.denominator)))
}

pub(crate) fn validate_tuning(tuning: &LiveTuning) -> Result<(), SchemaError> {
    if tuning.reference_midi_note > 127 || tuning.reference_frequency_millihertz == 0 {
        return Err(SchemaError::InvalidValue {
            field: "tuning reference",
            reason: "reference note must be MIDI 0 through 127 and frequency must be positive",
        });
    }
    match &tuning.values {
        TuningValues::Periodic {
            period_microcents,
            degree_microcents,
        } => {
            check_len(
                "tuning degrees",
                degree_microcents.len(),
                MAX_TUNING_ENTRIES,
            )?;
            if *period_microcents == 0
                || degree_microcents.is_empty()
                || degree_microcents[0] != 0
                || degree_microcents.windows(2).any(|pair| pair[0] >= pair[1])
                || degree_microcents
                    .last()
                    .is_some_and(|degree| degree >= period_microcents)
            {
                return Err(SchemaError::InvalidValue {
                    field: "periodic tuning",
                    reason: "period must be positive and degrees strictly increase from zero below it",
                });
            }
        }
        TuningValues::MidiFrequencyTable {
            frequencies_millihertz,
        } => {
            if frequencies_millihertz.len() != 128 || frequencies_millihertz.contains(&0) {
                return Err(SchemaError::InvalidValue {
                    field: "MIDI frequency table",
                    reason: "table must contain exactly 128 positive frequencies",
                });
            }
        }
    }
    Ok(())
}

fn require_sorted(field: &'static str, sorted: bool) -> Result<(), SchemaError> {
    if !sorted {
        return Err(SchemaError::NonCanonicalOrder { field });
    }
    Ok(())
}

fn strictly_sorted<'a, T: Ord + 'a>(values: impl Iterator<Item = &'a T>) -> bool {
    let mut previous: Option<&T> = None;
    for value in values {
        if previous.is_some_and(|candidate| candidate >= value) {
            return false;
        }
        previous = Some(value);
    }
    true
}

fn require_ref<T: Ord + fmt::Display>(
    field: &'static str,
    target: &'static str,
    value: &T,
    known: &BTreeSet<&T>,
) -> Result<(), SchemaError> {
    if !known.contains(value) {
        return Err(SchemaError::MissingReference {
            field,
            target,
            id: value.to_string(),
        });
    }
    Ok(())
}
