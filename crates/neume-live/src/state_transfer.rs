//! Pure state planning for topology-changing live reloads.
//!
//! This module compares retained authored fingerprints with a freshly built
//! candidate session. It transfers only state whose stable identity and source
//! authority are unchanged. Planning owns no plugin hosts, launcher state,
//! audio resources, command queues, or callback work.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::param_runtime::{DrumModField, DrumModMapping, Evaluator, ParamMapping};
use crate::project::{ClickState, PluginParamOverride, Project};
use crate::session::{LaunchQuantize, Session};
use crate::track::TrackKind;
use neume_dsp::insert::EffectKind;
use neume_engine::effect::EffectSlot;

/// Stable digest of authored semantic facts.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuthoredFingerprint([u8; 32]);

impl AuthoredFingerprint {
    /// Raw SHA-256 bytes.
    #[must_use]
    pub const fn bytes(self) -> [u8; 32] {
        self.0
    }
}

/// Canonical plugin format used in a plugin-instance fingerprint.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthoredPluginFormat {
    /// CLAP plugin.
    Clap,
    /// VST3 plugin.
    Vst3,
    /// Per-track host wrapping Neume's built-in synth implementation.
    BuiltinSynth,
    /// Built-in DSP host installed on a named send/return track.
    BuiltinEffect,
}

/// Authored facts that identify one plugin instance without opening its host.
///
/// The owner track and bus are part of the identity. The format is typed, the
/// path and selector are exact authored values, the preset is explicit, and
/// configuration uses a sorted map. Display names and track indices are not
/// identities.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct PluginInstanceFingerprint {
    /// Unique owner track name.
    pub track_name: String,
    /// Authored bus name.
    pub bus_name: String,
    /// Canonical plugin format.
    pub format: AuthoredPluginFormat,
    /// Authored plugin bundle or library path.
    pub path: String,
    /// Authored plugin selector.
    pub selector: String,
    /// Authored preset path or identifier.
    pub preset: Option<String>,
    /// Additional authored instance configuration in canonical key order.
    pub configuration: BTreeMap<String, String>,
}

impl PluginInstanceFingerprint {
    /// Build a plugin fingerprint with no additional configuration.
    #[must_use]
    pub fn new(
        track_name: impl Into<String>,
        bus_name: impl Into<String>,
        format: AuthoredPluginFormat,
        path: impl Into<String>,
        selector: impl Into<String>,
        preset: Option<String>,
    ) -> Self {
        Self {
            track_name: track_name.into(),
            bus_name: bus_name.into(),
            format,
            path: path.into(),
            selector: selector.into(),
            preset,
            configuration: BTreeMap::new(),
        }
    }

    /// Stable identity used in reports and mapping keys.
    pub fn identity(&self) -> Result<PluginInstanceIdentity, StateTransferError> {
        Ok(PluginInstanceIdentity {
            track_name: self.track_name.clone(),
            bus_name: self.bus_name.clone(),
            authored: fingerprint(self, "plugin instance")?,
        })
    }
}

/// Compact exact identity for a plugin instance.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginInstanceIdentity {
    /// Unique owner track name.
    pub track_name: String,
    /// Authored bus name.
    pub bus_name: String,
    /// Digest of format, path, selector, preset, and configuration.
    pub authored: AuthoredFingerprint,
}

/// Stable identity of one live parameter mapping.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParameterMappingIdentity {
    /// Mapping into a plugin parameter.
    Plugin {
        /// Exact plugin instance.
        plugin: PluginInstanceIdentity,
        /// Name-first parameter identity with exact-instance numeric fallback.
        parameter: PluginParameterIdentity,
    },
    /// Mapping into one built-in drum field.
    Drum {
        /// Unique track name.
        track_name: String,
        /// Typed drum field.
        field: DrumModField,
    },
}

/// Stable plugin parameter identity.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginParameterIdentity {
    /// Nonempty stable parameter name. Runtime integration resolves this first.
    Name(String),
    /// Numeric fallback, valid only inside the exact plugin fingerprint that
    /// encloses it in a mapping or transfer value.
    ExactId(u32),
}

impl PluginParameterIdentity {
    fn from_name_or_id(name: &str, id: u32) -> Self {
        if name.trim().is_empty() {
            Self::ExactId(id)
        } else {
            Self::Name(name.to_owned())
        }
    }
}

/// Host-free mapping value used by the transfer planner.
#[derive(Clone, Debug, PartialEq)]
pub struct ParameterMappingState {
    /// Stable target identity.
    pub identity: ParameterMappingIdentity,
    /// Numeric plugin parameter id. This is meaningful only for the exact
    /// plugin fingerprint carried by a plugin identity.
    pub param_id: Option<u32>,
    /// Plain parameter range from the prepared candidate.
    pub range: (f32, f32),
    /// Current live evaluator or candidate authored evaluator.
    pub evaluator: Evaluator,
}

impl ParameterMappingState {
    /// Capture one compiled plugin mapping against exact authored plugin facts.
    pub fn from_plugin(
        mapping: &ParamMapping,
        plugin: &PluginInstanceFingerprint,
    ) -> Result<Self, StateTransferError> {
        if mapping.host_name != plugin.track_name {
            return Err(StateTransferError::PluginOwnerMismatch {
                mapping_host: mapping.host_name.clone(),
                plugin_track: plugin.track_name.clone(),
            });
        }
        Ok(Self {
            identity: ParameterMappingIdentity::Plugin {
                plugin: plugin.identity()?,
                parameter: PluginParameterIdentity::from_name_or_id(
                    &mapping.param_name,
                    mapping.param_id,
                ),
            },
            param_id: Some(mapping.param_id),
            range: mapping.range,
            evaluator: mapping.evaluator.clone(),
        })
    }

    /// Capture one compiled drum mapping using the unique owner track name.
    pub fn from_drum(
        mapping: &DrumModMapping,
        session: &Session,
    ) -> Result<Self, StateTransferError> {
        let track = session.tracks.get(mapping.track_idx).ok_or(
            StateTransferError::InvalidMappingTrack {
                track_index: mapping.track_idx,
            },
        )?;
        Ok(Self {
            identity: ParameterMappingIdentity::Drum {
                track_name: track.name.clone(),
                field: mapping.field,
            },
            param_id: None,
            range: mapping.range,
            evaluator: mapping.evaluator.clone(),
        })
    }

    fn authored_fingerprint(&self) -> Result<AuthoredFingerprint, StateTransferError> {
        fingerprint(
            &MappingAuthoredShape::from_state(self),
            "authored parameter mapping",
        )
    }
}

#[derive(Serialize)]
struct MappingAuthoredShape {
    range_bits: [u32; 2],
    evaluator: EvaluatorAuthoredShape,
}

impl MappingAuthoredShape {
    fn from_state(state: &ParameterMappingState) -> Self {
        Self {
            range_bits: [state.range.0.to_bits(), state.range.1.to_bits()],
            evaluator: EvaluatorAuthoredShape::from(&state.evaluator),
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum EvaluatorAuthoredShape {
    Constant {
        value_bits: u32,
    },
    Lfo {
        rate_bits: u64,
        depth_bits: u64,
        center_bits: u64,
        shape: crate::param_runtime::LfoShape,
    },
    Ramp {
        from_bits: u32,
        to_bits: u32,
        over_bits: u64,
        repeat: bool,
    },
}

impl From<&Evaluator> for EvaluatorAuthoredShape {
    fn from(evaluator: &Evaluator) -> Self {
        match evaluator {
            Evaluator::Constant(value) => Self::Constant {
                value_bits: value.to_bits(),
            },
            Evaluator::Lfo {
                rate_hz,
                depth,
                center,
                shape,
            } => Self::Lfo {
                rate_bits: rate_hz.to_bits(),
                depth_bits: depth.to_bits(),
                center_bits: center.to_bits(),
                shape: *shape,
            },
            Evaluator::Ramp {
                from,
                to,
                over_seconds,
                repeat,
            } => Self::Ramp {
                from_bits: from.to_bits(),
                to_bits: to.to_bits(),
                over_bits: over_seconds.to_bits(),
                repeat: *repeat,
            },
        }
    }
}

/// One global control whose value can be authored or changed live.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ManualOverrideField {
    /// Live tempo override.
    Tempo,
    /// Live meter override.
    Meter,
    /// Live launch quantization override.
    LaunchQuantize,
    /// Click enabled flag.
    ClickEnabled,
    /// Click volume.
    ClickVolume,
    /// Click regular and accent frequencies.
    ClickFrequencies,
    /// Click accent beat.
    ClickAccent,
}

impl ManualOverrideField {
    const fn bit(self) -> u16 {
        match self {
            Self::Tempo => 1 << 0,
            Self::Meter => 1 << 1,
            Self::LaunchQuantize => 1 << 2,
            Self::ClickEnabled => 1 << 3,
            Self::ClickVolume => 1 << 4,
            Self::ClickFrequencies => 1 << 5,
            Self::ClickAccent => 1 << 6,
        }
    }
}

/// Compact runtime provenance for manual global and channel overrides.
///
/// This value is intentionally not part of the persisted project schema. It
/// owns no reload behavior and performs no runtime mutation.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ManualOverrideProvenance {
    global_fields: u16,
    synth_program_channels: u16,
    synth_tuning_channels: u16,
}

impl ManualOverrideProvenance {
    /// Mark or clear one global override field.
    pub fn set(&mut self, field: ManualOverrideField, overridden: bool) {
        if overridden {
            self.global_fields |= field.bit();
        } else {
            self.global_fields &= !field.bit();
        }
    }

