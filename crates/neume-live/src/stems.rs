//! Offline stem selection, capture metadata, and recombination contracts.
//!
//! Stem stages name exact points in the existing [`crate::MixDown`]
//! traversal. This module does not schedule, render, activate plugins, or own
//! project state. It validates requests against one frozen [`crate::Session`]
//! and stores optional copies of buffers that the mixer already computed.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::session::Session;
use crate::track::TrackKind;

/// Current serialized offline-stem manifest schema.
pub const STEM_MANIFEST_SCHEMA_VERSION: u32 = 1;

/// A mixer object from which an offline stem is captured.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StemSource {
    /// Ordinary MIDI or audio track, addressed by stable session name.
    Track {
        /// Track name.
        name: String,
    },
    /// Audio-bearing submix group. VCA groups have no bus and are rejected.
    Group {
        /// Group name.
        name: String,
    },
    /// Send-return track, addressed separately from ordinary tracks.
    Send {
        /// Send-return track name.
        name: String,
    },
    /// The session master path.
    Master,
}

impl StemSource {
    fn kind_name(&self) -> &'static str {
        match self {
            Self::Track { .. } => "track",
            Self::Group { .. } => "group",
            Self::Send { .. } => "send",
            Self::Master => "master",
        }
    }

    fn display_name(&self) -> &str {
        match self {
            Self::Track { name } | Self::Group { name } | Self::Send { name } => name,
            Self::Master => "master",
        }
    }
}

/// Exact mixer stage captured for a stem.
///
/// Variant names deliberately include effect, fader, and limiter placement.
/// A stage is only valid for the source family named by the variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StemStage {
    /// Ordinary track after insert effects and before its fader and pan.
    TrackPostEffectsPreFader,
    /// Ordinary track after insert effects, fader, VCA gain, and pan.
    TrackPostEffectsPostFader,
    /// Summed submix-group bus before the group's fader and pan.
    GroupPreFader,
    /// Summed submix-group bus after the group's fader and pan.
    GroupPostFader,
    /// Send accumulator before the return track's effect chain and fader.
    SendPreEffectsPreFader,
    /// Send return after effects and before its fader and pan.
    SendPostEffectsPreFader,
    /// Send return after effects, fader, and pan.
    SendPostEffectsPostFader,
    /// Sum of track, group, and send contributions before master effects.
    MasterPreEffects,
    /// Master after its effects, fader, and pan but before the limiter.
    MasterPostEffectsPreLimiter,
    /// Master immediately after the limiter but before the click overlay.
    MasterPostLimiter,
    /// Final offline output, including the click overlay when enabled.
    MasterFinalOutput,
}

impl StemStage {
    fn source_kind(self) -> &'static str {
        match self {
            Self::TrackPostEffectsPreFader | Self::TrackPostEffectsPostFader => "track",
            Self::GroupPreFader | Self::GroupPostFader => "group",
            Self::SendPreEffectsPreFader
            | Self::SendPostEffectsPreFader
            | Self::SendPostEffectsPostFader => "send",
            Self::MasterPreEffects
            | Self::MasterPostEffectsPreLimiter
            | Self::MasterPostLimiter
            | Self::MasterFinalOutput => "master",
        }
    }

    fn slug(self) -> &'static str {
        match self {
            Self::TrackPostEffectsPreFader | Self::SendPostEffectsPreFader => {
                "post-effects-pre-fader"
            }
            Self::TrackPostEffectsPostFader | Self::SendPostEffectsPostFader => {
                "post-effects-post-fader"
            }
            Self::GroupPreFader => "pre-fader",
            Self::GroupPostFader => "post-fader",
            Self::SendPreEffectsPreFader => "pre-effects-pre-fader",
            Self::MasterPreEffects => "pre-effects",
            Self::MasterPostEffectsPreLimiter => "post-effects-pre-limiter",
            Self::MasterPostLimiter => "post-limiter",
            Self::MasterFinalOutput => "final-output",
        }
    }
}

/// One requested source and stage.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StemRequest {
    /// Mixer object to capture.
    pub source: StemSource,
    /// Exact signal-chain stage.
    pub stage: StemStage,
}

