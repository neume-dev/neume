//! `.neume-project` save / load: a JSON snapshot of every mutable
//! runtime knob that lives outside the `.neu` source.
//!
//! The `.neu` file is the composition. A [`Project`] captures the
//! state operators set live in the TUI or via CLI flags:
//!
//! - per-track mixer fader (`volume_db`), pan, mute / solo / arm,
//! - send slots (target track, amount, mode, enabled),
//! - plugin instrument parameter overrides (value + parameter name
//!   so we can re-resolve the parameter id even if the plugin's
//!   internal numbering shifts between loads),
//! - bounded opaque CLAP or VST3 native state, when the exact plugin
//!   advertises its state extension,
//! - transport overrides (BPM, launch quantization).
//!
//! The file is plain JSON with a stable field order so two saves of the
//! same state diff cleanly under git. The schema is strict:
//! [`Project::load`] deserializes with every field required and
//! rejects an unknown or missing field rather than guessing at its
//! meaning.
//!
//! End-to-end:
//!
//! 1. `LiveRuntime::capture_project_with_plugin_state` reads the audio
//!    thread's `Session` and `LivePlugins`, captures cooperative native state
//!    on the control thread, materializes a [`Project`], and returns visible
//!    per-track diagnostics with it.
//! 2. `Project::apply(&runtime)` sends per-field commands back into
//!    the runtime in a deterministic order; unknown plugin parameters
//!    are skipped with a [`ApplyDiagnostic::UnknownPluginParam`].
//!
//! Round-trip:
//!
//! ```ignore
//! let (p, diagnostics) = runtime
//!     .capture_project_with_plugin_state("piece.neu", "abc...")
//!     .unwrap();
//! assert!(diagnostics.is_empty());
//! let json = serde_json::to_string_pretty(&p).unwrap();
//! let p2: Project = serde_json::from_str(&json).unwrap();
//! p2.apply(&runtime);
//! ```

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Process-wide counter that, combined with the wall-clock nanos, gives
/// each `Project::save` a unique temp-file name even when two threads
/// call save in the same nanosecond.
static SAVE_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

use neume_rt::plugin_host::{
    MAX_PLUGIN_STATE_BYTES, OpaquePluginState, PluginParam, PluginStateFormat, PluginStateIdentity,
};

use crate::clip::Clip;
use crate::effect::EffectSlot;
use crate::live_plugins::LivePlugins;
use crate::runtime::{Command, DeliveryError, LiveRuntime};
use crate::session::{LaunchQuantize, Session};
use crate::state_transfer::{AuthoredPluginFormat, PluginInstanceFingerprint};
use crate::track::SendMode;

/// Current opaque plugin-state record schema.
pub const PROJECT_PLUGIN_STATE_SCHEMA_VERSION: u32 = 1;

/// Maximum accepted serialized project size. This bounds allocation before
/// untrusted JSON and embedded opaque plugin-state text are deserialized.
pub const MAX_PROJECT_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Native format that owns a persisted opaque payload.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectPluginStateFormat {
    /// CLAP `clap.state` payload.
    Clap,
    /// VST3 component and controller payload.
    Vst3,
}

impl From<PluginStateFormat> for ProjectPluginStateFormat {
    fn from(value: PluginStateFormat) -> Self {
        match value {
            PluginStateFormat::Clap => Self::Clap,
            PluginStateFormat::Vst3 => Self::Vst3,
        }
    }
}

impl From<ProjectPluginStateFormat> for PluginStateFormat {
    fn from(value: ProjectPluginStateFormat) -> Self {
        match value {
            ProjectPluginStateFormat::Clap => Self::Clap,
            ProjectPluginStateFormat::Vst3 => Self::Vst3,
        }
    }
}

/// Versioned opaque native state tied to both authored and host identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectPluginState {
    /// Record schema version.
    pub schema_version: u32,
    /// Native plugin format.
    pub format: ProjectPluginStateFormat,
    /// CLAP plugin id or VST3 class id returned by the host.
    pub native_id: String,
    /// SHA-256 of the exact authored plugin-instance fingerprint.
    pub authored_identity_sha256: String,
    /// SHA-256 of the decoded opaque bytes.
    pub payload_sha256: String,
    /// Lowercase hexadecimal encoding of the opaque native bytes.
    pub payload_hex: String,
}

/// Per-track source of plugin-instrument parameter snapshots for
/// project capture and apply.
///
/// Implemented both by the live [`LivePlugins`] sidecar (which reads the
/// hosts directly, used by the offline `neume project save` / diff paths
/// that own the plugins) and by the runtime's lock-free
/// `WorldSnapshot` (used by [`LiveRuntime::with_world`], so capture never
/// takes the audio-thread mutex across an introspection call).
pub trait TrackPluginParams {
    /// Full parameter snapshot for the plugin instrument on `track_idx`,
    /// or `None` when the track has no plugin instrument.
    fn track_params(&self, track_idx: usize) -> Option<Vec<PluginParam>>;
}

impl TrackPluginParams for LivePlugins {
    fn track_params(&self, track_idx: usize) -> Option<Vec<PluginParam>> {
        self.instruments
            .get(track_idx)?
            .as_ref()
            .map(|host| host.params())
    }
}

/// Errors raised by [`Project::load`] / [`Project::save`].
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// JSON serialization / deserialization failure.
    #[error("project JSON error: {0}")]
    Json(#[from] serde_json::Error),
    /// Filesystem I/O failure.
    #[error("project I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Serialized project exceeds the hard allocation bound.
    #[error("project file is {actual} bytes, exceeding the {limit}-byte limit")]
    ProjectTooLarge {
        /// Maximum accepted serialized size.
        limit: u64,
        /// Observed size, or the smallest known size above the limit.
        actual: u64,
    },
    /// Opaque plugin-state metadata, encoding, digest, or bound is invalid.
    #[error("invalid plugin state on track `{track}`: {reason}")]
    InvalidPluginState {
        /// Owning project track.
        track: String,
        /// Exact validation failure.
        reason: String,
    },
}

/// Visible result when native plugin state cannot be captured or restored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginStateDiagnostic {
    /// The plugin does not advertise its native state extension.
    Unsupported {
        /// Owning track.
        track: String,
        /// Native format.
        format: ProjectPluginStateFormat,
    },
    /// Host capture failed without publishing partial bytes.
    CaptureFailed {
        /// Owning track.
        track: String,
        /// Host error.
        reason: String,
    },
    /// The project names a plugin track absent from the candidate.
    MissingPlugin {
        /// Owning track.
        track: String,
    },
    /// The candidate's exact authored identity differs from the project.
    IdentityMismatch {
        /// Owning track.
        track: String,
        /// Project fingerprint digest.
        expected: String,
        /// Candidate fingerprint digest.
        actual: String,
    },
    /// Native restore failed before runtime publication.
    RestoreFailed {
        /// Owning track.
        track: String,
        /// Host error.
        reason: String,
    },
}

impl PluginStateDiagnostic {
    /// Concise operator-facing explanation.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::Unsupported { track, format } => format!(
                "plugin on track `{track}` does not advertise {format:?} opaque state; parameter overrides remain available"
            ),
            Self::CaptureFailed { track, reason } => {
                format!("plugin state capture failed on track `{track}`: {reason}")
            }
            Self::MissingPlugin { track } => {
                format!("project plugin state references missing track `{track}`")
            }
            Self::IdentityMismatch {
                track,
                expected,
                actual,
            } => format!(
                "project plugin identity mismatch on track `{track}`: expected {}, got {}",
                short_sha(expected),
                short_sha(actual)
            ),
            Self::RestoreFailed { track, reason } => {
                format!("plugin state restore failed on track `{track}`: {reason}")
            }
        }
    }
}

/// Non-fatal diagnostics produced by [`Project::apply`].
///
/// `apply` never aborts on partial-restore failures; instead it logs
/// the unrecoverable mismatch and continues so the operator always
/// gets the safe parts (mixer state, transport) even if a
/// plugin-specific override cannot be re-bound.
#[derive(Debug, Clone, PartialEq)]
pub enum ApplyDiagnostic {
    /// Captured source SHA does not match the loaded source; mixer
    /// state by track name still applies, but cross-checked overrides
    /// were skipped.
    SourceMismatch {
        /// SHA recorded in the project file.
        expected: String,
        /// SHA computed from the currently loaded source.
        actual: String,
    },
    /// Project named a track that does not exist in the runtime.
    UnknownTrack {
        /// Track name from the project file.
        track: String,
    },
    /// A send slot's destination track does not exist in the runtime.
    UnknownSendTarget {
        /// Source track name.
        track: String,
        /// Destination track name.
        target: String,
    },
    /// A plugin parameter named in the project file could not be
    /// resolved against the runtime's plugin host.
    UnknownPluginParam {
        /// Owning track name.
        track: String,
        /// Parameter name as captured.
        param_name: String,
    },
    /// A captured group name does not match any live group; the group's
    /// fader / pan / mute / solo state was dropped.
    UnknownGroup {
        /// Group name from the project file.
        name: String,
    },
    /// A restore command could not be delivered to the audio thread
    /// within the bounded deadline (the command channel stayed
    /// saturated); the corresponding knob was not restored. The
    /// command is named for the operator, but no state was silently
    /// lost without this diagnostic.
    CommandDropped {
        /// Human-readable name of the command that was not delivered.
        command: String,
    },
    /// The audio output stream is dead (its cpal error callback fired),
    /// so `apply` aborted before enqueueing restore commands nothing
    /// would drain. State captured earlier in `apply` (transport,
    /// click, synth) may have partially applied before the abort.
    StreamDead,
}