    /// Whether one global field was changed manually after source load.
    #[must_use]
    pub const fn contains(self, field: ManualOverrideField) -> bool {
        self.global_fields & field.bit() != 0
    }

    /// Mark or clear a built-in synth program override for one MIDI channel.
    /// Returns `false` for channels outside `0..=15`.
    pub fn set_synth_program_channel(&mut self, channel: u8, overridden: bool) -> bool {
        set_channel_bit(&mut self.synth_program_channels, channel, overridden)
    }

    /// Whether a built-in synth program was changed manually on `channel`.
    #[must_use]
    pub const fn contains_synth_program_channel(self, channel: u8) -> bool {
        contains_channel_bit(self.synth_program_channels, channel)
    }

    /// Mark or clear a synth tuning override for one MIDI channel. Returns
    /// `false` for channels outside `0..=15`.
    pub fn set_synth_tuning_channel(&mut self, channel: u8, overridden: bool) -> bool {
        set_channel_bit(&mut self.synth_tuning_channels, channel, overridden)
    }

    /// Whether a synth tuning was changed manually on `channel`.
    #[must_use]
    pub const fn contains_synth_tuning_channel(self, channel: u8) -> bool {
        contains_channel_bit(self.synth_tuning_channels, channel)
    }
}

fn set_channel_bit(mask: &mut u16, channel: u8, overridden: bool) -> bool {
    if channel >= 16 {
        return false;
    }
    let bit = 1_u16 << channel;
    if overridden {
        *mask |= bit;
    } else {
        *mask &= !bit;
    }
    true
}

const fn contains_channel_bit(mask: u16, channel: u8) -> bool {
    channel < 16 && mask & (1_u16 << channel) != 0
}

/// Current global and per-channel values available to pure reload planning.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ManualLiveState {
    /// Current live BPM.
    pub bpm: Option<f64>,
    /// Current live meter.
    pub meter: Option<(u32, u32)>,
    /// Current live launch quantization.
    pub launch_quantize: Option<LaunchQuantize>,
    /// Current click state.
    pub click: Option<ClickState>,
    /// Current built-in synth programs by MIDI channel.
    pub synth_programs: BTreeMap<u8, String>,
    /// Current synth tuning identities by MIDI channel.
    pub synth_tunings: BTreeMap<u8, String>,
}

impl ManualLiveState {
    /// Build the subset already captured by a project snapshot.
    #[must_use]
    pub fn from_project(project: &Project) -> Self {
        Self {
            bpm: project.transport.bpm,
            meter: project.meter,
            launch_quantize: Some(project.transport.launch_quantize),
            click: project.click.clone(),
            synth_programs: project.synth_programs.iter().cloned().collect(),
            synth_tunings: BTreeMap::new(),
        }
    }
}

/// Kind of name whose uniqueness is required for safe preparation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StateIdentityKind {
    /// Track name.
    Track,
    /// Scene name.
    Scene,
    /// Group name.
    Group,
    /// Input name.
    Input,
    /// Device name.
    Device,
    /// Name shared by the track and group lookup namespace.
    Bus,
    /// Project track name.
    ProjectTrack,
    /// Project group name.
    ProjectGroup,
    /// Plugin owner track.
    PluginTrack,
    /// Parameter mapping target.
    ParameterMapping,
}

/// Which side of a transfer contains invalid state.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StateTransferSide {
    /// Current sounding state.
    Current,
    /// Fresh candidate state.
    Candidate,
    /// Captured project state.
    Project,
}

/// Pure preparation failures. No candidate is published when any error occurs.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum StateTransferError {
    /// A stable name is ambiguous.
    #[error("duplicate {kind:?} identity `{name}` on the {side:?} side")]
    DuplicateIdentity {
        /// Side containing the duplicate.
        side: StateTransferSide,
        /// Identity namespace.
        kind: StateIdentityKind,
        /// Duplicated name.
        name: String,
    },
    /// A send has an invalid numeric target.
    #[error("track `{source_track}` has invalid send target index {target} on the {side:?} side")]
    InvalidSendTarget {
        /// Side containing the invalid send.
        side: StateTransferSide,
        /// Source track.
        source_track: String,
        /// Invalid target index.
        target: usize,
    },
    /// A send target is not a return track.
    #[error("track `{source_track}` sends to non-return track `{target}` on the {side:?} side")]
    InvalidSendTargetKind {
        /// Side containing the invalid send.
        side: StateTransferSide,
        /// Source track.
        source_track: String,
        /// Invalid target track.
        target: String,
    },
    /// A track's clip-slot row does not match the scene count.
    #[error(
        "track `{track}` has {actual} clip slots but the {side:?} session has {expected} scenes"
    )]
    ClipSlotArity {
        /// Side containing the invalid row.
        side: StateTransferSide,
        /// Track name.
        track: String,
        /// Required slot count.
        expected: usize,
        /// Actual slot count.
        actual: usize,
    },
    /// Project and current session track sets do not agree.
    #[error("project state is missing current track `{0}`")]
    MissingProjectTrack(String),
    /// Project and current session group sets do not agree.
    #[error("project state is missing current group `{0}`")]
    MissingProjectGroup(String),
    /// Authored fingerprint creation failed.
    #[error("could not fingerprint {context}: {detail}")]
    Fingerprint {
        /// Semantic value being fingerprinted.
        context: String,
        /// Serialization detail.
        detail: String,
    },
    /// A mapping refers to no current track.
    #[error("parameter mapping refers to invalid track index {track_index}")]
    InvalidMappingTrack {
        /// Invalid track index.
        track_index: usize,
    },
    /// A plugin mapping and plugin fingerprint name different owner tracks.
    #[error(
        "parameter mapping host `{mapping_host}` does not match plugin owner track `{plugin_track}`"
    )]
    PluginOwnerMismatch {
        /// Mapping host name.
        mapping_host: String,
        /// Plugin owner track name.
        plugin_track: String,
    },
    /// A planner-selected live mapping identity had no concrete runtime slot.
    #[error("preserved parameter mapping `{identity:?}` has no {side} runtime slot")]
    MissingMappingTransfer {
        /// `source` or `candidate`.
        side: &'static str,
        /// Stable authored mapping identity.
        identity: ParameterMappingIdentity,
    },
}

/// Result class for one transferred state value.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StateTransferOutcome {
    /// Current live value is retained.
    Preserved,
    /// Candidate source value wins.
    Reset,
    /// Current value has no candidate identity and is discarded.
    Dropped,
    /// Identity exists but cannot safely accept current state.
    Incompatible,
}

/// Machine-readable reason for a transfer outcome.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StateTransferReason {
    /// Stable identity and authored fingerprint are unchanged.
    UnchangedIdentity,
    /// Candidate introduced this identity.
    AddedBySource,
    /// Candidate removed this identity.
    RemovedBySource,
    /// Source changed authored facts under the same identity.
    AuthoredStructureChanged,
    /// A send's return target was removed.
    RemovedSendTarget,
    /// Exact plugin instance facts changed.
    PluginInstanceChanged,
    /// A live override was explicit.
    ManualOverride,
    /// Source remains authoritative because no manual override exists.
    SourceAuthoritative,
    /// Live state had no matching authored identity.
    UntrackedLiveStructure,
}

/// Typed report subject.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StateTransferSubject {
    /// Track mixer state.
    Track(String),
    /// Authored track structure, separate from mixer identity.
    TrackStructure(String),
    /// Group mixer state.
    Group(String),
    /// Authored group topology, separate from mixer identity.
    GroupStructure(String),
    /// Scene identity.
    Scene(String),
    /// Playable cell identified by track and scene names.
    Cell {
        /// Track name.
        track: String,
        /// Scene name.
        scene: String,
    },
    /// Track send slot.
    Send {
        /// Source track name.
        source: String,
        /// Return target name.
        target: String,
        /// Zero-based occurrence among sends with the same source and target.
        occurrence: usize,
    },
    /// Insert effect slot.
    Effect {
        /// Owner track name.
        track: String,
        /// Typed implementation family.
        implementation: EffectImplementation,
        /// Authored slot name.
        name: String,
        /// Zero-based occurrence among matching implementation and name pairs.
        occurrence: usize,
    },
    /// Plugin instance.
    Plugin {
        /// Owner track name.
        track: String,
        /// Authored bus name.
        bus: String,
    },
    /// Plugin parameter override.
    PluginParameter {
        /// Owner track name.
        track: String,
        /// Name-first identity with exact-instance numeric fallback.
        parameter: PluginParameterIdentity,
    },
    /// Authored parameter mapping.
    ParameterMapping(ParameterMappingIdentity),
    /// One global control field.
    Global(ManualOverrideField),
    /// Per-channel built-in synth program.
    SynthProgram(u8),
    /// Per-channel synth tuning.
    SynthTuning(u8),
}

/// One deterministically ordered transfer decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateTransferEntry {
    /// State identity.
    pub subject: StateTransferSubject,
    /// Result class.
    pub outcome: StateTransferOutcome,
    /// Machine-readable explanation.
    pub reason: StateTransferReason,
}

/// Structured full-reload state matrix.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateTransferReport {
    entries: Vec<StateTransferEntry>,
}

impl StateTransferReport {
    /// Decisions sorted by subject, outcome, and reason.
    #[must_use]
    pub fn entries(&self) -> &[StateTransferEntry] {
        &self.entries
    }