impl StemRequest {
    /// Construct a stem request. Source-stage compatibility is checked against
    /// the frozen session before rendering begins.
    #[must_use]
    pub const fn new(source: StemSource, stage: StemStage) -> Self {
        Self { source, stage }
    }
}

/// Canonically ordered, duplicate-free stem request set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StemSelection {
    requests: Vec<StemRequest>,
}

impl StemSelection {
    /// Sort and deduplicate a request set. Session-specific validation occurs
    /// in [`crate::runtime::render_offline_with_stems`].
    #[must_use]
    pub fn new(requests: impl IntoIterator<Item = StemRequest>) -> Self {
        let mut requests = requests.into_iter().collect::<Vec<_>>();
        requests.sort();
        requests.dedup();
        Self { requests }
    }

    /// Canonical requests in stable order.
    #[must_use]
    pub fn requests(&self) -> &[StemRequest] {
        &self.requests
    }

    /// Build the non-overlapping set of contributions to the master input.
    ///
    /// Direct tracks, submix groups, and send returns are selected at their
    /// post-fader contribution points. Tracks routed into a submix are omitted
    /// because their owning group's contribution represents them at the
    /// master boundary.
    pub fn master_contributions(session: &Session) -> Result<Self, StemError> {
        let group_state = session
            .resolve_group_state()
            .map_err(|error| StemError::InvalidSession(error.to_string()))?;
        let mut requests = Vec::new();
        for (index, track) in session.tracks.iter().enumerate() {
            match track.kind {
                TrackKind::Midi | TrackKind::Audio
                    if group_state
                        .get(index)
                        .is_none_or(|state| state.submix_owner.is_none()) =>
                {
                    requests.push(StemRequest::new(
                        StemSource::Track {
                            name: track.name.clone(),
                        },
                        StemStage::TrackPostEffectsPostFader,
                    ));
                }
                TrackKind::Send => requests.push(StemRequest::new(
                    StemSource::Send {
                        name: track.name.clone(),
                    },
                    StemStage::SendPostEffectsPostFader,
                )),
                TrackKind::Midi | TrackKind::Audio | TrackKind::Master => {}
            }
        }
        for group in &session.groups {
            if group.submix {
                requests.push(StemRequest::new(
                    StemSource::Group {
                        name: group.name.clone(),
                    },
                    StemStage::GroupPostFader,
                ));
            }
        }
        Ok(Self::new(requests))
    }
}

/// Mixer destination reconstructed by one or more contribution stems.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StemDestination {
    /// One submix group's pre-fader bus.
    GroupPreFader {
        /// Destination group name.
        name: String,
    },
    /// The master input before master effects.
    MasterPreEffects,
}

/// Whether and where a stem participates in ordered additive recombination.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StemRecombinationRole {
    /// Observational tap that overlaps another stage or is not a routed
    /// contribution.
    DiagnosticOnly,
    /// One contribution to a destination, summed in `order` order.
    Contribution {
        /// Destination reconstructed by the contribution set.
        destination: StemDestination,
        /// Mixer traversal order at that destination.
        order: u32,
    },
}

/// Honest limitation on distributing master processing over stems.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StemRecombinationLimit {
    /// Master effects must process the summed contributions once because a
    /// nonlinear effect generally does not distribute over addition.
    MasterEffectsMustRunOnceAfterSum,
    /// The master limiter must process the summed signal once.
    MasterLimiterMustRunOnceAfterSum,
    /// Diagnostic taps and taps from nested stages may overlap and must not be
    /// summed as independent contributions.
    DiagnosticAndNestedTapsMayOverlap,
    /// The final output may contain a click overlay absent from the
    /// pre-effects contribution set.
    FinalOutputMayIncludeClickOverlay,
}

/// Recombination law carried by every stem manifest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StemRecombinationContract {
    /// Linear target reconstructed by the canonical master contribution set.
    pub additive_target: StemDestination,
    /// Maximum per-sample absolute comparison tolerance for ordered `f32`
    /// recombination before master processing.
    pub absolute_tolerance: f32,
    /// Processing boundaries that prevent naive post-master stem addition.
    pub limits: Vec<StemRecombinationLimit>,
}