impl ApplyDiagnostic {
    /// Human-readable summary, suitable for stderr / status bars.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::SourceMismatch { expected, actual } => format!(
                "project source SHA mismatch (expected {}, got {}); mixer state \
                 by track name still applies, but plugin-parameter cross-checks \
                 were skipped",
                short_sha(expected),
                short_sha(actual)
            ),
            Self::UnknownTrack { track } => {
                format!("project references unknown track `{track}`; ignored")
            }
            Self::UnknownSendTarget { track, target } => format!(
                "project references unknown send target `{target}` on track \
                 `{track}`; send slot dropped"
            ),
            Self::UnknownPluginParam { track, param_name } => format!(
                "project references unknown plugin parameter `{param_name}` on \
                 track `{track}`; override skipped"
            ),
            Self::UnknownGroup { name } => {
                format!("project references unknown group `{name}`; group state dropped")
            }
            Self::CommandDropped { command } => format!(
                "restore command `{command}` could not be delivered to the audio thread \
                 (command channel saturated); that knob was not restored"
            ),
            Self::StreamDead => {
                "audio output stream is dead; project apply aborted before restoring state"
                    .to_owned()
            }
        }
    }
}

/// Transport state captured at save time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportState {
    /// Live BPM. `None` keeps the source's `@bpm`.
    pub bpm: Option<f64>,
    /// Launch quantization.
    pub launch_quantize: LaunchQuantize,
}

/// One send slot, captured by destination *name* (rather than index)
/// so a project saved against a session whose track ordering shifts
/// still finds its target.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SendState {
    /// Destination track name (must be a `TrackKind::Send` track).
    pub target: String,
    /// Send level in dB.
    pub amount_db: f32,
    /// Pre / post-fader tap.
    pub mode: SendMode,
    /// `true` to engage; `false` to bypass without losing the amount.
    pub enabled: bool,
}

/// One plugin-parameter override. Captures *both* the plugin-stable
/// `param_id` and the human `param_name`; load resolves by name so a
/// plugin that renumbers its parameters between versions still picks
/// the right knob.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginParamOverride {
    /// Plugin-stable parameter id at save time. The loader prefers
    /// `param_name` (re-resolved against the live host) and falls
    /// back to this id only when the lookup misses.
    pub param_id: u32,
    /// Human-readable parameter name (used for resolution on load).
    pub param_name: String,
    /// Plain (non-normalized) parameter value.
    pub value: f32,
}

/// One VCA / submix group's live-mutable mixer state, captured by
/// *name* so a project saved against a session whose group ordering
/// shifts still re-binds. Group membership and the VCA / submix
/// distinction live in the `.neu` source and are not captured here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupState {
    /// Group name (used to re-bind on apply).
    pub name: String,
    /// Group fader in dB.
    pub volume_db: f32,
    /// Group pan, `-1.0` to `1.0`.
    pub pan: f32,
    /// Group mute flag.
    pub mute: bool,
    /// Group solo flag.
    pub solo: bool,
}

/// Click-track / metronome state captured at save time. The click
/// synth lives on the audio thread outside the [`Session`], so this is
/// read back through [`LiveRuntime::click_state`] at capture time and
/// re-applied with the `SetClick*` commands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClickState {
    /// `true` when the click is audible.
    pub enabled: bool,
    /// Click volume in dB.
    pub volume_db: f32,
    /// Regular-beat sine frequency in Hz.
    pub regular_hz: f32,
    /// Accent-beat sine frequency in Hz.
    pub accent_hz: f32,
    /// 1-based beat index inside a bar that receives the accent.
    pub accent_beat: u32,
}

/// One recorded audio take captured into a project. The take's PCM
/// lives in the sibling WAV named by `path` (relative to the project
/// file when possible); the project references the asset rather than
/// embedding raw samples. On load, [`Project::inject_takes`] reads the
/// WAV back into the session's clip slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioTakeState {
    /// Clip-slot (scene) index the take occupies on its track.
    pub slot: usize,
    /// Display name of the take.
    pub name: String,
    /// WAV asset path, relative to the project file when it sits beside
    /// or below it, absolute otherwise.
    pub path: String,
    /// Channel count of the take.
    pub channels: u16,
    /// Sample rate of the take in Hz.
    pub sample_rate: u32,
    /// Per-channel frame count of the take.
    pub frame_count: usize,
    /// `true` when the take's clip-player voice loops.
    pub looping: bool,
    /// `true` when warping is enabled on the take.
    pub warp: bool,
}

/// Per-track captured state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackState {
    /// Track name (used to re-bind on apply).
    pub name: String,
    /// Volume in dB.
    pub volume_db: f32,
    /// Pan, `-1.0` to `1.0`.
    pub pan: f32,
    /// Mute flag.
    pub mute: bool,
    /// Solo flag.
    pub solo: bool,
    /// Record-arm flag.
    pub arm: bool,
    /// Send slots in declaration order.
    pub sends: Vec<SendState>,
    /// Plugin parameter overrides, sorted by `param_id` for stable
    /// diff-friendly output.
    pub plugin_param_overrides: Vec<PluginParamOverride>,
    /// Opaque native plugin state. `None` means no cooperative native state
    /// extension was captured for this track.
    pub plugin_state: Option<ProjectPluginState>,
    /// Insert-effect chain in slot order. Captured verbatim (name,
    /// enabled flag, typed params) because insert slots carry no
    /// cross-track index that could drift; empty when the track has no
    /// insert effects.
    pub effects: Vec<EffectSlot>,
    /// Recorded audio takes on this track that were persisted to a WAV
    /// asset, in slot order. Empty for tracks with no persisted takes.
    /// A reload restores each take from its WAV via
    /// [`Project::inject_takes`].
    pub takes: Vec<AudioTakeState>,
}

/// Project-state document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// RFC3339 UTC timestamp of file creation.
    pub created_at: String,
    /// RFC3339 UTC timestamp of the most recent write.
    pub updated_at: String,
    /// `.neu` source file path the project is bound to (relative to
    /// the project file when possible, absolute otherwise).
    pub source_file: String,
    /// SHA-256 hex digest of the source bytes at save time. Used to
    /// detect drift between the project and the `.neu` it was saved
    /// against.
    pub source_sha256: String,
    /// Transport state.
    pub transport: TransportState,
    /// Per-track state, in source-track order so diffs read cleanly.
    pub tracks: Vec<TrackState>,
    /// VCA / submix group mixer state, in session-declaration order.
    /// Empty for sessions without groups; apply leaves live groups
    /// untouched when empty.
    pub groups: Vec<GroupState>,
    /// Click-track state, or `None` for a session whose metronome was
    /// never captured. Apply issues no `SetClick*` commands when
    /// `None`, so loading a click-less project never clobbers the live
    /// metronome.
    pub click: Option<ClickState>,
    /// Per-channel built-in-synth preset assignments as
    /// `(midi_channel, preset_name)`, sorted by channel. Empty when the
    /// session declared none; apply issues no `SetSynthProgram`
    /// commands then.
    pub synth_programs: Vec<(u8, String)>,
    /// Transport time signature as `(beats_per_bar, beat_unit)`, or
    /// `None` when the session left the source's `@meter` in force.
    /// Apply issues no `SetMeter` command when `None`.
    pub meter: Option<(u32, u32)>,
}