    fn push(
        &mut self,
        subject: StateTransferSubject,
        outcome: StateTransferOutcome,
        reason: StateTransferReason,
    ) {
        self.entries.push(StateTransferEntry {
            subject,
            outcome,
            reason,
        });
    }

    fn finish(&mut self) {
        self.entries.sort_by(|left, right| {
            (&left.subject, left.outcome, left.reason).cmp(&(
                &right.subject,
                right.outcome,
                right.reason,
            ))
        });
    }
}

/// Typed insert-effect implementation used in stable identities.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectImplementation {
    /// EQ Eight.
    Eq,
    /// Compressor.
    Compressor,
    /// Reverb.
    Reverb,
    /// Delay.
    Delay,
    /// Saturator.
    Saturator,
    /// Limiter.
    Limiter,
}

impl From<&EffectKind> for EffectImplementation {
    fn from(kind: &EffectKind) -> Self {
        match kind {
            EffectKind::Eq(_) => Self::Eq,
            EffectKind::Compressor(_) => Self::Compressor,
            EffectKind::Reverb(_) => Self::Reverb,
            EffectKind::Delay(_) => Self::Delay,
            EffectKind::Saturator(_) => Self::Saturator,
            EffectKind::Limiter(_) => Self::Limiter,
        }
    }
}

/// Retained authored facts for the currently sounding session.
///
/// Capture this immediately after source preparation and before any live
/// mutation. The value contains digests and identities, not a second session
/// or reload engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthoredState {
    tracks: BTreeMap<String, AuthoredFingerprint>,
    groups: BTreeMap<String, AuthoredFingerprint>,
    cells: BTreeMap<CellIdentity, AuthoredFingerprint>,
    sends: BTreeMap<SendIdentity, AuthoredFingerprint>,
    effects: BTreeMap<EffectIdentity, AuthoredFingerprint>,
    plugins: BTreeMap<String, PluginInstanceFingerprint>,
    mappings: BTreeMap<ParameterMappingIdentity, AuthoredFingerprint>,
}

impl AuthoredState {
    /// Capture current source authority before the session becomes live.
    pub fn capture(
        session: &Session,
        plugin_instances: &[PluginInstanceFingerprint],
        parameter_mappings: &[ParameterMappingState],
    ) -> Result<Self, StateTransferError> {
        Self::capture_for(
            session,
            plugin_instances,
            parameter_mappings,
            StateTransferSide::Current,
        )
    }

    fn capture_for(
        session: &Session,
        plugin_instances: &[PluginInstanceFingerprint],
        parameter_mappings: &[ParameterMappingState],
        side: StateTransferSide,
    ) -> Result<Self, StateTransferError> {
        let index = SessionIdentityIndex::new(session, side)?;
        let tracks = capture_tracks(session)?;
        let groups = capture_groups(session)?;
        let cells = capture_cells(session)?;
        let sends = capture_sends(session, side)?;
        let effects = capture_effects(session)?;
        let mut plugins = BTreeMap::new();
        for plugin in plugin_instances {
            if !index.tracks.contains_key(&plugin.track_name) {
                return Err(StateTransferError::PluginOwnerMismatch {
                    mapping_host: plugin.bus_name.clone(),
                    plugin_track: plugin.track_name.clone(),
                });
            }
            if plugins
                .insert(plugin.track_name.clone(), plugin.clone())
                .is_some()
            {
                return Err(StateTransferError::DuplicateIdentity {
                    side,
                    kind: StateIdentityKind::PluginTrack,
                    name: plugin.track_name.clone(),
                });
            }
        }
        let mut mappings = BTreeMap::new();
        for mapping in parameter_mappings {
            if mappings
                .insert(mapping.identity.clone(), mapping.authored_fingerprint()?)
                .is_some()
            {
                return Err(StateTransferError::DuplicateIdentity {
                    side,
                    kind: StateIdentityKind::ParameterMapping,
                    name: format!("{:?}", mapping.identity),
                });
            }
        }
        Ok(Self {
            tracks,
            groups,
            cells,
            sends,
            effects,
            plugins,
            mappings,
        })
    }
}

/// Current state consumed by pure reload preparation.
#[derive(Copy, Clone)]
pub struct StateTransferSource<'a> {
    /// Current live session.
    pub session: &'a Session,
    /// Atomic project snapshot of current mutable state.
    pub project: &'a Project,
    /// Authored facts retained before live mutation.
    pub authored: &'a AuthoredState,
    /// Current live mapping values.
    pub parameter_mappings: &'a [ParameterMappingState],
    /// Manual runtime values.
    pub manual_state: &'a ManualLiveState,
    /// Provenance for manual runtime values.
    pub manual_provenance: ManualOverrideProvenance,
}

/// Fresh off-thread candidate consumed by pure reload preparation.
pub struct StateTransferCandidate {
    /// Candidate session built from new source.
    pub session: Session,
    /// Candidate plugin facts built from source without opening a host here.
    pub plugin_instances: Vec<PluginInstanceFingerprint>,
    /// Candidate authored mappings.
    pub parameter_mappings: Vec<ParameterMappingState>,
}

/// One plugin parameter value eligible for later application to a prepared
/// host. The planner never opens or mutates that host.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginParameterTransfer {
    /// Exact plugin identity.
    pub plugin: PluginInstanceIdentity,
    /// Captured parameter value and name-first identity.
    pub parameter: PluginParamOverride,
}

/// Pure full-reload plan. Runtime integration may publish this candidate only
/// after its own resource preparation succeeds.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedStateTransfer {
    /// Candidate session with safe mutable values copied in.
    pub session: Session,
    /// Plugin parameters eligible for exact-fingerprint host application.
    pub plugin_parameters: Vec<PluginParameterTransfer>,
    /// Candidate mapping set with eligible live evaluators copied in.
    pub parameter_mappings: Vec<ParameterMappingState>,
    /// Stable mapping identities whose callback-owned evaluator state must be
    /// moved at the commit boundary.
    pub preserved_parameter_mappings: Vec<ParameterMappingIdentity>,
    /// Eligible manual runtime state. The runtime remains its owner.
    pub manual_state: ManualLiveState,
    /// Field mask that tells runtime integration which values are eligible.
    pub manual_provenance: ManualOverrideProvenance,
    /// Deterministic decision report.
    pub report: StateTransferReport,
    /// Candidate source authority to retain after atomic publication.
    pub authored: AuthoredState,
}