impl Default for StemRecombinationContract {
    fn default() -> Self {
        Self {
            additive_target: StemDestination::MasterPreEffects,
            absolute_tolerance: 1.0e-6,
            limits: vec![
                StemRecombinationLimit::MasterEffectsMustRunOnceAfterSum,
                StemRecombinationLimit::MasterLimiterMustRunOnceAfterSum,
                StemRecombinationLimit::DiagnosticAndNestedTapsMayOverlap,
                StemRecombinationLimit::FinalOutputMayIncludeClickOverlay,
            ],
        }
    }
}

/// One rendered stem artifact described by the manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StemManifestEntry {
    /// Stable source-and-stage identity.
    pub id: String,
    /// Requested mixer object.
    pub source: StemSource,
    /// Exact captured stage.
    pub stage: StemStage,
    /// Deterministic relative WAV filename.
    pub relative_path: String,
    /// First frame in the common render origin.
    pub start_frame: u64,
    /// Number of captured frames.
    pub frame_count: u64,
    /// Additive role at a specific mixer destination.
    pub recombination: StemRecombinationRole,
}

/// Versioned manifest for one aligned offline stem render.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StemManifest {
    /// Manifest schema version.
    pub schema_version: u32,
    /// Output sample rate.
    pub sample_rate_hz: u32,
    /// Interleaved channel count. XCH-002 renders stereo.
    pub channels: u16,
    /// Requested total frame count shared by every artifact.
    pub total_frames: u64,
    /// Maximum frames processed per block.
    pub frames_per_block: u32,
    /// Common absolute frame origin.
    pub start_frame: u64,
    /// Common transport-tick origin.
    pub start_tick: i64,
    /// Number of calls to `Transport::advance_block`.
    pub transport_advances: u64,
    /// Number of calls to `audio_tick`.
    pub rendered_blocks: u64,
    /// Number of `MixDown::render_inner` traversals.
    pub mixer_traversals: u64,
    /// Canonically ordered stem descriptions.
    pub stems: Vec<StemManifestEntry>,
    /// Linear recombination target and nonlinear limitations.
    pub recombination: StemRecombinationContract,
}

impl StemManifest {
    /// Serialize the manifest as deterministic pretty JSON.
    pub fn to_canonical_json(&self) -> Result<String, serde_json::Error> {
        let mut source = serde_json::to_string_pretty(self)?;
        source.push('\n');
        Ok(source)
    }
}

/// Captured samples for one manifest entry.
#[derive(Clone, Debug, PartialEq)]
pub struct RenderedStem {
    /// Stable identity matching [`StemManifestEntry::id`].
    pub id: String,
    /// Complete aligned interleaved-stereo sample buffer.
    pub samples: Vec<f32>,
}

/// Master output, selected stems, and their shared manifest.
#[derive(Clone, Debug, PartialEq)]
pub struct OfflineStemRender {
    /// Existing final offline master output.
    pub master: Vec<f32>,
    /// Stem buffers in manifest order.
    pub stems: Vec<RenderedStem>,
    /// Versioned timing, stage, routing, and recombination metadata.
    pub manifest: StemManifest,
}