impl Project {
    /// Build a project snapshot from a `(Session, LivePlugins)` pair.
    /// `source_file` and `source_sha256` are recorded verbatim.
    #[must_use]
    pub fn from_session(
        session: &Session,
        plugins: &dyn TrackPluginParams,
        source_file: &str,
        source_sha256: &str,
    ) -> Self {
        let now = now_rfc3339();
        let mut tracks = Vec::with_capacity(session.tracks.len());
        for (idx, track) in session.tracks.iter().enumerate() {
            let sends = track
                .sends
                .iter()
                .filter_map(|s| {
                    session
                        .tracks
                        .get(s.target)
                        .map(|t| t.name.clone())
                        .map(|name| SendState {
                            target: name,
                            amount_db: s.amount_db,
                            mode: s.mode,
                            enabled: s.enabled,
                        })
                })
                .collect();
            let plugin_param_overrides = capture_plugin_params(plugins, idx);
            let takes = capture_takes(track);
            tracks.push(TrackState {
                name: track.name.clone(),
                volume_db: track.volume_db,
                pan: track.pan,
                mute: track.mute,
                solo: track.solo,
                arm: track.armed,
                sends,
                plugin_param_overrides,
                plugin_state: None,
                effects: track.effects.clone(),
                takes,
            });
        }
        let groups = session
            .groups
            .iter()
            .map(|g| GroupState {
                name: g.name.clone(),
                volume_db: g.volume_db,
                pan: g.pan,
                mute: g.mute,
                solo: g.solo,
            })
            .collect();
        Self {
            created_at: now.clone(),
            updated_at: now,
            source_file: source_file.to_owned(),
            source_sha256: source_sha256.to_owned(),
            transport: TransportState {
                bpm: None,
                launch_quantize: session.launch_quantize,
            },
            tracks,
            groups,
            // Click / synth / meter live on the audio thread, outside the
            // session. `from_session` cannot read them; `from_runtime`
            // fills them from the live runtime's control-side readers.
            click: None,
            synth_programs: Vec::new(),
            meter: None,
        }
    }

    /// Capture cooperative CLAP and VST3 opaque state from exclusively owned
    /// plugin hosts. Parameter snapshots remain independent and are retained
    /// when a plugin has no native state extension.
    pub fn capture_plugin_states(
        &mut self,
        session: &Session,
        plugins: &mut LivePlugins,
    ) -> Vec<PluginStateDiagnostic> {
        let mut diagnostics = Vec::new();
        for track in &mut self.tracks {
            track.plugin_state = None;
            let Some(fingerprint) = plugins
                .plugin_instances()
                .iter()
                .find(|candidate| candidate.track_name == track.name)
            else {
                continue;
            };
            let Some(format) = project_state_format(fingerprint.format) else {
                continue;
            };
            let Some(track_index) = session
                .tracks
                .iter()
                .position(|candidate| candidate.name == track.name)
            else {
                diagnostics.push(PluginStateDiagnostic::MissingPlugin {
                    track: track.name.clone(),
                });
                continue;
            };
            let authored_identity_sha256 = match authored_plugin_digest(fingerprint) {
                Ok(digest) => digest,
                Err(reason) => {
                    diagnostics.push(PluginStateDiagnostic::CaptureFailed {
                        track: track.name.clone(),
                        reason,
                    });
                    continue;
                }
            };
            let Some(host) = plugins
                .instruments
                .get_mut(track_index)
                .and_then(Option::as_mut)
            else {
                diagnostics.push(PluginStateDiagnostic::MissingPlugin {
                    track: track.name.clone(),
                });
                continue;
            };
            match host.capture_state(MAX_PLUGIN_STATE_BYTES) {
                Ok(Some(state)) => {
                    if ProjectPluginStateFormat::from(state.identity.format) != format {
                        diagnostics.push(PluginStateDiagnostic::CaptureFailed {
                            track: track.name.clone(),
                            reason:
                                "native host format disagrees with the authored plugin instance"
                                    .to_owned(),
                        });
                        continue;
                    }
                    track.plugin_state = Some(ProjectPluginState {
                        schema_version: PROJECT_PLUGIN_STATE_SCHEMA_VERSION,
                        format,
                        native_id: state.identity.stable_id,
                        authored_identity_sha256,
                        payload_sha256: sha256_hex(&state.payload),
                        payload_hex: encode_hex(&state.payload),
                    });
                }
                Ok(None) => diagnostics.push(PluginStateDiagnostic::Unsupported {
                    track: track.name.clone(),
                    format,
                }),
                Err(error) => diagnostics.push(PluginStateDiagnostic::CaptureFailed {
                    track: track.name.clone(),
                    reason: error.to_string(),
                }),
            }
        }
        diagnostics
    }

    /// Restore cooperative CLAP and VST3 state into prepared hosts before
    /// they enter a live runtime. Exact authored identity and native identity
    /// are both checked before untrusted bytes reach a plugin.
    pub fn restore_plugin_states(
        &self,
        session: &Session,
        plugins: &mut LivePlugins,
    ) -> Vec<PluginStateDiagnostic> {
        let mut diagnostics = Vec::new();
        for track in &self.tracks {
            let Some(record) = track.plugin_state.as_ref() else {
                continue;
            };
            let Some(fingerprint) = plugins
                .plugin_instances()
                .iter()
                .find(|candidate| candidate.track_name == track.name)
            else {
                diagnostics.push(PluginStateDiagnostic::MissingPlugin {
                    track: track.name.clone(),
                });
                continue;
            };
            let actual_identity = match authored_plugin_digest(fingerprint) {
                Ok(digest) => digest,
                Err(reason) => {
                    diagnostics.push(PluginStateDiagnostic::RestoreFailed {
                        track: track.name.clone(),
                        reason,
                    });
                    continue;
                }
            };
            if actual_identity != record.authored_identity_sha256
                || project_state_format(fingerprint.format) != Some(record.format)
            {
                diagnostics.push(PluginStateDiagnostic::IdentityMismatch {
                    track: track.name.clone(),
                    expected: record.authored_identity_sha256.clone(),
                    actual: actual_identity,
                });
                continue;
            }
            let Some(track_index) = session
                .tracks
                .iter()
                .position(|candidate| candidate.name == track.name)
            else {
                diagnostics.push(PluginStateDiagnostic::MissingPlugin {
                    track: track.name.clone(),
                });
                continue;
            };
            let payload = match decode_project_plugin_state(&track.name, record) {
                Ok(payload) => payload,
                Err(error) => {
                    diagnostics.push(PluginStateDiagnostic::RestoreFailed {
                        track: track.name.clone(),
                        reason: error.to_string(),
                    });
                    continue;
                }
            };
            let Some(host) = plugins
                .instruments
                .get_mut(track_index)
                .and_then(Option::as_mut)
            else {
                diagnostics.push(PluginStateDiagnostic::MissingPlugin {
                    track: track.name.clone(),
                });
                continue;
            };
            let state = OpaquePluginState {
                identity: PluginStateIdentity {
                    format: record.format.into(),
                    stable_id: record.native_id.clone(),
                },
                payload,
            };
            if let Err(error) = host.restore_state(&state, MAX_PLUGIN_STATE_BYTES) {
                diagnostics.push(PluginStateDiagnostic::RestoreFailed {
                    track: track.name.clone(),
                    reason: error.to_string(),
                });
            }
        }
        diagnostics
    }

    /// Build a project snapshot from a live runtime by locking its
    /// audio-thread state. Returns `None` only when the world mutex is
    /// poisoned (audio-thread panic).
    #[must_use]
    pub fn from_runtime(
        runtime: &LiveRuntime,
        source_file: &str,
        source_sha256: &str,
    ) -> Option<Self> {
        runtime.with_world(|session, plugins| {
            let mut project = Self::from_session(session, plugins, source_file, source_sha256);
            // Audio-side BPM is the live transport BPM, which can
            // differ from the source's `@bpm`. Snapshot it via the
            // runtime's metrics-side BPM (set by `SetBpm` commands).
            project.transport.bpm = Some(runtime.snapshot().bpm);
            // Click, per-channel synth program, and meter live on the
            // audio thread, so read them through the runtime's
            // control-side readers rather than the session snapshot.
            project.meter = Some(runtime.meter());
            project.click = runtime.click_state();
            project.synth_programs = runtime.synth_programs();
            project
        })
    }