/// Build a host-free, side-effect-free full-reload transfer plan.
pub fn prepare_state_transfer(
    source: StateTransferSource<'_>,
    mut candidate: StateTransferCandidate,
) -> Result<PreparedStateTransfer, StateTransferError> {
    let current_index = SessionIdentityIndex::new(source.session, StateTransferSide::Current)?;
    let candidate_index =
        SessionIdentityIndex::new(&candidate.session, StateTransferSide::Candidate)?;
    let project_index = ProjectIdentityIndex::new(source.project)?;
    for name in current_index.tracks.keys() {
        if !project_index.tracks.contains_key(name) {
            return Err(StateTransferError::MissingProjectTrack(name.clone()));
        }
    }
    for name in current_index.groups.keys() {
        if !project_index.groups.contains_key(name) {
            return Err(StateTransferError::MissingProjectGroup(name.clone()));
        }
    }

    let candidate_authored = AuthoredState::capture_for(
        &candidate.session,
        &candidate.plugin_instances,
        &candidate.parameter_mappings,
        StateTransferSide::Candidate,
    )?;
    let mut report = StateTransferReport::default();

    transfer_tracks(
        source.project,
        source.authored,
        &candidate_authored,
        &candidate_index,
        &mut candidate.session,
        &mut report,
    );
    transfer_groups(
        source.project,
        source.authored,
        &candidate_authored,
        &candidate_index,
        &mut candidate.session,
        &mut report,
    );
    transfer_scenes_and_cells(
        source.session,
        source.authored,
        &candidate_authored,
        &current_index,
        &candidate_index,
        &mut candidate.session,
        &mut report,
    );
    transfer_sends(
        source.project,
        source.authored,
        &candidate_authored,
        &candidate_index,
        &mut candidate.session,
        &mut report,
    );
    transfer_effects(
        source.project,
        source.authored,
        &candidate_authored,
        &candidate_index,
        &mut candidate.session,
        &mut report,
    );
    let plugin_parameters = transfer_plugins(
        source.project,
        source.authored,
        &candidate_authored,
        &mut report,
    )?;
    let (parameter_mappings, preserved_parameter_mappings) = transfer_mappings(
        source.parameter_mappings,
        source.authored,
        &candidate_authored,
        candidate.parameter_mappings,
        &mut report,
    );
    let manual_state =
        transfer_manual_state(source.manual_state, source.manual_provenance, &mut report);
    report.finish();

    Ok(PreparedStateTransfer {
        session: candidate.session,
        plugin_parameters,
        parameter_mappings,
        preserved_parameter_mappings,
        manual_state,
        manual_provenance: source.manual_provenance,
        report,
        authored: candidate_authored,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CellIdentity {
    track: String,
    scene: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SendIdentity {
    source: String,
    target: String,
    occurrence: usize,
}

impl SendIdentity {
    fn subject(&self) -> StateTransferSubject {
        StateTransferSubject::Send {
            source: self.source.clone(),
            target: self.target.clone(),
            occurrence: self.occurrence,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct EffectIdentity {
    track: String,
    implementation: EffectImplementation,
    name: String,
    occurrence: usize,
}

impl EffectIdentity {
    fn subject(&self) -> StateTransferSubject {
        StateTransferSubject::Effect {
            track: self.track.clone(),
            implementation: self.implementation,
            name: self.name.clone(),
            occurrence: self.occurrence,
        }
    }
}

struct SessionIdentityIndex {
    tracks: BTreeMap<String, usize>,
    scenes: BTreeMap<String, usize>,
    groups: BTreeMap<String, usize>,
}

impl SessionIdentityIndex {
    fn new(session: &Session, side: StateTransferSide) -> Result<Self, StateTransferError> {
        let tracks = unique_names(
            session.tracks.iter().map(|track| track.name.as_str()),
            side,
            StateIdentityKind::Track,
        )?;
        let scenes = unique_names(
            session.scenes.iter().map(|scene| scene.name.as_str()),
            side,
            StateIdentityKind::Scene,
        )?;
        let groups = unique_names(
            session.groups.iter().map(|group| group.name.as_str()),
            side,
            StateIdentityKind::Group,
        )?;
        let _inputs = unique_names(
            session.inputs.iter().map(|input| input.name.as_str()),
            side,
            StateIdentityKind::Input,
        )?;
        let _devices = unique_names(
            session.devices.iter().map(|device| device.name.as_str()),
            side,
            StateIdentityKind::Device,
        )?;
        for name in tracks.keys() {
            if groups.contains_key(name) {
                return Err(StateTransferError::DuplicateIdentity {
                    side,
                    kind: StateIdentityKind::Bus,
                    name: name.clone(),
                });
            }
        }
        for track in &session.tracks {
            if track.clip_slots.len() != session.scenes.len() {
                return Err(StateTransferError::ClipSlotArity {
                    side,
                    track: track.name.clone(),
                    expected: session.scenes.len(),
                    actual: track.clip_slots.len(),
                });
            }
            for send in &track.sends {
                let Some(target) = session.tracks.get(send.target) else {
                    return Err(StateTransferError::InvalidSendTarget {
                        side,
                        source_track: track.name.clone(),
                        target: send.target,
                    });
                };
                if target.kind != TrackKind::Send {
                    return Err(StateTransferError::InvalidSendTargetKind {
                        side,
                        source_track: track.name.clone(),
                        target: target.name.clone(),
                    });
                }
            }
        }
        Ok(Self {
            tracks,
            scenes,
            groups,
        })
    }
}

struct ProjectIdentityIndex {
    tracks: BTreeMap<String, usize>,
    groups: BTreeMap<String, usize>,
}

impl ProjectIdentityIndex {
    fn new(project: &Project) -> Result<Self, StateTransferError> {
        Ok(Self {
            tracks: unique_names(
                project.tracks.iter().map(|track| track.name.as_str()),
                StateTransferSide::Project,
                StateIdentityKind::ProjectTrack,
            )?,
            groups: unique_names(
                project.groups.iter().map(|group| group.name.as_str()),
                StateTransferSide::Project,
                StateIdentityKind::ProjectGroup,
            )?,
        })
    }
}

fn unique_names<'a>(
    names: impl Iterator<Item = &'a str>,
    side: StateTransferSide,
    kind: StateIdentityKind,
) -> Result<BTreeMap<String, usize>, StateTransferError> {
    let mut out = BTreeMap::new();
    for (index, name) in names.enumerate() {
        if out.insert(name.to_owned(), index).is_some() {
            return Err(StateTransferError::DuplicateIdentity {
                side,
                kind,
                name: name.to_owned(),
            });
        }
    }
    Ok(out)
}

#[derive(Serialize)]
struct TrackAuthoredShape<'a> {
    kind: TrackKind,
    output: &'a str,
    midi_channel: u8,
}

fn capture_tracks(
    session: &Session,
) -> Result<BTreeMap<String, AuthoredFingerprint>, StateTransferError> {
    session
        .tracks
        .iter()
        .map(|track| {
            Ok((
                track.name.clone(),
                fingerprint(
                    &TrackAuthoredShape {
                        kind: track.kind,
                        output: track.output.as_str(),
                        midi_channel: track.midi_channel,
                    },
                    "track structure",
                )?,
            ))
        })
        .collect()
}

#[derive(Serialize)]
struct GroupAuthoredShape<'a> {
    members: Vec<&'a str>,
    submix: bool,
}

fn capture_groups(
    session: &Session,
) -> Result<BTreeMap<String, AuthoredFingerprint>, StateTransferError> {
    session
        .groups
        .iter()
        .map(|group| {
            let mut members: Vec<_> = group.members.iter().map(String::as_str).collect();
            members.sort_unstable();
            Ok((
                group.name.clone(),
                fingerprint(
                    &GroupAuthoredShape {
                        members,
                        submix: group.submix,
                    },
                    "group structure",
                )?,
            ))
        })
        .collect()
}

fn capture_cells(
    session: &Session,
) -> Result<BTreeMap<CellIdentity, AuthoredFingerprint>, StateTransferError> {
    let mut out = BTreeMap::new();
    for track in &session.tracks {
        for (scene_index, scene) in session.scenes.iter().enumerate() {
            let clip = track.clip_slots.get(scene_index).and_then(Option::as_ref);
            out.insert(
                CellIdentity {
                    track: track.name.clone(),
                    scene: scene.name.clone(),
                },
                fingerprint(&clip, "scene cell")?,
            );
        }
    }
    Ok(out)
}

fn capture_sends(
    session: &Session,
    side: StateTransferSide,
) -> Result<BTreeMap<SendIdentity, AuthoredFingerprint>, StateTransferError> {
    let mut out = BTreeMap::new();
    for track in &session.tracks {
        let mut occurrences: BTreeMap<&str, usize> = BTreeMap::new();
        for send in &track.sends {
            let target = session.tracks.get(send.target).ok_or_else(|| {
                StateTransferError::InvalidSendTarget {
                    side,
                    source_track: track.name.clone(),
                    target: send.target,
                }
            })?;
            let occurrence = occurrences.entry(&target.name).or_default();
            let identity = SendIdentity {
                source: track.name.clone(),
                target: target.name.clone(),
                occurrence: *occurrence,
            };
            *occurrence += 1;
            out.insert(
                identity,
                fingerprint(&(send.amount_db, send.mode, send.enabled), "send structure")?,
            );
        }
    }
    Ok(out)
}

fn effect_identities<'a>(
    track: &str,
    effects: &'a [EffectSlot],
) -> Vec<(EffectIdentity, &'a EffectSlot)> {
    let mut occurrences: BTreeMap<(EffectImplementation, &str), usize> = BTreeMap::new();
    effects
        .iter()
        .map(|slot| {
            let implementation = EffectImplementation::from(&slot.kind);
            let occurrence = occurrences
                .entry((implementation, slot.name.as_str()))
                .or_default();
            let identity = EffectIdentity {
                track: track.to_owned(),
                implementation,
                name: slot.name.clone(),
                occurrence: *occurrence,
            };
            *occurrence += 1;
            (identity, slot)
        })
        .collect()
}

fn capture_effects(
    session: &Session,
) -> Result<BTreeMap<EffectIdentity, AuthoredFingerprint>, StateTransferError> {
    let mut out = BTreeMap::new();
    for track in &session.tracks {
        for (identity, effect) in effect_identities(&track.name, &track.effects) {
            out.insert(identity, fingerprint(effect, "effect structure")?);
        }
    }
    Ok(out)
}

fn fingerprint<T: Serialize + ?Sized>(
    value: &T,
    context: &str,
) -> Result<AuthoredFingerprint, StateTransferError> {
    let bytes = serde_json::to_vec(value).map_err(|error| StateTransferError::Fingerprint {
        context: context.to_owned(),
        detail: error.to_string(),
    })?;
    let digest = Sha256::digest(bytes);
    let mut out = [0_u8; 32];
    out.copy_from_slice(&digest);
    Ok(AuthoredFingerprint(out))
}

fn union_keys<K: Ord + Clone, V, W>(left: &BTreeMap<K, V>, right: &BTreeMap<K, W>) -> BTreeSet<K> {
    left.keys().chain(right.keys()).cloned().collect()
}

fn transfer_tracks(
    project: &Project,
    current: &AuthoredState,
    candidate: &AuthoredState,
    candidate_index: &SessionIdentityIndex,
    session: &mut Session,
    report: &mut StateTransferReport,
) {
    let project_tracks: BTreeMap<_, _> = project
        .tracks
        .iter()
        .map(|track| (track.name.as_str(), track))
        .collect();
    for name in union_keys(&current.tracks, &candidate.tracks) {
        let subject = StateTransferSubject::Track(name.clone());
        match (current.tracks.get(&name), candidate.tracks.get(&name)) {
            (Some(before), Some(after)) => {
                let state = project_tracks[&name.as_str()];
                let track = &mut session.tracks[candidate_index.tracks[&name]];
                track.volume_db = state.volume_db;
                track.pan = state.pan;
                track.mute = state.mute;
                track.solo = state.solo;
                track.armed = state.arm;
                report.push(
                    subject,
                    StateTransferOutcome::Preserved,
                    StateTransferReason::UnchangedIdentity,
                );
                report.push(
                    StateTransferSubject::TrackStructure(name),
                    if before == after {
                        StateTransferOutcome::Preserved
                    } else {
                        StateTransferOutcome::Reset
                    },
                    if before == after {
                        StateTransferReason::UnchangedIdentity
                    } else {
                        StateTransferReason::AuthoredStructureChanged
                    },
                );
            }
            (None, Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AddedBySource,
            ),
            (Some(_), None) => report.push(
                subject,
                StateTransferOutcome::Dropped,
                StateTransferReason::RemovedBySource,
            ),
            (None, None) => {}
        }
    }
}

fn transfer_groups(
    project: &Project,
    current: &AuthoredState,
    candidate: &AuthoredState,
    candidate_index: &SessionIdentityIndex,
    session: &mut Session,
    report: &mut StateTransferReport,
) {
    let project_groups: BTreeMap<_, _> = project
        .groups
        .iter()
        .map(|group| (group.name.as_str(), group))
        .collect();
    for name in union_keys(&current.groups, &candidate.groups) {
        let subject = StateTransferSubject::Group(name.clone());
        match (current.groups.get(&name), candidate.groups.get(&name)) {
            (Some(before), Some(after)) => {
                let state = project_groups[&name.as_str()];
                let group = &mut session.groups[candidate_index.groups[&name]];
                group.volume_db = state.volume_db;
                group.pan = state.pan;
                group.mute = state.mute;
                group.solo = state.solo;
                report.push(
                    subject,
                    StateTransferOutcome::Preserved,
                    StateTransferReason::UnchangedIdentity,
                );
                report.push(
                    StateTransferSubject::GroupStructure(name),
                    if before == after {
                        StateTransferOutcome::Preserved
                    } else {
                        StateTransferOutcome::Reset
                    },
                    if before == after {
                        StateTransferReason::UnchangedIdentity
                    } else {
                        StateTransferReason::AuthoredStructureChanged
                    },
                );
            }
            (None, Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AddedBySource,
            ),
            (Some(_), None) => report.push(
                subject,
                StateTransferOutcome::Dropped,
                StateTransferReason::RemovedBySource,
            ),
            (None, None) => {}
        }
    }
}

fn transfer_scenes_and_cells(
    current_session: &Session,
    current: &AuthoredState,
    candidate: &AuthoredState,
    current_index: &SessionIdentityIndex,
    candidate_index: &SessionIdentityIndex,
    session: &mut Session,
    report: &mut StateTransferReport,
) {
    for name in union_keys(&current_index.scenes, &candidate_index.scenes) {
        let subject = StateTransferSubject::Scene(name.clone());
        match (
            current_index.scenes.contains_key(&name),
            candidate_index.scenes.contains_key(&name),
        ) {
            (true, true) => report.push(
                subject,
                StateTransferOutcome::Preserved,
                StateTransferReason::UnchangedIdentity,
            ),
            (false, true) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AddedBySource,
            ),
            (true, false) => report.push(
                subject,
                StateTransferOutcome::Dropped,
                StateTransferReason::RemovedBySource,
            ),
            (false, false) => {}
        }
    }

    for identity in union_keys(&current.cells, &candidate.cells) {
        let subject = StateTransferSubject::Cell {
            track: identity.track.clone(),
            scene: identity.scene.clone(),
        };
        match (current.cells.get(&identity), candidate.cells.get(&identity)) {
            (Some(before), Some(after)) if before == after => {
                if current.tracks.get(&identity.track) == candidate.tracks.get(&identity.track) {
                    let old_track = current_index.tracks[&identity.track];
                    let old_scene = current_index.scenes[&identity.scene];
                    let new_track = candidate_index.tracks[&identity.track];
                    let new_scene = candidate_index.scenes[&identity.scene];
                    session.tracks[new_track].clip_slots[new_scene]
                        .clone_from(&current_session.tracks[old_track].clip_slots[old_scene]);
                    report.push(
                        subject,
                        StateTransferOutcome::Preserved,
                        StateTransferReason::UnchangedIdentity,
                    );
                } else {
                    report.push(
                        subject,
                        StateTransferOutcome::Reset,
                        StateTransferReason::AuthoredStructureChanged,
                    );
                }
            }
            (Some(_), Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AuthoredStructureChanged,
            ),
            (None, Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AddedBySource,
            ),
            (Some(_), None) => report.push(
                subject,
                StateTransferOutcome::Dropped,
                StateTransferReason::RemovedBySource,
            ),
            (None, None) => {}
        }
    }
}

fn project_sends(project: &Project) -> BTreeMap<SendIdentity, &crate::project::SendState> {
    let mut out = BTreeMap::new();
    for track in &project.tracks {
        let mut occurrences: BTreeMap<&str, usize> = BTreeMap::new();
        for send in &track.sends {
            let occurrence = occurrences.entry(&send.target).or_default();
            out.insert(
                SendIdentity {
                    source: track.name.clone(),
                    target: send.target.clone(),
                    occurrence: *occurrence,
                },
                send,
            );
            *occurrence += 1;
        }
    }
    out
}

fn candidate_send_slots(session: &Session) -> BTreeMap<SendIdentity, (usize, usize)> {
    let mut out = BTreeMap::new();
    for (track_index, track) in session.tracks.iter().enumerate() {
        let mut occurrences: BTreeMap<&str, usize> = BTreeMap::new();
        for (send_index, send) in track.sends.iter().enumerate() {
            let target = &session.tracks[send.target].name;
            let occurrence = occurrences.entry(target).or_default();
            out.insert(
                SendIdentity {
                    source: track.name.clone(),
                    target: target.clone(),
                    occurrence: *occurrence,
                },
                (track_index, send_index),
            );
            *occurrence += 1;
        }
    }
    out
}

fn transfer_sends(
    project: &Project,
    current: &AuthoredState,
    candidate: &AuthoredState,
    candidate_index: &SessionIdentityIndex,
    session: &mut Session,
    report: &mut StateTransferReport,
) {
    let project_sends = project_sends(project);
    let candidate_slots = candidate_send_slots(session);
    for identity in union_keys(&current.sends, &candidate.sends) {
        let subject = identity.subject();
        match (current.sends.get(&identity), candidate.sends.get(&identity)) {
            (Some(before), Some(after)) if before == after => {
                if current.tracks.get(&identity.source) == candidate.tracks.get(&identity.source) {
                    if let (Some(state), Some(&(track_index, send_index))) =
                        (project_sends.get(&identity), candidate_slots.get(&identity))
                    {
                        let slot = &mut session.tracks[track_index].sends[send_index];
                        slot.amount_db = state.amount_db;
                        slot.mode = state.mode;
                        slot.enabled = state.enabled;
                        report.push(
                            subject,
                            StateTransferOutcome::Preserved,
                            StateTransferReason::UnchangedIdentity,
                        );
                    } else {
                        report.push(
                            subject,
                            StateTransferOutcome::Incompatible,
                            StateTransferReason::UntrackedLiveStructure,
                        );
                    }
                } else {
                    report.push(
                        subject,
                        StateTransferOutcome::Reset,
                        StateTransferReason::AuthoredStructureChanged,
                    );
                }
            }
            (Some(_), Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AuthoredStructureChanged,
            ),
            (None, Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AddedBySource,
            ),
            (Some(_), None) => {
                let reason = if candidate_index.tracks.contains_key(&identity.target) {
                    StateTransferReason::RemovedBySource
                } else {
                    StateTransferReason::RemovedSendTarget
                };
                report.push(subject, StateTransferOutcome::Dropped, reason);
            }
            (None, None) => {}
        }
    }
}

fn project_effects(project: &Project) -> BTreeMap<EffectIdentity, &EffectSlot> {
    let mut out = BTreeMap::new();
    for track in &project.tracks {
        for (identity, slot) in effect_identities(&track.name, &track.effects) {
            out.insert(identity, slot);
        }
    }
    out
}

fn candidate_effect_slots(session: &Session) -> BTreeMap<EffectIdentity, (usize, usize)> {
    let mut out = BTreeMap::new();
    for (track_index, track) in session.tracks.iter().enumerate() {
        for (effect_index, (identity, _)) in effect_identities(&track.name, &track.effects)
            .into_iter()
            .enumerate()
        {
            out.insert(identity, (track_index, effect_index));
        }
    }
    out
}

fn transfer_effects(
    project: &Project,
    current: &AuthoredState,
    candidate: &AuthoredState,
    _candidate_index: &SessionIdentityIndex,
    session: &mut Session,
    report: &mut StateTransferReport,
) {
    let project_effects = project_effects(project);
    let candidate_slots = candidate_effect_slots(session);
    for identity in union_keys(&current.effects, &candidate.effects) {
        let subject = identity.subject();
        match (
            current.effects.get(&identity),
            candidate.effects.get(&identity),
        ) {
            (Some(before), Some(after)) if before == after => {
                if current.tracks.get(&identity.track) == candidate.tracks.get(&identity.track) {
                    if let (Some(state), Some(&(track_index, effect_index))) = (
                        project_effects.get(&identity),
                        candidate_slots.get(&identity),
                    ) {
                        session.tracks[track_index].effects[effect_index] = (*state).clone();
                        report.push(
                            subject,
                            StateTransferOutcome::Preserved,
                            StateTransferReason::UnchangedIdentity,
                        );
                    } else {
                        report.push(
                            subject,
                            StateTransferOutcome::Incompatible,
                            StateTransferReason::UntrackedLiveStructure,
                        );
                    }
                } else {
                    report.push(
                        subject,
                        StateTransferOutcome::Reset,
                        StateTransferReason::AuthoredStructureChanged,
                    );
                }
            }
            (Some(_), Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AuthoredStructureChanged,
            ),
            (None, Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AddedBySource,
            ),
            (Some(_), None) => report.push(
                subject,
                StateTransferOutcome::Dropped,
                StateTransferReason::RemovedBySource,
            ),
            (None, None) => {}
        }
    }
}

fn transfer_plugins(
    project: &Project,
    current: &AuthoredState,
    candidate: &AuthoredState,
    report: &mut StateTransferReport,
) -> Result<Vec<PluginParameterTransfer>, StateTransferError> {
    let project_tracks: BTreeMap<_, _> = project
        .tracks
        .iter()
        .map(|track| (track.name.as_str(), track))
        .collect();
    let mut parameters = Vec::new();
    for track in union_keys(&current.plugins, &candidate.plugins) {
        let before = current.plugins.get(&track);
        let after = candidate.plugins.get(&track);
        let subject = StateTransferSubject::Plugin {
            track: track.clone(),
            bus: after
                .or(before)
                .map(|plugin| plugin.bus_name.clone())
                .unwrap_or_default(),
        };
        match (before, after) {
            (Some(old), Some(new)) if old == new => {
                report.push(
                    subject,
                    StateTransferOutcome::Preserved,
                    StateTransferReason::UnchangedIdentity,
                );
                if let Some(track_state) = project_tracks.get(track.as_str()) {
                    let plugin = new.identity()?;
                    for parameter in &track_state.plugin_param_overrides {
                        parameters.push(PluginParameterTransfer {
                            plugin: plugin.clone(),
                            parameter: parameter.clone(),
                        });
                        report.push(
                            StateTransferSubject::PluginParameter {
                                track: track.clone(),
                                parameter: PluginParameterIdentity::from_name_or_id(
                                    &parameter.param_name,
                                    parameter.param_id,
                                ),
                            },
                            StateTransferOutcome::Preserved,
                            StateTransferReason::UnchangedIdentity,
                        );
                    }
                }
            }
            (Some(_), Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::PluginInstanceChanged,
            ),
            (None, Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AddedBySource,
            ),
            (Some(_), None) => report.push(
                subject,
                StateTransferOutcome::Dropped,
                StateTransferReason::RemovedBySource,
            ),
            (None, None) => {}
        }
    }
    parameters.sort_by(|left, right| {
        (
            &left.plugin,
            &left.parameter.param_name,
            left.parameter.param_id,
        )
            .cmp(&(
                &right.plugin,
                &right.parameter.param_name,
                right.parameter.param_id,
            ))
    });
    Ok(parameters)
}

fn transfer_mappings(
    current_live: &[ParameterMappingState],
    current: &AuthoredState,
    candidate: &AuthoredState,
    candidate_mappings: Vec<ParameterMappingState>,
    report: &mut StateTransferReport,
) -> (Vec<ParameterMappingState>, Vec<ParameterMappingIdentity>) {
    let current_live: BTreeMap<_, _> = current_live
        .iter()
        .map(|mapping| (mapping.identity.clone(), mapping))
        .collect();
    let mut candidate_values: BTreeMap<_, _> = candidate_mappings
        .into_iter()
        .map(|mapping| (mapping.identity.clone(), mapping))
        .collect();
    let mut preserved = Vec::new();
    for identity in union_keys(&current.mappings, &candidate.mappings) {
        let subject = StateTransferSubject::ParameterMapping(identity.clone());
        match (
            current.mappings.get(&identity),
            candidate.mappings.get(&identity),
        ) {
            (Some(before), Some(after)) if before == after => {
                if let (Some(live), Some(candidate_value)) = (
                    current_live.get(&identity),
                    candidate_values.get_mut(&identity),
                ) {
                    candidate_value.evaluator = live.evaluator.clone();
                    report.push(
                        subject,
                        StateTransferOutcome::Preserved,
                        StateTransferReason::UnchangedIdentity,
                    );
                    preserved.push(identity.clone());
                } else {
                    report.push(
                        subject,
                        StateTransferOutcome::Incompatible,
                        StateTransferReason::UntrackedLiveStructure,
                    );
                }
            }
            (Some(_), Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AuthoredStructureChanged,
            ),
            (None, Some(_)) => report.push(
                subject,
                StateTransferOutcome::Reset,
                StateTransferReason::AddedBySource,
            ),
            (Some(_), None) => report.push(
                subject,
                StateTransferOutcome::Dropped,
                StateTransferReason::RemovedBySource,
            ),
            (None, None) => {}
        }
    }
    (candidate_values.into_values().collect(), preserved)
}

fn transfer_manual_state(
    current: &ManualLiveState,
    provenance: ManualOverrideProvenance,
    report: &mut StateTransferReport,
) -> ManualLiveState {
    let mut retained = ManualLiveState::default();
    transfer_global(
        ManualOverrideField::Tempo,
        provenance,
        current.bpm,
        &mut retained.bpm,
        report,
    );
    transfer_global(
        ManualOverrideField::Meter,
        provenance,
        current.meter,
        &mut retained.meter,
        report,
    );
    transfer_global(
        ManualOverrideField::LaunchQuantize,
        provenance,
        current.launch_quantize,
        &mut retained.launch_quantize,
        report,
    );
    if let Some(click) = &current.click {
        let fields = [
            ManualOverrideField::ClickEnabled,
            ManualOverrideField::ClickVolume,
            ManualOverrideField::ClickFrequencies,
            ManualOverrideField::ClickAccent,
        ];
        let any = fields
            .iter()
            .copied()
            .any(|field| provenance.contains(field));
        for field in fields {
            report.push(
                StateTransferSubject::Global(field),
                if provenance.contains(field) {
                    StateTransferOutcome::Preserved
                } else {
                    StateTransferOutcome::Reset
                },
                if provenance.contains(field) {
                    StateTransferReason::ManualOverride
                } else {
                    StateTransferReason::SourceAuthoritative
                },
            );
        }
        if any {
            // Runtime integration reads the provenance bitset and applies only
            // the marked fields from this value.
            retained.click = Some(click.clone());
        }
    }
    for (&channel, program) in &current.synth_programs {
        let preserved = provenance.contains_synth_program_channel(channel);
        report.push(
            StateTransferSubject::SynthProgram(channel),
            if preserved {
                StateTransferOutcome::Preserved
            } else {
                StateTransferOutcome::Reset
            },
            if preserved {
                StateTransferReason::ManualOverride
            } else {
                StateTransferReason::SourceAuthoritative
            },
        );
        if preserved {
            retained.synth_programs.insert(channel, program.clone());
        }
    }
    for (&channel, tuning) in &current.synth_tunings {
        let preserved = provenance.contains_synth_tuning_channel(channel);
        report.push(
            StateTransferSubject::SynthTuning(channel),
            if preserved {
                StateTransferOutcome::Preserved
            } else {
                StateTransferOutcome::Reset
            },
            if preserved {
                StateTransferReason::ManualOverride
            } else {
                StateTransferReason::SourceAuthoritative
            },
        );
        if preserved {
            retained.synth_tunings.insert(channel, tuning.clone());
        }
    }
    retained
}

fn transfer_global<T: Copy>(
    field: ManualOverrideField,
    provenance: ManualOverrideProvenance,
    current: Option<T>,
    retained: &mut Option<T>,
    report: &mut StateTransferReport,
) {
    let preserved = provenance.contains(field) && current.is_some();
    report.push(
        StateTransferSubject::Global(field),
        if preserved {
            StateTransferOutcome::Preserved
        } else {
            StateTransferOutcome::Reset
        },
        if preserved {
            StateTransferReason::ManualOverride
        } else {
            StateTransferReason::SourceAuthoritative
        },
    );
    if preserved {
        *retained = current;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_plugins::LivePlugins;
    use crate::session::{DeviceBinding, Group, InputSource, Scene};
    use crate::track::{SendMode, SendSlot, Track};
    use neume_dsp::insert::effect_kind_from_dsl;

    fn snapshot(session: &Session) -> Project {
        Project::from_session(
            session,
            &LivePlugins::empty_for(session.tracks.len()),
            "piece.neu",
            "source",
        )
    }

    fn source<'a>(
        session: &'a Session,
        project: &'a Project,
        authored: &'a AuthoredState,
        mappings: &'a [ParameterMappingState],
        manual: &'a ManualLiveState,
    ) -> StateTransferSource<'a> {
        StateTransferSource {
            session,
            project,
            authored,
            parameter_mappings: mappings,
            manual_state: manual,
            manual_provenance: ManualOverrideProvenance::default(),
        }
    }

    fn simple_session() -> Session {
        let mut session = Session::new("piece");
        session.add_scene("A");
        session.add_track(Track::midi("lead", 1));
        session.add_track(Track::midi("bass", 1));
        session.groups.push(Group::vca(
            "band",
            vec!["lead".to_owned(), "bass".to_owned()],
        ));
        session
    }

    fn empty_facts(session: &Session) -> AuthoredState {
        AuthoredState::capture(session, &[], &[]).expect("valid authored facts")
    }

    fn report_entry<'a>(
        report: &'a StateTransferReport,
        subject: &StateTransferSubject,
    ) -> &'a StateTransferEntry {
        report
            .entries()
            .iter()
            .find(|entry| &entry.subject == subject)
            .expect("report subject")
    }

    fn assert_f32_eq(actual: f32, expected: f32) {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }

    #[test]
    fn reorder_preserves_unique_name_mixers_and_report_order() {
        let authored_session = simple_session();
        let authored = empty_facts(&authored_session);
        let mut current = authored_session.clone();
        current.tracks[0].volume_db = -9.0;
        current.tracks[0].pan = 0.35;
        current.groups[0].volume_db = -4.0;
        current.groups[0].mute = true;
        let project = snapshot(&current);

        let mut candidate = authored_session.clone();
        candidate.tracks.swap(0, 1);
        candidate.groups[0].members.reverse();
        let run = || {
            prepare_state_transfer(
                source(
                    &current,
                    &project,
                    &authored,
                    &[],
                    &ManualLiveState::default(),
                ),
                StateTransferCandidate {
                    session: candidate.clone(),
                    plugin_instances: Vec::new(),
                    parameter_mappings: Vec::new(),
                },
            )
            .expect("transfer")
        };
        let first = run();
        let second = run();
        assert_eq!(first.report, second.report);
        assert!(first.report.entries().windows(2).all(|pair| {
            (&pair[0].subject, pair[0].outcome, pair[0].reason)
                <= (&pair[1].subject, pair[1].outcome, pair[1].reason)
        }));
        let lead = first
            .session
            .tracks
            .iter()
            .find(|track| track.name == "lead")
            .expect("lead");
        assert_f32_eq(lead.volume_db, -9.0);
        assert_f32_eq(lead.pan, 0.35);
        assert_f32_eq(first.session.groups[0].volume_db, -4.0);
        assert!(first.session.groups[0].mute);
        assert_eq!(
            report_entry(
                &first.report,
                &StateTransferSubject::Track("lead".to_owned())
            )
            .outcome,
            StateTransferOutcome::Preserved
        );
    }

    #[test]
    fn mixer_identity_survives_unrelated_authored_structure_changes() {
        let authored_session = simple_session();
        let authored = empty_facts(&authored_session);
        let mut current = authored_session.clone();
        current.tracks[0].volume_db = -12.0;
        current.groups[0].pan = -0.4;
        let project = snapshot(&current);
        let mut candidate = authored_session.clone();
        candidate.tracks[0].output = "synth:other".into();
        candidate.groups[0].members = vec!["lead".to_owned()];

        let prepared = prepare_state_transfer(
            source(
                &current,
                &project,
                &authored,
                &[],
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: candidate,
                plugin_instances: Vec::new(),
                parameter_mappings: Vec::new(),
            },
        )
        .expect("transfer");
        assert_f32_eq(prepared.session.tracks[0].volume_db, -12.0);
        assert_f32_eq(prepared.session.groups[0].pan, -0.4);
        assert_eq!(
            report_entry(
                &prepared.report,
                &StateTransferSubject::TrackStructure("lead".to_owned())
            )
            .outcome,
            StateTransferOutcome::Reset
        );
        assert_eq!(
            report_entry(
                &prepared.report,
                &StateTransferSubject::GroupStructure("band".to_owned())
            )
            .outcome,
            StateTransferOutcome::Reset
        );
    }

    #[test]
    fn added_and_removed_tracks_groups_scenes_and_cells_are_explicit() {
        let mut authored_session = simple_session();
        authored_session.add_scene("B");
        authored_session
            .groups
            .push(Group::vca("old_group", vec!["bass".to_owned()]));
        let authored = empty_facts(&authored_session);
        let current = authored_session.clone();
        let project = snapshot(&current);

        let mut candidate = Session::new("piece");
        candidate.add_scene("A");
        candidate.add_scene("C");
        candidate.add_track(Track::midi("lead", 2));
        candidate.add_track(Track::midi("pad", 2));
        candidate
            .groups
            .push(Group::vca("band", vec!["lead".to_owned()]));
        candidate
            .groups
            .push(Group::vca("new_group", vec!["pad".to_owned()]));
        let prepared = prepare_state_transfer(
            source(
                &current,
                &project,
                &authored,
                &[],
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: candidate,
                plugin_instances: Vec::new(),
                parameter_mappings: Vec::new(),
            },
        )
        .expect("transfer");

        for (subject, outcome) in [
            (
                StateTransferSubject::Track("bass".to_owned()),
                StateTransferOutcome::Dropped,
            ),
            (
                StateTransferSubject::Track("pad".to_owned()),
                StateTransferOutcome::Reset,
            ),
            (
                StateTransferSubject::Group("old_group".to_owned()),
                StateTransferOutcome::Dropped,
            ),
            (
                StateTransferSubject::Group("new_group".to_owned()),
                StateTransferOutcome::Reset,
            ),
            (
                StateTransferSubject::Scene("B".to_owned()),
                StateTransferOutcome::Dropped,
            ),
            (
                StateTransferSubject::Scene("C".to_owned()),
                StateTransferOutcome::Reset,
            ),
            (
                StateTransferSubject::Cell {
                    track: "pad".to_owned(),
                    scene: "C".to_owned(),
                },
                StateTransferOutcome::Reset,
            ),
        ] {
            assert_eq!(report_entry(&prepared.report, &subject).outcome, outcome);
        }
    }

    #[test]
    fn duplicate_identity_names_are_hard_errors() {
        let mut current = Session::new("piece");
        current.add_track(Track::midi("lead", 0));
        let authored = empty_facts(&current);
        let project = snapshot(&current);

        let mut duplicate_track = current.clone();
        duplicate_track.add_track(Track::midi("lead", 0));
        let error = prepare_state_transfer(
            source(
                &current,
                &project,
                &authored,
                &[],
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: duplicate_track,
                plugin_instances: Vec::new(),
                parameter_mappings: Vec::new(),
            },
        )
        .expect_err("duplicate track must fail");
        assert!(matches!(
            error,
            StateTransferError::DuplicateIdentity {
                side: StateTransferSide::Candidate,
                kind: StateIdentityKind::Track,
                ..
            }
        ));

        let mut duplicate_scene = current.clone();
        duplicate_scene.scenes = vec![Scene { name: "A".into() }, Scene { name: "A".into() }];
        duplicate_scene.tracks[0].clip_slots = vec![None, None];
        assert!(matches!(
            AuthoredState::capture(&duplicate_scene, &[], &[]),
            Err(StateTransferError::DuplicateIdentity {
                kind: StateIdentityKind::Scene,
                ..
            })
        ));

        let mut duplicate_group = current.clone();
        duplicate_group.groups = vec![
            Group::vca("g", vec!["lead".into()]),
            Group::vca("g", vec!["lead".into()]),
        ];
        assert!(matches!(
            AuthoredState::capture(&duplicate_group, &[], &[]),
            Err(StateTransferError::DuplicateIdentity {
                kind: StateIdentityKind::Group,
                ..
            })
        ));

        let mut duplicate_input = current.clone();
        duplicate_input.inputs = vec![
            InputSource {
                name: "keys".into(),
                port: "a".into(),
                channel: None,
                profile: None,
            },
            InputSource {
                name: "keys".into(),
                port: "b".into(),
                channel: None,
                profile: None,
            },
        ];
        assert!(matches!(
            AuthoredState::capture(&duplicate_input, &[], &[]),
            Err(StateTransferError::DuplicateIdentity {
                kind: StateIdentityKind::Input,
                ..
            })
        ));

        let mut duplicate_device = current.clone();
        duplicate_device.devices = vec![
            DeviceBinding {
                name: "keys".into(),
                profile: "a/a".into(),
                port: None,
                channel: None,
            },
            DeviceBinding {
                name: "keys".into(),
                profile: "b/b".into(),
                port: None,
                channel: None,
            },
        ];
        assert!(matches!(
            AuthoredState::capture(&duplicate_device, &[], &[]),
            Err(StateTransferError::DuplicateIdentity {
                kind: StateIdentityKind::Device,
                ..
            })
        ));

        let mut duplicate_bus = current;
        duplicate_bus
            .groups
            .push(Group::vca("lead", vec!["lead".into()]));
        assert!(matches!(
            AuthoredState::capture(&duplicate_bus, &[], &[]),
            Err(StateTransferError::DuplicateIdentity {
                kind: StateIdentityKind::Bus,
                ..
            })
        ));
    }

    fn sends_session() -> Session {
        let mut session = Session::new("sends");
        session.add_track(Track::midi("source", 0));
        session.add_track(Track::send_return("return"));
        session.tracks[0].sends = vec![
            SendSlot::new(1, -12.0, SendMode::Post),
            SendSlot::new(1, -24.0, SendMode::Pre),
        ];
        session
    }

    #[test]
    fn duplicate_send_occurrences_preserve_independently() {
        let authored_session = sends_session();
        let authored = empty_facts(&authored_session);
        let mut current = authored_session.clone();
        current.tracks[0].sends[0].amount_db = -3.0;
        current.tracks[0].sends[1].amount_db = -6.0;
        current.tracks[0].sends[1].enabled = false;
        let project = snapshot(&current);
        let prepared = prepare_state_transfer(
            source(
                &current,
                &project,
                &authored,
                &[],
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: authored_session,
                plugin_instances: Vec::new(),
                parameter_mappings: Vec::new(),
            },
        )
        .expect("transfer");
        assert_f32_eq(prepared.session.tracks[0].sends[0].amount_db, -3.0);
        assert_f32_eq(prepared.session.tracks[0].sends[1].amount_db, -6.0);
        assert!(!prepared.session.tracks[0].sends[1].enabled);
        for occurrence in 0..2 {
            assert_eq!(
                report_entry(
                    &prepared.report,
                    &StateTransferSubject::Send {
                        source: "source".into(),
                        target: "return".into(),
                        occurrence,
                    }
                )
                .outcome,
                StateTransferOutcome::Preserved
            );
        }
    }

    #[test]
    fn sends_to_removed_targets_are_dropped_explicitly() {
        let current = sends_session();
        let authored = empty_facts(&current);
        let project = snapshot(&current);
        let mut candidate = Session::new("sends");
        candidate.add_track(Track::midi("source", 0));
        let prepared = prepare_state_transfer(
            source(
                &current,
                &project,
                &authored,
                &[],
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: candidate,
                plugin_instances: Vec::new(),
                parameter_mappings: Vec::new(),
            },
        )
        .expect("transfer");
        let entry = report_entry(
            &prepared.report,
            &StateTransferSubject::Send {
                source: "source".into(),
                target: "return".into(),
                occurrence: 0,
            },
        );
        assert_eq!(entry.outcome, StateTransferOutcome::Dropped);
        assert_eq!(entry.reason, StateTransferReason::RemovedSendTarget);
    }

    fn reverb(mix: f32) -> EffectSlot {
        EffectSlot {
            name: "Room".into(),
            enabled: true,
            kind: effect_kind_from_dsl("reverb", &[("mix", mix)]).expect("reverb"),
        }
    }

    #[test]
    fn effect_identity_preserves_typed_params_and_resets_source_changes() {
        let mut authored_session = Session::new("effects");
        authored_session.add_track(Track::midi("lead", 0));
        authored_session.tracks[0].effects.push(reverb(0.25));
        let authored = empty_facts(&authored_session);
        let mut current = authored_session.clone();
        current.tracks[0].effects[0] = reverb(0.75);
        current.tracks[0].effects[0].enabled = false;
        let project = snapshot(&current);

        let unchanged = prepare_state_transfer(
            source(
                &current,
                &project,
                &authored,
                &[],
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: authored_session.clone(),
                plugin_instances: Vec::new(),
                parameter_mappings: Vec::new(),
            },
        )
        .expect("unchanged effect");
        let mut expected_live = reverb(0.75);
        expected_live.enabled = false;
        assert_eq!(unchanged.session.tracks[0].effects[0], expected_live);

        let mut changed_candidate = authored_session.clone();
        changed_candidate.tracks[0].effects[0] = reverb(0.5);
        let changed = prepare_state_transfer(
            source(
                &current,
                &project,
                &authored,
                &[],
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: changed_candidate,
                plugin_instances: Vec::new(),
                parameter_mappings: Vec::new(),
            },
        )
        .expect("changed effect");
        assert_eq!(changed.session.tracks[0].effects[0], reverb(0.5));
        let identity = StateTransferSubject::Effect {
            track: "lead".into(),
            implementation: EffectImplementation::Reverb,
            name: "Room".into(),
            occurrence: 0,
        };
        assert_eq!(
            report_entry(&changed.report, &identity).reason,
            StateTransferReason::AuthoredStructureChanged
        );

        let mut removed_candidate = authored_session;
        removed_candidate.tracks[0].effects.clear();
        let removed = prepare_state_transfer(
            source(
                &current,
                &project,
                &authored,
                &[],
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: removed_candidate,
                plugin_instances: Vec::new(),
                parameter_mappings: Vec::new(),
            },
        )
        .expect("removed effect");
        assert_eq!(
            report_entry(&removed.report, &identity).outcome,
            StateTransferOutcome::Dropped
        );
    }

    fn plugin_fingerprint(path: &str) -> PluginInstanceFingerprint {
        PluginInstanceFingerprint::new(
            "lead",
            "instrument",
            AuthoredPluginFormat::Clap,
            path,
            "org.example.synth",
            Some("init.preset".into()),
        )
    }

    fn plugin_mapping(
        plugin: &PluginInstanceFingerprint,
        name: &str,
        id: u32,
        value: f32,
    ) -> ParameterMappingState {
        ParameterMappingState::from_plugin(
            &ParamMapping {
                track_idx: 0,
                param_id: id,
                range: (0.0, 1.0),
                evaluator: Evaluator::Constant(value),
                host_name: "lead".into(),
                param_name: name.into(),
            },
            plugin,
        )
        .expect("mapping")
    }

    #[test]
    fn unchanged_mapping_preserves_live_evaluator_changed_mapping_uses_candidate() {
        let mut session = Session::new("mapping");
        session.add_track(Track::midi("lead", 0));
        let plugin = plugin_fingerprint("synth.clap");
        let authored_mapping = plugin_mapping(&plugin, "cutoff", 7, 0.2);
        let authored = AuthoredState::capture(
            &session,
            std::slice::from_ref(&plugin),
            std::slice::from_ref(&authored_mapping),
        )
        .expect("authored");
        let live_mapping = plugin_mapping(&plugin, "cutoff", 7, 0.8);
        let project = snapshot(&session);
        let unchanged = prepare_state_transfer(
            source(
                &session,
                &project,
                &authored,
                std::slice::from_ref(&live_mapping),
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: session.clone(),
                plugin_instances: vec![plugin.clone()],
                parameter_mappings: vec![authored_mapping.clone()],
            },
        )
        .expect("unchanged mapping");
        assert_eq!(
            unchanged.parameter_mappings[0].evaluator,
            Evaluator::Constant(0.8)
        );

        let changed_mapping = plugin_mapping(&plugin, "cutoff", 7, 0.4);
        let changed = prepare_state_transfer(
            source(
                &session,
                &project,
                &authored,
                std::slice::from_ref(&live_mapping),
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: session.clone(),
                plugin_instances: vec![plugin],
                parameter_mappings: vec![changed_mapping],
            },
        )
        .expect("changed mapping");
        assert_eq!(
            changed.parameter_mappings[0].evaluator,
            Evaluator::Constant(0.4)
        );
        assert_eq!(
            report_entry(
                &changed.report,
                &changed.parameter_mappings[0].identity.clone().into()
            )
            .outcome,
            StateTransferOutcome::Reset
        );
    }

    #[test]
    fn plugin_parameter_identity_uses_name_then_exact_instance_id() {
        let plugin = plugin_fingerprint("synth.clap");
        let named = plugin_mapping(&plugin, "cutoff", 7, 0.2);
        let unnamed = plugin_mapping(&plugin, "", 9, 0.2);
        assert!(matches!(
            named.identity,
            ParameterMappingIdentity::Plugin {
                parameter: PluginParameterIdentity::Name(ref name),
                ..
            } if name == "cutoff"
        ));
        assert!(matches!(
            unnamed.identity,
            ParameterMappingIdentity::Plugin {
                parameter: PluginParameterIdentity::ExactId(9),
                ..
            }
        ));
        let other_plugin = plugin_fingerprint("other.clap");
        let other_unnamed = plugin_mapping(&other_plugin, "", 9, 0.2);
        assert_ne!(unnamed.identity, other_unnamed.identity);
    }

    #[test]
    fn changed_plugin_fingerprint_never_receives_old_parameters() {
        let mut session = Session::new("plugin");
        session.add_track(Track::midi("lead", 0));
        let old = plugin_fingerprint("old.clap");
        let new = plugin_fingerprint("new.clap");
        let authored =
            AuthoredState::capture(&session, std::slice::from_ref(&old), &[]).expect("authored");
        let mut project = snapshot(&session);
        project.tracks[0]
            .plugin_param_overrides
            .push(PluginParamOverride {
                param_id: 7,
                param_name: "cutoff".into(),
                value: 0.8,
            });
        let prepared = prepare_state_transfer(
            source(
                &session,
                &project,
                &authored,
                &[],
                &ManualLiveState::default(),
            ),
            StateTransferCandidate {
                session: session.clone(),
                plugin_instances: vec![new],
                parameter_mappings: Vec::new(),
            },
        )
        .expect("changed plugin");
        assert!(prepared.plugin_parameters.is_empty());
        assert_eq!(
            report_entry(
                &prepared.report,
                &StateTransferSubject::Plugin {
                    track: "lead".into(),
                    bus: "instrument".into(),
                }
            )
            .reason,
            StateTransferReason::PluginInstanceChanged
        );
    }

    #[test]
    fn manual_override_masks_are_bounded_and_filter_retained_state() {
        let mut provenance = ManualOverrideProvenance::default();
        provenance.set(ManualOverrideField::Tempo, true);
        assert!(provenance.set_synth_program_channel(15, true));
        assert!(!provenance.set_synth_program_channel(16, true));
        assert!(provenance.set_synth_tuning_channel(0, true));
        let current = ManualLiveState {
            bpm: Some(132.0),
            meter: Some((7, 8)),
            launch_quantize: Some(LaunchQuantize::Beat),
            click: None,
            synth_programs: BTreeMap::from([(15, "pad".into()), (2, "bass".into())]),
            synth_tunings: BTreeMap::from([(0, "ji".into()), (1, "edo31".into())]),
        };
        let mut report = StateTransferReport::default();
        let retained = transfer_manual_state(&current, provenance, &mut report);
        assert_eq!(retained.bpm, Some(132.0));
        assert_eq!(retained.meter, None);
        assert_eq!(
            retained.synth_programs,
            BTreeMap::from([(15, "pad".into())])
        );
        assert_eq!(retained.synth_tunings, BTreeMap::from([(0, "ji".into())]));
    }

    impl From<ParameterMappingIdentity> for StateTransferSubject {
        fn from(value: ParameterMappingIdentity) -> Self {
            Self::ParameterMapping(value)
        }
    }
}