/// Failure to validate or complete an offline stem capture.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StemError {
    /// Source stage belongs to another source family.
    #[error("stem stage `{stage:?}` requires source kind `{expected}`, got `{actual}`")]
    StageSourceMismatch {
        /// Requested stage.
        stage: StemStage,
        /// Required source family.
        expected: &'static str,
        /// Actual source family.
        actual: &'static str,
    },
    /// Named source does not exist in the frozen session.
    #[error("unknown stem {kind} `{name}`")]
    UnknownSource {
        /// Source family.
        kind: &'static str,
        /// Missing name.
        name: String,
    },
    /// A track exists but has the wrong mixer kind.
    #[error("stem {requested_kind} `{name}` resolves to track kind `{actual_kind}`")]
    WrongTrackKind {
        /// Requested source family.
        requested_kind: &'static str,
        /// Track name.
        name: String,
        /// Actual track kind.
        actual_kind: String,
    },
    /// VCA groups control members but expose no audio bus.
    #[error("group `{name}` is a VCA group and has no audio stem bus")]
    VcaGroupHasNoBus {
        /// VCA group name.
        name: String,
    },
    /// Frozen session group topology is invalid.
    #[error("invalid session for stem resolution: {0}")]
    InvalidSession(String),
    /// Requested frame count cannot be represented in memory.
    #[error("stem render frame count {frames} is too large")]
    FrameCountOverflow {
        /// Requested frames.
        frames: u64,
    },
    /// Mixer traversal did not fill the complete requested range.
    #[error("stem capture completed {captured} of {expected} interleaved samples")]
    IncompleteCapture {
        /// Captured interleaved samples.
        captured: usize,
        /// Expected interleaved samples.
        expected: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ResolvedStemSource {
    Track(usize),
    Group(usize),
    Send(usize),
    Master,
}

#[derive(Clone, Debug)]
struct ResolvedStemTap {
    source: ResolvedStemSource,
    entry: StemManifestEntry,
}

/// Offline-only capture storage installed into `MixDown`.
pub(crate) struct StemCapture {
    taps: Vec<ResolvedStemTap>,
    samples: Vec<Vec<f32>>,
    total_samples: usize,
    offset: usize,
    active_len: usize,
    mixer_traversals: u64,
    sample_rate_hz: u32,
    frames_per_block: u32,
    total_frames: u64,
}

impl StemCapture {
    pub(crate) fn new(
        session: &Session,
        selection: &StemSelection,
        sample_rate_hz: u32,
        frames_per_block: u32,
        total_frames: u64,
    ) -> Result<Self, StemError> {
        let frames = usize::try_from(total_frames).map_err(|_| StemError::FrameCountOverflow {
            frames: total_frames,
        })?;
        let total_samples = frames.checked_mul(2).ok_or(StemError::FrameCountOverflow {
            frames: total_frames,
        })?;
        let group_state = session
            .resolve_group_state()
            .map_err(|error| StemError::InvalidSession(error.to_string()))?;
        let contribution_orders = contribution_orders(session, &group_state);
        let mut taps = Vec::with_capacity(selection.requests.len());
        for (ordinal, request) in selection.requests.iter().enumerate() {
            let source = resolve_source(session, request)?;
            let recombination = recombination_role(
                session,
                &group_state,
                &contribution_orders,
                &source,
                request.stage,
            );
            let id = format!(
                "{}:{}:{}",
                request.source.kind_name(),
                request.source.display_name(),
                request.stage.slug()
            );
            let relative_path = format!(
                "stem-{ordinal:03}-{}-{}-{}.wav",
                request.source.kind_name(),
                sanitize_filename(request.source.display_name()),
                request.stage.slug()
            );
            taps.push(ResolvedStemTap {
                source,
                entry: StemManifestEntry {
                    id,
                    source: request.source.clone(),
                    stage: request.stage,
                    relative_path,
                    start_frame: 0,
                    frame_count: total_frames,
                    recombination,
                },
            });
        }
        Ok(Self {
            samples: taps.iter().map(|_| vec![0.0; total_samples]).collect(),
            taps,
            total_samples,
            offset: 0,
            active_len: 0,
            mixer_traversals: 0,
            sample_rate_hz,
            frames_per_block,
            total_frames,
        })
    }

    pub(crate) fn begin_block(&mut self, stereo_len: usize) {
        debug_assert_eq!(self.active_len, 0);
        debug_assert!(self.offset + stereo_len <= self.total_samples);
        self.active_len = stereo_len;
        self.mixer_traversals += 1;
    }

    pub(crate) fn capture_copy(
        &mut self,
        source: ResolvedStemSource,
        stage: StemStage,
        input: &[f32],
    ) {
        let len = self.active_len.min(input.len());
        let range = self.offset..self.offset + len;
        for (tap, output) in self.taps.iter().zip(&mut self.samples) {
            if tap.source == source && tap.entry.stage == stage {
                output[range.clone()].copy_from_slice(&input[..len]);
            }
        }
    }

    pub(crate) fn capture_scaled(
        &mut self,
        source: ResolvedStemSource,
        stage: StemStage,
        input: &[f32],
        left_gain: f32,
        right_gain: f32,
    ) {
        let len = self.active_len.min(input.len());
        for (tap, output) in self.taps.iter().zip(&mut self.samples) {
            if tap.source != source || tap.entry.stage != stage {
                continue;
            }
            let destination = &mut output[self.offset..self.offset + len];
            let mut index = 0;
            while index + 1 < len {
                destination[index] = input[index] * left_gain;
                destination[index + 1] = input[index + 1] * right_gain;
                index += 2;
            }
        }
    }

    pub(crate) fn finish_block(&mut self, final_output: &[f32]) {
        self.capture_copy(
            ResolvedStemSource::Master,
            StemStage::MasterFinalOutput,
            final_output,
        );
        self.offset += self.active_len;
        self.active_len = 0;
    }

    pub(crate) fn finish(
        self,
        transport_advances: u64,
        rendered_blocks: u64,
    ) -> Result<(Vec<RenderedStem>, StemManifest), StemError> {
        if self.offset != self.total_samples {
            return Err(StemError::IncompleteCapture {
                captured: self.offset,
                expected: self.total_samples,
            });
        }
        let stems = self
            .taps
            .iter()
            .zip(self.samples)
            .map(|(tap, samples)| RenderedStem {
                id: tap.entry.id.clone(),
                samples,
            })
            .collect::<Vec<_>>();
        let manifest = StemManifest {
            schema_version: STEM_MANIFEST_SCHEMA_VERSION,
            sample_rate_hz: self.sample_rate_hz,
            channels: 2,
            total_frames: self.total_frames,
            frames_per_block: self.frames_per_block,
            start_frame: 0,
            start_tick: 0,
            transport_advances,
            rendered_blocks,
            mixer_traversals: self.mixer_traversals,
            stems: self.taps.into_iter().map(|tap| tap.entry).collect(),
            recombination: StemRecombinationContract::default(),
        };
        Ok((stems, manifest))
    }
}

fn resolve_source(
    session: &Session,
    request: &StemRequest,
) -> Result<ResolvedStemSource, StemError> {
    let actual = request.source.kind_name();
    let expected = request.stage.source_kind();
    if actual != expected {
        return Err(StemError::StageSourceMismatch {
            stage: request.stage,
            expected,
            actual,
        });
    }
    match &request.source {
        StemSource::Track { name } => {
            let index = track_index(session, "track", name)?;
            let kind = session.tracks[index].kind;
            if !matches!(kind, TrackKind::Midi | TrackKind::Audio) {
                return Err(StemError::WrongTrackKind {
                    requested_kind: "track",
                    name: name.clone(),
                    actual_kind: format!("{kind:?}"),
                });
            }
            Ok(ResolvedStemSource::Track(index))
        }
        StemSource::Group { name } => {
            let index =
                session
                    .group_index_by_name(name)
                    .ok_or_else(|| StemError::UnknownSource {
                        kind: "group",
                        name: name.clone(),
                    })?;
            if !session.groups[index].submix {
                return Err(StemError::VcaGroupHasNoBus { name: name.clone() });
            }
            Ok(ResolvedStemSource::Group(index))
        }
        StemSource::Send { name } => {
            let index = track_index(session, "send", name)?;
            let kind = session.tracks[index].kind;
            if kind != TrackKind::Send {
                return Err(StemError::WrongTrackKind {
                    requested_kind: "send",
                    name: name.clone(),
                    actual_kind: format!("{kind:?}"),
                });
            }
            Ok(ResolvedStemSource::Send(index))
        }
        StemSource::Master => Ok(ResolvedStemSource::Master),
    }
}

fn track_index(session: &Session, kind: &'static str, name: &str) -> Result<usize, StemError> {
    session
        .tracks
        .iter()
        .position(|track| track.name == name)
        .ok_or_else(|| StemError::UnknownSource {
            kind,
            name: name.to_owned(),
        })
}

fn contribution_orders(
    session: &Session,
    group_state: &[crate::session::TrackGroupState],
) -> BTreeMap<(ResolvedStemSource, StemDestination), u32> {
    let mut orders = BTreeMap::new();
    let mut master_order = 0_u32;
    for (index, track) in session.tracks.iter().enumerate() {
        if !matches!(track.kind, TrackKind::Midi | TrackKind::Audio) {
            continue;
        }
        if let Some(group_index) = group_state.get(index).and_then(|state| state.submix_owner) {
            let destination = StemDestination::GroupPreFader {
                name: session.groups[group_index].name.clone(),
            };
            orders.insert(
                (ResolvedStemSource::Track(index), destination),
                u32::try_from(index).unwrap_or(u32::MAX),
            );
        } else {
            orders.insert(
                (
                    ResolvedStemSource::Track(index),
                    StemDestination::MasterPreEffects,
                ),
                master_order,
            );
            master_order = master_order.saturating_add(1);
        }
    }
    for (index, group) in session.groups.iter().enumerate() {
        if group.submix {
            orders.insert(
                (
                    ResolvedStemSource::Group(index),
                    StemDestination::MasterPreEffects,
                ),
                master_order,
            );
            master_order = master_order.saturating_add(1);
        }
    }
    for (index, track) in session.tracks.iter().enumerate() {
        if track.kind == TrackKind::Send {
            orders.insert(
                (
                    ResolvedStemSource::Send(index),
                    StemDestination::MasterPreEffects,
                ),
                master_order,
            );
            master_order = master_order.saturating_add(1);
        }
    }
    orders
}

fn recombination_role(
    session: &Session,
    group_state: &[crate::session::TrackGroupState],
    orders: &BTreeMap<(ResolvedStemSource, StemDestination), u32>,
    source: &ResolvedStemSource,
    stage: StemStage,
) -> StemRecombinationRole {
    let destination = match (source, stage) {
        (ResolvedStemSource::Track(index), StemStage::TrackPostEffectsPostFader) => group_state
            .get(*index)
            .and_then(|state| state.submix_owner)
            .map_or(StemDestination::MasterPreEffects, |group_index| {
                StemDestination::GroupPreFader {
                    name: session.groups[group_index].name.clone(),
                }
            }),
        (ResolvedStemSource::Group(_), StemStage::GroupPostFader)
        | (ResolvedStemSource::Send(_), StemStage::SendPostEffectsPostFader) => {
            StemDestination::MasterPreEffects
        }
        _ => return StemRecombinationRole::DiagnosticOnly,
    };
    let order = orders
        .get(&(*source, destination.clone()))
        .copied()
        .unwrap_or(u32::MAX);
    StemRecombinationRole::Contribution { destination, order }
}

fn sanitize_filename(name: &str) -> String {
    let mut output = String::with_capacity(name.len());
    let mut previous_separator = false;
    for character in name.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
            output.push(character.to_ascii_lowercase());
            previous_separator = false;
        } else if !previous_separator {
            output.push('_');
            previous_separator = true;
        }
    }
    let output = output.trim_matches('_');
    if output.is_empty() {
        "unnamed".to_owned()
    } else {
        output.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Group;
    use crate::track::Track;

    #[test]
    fn selection_order_and_duplicates_are_canonical() {
        let a = StemRequest::new(
            StemSource::Track { name: "a".into() },
            StemStage::TrackPostEffectsPostFader,
        );
        let z = StemRequest::new(StemSource::Master, StemStage::MasterPostEffectsPreLimiter);
        assert_eq!(
            StemSelection::new([z.clone(), a.clone(), z]).requests(),
            &[
                a,
                StemRequest::new(StemSource::Master, StemStage::MasterPostEffectsPreLimiter)
            ]
        );
    }

    #[test]
    fn master_contributions_exclude_members_of_a_submix() {
        let mut session = Session::new("piece");
        session.tracks.push(Track::midi("inside", 0));
        session.tracks.push(Track::midi("direct", 1));
        session.tracks.push(Track::send_return("verb"));
        session
            .groups
            .push(Group::submix("drums", vec!["inside".into()]));
        let selection = StemSelection::master_contributions(&session).unwrap();
        assert!(selection.requests().iter().any(|request| {
            request.source
                == StemSource::Track {
                    name: "direct".into(),
                }
        }));
        assert!(!selection.requests().iter().any(|request| {
            request.source
                == StemSource::Track {
                    name: "inside".into(),
                }
        }));
        assert!(selection.requests().iter().any(|request| {
            request.source
                == StemSource::Group {
                    name: "drums".into(),
                }
        }));
        assert!(selection.requests().iter().any(|request| {
            request.source
                == StemSource::Send {
                    name: "verb".into(),
                }
        }));
    }
}