    /// Read a project from `path`. The schema is strict: an unknown or
    /// missing field is a hard error rather than a silent default.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ProjectError> {
        let mut file = std::fs::File::open(path)?;
        let metadata_len = file.metadata()?.len();
        if metadata_len > MAX_PROJECT_FILE_BYTES {
            return Err(ProjectError::ProjectTooLarge {
                limit: MAX_PROJECT_FILE_BYTES,
                actual: metadata_len,
            });
        }
        let mut bytes = Vec::with_capacity(metadata_len as usize);
        file.by_ref()
            .take(MAX_PROJECT_FILE_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_PROJECT_FILE_BYTES {
            return Err(ProjectError::ProjectTooLarge {
                limit: MAX_PROJECT_FILE_BYTES,
                actual: bytes.len() as u64,
            });
        }
        let text = std::str::from_utf8(&bytes).map_err(|error| {
            ProjectError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, error))
        })?;
        let project: Self = serde_json::from_str(text)?;
        project.validate_plugin_states()?;
        Ok(project)
    }

    /// Write the project to `path`. Updates `updated_at` to the
    /// current time before serialising. The file is JSON with
    /// 2-space indentation and a trailing newline.
    ///
    /// The write is atomic: the bytes go to a uniquified sibling temp
    /// file in the same directory and then `rename` swings the target
    /// into place. On POSIX `rename(2)` is atomic with respect to other
    /// readers; concurrent saves to the same path therefore observe
    /// either the prior file or one of the new payloads, never a
    /// truncated mid-write file. The temp file is on the same
    /// filesystem as the destination so the rename never falls back to
    /// a copy.
    pub fn save(&mut self, path: impl AsRef<Path>) -> Result<(), ProjectError> {
        self.validate_plugin_states()?;
        self.updated_at = now_rfc3339();
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        if text.len() as u64 > MAX_PROJECT_FILE_BYTES {
            return Err(ProjectError::ProjectTooLarge {
                limit: MAX_PROJECT_FILE_BYTES,
                actual: text.len() as u64,
            });
        }
        let path = path.as_ref();
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        let file_name = path.file_name().map_or_else(
            || "project".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        // Uniquify the temp name so two concurrent saves do not stomp
        // each other's in-flight bytes. `pid + nanos + counter` is more
        // than enough entropy for an interactive `:save` storm.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let n = SAVE_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let tmp = parent.join(format!(".{file_name}.tmp-{pid}-{nanos}-{n}"));
        std::fs::write(&tmp, text.as_bytes())?;
        match std::fs::rename(&tmp, path) {
            Ok(()) => Ok(()),
            Err(err) => {
                // Best-effort cleanup; ignore the secondary error so the
                // primary rename failure is what the caller sees.
                let _ = std::fs::remove_file(&tmp);
                Err(err.into())
            }
        }
    }

    fn validate_plugin_states(&self) -> Result<(), ProjectError> {
        for track in &self.tracks {
            if let Some(state) = &track.plugin_state {
                let _ = decode_project_plugin_state(&track.name, state)?;
            }
        }
        Ok(())
    }

    /// Apply this project's state to `runtime`. Returns the list of
    /// non-fatal diagnostics (unknown track names, plugin parameters
    /// that could not be re-resolved). Mixer state always applies for
    /// tracks that match by name; sends and plugin overrides skip
    /// cleanly on mismatch.
    pub fn apply(&self, runtime: &LiveRuntime) -> Vec<ApplyDiagnostic> {
        self.apply_with_source(runtime, &self.source_sha256)
    }

    /// Apply this project's state, treating `actual_source_sha` as the
    /// SHA of the currently-loaded source. If the SHAs differ, an
    /// [`ApplyDiagnostic::SourceMismatch`] is recorded and apply
    /// proceeds with safe defaults (mixer state by name, no
    /// plugin-id-only overrides).
    pub fn apply_with_source(
        &self,
        runtime: &LiveRuntime,
        actual_source_sha: &str,
    ) -> Vec<ApplyDiagnostic> {
        let mut diagnostics = Vec::new();
        let source_matches = actual_source_sha == self.source_sha256;
        if !source_matches {
            diagnostics.push(ApplyDiagnostic::SourceMismatch {
                expected: self.source_sha256.clone(),
                actual: actual_source_sha.to_owned(),
            });
        }

        // A dead audio stream drains no commands, so restoring into it
        // would silently lose every knob. Abort before the first send
        // with a typed diagnostic rather than enqueueing into a channel
        // nothing consumes.
        if runtime.audio_stream_failed() {
            diagnostics.push(ApplyDiagnostic::StreamDead);
            return diagnostics;
        }

        // Restore commands are must-deliver: `runtime.send` blocks
        // briefly against the draining audio thread and returns a typed
        // `DeliveryError`. `deliver!` records a per-command diagnostic
        // on saturation and aborts the whole apply if the stream dies
        // mid-restore, so no restore command is ever silently dropped.
        macro_rules! deliver {
            ($cmd:expr, $label:expr) => {
                match runtime.send($cmd) {
                    Ok(()) => {}
                    Err(DeliveryError::ChannelFull) => {
                        diagnostics.push(ApplyDiagnostic::CommandDropped {
                            command: ($label).to_owned(),
                        });
                    }
                    Err(DeliveryError::StreamDead) => {
                        diagnostics.push(ApplyDiagnostic::StreamDead);
                        return diagnostics;
                    }
                }
            };
        }

        // Transport first so subsequent track-level changes land on the
        // correct tempo / quantize.
        if let Some(bpm) = self.transport.bpm {
            deliver!(Command::SetBpm(bpm), "SetBpm");
        }
        deliver!(
            Command::SetLaunchQuantize(self.transport.launch_quantize),
            "SetLaunchQuantize"
        );
        if let Some((beats_per_bar, beat_unit)) = self.meter {
            deliver!(
                Command::SetMeter {
                    beats_per_bar,
                    beat_unit,
                },
                "SetMeter"
            );
        }

        // Click and per-channel synth program are session-independent
        // audio-thread knobs; they resolve without the track view. Both
        // are skipped when the project did not capture them (`None` /
        // empty), so a click-less or synth-less project never clobbers
        // the live state.
        if let Some(click) = &self.click {
            deliver!(Command::SetClickEnabled(click.enabled), "SetClickEnabled");
            deliver!(Command::SetClickVolume(click.volume_db), "SetClickVolume");
            deliver!(
                Command::SetClickFrequency {
                    regular: click.regular_hz,
                    accent: click.accent_hz,
                },
                "SetClickFrequency"
            );
            deliver!(
                Command::SetClickAccentOn(click.accent_beat),
                "SetClickAccentOn"
            );
        }
        for (channel, preset) in &self.synth_programs {
            deliver!(
                Command::SetSynthProgram {
                    channel: *channel,
                    preset: preset.clone(),
                },
                "SetSynthProgram"
            );
        }

        // Snapshot the runtime's current track names (and per-name send
        // targets / plugin parameter ids) once, under one lock, so the
        // remainder of apply runs without locking.
        let view = runtime
            .with_world(|session, plugins| TrackResolverView::from_session(session, plugins));
        let Some(view) = view else {
            return diagnostics;
        };

        // Group mixer state, re-bound by name against the live groups.
        // Fader / pan are absolute; mute / solo are toggles, so compare
        // against the live flag (captured in the view) and only toggle
        // when the captured state differs.
        for group_state in &self.groups {
            let Some(&(index, live_mute, live_solo)) = view.groups.get(&group_state.name) else {
                diagnostics.push(ApplyDiagnostic::UnknownGroup {
                    name: group_state.name.clone(),
                });
                continue;
            };
            deliver!(
                Command::SetGroupVolume {
                    index,
                    db: group_state.volume_db,
                },
                "SetGroupVolume"
            );
            deliver!(
                Command::SetGroupPan {
                    index,
                    pan: group_state.pan,
                },
                "SetGroupPan"
            );
            if live_mute != group_state.mute {
                deliver!(Command::ToggleGroupMute { index }, "ToggleGroupMute");
            }
            if live_solo != group_state.solo {
                deliver!(Command::ToggleGroupSolo { index }, "ToggleGroupSolo");
            }
        }

        for track_state in &self.tracks {
            let Some(&track_idx) = view.name_to_index.get(&track_state.name) else {
                diagnostics.push(ApplyDiagnostic::UnknownTrack {
                    track: track_state.name.clone(),
                });
                continue;
            };
            deliver!(
                Command::SetVolume {
                    track: track_idx,
                    db: track_state.volume_db,
                },
                "SetVolume"
            );
            deliver!(
                Command::SetPan {
                    track: track_idx,
                    pan: track_state.pan,
                },
                "SetPan"
            );
            deliver!(
                Command::SetMute {
                    track: track_idx,
                    mute: track_state.mute,
                },
                "SetMute"
            );
            deliver!(
                Command::SetSolo {
                    track: track_idx,
                    solo: track_state.solo,
                },
                "SetSolo"
            );
            deliver!(
                Command::SetArm {
                    track: track_idx,
                    arm: track_state.arm,
                },
                "SetArm"
            );

            // Reset sends, then push the captured ones in order so the
            // result is deterministic regardless of what the live state
            // looked like before.
            deliver!(Command::ClearSends { track: track_idx }, "ClearSends");
            for send in &track_state.sends {
                let Some(&target_idx) = view.name_to_index.get(&send.target) else {
                    diagnostics.push(ApplyDiagnostic::UnknownSendTarget {
                        track: track_state.name.clone(),
                        target: send.target.clone(),
                    });
                    continue;
                };
                deliver!(
                    Command::AddSend {
                        track: track_idx,
                        target: target_idx,
                        amount_db: send.amount_db,
                        mode: send.mode,
                    },
                    "AddSend"
                );
                if !send.enabled {
                    // AddSend installs the slot enabled; flip after the
                    // fact. The send is the last one we just appended.
                    deliver!(
                        Command::SetSendEnabledByLast {
                            track: track_idx,
                            enabled: false,
                        },
                        "SetSendEnabledByLast"
                    );
                }
            }

            // Reset the insert chain, then re-push the captured slots in
            // order so the result is deterministic regardless of the live
            // state. Each `AddEffect` carries the slot's full state
            // (name, enabled flag, typed params), so no follow-up
            // enable / disable command is needed.
            deliver!(Command::ClearEffects { track: track_idx }, "ClearEffects");
            for slot in &track_state.effects {
                deliver!(
                    Command::AddEffect {
                        track: track_idx,
                        slot: Box::new(slot.clone()),
                    },
                    "AddEffect"
                );
            }

            // Plugin parameter overrides: re-resolve `param_name` against
            // the live host so we tolerate renumbering. Fall back to the
            // recorded `param_id` only when the source SHA matches (so
            // the plugin layout is known stable).
            let plugin_lookup = view.plugin_params.get(&track_idx);
            for ov in &track_state.plugin_param_overrides {
                let resolved = plugin_lookup
                    .and_then(|m| m.get(&ov.param_name).copied())
                    .or_else(|| {
                        if source_matches {
                            // Trust the captured id when source matches
                            // and the live host exposes it.
                            plugin_lookup
                                .and_then(|m| m.values().find(|&&id| id == ov.param_id).copied())
                        } else {
                            None
                        }
                    });
                match resolved {
                    Some(param_id) => deliver!(
                        Command::SetPluginParam {
                            track_idx,
                            param_id,
                            value: ov.value,
                        },
                        "SetPluginParam"
                    ),
                    None => diagnostics.push(ApplyDiagnostic::UnknownPluginParam {
                        track: track_state.name.clone(),
                        param_name: ov.param_name.clone(),
                    }),
                }
            }
        }

        diagnostics
    }

    /// Reconstruct every persisted audio take into `session` by reading
    /// its WAV asset back into the matching track's clip slot. `base_dir`
    /// is the directory the project file lives in; relative take paths
    /// resolve against it. Returns the non-fatal diagnostics for takes
    /// that could not be restored (unknown track, missing / unreadable
    /// WAV). Called before a runtime starts so a launched session plays
    /// the reloaded samples.
    pub fn inject_takes(&self, session: &mut Session, base_dir: &Path) -> Vec<TakeLoadDiagnostic> {
        let mut diagnostics = Vec::new();
        for track_state in &self.tracks {
            if track_state.takes.is_empty() {
                continue;
            }
            let Some(idx) = session
                .tracks
                .iter()
                .position(|t| t.name == track_state.name)
            else {
                for take in &track_state.takes {
                    diagnostics.push(TakeLoadDiagnostic::UnknownTrack {
                        track: track_state.name.clone(),
                        take: take.name.clone(),
                    });
                }
                continue;
            };
            for take in &track_state.takes {
                let candidate = PathBuf::from(&take.path);
                let path = if candidate.is_absolute() {
                    candidate
                } else {
                    base_dir.join(&candidate)
                };
                match Clip::from_take_wav(&take.name, &path) {
                    Ok(mut clip) => {
                        if let Clip::Audio { looping, warp, .. } = &mut clip {
                            *looping = take.looping;
                            *warp = take.warp;
                        }
                        let track = &mut session.tracks[idx];
                        if take.slot >= track.clip_slots.len() {
                            track.clip_slots.resize(take.slot + 1, None);
                        }
                        track.clip_slots[take.slot] = Some(clip);
                    }
                    Err(err) => diagnostics.push(TakeLoadDiagnostic::WavUnreadable {
                        track: track_state.name.clone(),
                        take: take.name.clone(),
                        path: path.to_string_lossy().into_owned(),
                        reason: err.to_string(),
                    }),
                }
            }
        }
        diagnostics
    }

    /// SHA-256 hex digest used to detect drift between two captures of
    /// the same project. Computed deterministically over the
    /// canonical-serialised body (excluding `created_at` / `updated_at`
    /// so two captures of the same live state hash equal).
    #[must_use]
    pub fn content_hash(&self) -> String {
        let mut canonical = self.clone();
        canonical.created_at.clear();
        canonical.updated_at.clear();
        let bytes = serde_json::to_vec(&canonical).unwrap_or_default();
        sha256_hex(&bytes)
    }
}

/// Lookup table built once per apply so the per-track loop runs
/// without locking the audio-thread world more than once.
struct TrackResolverView {
    name_to_index: std::collections::BTreeMap<String, usize>,
    /// For each track index that owns a plugin host, the host's
    /// `param_name -> param_id` table.
    plugin_params: std::collections::BTreeMap<usize, std::collections::BTreeMap<String, u32>>,
    /// Group name to `(index, mute, solo)` so apply can address a group
    /// by index and decide whether the toggle-style mute / solo need
    /// flipping to reach the captured state.
    groups: std::collections::BTreeMap<String, (usize, bool, bool)>,
}

impl TrackResolverView {
    fn from_session(session: &Session, plugins: &dyn TrackPluginParams) -> Self {
        let mut name_to_index = std::collections::BTreeMap::new();
        for (i, t) in session.tracks.iter().enumerate() {
            // Last-write-wins on duplicates so the deterministic apply
            // path still has a definite resolution.
            name_to_index.insert(t.name.clone(), i);
        }
        let mut groups = std::collections::BTreeMap::new();
        for (i, g) in session.groups.iter().enumerate() {
            groups.insert(g.name.clone(), (i, g.mute, g.solo));
        }
        let mut plugin_params = std::collections::BTreeMap::new();
        for idx in 0..session.tracks.len() {
            if let Some(params) = plugins.track_params(idx) {
                let mut table = std::collections::BTreeMap::new();
                for p in params {
                    table.insert(p.name, p.id);
                }
                if !table.is_empty() {
                    plugin_params.insert(idx, table);
                }
            }
        }
        Self {
            name_to_index,
            plugin_params,
            groups,
        }
    }
}

/// Render a [`Project`] -> [`Project`] diff as a list of one-line
/// human-readable strings. Lines are stable-sorted so two diffs of the
/// same change set compare equal.
#[must_use]
pub fn diff(before: &Project, after: &Project) -> Vec<String> {
    let mut lines = Vec::new();
    if before.source_file != after.source_file {
        lines.push(format!(
            "source_file: {} -> {}",
            before.source_file, after.source_file
        ));
    }
    if before.source_sha256 != after.source_sha256 {
        lines.push(format!(
            "source_sha256: {} -> {}",
            short_sha(&before.source_sha256),
            short_sha(&after.source_sha256)
        ));
    }
    if before.transport != after.transport {
        if before.transport.bpm != after.transport.bpm {
            lines.push(format!(
                "transport.bpm: {:?} -> {:?}",
                before.transport.bpm, after.transport.bpm
            ));
        }
        if before.transport.launch_quantize != after.transport.launch_quantize {
            lines.push(format!(
                "transport.launch_quantize: {:?} -> {:?}",
                before.transport.launch_quantize, after.transport.launch_quantize
            ));
        }
    }
    if before.meter != after.meter {
        lines.push(format!("meter: {:?} -> {:?}", before.meter, after.meter));
    }
    if before.click != after.click {
        lines.push(format!(
            "click: {:?} -> {:?}",
            before.click.as_ref().map(|c| c.enabled),
            after.click.as_ref().map(|c| c.enabled)
        ));
    }
    if before.synth_programs != after.synth_programs {
        lines.push(format!(
            "synth_programs: {} -> {} channel(s)",
            before.synth_programs.len(),
            after.synth_programs.len()
        ));
    }
    diff_groups(&before.groups, &after.groups, &mut lines);
    let before_tracks: std::collections::BTreeMap<&str, &TrackState> =
        before.tracks.iter().map(|t| (t.name.as_str(), t)).collect();
    let after_tracks: std::collections::BTreeMap<&str, &TrackState> =
        after.tracks.iter().map(|t| (t.name.as_str(), t)).collect();
    let mut all_names: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    all_names.extend(before_tracks.keys().copied());
    all_names.extend(after_tracks.keys().copied());
    for name in all_names {
        match (before_tracks.get(name), after_tracks.get(name)) {
            (Some(b), Some(a)) => diff_track(name, b, a, &mut lines),
            (Some(_), None) => lines.push(format!("track `{name}`: removed")),
            (None, Some(_)) => lines.push(format!("track `{name}`: added")),
            (None, None) => {}
        }
    }
    lines
}

fn diff_groups(before: &[GroupState], after: &[GroupState], lines: &mut Vec<String>) {
    let before_by_name: std::collections::BTreeMap<&str, &GroupState> =
        before.iter().map(|g| (g.name.as_str(), g)).collect();
    let after_by_name: std::collections::BTreeMap<&str, &GroupState> =
        after.iter().map(|g| (g.name.as_str(), g)).collect();
    let mut names: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    names.extend(before_by_name.keys().copied());
    names.extend(after_by_name.keys().copied());
    for name in names {
        match (before_by_name.get(name), after_by_name.get(name)) {
            (Some(b), Some(a)) => {
                if (b.volume_db - a.volume_db).abs() > f32::EPSILON {
                    lines.push(format!(
                        "group `{name}`.volume_db: {:.3} -> {:.3}",
                        b.volume_db, a.volume_db
                    ));
                }
                if (b.pan - a.pan).abs() > f32::EPSILON {
                    lines.push(format!("group `{name}`.pan: {:.3} -> {:.3}", b.pan, a.pan));
                }
                for (field, bv, av) in [("mute", b.mute, a.mute), ("solo", b.solo, a.solo)] {
                    if bv != av {
                        lines.push(format!("group `{name}`.{field}: {bv} -> {av}"));
                    }
                }
            }
            (Some(_), None) => lines.push(format!("group `{name}`: removed")),
            (None, Some(_)) => lines.push(format!("group `{name}`: added")),
            (None, None) => {}
        }
    }
}

fn diff_track(name: &str, before: &TrackState, after: &TrackState, lines: &mut Vec<String>) {
    if (before.volume_db - after.volume_db).abs() > f32::EPSILON {
        lines.push(format!(
            "track `{name}`.volume_db: {:.3} -> {:.3}",
            before.volume_db, after.volume_db
        ));
    }
    if (before.pan - after.pan).abs() > f32::EPSILON {
        lines.push(format!(
            "track `{name}`.pan: {:.3} -> {:.3}",
            before.pan, after.pan
        ));
    }
    for (field, b, a) in [
        ("mute", before.mute, after.mute),
        ("solo", before.solo, after.solo),
        ("arm", before.arm, after.arm),
    ] {
        if b != a {
            lines.push(format!("track `{name}`.{field}: {b} -> {a}"));
        }
    }
    if before.sends != after.sends {
        lines.push(format!(
            "track `{name}`.sends: {} -> {} slot(s)",
            before.sends.len(),
            after.sends.len()
        ));
    }
    if before.plugin_param_overrides != after.plugin_param_overrides {
        lines.push(format!(
            "track `{name}`.plugin_param_overrides: {} -> {} entries",
            before.plugin_param_overrides.len(),
            after.plugin_param_overrides.len()
        ));
    }
    if before.plugin_state != after.plugin_state {
        lines.push(format!(
            "track `{name}`.plugin_state: {} -> {}",
            plugin_state_diff_label(before.plugin_state.as_ref()),
            plugin_state_diff_label(after.plugin_state.as_ref())
        ));
    }
    if before.effects != after.effects {
        lines.push(format!(
            "track `{name}`.effects: {} -> {} slot(s)",
            before.effects.len(),
            after.effects.len()
        ));
    }
    if before.takes != after.takes {
        lines.push(format!(
            "track `{name}`.takes: {} -> {} take(s)",
            before.takes.len(),
            after.takes.len()
        ));
    }
}

fn plugin_state_diff_label(state: Option<&ProjectPluginState>) -> String {
    state.map_or_else(
        || "absent".to_owned(),
        |state| {
            format!(
                "{:?}:{}:{}",
                state.format,
                state.native_id,
                short_sha(&state.payload_sha256)
            )
        },
    )
}

/// Non-fatal diagnostic from [`Project::inject_takes`]: a persisted
/// take that could not be restored into the session.
#[derive(Debug, Clone, PartialEq)]
pub enum TakeLoadDiagnostic {
    /// The project named a track that does not exist in the session.
    UnknownTrack {
        /// Track name from the project file.
        track: String,
        /// Take name that was dropped.
        take: String,
    },
    /// The take's WAV asset could not be read.
    WavUnreadable {
        /// Owning track name.
        track: String,
        /// Take name.
        take: String,
        /// Resolved WAV path.
        path: String,
        /// Underlying I/O / decode error.
        reason: String,
    },
}

impl TakeLoadDiagnostic {
    /// Human-readable summary, suitable for stderr / status bars.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::UnknownTrack { track, take } => {
                format!("take `{take}` references unknown track `{track}`; dropped")
            }
            Self::WavUnreadable {
                track,
                take,
                path,
                reason,
            } => format!(
                "take `{take}` on track `{track}` could not load its WAV `{path}`: {reason}"
            ),
        }
    }
}

/// Capture the persisted audio takes on `track`, in slot order. Only
/// audio clips that were written to a WAV asset (`path` set) are
/// captured; a take still held only in RAM is skipped until it is
/// persisted.
fn capture_takes(track: &crate::track::Track) -> Vec<AudioTakeState> {
    let mut takes = Vec::new();
    for (slot, clip) in track.clip_slots.iter().enumerate() {
        if let Some(Clip::Audio {
            name,
            samples,
            channels,
            sample_rate,
            warp,
            looping,
            path: Some(path),
        }) = clip
        {
            let frame_count = samples.len() / usize::from((*channels).max(1));
            takes.push(AudioTakeState {
                slot,
                name: name.clone(),
                path: path.to_string_lossy().into_owned(),
                channels: *channels,
                sample_rate: *sample_rate,
                frame_count,
                looping: *looping,
                warp: *warp,
            });
        }
    }
    takes
}

fn capture_plugin_params(
    plugins: &dyn TrackPluginParams,
    track_idx: usize,
) -> Vec<PluginParamOverride> {
    let Some(params) = plugins.track_params(track_idx) else {
        return Vec::new();
    };
    let mut out: Vec<PluginParamOverride> = params
        .into_iter()
        // Drop read-only / hidden parameters: they can't be overridden,
        // they would only bloat the project file.
        .filter(|p| !p.flags.is_readonly)
        .map(|p| PluginParamOverride {
            param_id: p.id,
            param_name: p.name,
            value: p.value,
        })
        .collect();
    out.sort_by_key(|o| o.param_id);
    out
}

fn project_state_format(format: AuthoredPluginFormat) -> Option<ProjectPluginStateFormat> {
    match format {
        AuthoredPluginFormat::Clap => Some(ProjectPluginStateFormat::Clap),
        AuthoredPluginFormat::Vst3 => Some(ProjectPluginStateFormat::Vst3),
        AuthoredPluginFormat::BuiltinSynth | AuthoredPluginFormat::BuiltinEffect => None,
    }
}

fn authored_plugin_digest(fingerprint: &PluginInstanceFingerprint) -> Result<String, String> {
    let identity = fingerprint.identity().map_err(|error| error.to_string())?;
    Ok(encode_hex(&identity.authored.bytes()))
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(encoded, "{byte:02x}");
    }
    encoded
}

fn decode_hex(track: &str, source: &str) -> Result<Vec<u8>, ProjectError> {
    if source.len() > MAX_PLUGIN_STATE_BYTES.saturating_mul(2) {
        return Err(ProjectError::InvalidPluginState {
            track: track.to_owned(),
            reason: format!("hex payload exceeds the {MAX_PLUGIN_STATE_BYTES}-byte decoded limit"),
        });
    }
    if !source.len().is_multiple_of(2) {
        return Err(ProjectError::InvalidPluginState {
            track: track.to_owned(),
            reason: "hex payload has odd length".to_owned(),
        });
    }
    let mut bytes = Vec::with_capacity(source.len() / 2);
    for pair in source.as_bytes().chunks_exact(2) {
        let high = decode_hex_nibble(pair[0]).ok_or_else(|| ProjectError::InvalidPluginState {
            track: track.to_owned(),
            reason: "payload is not lowercase hexadecimal".to_owned(),
        })?;
        let low = decode_hex_nibble(pair[1]).ok_or_else(|| ProjectError::InvalidPluginState {
            track: track.to_owned(),
            reason: "payload is not lowercase hexadecimal".to_owned(),
        })?;
        bytes.push((high << 4) | low);
    }
    Ok(bytes)
}

fn decode_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn valid_sha256(source: &str) -> bool {
    source.len() == 64
        && source
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn decode_project_plugin_state(
    track: &str,
    state: &ProjectPluginState,
) -> Result<Vec<u8>, ProjectError> {
    if state.schema_version != PROJECT_PLUGIN_STATE_SCHEMA_VERSION {
        return Err(ProjectError::InvalidPluginState {
            track: track.to_owned(),
            reason: format!("unsupported schema version {}", state.schema_version),
        });
    }
    if state.native_id.is_empty() {
        return Err(ProjectError::InvalidPluginState {
            track: track.to_owned(),
            reason: "native plugin identity is empty".to_owned(),
        });
    }
    if !valid_sha256(&state.authored_identity_sha256) {
        return Err(ProjectError::InvalidPluginState {
            track: track.to_owned(),
            reason: "authored identity digest is not lowercase SHA-256".to_owned(),
        });
    }
    if !valid_sha256(&state.payload_sha256) {
        return Err(ProjectError::InvalidPluginState {
            track: track.to_owned(),
            reason: "payload digest is not lowercase SHA-256".to_owned(),
        });
    }
    let payload = decode_hex(track, &state.payload_hex)?;
    let actual = sha256_hex(&payload);
    if actual != state.payload_sha256 {
        return Err(ProjectError::InvalidPluginState {
            track: track.to_owned(),
            reason: format!(
                "payload digest mismatch: expected {}, got {}",
                short_sha(&state.payload_sha256),
                short_sha(&actual)
            ),
        });
    }
    Ok(payload)
}

/// Compute the SHA-256 hex digest of `bytes`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn short_sha(s: &str) -> String {
    let take = s.chars().take(12).collect::<String>();
    if s.len() > 12 {
        format!("{take}...")
    } else {
        take
    }
}

/// RFC3339 UTC timestamp from `SystemTime::now()`.
///
/// Produces strings of the form `2026-05-14T12:34:56Z`. Implemented
/// without pulling a date-time crate so the project layer's
/// dependency footprint stays minimal.
#[must_use]
pub fn now_rfc3339() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as i64;
    format_unix_seconds_utc(secs)
}

fn format_unix_seconds_utc(secs: i64) -> String {
    // Civil-from-days algorithm by Howard Hinnant
    // (https://howardhinnant.github.io/date_algorithms.html). Splits a
    // signed Unix-epoch seconds count into the calendar fields used by
    // RFC3339 / ISO8601 without pulling a date-time crate.
    let days = secs.div_euclid(86_400);
    let time = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    let hour = time / 3600;
    let minute = (time % 3600) / 60;
    let second = time % 60;
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::Track;

    fn small_session() -> Session {
        let mut s = Session::new("piece");
        s.add_track(Track::midi("lead", 0));
        s.add_track(Track::send_return("reverb_bus"));
        s
    }

    #[test]
    fn insert_effects_survive_capture_and_serde_round_trip() {
        use crate::effect::{EffectKind, EffectSlot};
        // Simulate a live insert-effect mutation on `lead`, then capture
        // and JSON round-trip the project. The chain must survive.
        let mut session = small_session();
        session.tracks[0]
            .effects
            .push(EffectSlot::new(EffectKind::Saturator(
                neume_dsp::SaturatorParams::default(),
            )));
        let plugins = LivePlugins::empty();
        let project = Project::from_session(&session, &plugins, "piece.neu", "sha");
        let lead = project.tracks.iter().find(|t| t.name == "lead").unwrap();
        assert_eq!(lead.effects.len(), 1, "captured insert chain missing");

        let json = serde_json::to_string(&project).unwrap();
        let back: Project = serde_json::from_str(&json).unwrap();
        let lead_back = back.tracks.iter().find(|t| t.name == "lead").unwrap();
        assert_eq!(
            lead_back.effects, lead.effects,
            "insert chain lost on reload"
        );
    }

    #[test]
    fn capture_round_trips_basic_mixer_state() {
        let mut session = small_session();
        session.tracks[0].volume_db = -3.0;
        session.tracks[0].pan = 0.25;
        session.tracks[0].mute = true;
        session.tracks[0]
            .sends
            .push(crate::track::SendSlot::new(1, -12.0, SendMode::Post));
        let plugins = LivePlugins::empty_for(session.tracks.len());
        let project = Project::from_session(&session, &plugins, "piece.neu", "abc");
        let lead = &project.tracks[0];
        assert_eq!(lead.name, "lead");
        assert!((lead.volume_db + 3.0).abs() < f32::EPSILON);
        assert!((lead.pan - 0.25).abs() < f32::EPSILON);
        assert!(lead.mute);
        assert_eq!(lead.sends.len(), 1);
        assert_eq!(lead.sends[0].target, "reverb_bus");
        assert!((lead.sends[0].amount_db + 12.0).abs() < f32::EPSILON);
        let json = serde_json::to_string_pretty(&project).unwrap();
        let restored: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.tracks, project.tracks);
        assert_eq!(restored.source_sha256, "abc");
    }

    #[test]
    fn diff_reports_changed_fields() {
        let session = small_session();
        let plugins = LivePlugins::empty();
        let before = Project::from_session(&session, &plugins, "piece.neu", "abc");
        let mut after = before.clone();
        after.tracks[0].volume_db = -6.0;
        after.tracks[0].mute = true;
        let lines = diff(&before, &after);
        assert!(lines.iter().any(|l| l.contains("volume_db")), "{lines:?}");
        assert!(
            lines
                .iter()
                .any(|l| l.contains("mute") && l.contains("false -> true")),
            "{lines:?}"
        );
    }

    #[test]
    fn diff_identifies_changed_plugin_state_without_printing_opaque_bytes() {
        let session = small_session();
        let plugins = LivePlugins::empty();
        let mut before = Project::from_session(&session, &plugins, "piece.neu", "abc");
        let mut after = before.clone();
        let state = |payload_sha256: &str, payload_hex: &str| ProjectPluginState {
            schema_version: PROJECT_PLUGIN_STATE_SCHEMA_VERSION,
            format: ProjectPluginStateFormat::Clap,
            native_id: "org.example.instrument".to_owned(),
            authored_identity_sha256: "a".repeat(64),
            payload_sha256: payload_sha256.to_owned(),
            payload_hex: payload_hex.to_owned(),
        };
        before.tracks[0].plugin_state = Some(state(&"b".repeat(64), "0102"));
        after.tracks[0].plugin_state = Some(state(&"c".repeat(64), "0304"));

        let lines = diff(&before, &after);

        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("Clap:org.example.instrument:bbbbbbbbbbbb"));
        assert!(lines[0].contains("Clap:org.example.instrument:cccccccccccc"));
        assert!(!lines[0].contains("0102"));
        assert!(!lines[0].contains("0304"));
    }

    #[test]
    fn content_hash_excludes_timestamps() {
        let session = small_session();
        let plugins = LivePlugins::empty();
        let mut a = Project::from_session(&session, &plugins, "piece.neu", "abc");
        let mut b = a.clone();
        b.created_at = "different".into();
        b.updated_at = "different".into();
        assert_eq!(a.content_hash(), b.content_hash());
        a.tracks[0].volume_db = -9.0;
        assert_ne!(a.content_hash(), b.content_hash());
    }

    #[test]
    fn sha256_hex_known_vector() {
        // "abc" -> ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn rfc3339_now_has_expected_shape() {
        let s = now_rfc3339();
        assert_eq!(s.len(), 20, "{s}");
        assert!(s.ends_with('Z'), "{s}");
        assert_eq!(&s[4..5], "-");
        assert_eq!(&s[7..8], "-");
        assert_eq!(&s[10..11], "T");
        assert_eq!(&s[13..14], ":");
        assert_eq!(&s[16..17], ":");
    }

    #[test]
    fn source_mismatch_diagnostic_summary_mentions_both_shas() {
        let d = ApplyDiagnostic::SourceMismatch {
            expected: "abcdef0123456789".into(),
            actual: "fedcba9876543210".into(),
        };
        let s = d.summary();
        assert!(s.contains("abcdef012345"));
        assert!(s.contains("fedcba987654"));
        assert!(s.contains("source SHA mismatch"));
    }

    #[test]
    fn unknown_track_diagnostic_names_the_track() {
        let d = ApplyDiagnostic::UnknownTrack {
            track: "ghost".into(),
        };
        assert!(d.summary().contains("ghost"));
    }

    #[test]
    fn diff_reports_added_and_removed_tracks() {
        let session = small_session();
        let plugins = LivePlugins::empty();
        let mut before = Project::from_session(&session, &plugins, "piece.neu", "abc");
        let mut after = before.clone();
        after.tracks.push(TrackState {
            name: "new_track".into(),
            volume_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
            arm: false,
            sends: Vec::new(),
            plugin_param_overrides: Vec::new(),
            plugin_state: None,
            effects: Vec::new(),
            takes: Vec::new(),
        });
        let lines = diff(&before, &after);
        assert!(
            lines
                .iter()
                .any(|l| l.contains("new_track") && l.contains("added"))
        );
        // And removal.
        before.tracks.push(TrackState {
            name: "gone".into(),
            volume_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
            arm: false,
            sends: Vec::new(),
            plugin_param_overrides: Vec::new(),
            plugin_state: None,
            effects: Vec::new(),
            takes: Vec::new(),
        });
        let lines = diff(&before, &after);
        assert!(
            lines
                .iter()
                .any(|l| l.contains("gone") && l.contains("removed"))
        );
    }

    /// Session with one `synth:`-routed track on channel 0 and one VCA
    /// group named `drums` for the group / synth capture paths.
    fn grouped_session() -> Session {
        let mut s = Session::new("piece");
        let mut lead = Track::midi("lead", 1);
        lead.output = "synth:default".into();
        lead.midi_channel = 0;
        s.add_track(lead);
        s.groups
            .push(crate::session::Group::vca("drums", vec!["lead".into()]));
        s
    }

    /// Start a runtime on the default audio device, or `None` in a
    /// headless environment (typical CI) where no device opens.
    fn try_start_runtime(session: Session) -> Option<LiveRuntime> {
        LiveRuntime::start(session, &crate::runtime::RuntimeOptions::default()).ok()
    }

    /// Poll `cond` for up to a second, giving the audio thread time to
    /// drain the command channel before we read back a knob.
    fn wait_until(cond: impl Fn() -> bool) -> bool {
        for _ in 0..100 {
            if cond() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        cond()
    }

    /// A session with `n` named tracks each carrying a distinct,
    /// non-default volume, so `apply` issues well over the 256-slot
    /// channel capacity (about six commands per track) and every
    /// delivered `SetVolume` is observable by reading the volume back.
    fn many_track_session(n: usize) -> Session {
        let mut s = Session::new("many");
        for i in 0..n {
            let mut t = Track::midi(&format!("t{i}"), 0);
            t.output = "synth:default".into();
            // Distinct and non-zero so a delivered SetVolume is
            // distinguishable from the runtime's default 0 dB.
            t.volume_db = -1.0 - (i as f32) * 0.1;
            s.add_track(t);
        }
        s
    }

    /// Count tracks in `recap` whose captured volume matches `want`
    /// (compared by track name).
    fn matching_volumes(recap: &Project, want: &Project) -> usize {
        want.tracks
            .iter()
            .filter(|w| {
                recap
                    .tracks
                    .iter()
                    .find(|r| r.name == w.name)
                    .is_some_and(|r| (r.volume_db - w.volume_db).abs() < f32::EPSILON)
            })
            .count()
    }

    /// A capture of a `>256`-command session applied to a live runtime
    /// is delivered without any *silent* drop: every `SetVolume` in the
    /// burst is either delivered (observable when the volume reads back)
    /// or accounted for by a `CommandDropped` diagnostic, so delivered +
    /// reported equals the full track count. The must-deliver `send`
    /// blocks briefly against the draining audio thread; a saturated
    /// channel surfaces a diagnostic rather than losing state silently.
    /// Skipped cleanly when no audio device is available.
    #[test]
    fn large_apply_has_no_silent_drop() {
        let session = many_track_session(60);
        let n = session.tracks.len();
        let plugins = LivePlugins::empty_for(n);
        let project = Project::from_session(&session, &plugins, "many.neu", "abc");
        // 60 tracks * ~6 commands each is comfortably past the 256-slot
        // channel, so a fire-and-forget path would overflow.
        assert!(n * 5 > 256);

        let Some(runtime) = try_start_runtime(many_track_session(n)) else {
            eprintln!("skipping large-apply delivery: no audio device available");
            return;
        };
        let diagnostics = project.apply_with_source(&runtime, "abc");
        // A healthy stream never aborts the whole apply.
        assert!(
            !diagnostics.contains(&ApplyDiagnostic::StreamDead),
            "healthy stream must not report StreamDead, got {diagnostics:?}"
        );
        let volume_drops = diagnostics
            .iter()
            .filter(|d| matches!(d, ApplyDiagnostic::CommandDropped { command } if command == "SetVolume"))
            .count();
        let want_delivered = n - volume_drops;
        // Every SetVolume that was not reported dropped must actually
        // reach the audio thread; poll until the drainer has applied
        // exactly that many. Equality (never fewer, never more) is the
        // no-silent-drop invariant: delivered + reported == n.
        let ok = wait_until(|| {
            runtime
                .capture_project("many.neu", "abc")
                .is_some_and(|recap| matching_volumes(&recap, &project) == want_delivered)
        });
        assert!(
            ok,
            "delivered SetVolume + reported drops ({volume_drops}) must equal {n}; \
             a silent drop would leave the count short"
        );
    }

    /// Applying to a runtime whose audio stream has died aborts early
    /// with a typed `StreamDead` diagnostic instead of enqueueing
    /// restore commands nothing would drain. Skipped cleanly when no
    /// audio device is available.
    #[test]
    fn apply_aborts_on_dead_stream() {
        let session = small_session();
        let plugins = LivePlugins::empty_for(session.tracks.len());
        let project = Project::from_session(&session, &plugins, "piece.neu", "abc");

        let Some(runtime) = try_start_runtime(small_session()) else {
            eprintln!("skipping dead-stream abort: no audio device available");
            return;
        };
        runtime.simulate_stream_failure();
        let diagnostics = project.apply_with_source(&runtime, "abc");
        assert!(
            diagnostics.contains(&ApplyDiagnostic::StreamDead),
            "a dead stream must surface StreamDead, got {diagnostics:?}"
        );
        assert!(
            !diagnostics
                .iter()
                .any(|d| matches!(d, ApplyDiagnostic::CommandDropped { .. })),
            "apply must abort before per-command sends, got {diagnostics:?}"
        );
    }

    #[test]
    fn captures_groups_click_synth_meter() {
        // Group state lives on the session, so `from_session` captures
        // it with no audio device needed.
        let mut session = grouped_session();
        session.groups[0].volume_db = -4.0;
        session.groups[0].pan = 0.3;
        session.groups[0].mute = true;
        let plugins = LivePlugins::empty_for(session.tracks.len());
        let mut project = Project::from_session(&session, &plugins, "piece.neu", "abc");
        assert_eq!(project.groups.len(), 1);
        assert_eq!(project.groups[0].name, "drums");
        assert!((project.groups[0].volume_db + 4.0).abs() < f32::EPSILON);
        assert!((project.groups[0].pan - 0.3).abs() < f32::EPSILON);
        assert!(project.groups[0].mute);

        // Click / synth / meter live outside the session; populate them
        // as a capture would so the whole document survives serde.
        project.click = Some(ClickState {
            enabled: true,
            volume_db: -6.0,
            regular_hz: 1200.0,
            accent_hz: 1800.0,
            accent_beat: 2,
        });
        project.synth_programs = vec![(0, "epiano".to_owned())];
        project.meter = Some((3, 4));
        let json = serde_json::to_string_pretty(&project).unwrap();
        let restored: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, project);
        assert_eq!(restored.groups, project.groups);
        assert_eq!(restored.click, project.click);
        assert_eq!(restored.synth_programs, project.synth_programs);
        assert_eq!(restored.meter, project.meter);
        // content_hash is stable across two captures of identical state
        // including the new fields.
        assert_eq!(restored.content_hash(), project.content_hash());

        // Full live capture + apply reaches every knob when an audio
        // device is present; skip cleanly in headless CI.
        let Some(runtime) = try_start_runtime(grouped_session()) else {
            eprintln!("skipping live cycle: no audio device available");
            return;
        };
        runtime.set_group_volume(0, -4.0);
        runtime.toggle_group_mute(0);
        runtime.set_click_enabled(true);
        runtime.set_click_volume(-6.0);
        runtime.set_synth_program(0, "epiano");
        runtime.set_meter(3, 4);
        assert!(
            wait_until(|| runtime.meter() == (3, 4)),
            "meter command never drained"
        );
        let captured = runtime.capture_project("piece.neu", "abc").unwrap();
        assert_eq!(captured.meter, Some((3, 4)));
        let click = captured.click.clone().expect("click captured");
        assert!(click.enabled);
        assert!((click.volume_db + 6.0).abs() < 1e-3);
        assert!(
            captured
                .synth_programs
                .iter()
                .any(|(ch, p)| *ch == 0 && p == "epiano"),
            "synth program not captured: {:?}",
            captured.synth_programs
        );
        let g = captured
            .groups
            .iter()
            .find(|g| g.name == "drums")
            .expect("group captured");
        assert!((g.volume_db + 4.0).abs() < 1e-3);
        assert!(g.mute);
        drop(runtime);

        // Apply the captured project to a fresh runtime and re-capture;
        // every knob reaches the captured value.
        let Some(fresh) = try_start_runtime(grouped_session()) else {
            return;
        };
        let _ = captured.apply(&fresh);
        assert!(
            wait_until(|| fresh.meter() == (3, 4)),
            "meter not applied to fresh runtime"
        );
        let recap = fresh.capture_project("piece.neu", "abc").unwrap();
        assert_eq!(recap.meter, captured.meter);
        assert_eq!(
            recap.click.map(|c| c.enabled),
            captured.click.map(|c| c.enabled)
        );
        assert_eq!(recap.synth_programs, captured.synth_programs);
        let rg = recap.groups.iter().find(|g| g.name == "drums").unwrap();
        assert!((rg.volume_db + 4.0).abs() < 1e-3);
        assert!(rg.mute);
    }

    #[test]
    fn load_rejects_unknown_field() {
        // `deny_unknown_fields` makes a stray top-level key a hard
        // error rather than a silently dropped field.
        let base =
            Project::from_session(&small_session(), &LivePlugins::empty(), "piece.neu", "abc");
        let mut value: serde_json::Value = serde_json::to_value(&base).unwrap();
        value
            .as_object_mut()
            .unwrap()
            .insert("stray".into(), serde_json::json!("nope"));
        let text = serde_json::to_string(&value).unwrap();
        let err = serde_json::from_str::<Project>(&text).unwrap_err();
        assert!(err.to_string().contains("stray"), "{err}");
    }

    #[test]
    fn load_rejects_missing_field() {
        // Every field is required under the strict schema: dropping one
        // fails the deserialize instead of defaulting it.
        let base =
            Project::from_session(&small_session(), &LivePlugins::empty(), "piece.neu", "abc");
        let mut value: serde_json::Value = serde_json::to_value(&base).unwrap();
        value.as_object_mut().unwrap().remove("groups");
        let text = serde_json::to_string(&value).unwrap();
        let err = serde_json::from_str::<Project>(&text).unwrap_err();
        assert!(err.to_string().contains("groups"), "{err}");
    }
}
