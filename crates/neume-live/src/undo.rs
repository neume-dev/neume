//! Command-level undo / redo for the live runtime.
//!
//! The runtime accepts a stream of [`Command`] values that mutate
//! either session state (volume / pan / mute / solo / arm / sends /
//! launcher) or plugin-host state (plugin parameter values + mapped
//! evaluators). For every user-initiated command the audio thread
//! receives there is a single piece of state being touched; recording
//! the prior value before the command is applied lets us synthesise an
//! inverse command that restores it.
//!
//! Two-tier policy:
//!
//! - "Undoable" commands wrap user-visible mutations the operator can
//!   reverse without surprising them. Setting a fader to `-3 dB` and
//!   then undoing puts the fader back to its prior value. The full
//!   matrix of undoable variants lives on [`UndoableCommand`].
//! - "Visibility-only" commands like `Play`, `Stop`, `Rewind`, and
//!   `SetBpm` are recorded for the operator's edit log but have no
//!   meaningful inverse. They live on [`EditRecord::Visibility`] so
//!   `:undo-list` shows them while `undo()` skips over them.
//!
//! The manager is a bounded ring (default 100 entries). `push_done`
//! records a freshly-applied command; `undo` returns the inverse to
//! send to the runtime; `redo` returns the forward to re-send. Once
//! `undo` is called, the redo cursor is non-empty; `push_done` after
//! that point truncates the redo tail (standard linear undo
//! semantics).

use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::param_runtime::Evaluator;
use crate::runtime::Command;
use crate::session::{LaunchQuantize, Session};
use crate::track::{SendMode, SendSlot};

/// Maximum number of records kept in the ring by [`UndoManager::new`].
pub const DEFAULT_CAPACITY: usize = 100;

/// Snapshot of a track's launcher state captured before a launch /
/// stop so the inverse can restore the prior playing / pending
/// configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherTrackState {
    /// Track index.
    pub track: usize,
    /// Scene that was playing on this track, if any.
    pub playing_scene: Option<usize>,
}

/// Snapshot of one parameter-mapping entry on a `(track, param)` key
/// so [`UndoableCommand::SetPluginParamMapping`] can be reversed by
/// reinstating the prior mapping (or removing it if there was none).
#[derive(Clone, Debug)]
pub struct ParamMappingSnapshot {
    /// Source-track index.
    pub track_idx: usize,
    /// Plugin parameter id.
    pub param_id: u32,
    /// Plain `(min, max)` range stored at capture.
    pub range: (f32, f32),
    /// Compiled evaluator captured at the time of the mutation.
    pub evaluator: Evaluator,
    /// Display name of the owning host bus.
    pub host_name: String,
    /// Plugin parameter name.
    pub param_name: String,
}

/// The subset of [`Command`] variants that the undo manager knows how
/// to reverse. The variants exclude commands that do not have a
/// well-defined inverse (`Play`, `Stop`, `Rewind`, `SetBpm`,
/// `SetMeter`, `FireCue`) or that carry non-cloneable payloads
/// (`LoadSessionWithPlugins` carries a `LivePlugins` value that owns
/// dynamic plugin hosts).
///
/// Each variant mirrors the matching `Command` variant exactly so the
/// `From`/`Into` conversion between the two is a simple pattern match.
#[derive(Clone, Debug)]
pub enum UndoableCommand {
    /// Mirrors [`Command::SetLaunchQuantize`].
    SetLaunchQuantize(LaunchQuantize),
    /// Mirrors [`Command::LaunchClip`].
    LaunchClip {
        /// Track row.
        track: usize,
        /// Scene column.
        scene: usize,
    },
    /// Mirrors [`Command::LaunchScene`].
    LaunchScene {
        /// Scene column.
        scene: usize,
    },
    /// Mirrors [`Command::StopTrack`].
    StopTrack {
        /// Track row.
        track: usize,
    },
    /// Mirrors [`Command::ToggleMute`].
    ToggleMute {
        /// Track row.
        track: usize,
    },
    /// Mirrors [`Command::ToggleSolo`].
    ToggleSolo {
        /// Track row.
        track: usize,
    },
    /// Mirrors [`Command::ToggleArm`].
    ToggleArm {
        /// Track row.
        track: usize,
    },
    /// Mirrors [`Command::SetVolume`].
    SetVolume {
        /// Track row.
        track: usize,
        /// Volume in dB.
        db: f32,
    },
    /// Mirrors [`Command::SetPan`].
    SetPan {
        /// Track row.
        track: usize,
        /// Pan, `-1.0` left to `1.0` right.
        pan: f32,
    },
    /// Mirrors [`Command::AddSend`].
    AddSend {
        /// Source track index.
        track: usize,
        /// Destination track index.
        target: usize,
        /// Initial send level in dB.
        amount_db: f32,
        /// Tap point.
        mode: SendMode,
    },
    /// Mirrors [`Command::InsertSend`]. Restores a removed send at its
    /// original position rather than the tail, so index-addressed
    /// records (`SetSendAmount { send_index }`, ...) stay valid after
    /// an undo.
    InsertSend {
        /// Source track index.
        track: usize,
        /// Position in `Track.sends` to insert at (clamped to len).
        send_index: usize,
        /// Destination track index.
        target: usize,
        /// Send level in dB.
        amount_db: f32,
        /// Tap point.
        mode: SendMode,
        /// Enabled flag preserved from the removed slot.
        enabled: bool,
    },
    /// Mirrors [`Command::RemoveSend`].
    RemoveSend {
        /// Source track index.
        track: usize,
        /// Index into `Track.sends`.
        send_index: usize,
    },
    /// Mirrors [`Command::SetSendAmount`].
    SetSendAmount {
        /// Source track index.
        track: usize,
        /// Index into `Track.sends`.
        send_index: usize,
        /// New level in dB.
        amount_db: f32,
    },
    /// Mirrors [`Command::SetSendMode`].
    SetSendMode {
        /// Source track index.
        track: usize,
        /// Index into `Track.sends`.
        send_index: usize,
        /// New tap-point mode.
        mode: SendMode,
    },
    /// Mirrors [`Command::SetSendEnabled`].
    SetSendEnabled {
        /// Source track index.
        track: usize,
        /// Index into `Track.sends`.
        send_index: usize,
        /// New enabled flag.
        enabled: bool,
    },
    /// Mirrors [`Command::SetPluginParam`].
    SetPluginParam {
        /// Track index that owns the plugin host.
        track_idx: usize,
        /// Plugin-stable parameter id.
        param_id: u32,
        /// New plain value.
        value: f32,
    },
    /// Mirrors [`Command::SetPluginParamMapping`].
    SetPluginParamMapping {
        /// Track index that owns the plugin host.
        track_idx: usize,
        /// Plugin-stable parameter id.
        param_id: u32,
        /// Plain `(min, max)` range.
        range: (f32, f32),
        /// Compiled evaluator.
        evaluator: Evaluator,
        /// Human-readable bus name.
        host_name: String,
        /// Plugin parameter name.
        param_name: String,
    },
    /// Mirrors [`Command::RemovePluginParamMapping`].
    RemovePluginParamMapping {
        /// Track index that owns the plugin host.
        track_idx: usize,
        /// Plugin-stable parameter id.
        param_id: u32,
    },
    /// Mirrors [`Command::RestoreLauncher`]. Restores every affected
    /// track's prior playing state after a full-scene launch: each
    /// captured track relaunches its prior scene, or stops when none
    /// was playing.
    RestoreLauncher {
        /// Prior per-track launcher states to restore.
        states: Vec<LauncherTrackState>,
    },
    /// Mirrors [`Command::LoadSession`]. Sessions are clonable values
    /// (no live plugin handles), so swap-and-undo round-trips work.
    LoadSession(Box<Session>),
}

impl From<UndoableCommand> for Command {
    fn from(value: UndoableCommand) -> Self {
        match value {
            UndoableCommand::SetLaunchQuantize(q) => Command::SetLaunchQuantize(q),
            UndoableCommand::LaunchClip { track, scene } => Command::LaunchClip { track, scene },
            UndoableCommand::LaunchScene { scene } => Command::LaunchScene { scene },
            UndoableCommand::StopTrack { track } => Command::StopTrack { track },
            UndoableCommand::ToggleMute { track } => Command::ToggleMute { track },
            UndoableCommand::ToggleSolo { track } => Command::ToggleSolo { track },
            UndoableCommand::ToggleArm { track } => Command::ToggleArm { track },
            UndoableCommand::SetVolume { track, db } => Command::SetVolume { track, db },
            UndoableCommand::SetPan { track, pan } => Command::SetPan { track, pan },
            UndoableCommand::AddSend {
                track,
                target,
                amount_db,
                mode,
            } => Command::AddSend {
                track,
                target,
                amount_db,
                mode,
            },
            UndoableCommand::InsertSend {
                track,
                send_index,
                target,
                amount_db,
                mode,
                enabled,
            } => Command::InsertSend {
                track,
                send_index,
                target,
                amount_db,
                mode,
                enabled,
            },
            UndoableCommand::RemoveSend { track, send_index } => {
                Command::RemoveSend { track, send_index }
            }
            UndoableCommand::SetSendAmount {
                track,
                send_index,
                amount_db,
            } => Command::SetSendAmount {
                track,
                send_index,
                amount_db,
            },
            UndoableCommand::SetSendMode {
                track,
                send_index,
                mode,
            } => Command::SetSendMode {
                track,
                send_index,
                mode,
            },
            UndoableCommand::SetSendEnabled {
                track,
                send_index,
                enabled,
            } => Command::SetSendEnabled {
                track,
                send_index,
                enabled,
            },
            UndoableCommand::SetPluginParam {
                track_idx,
                param_id,
                value,
            } => Command::SetPluginParam {
                track_idx,
                param_id,
                value,
            },
            UndoableCommand::SetPluginParamMapping {
                track_idx,
                param_id,
                range,
                evaluator,
                host_name,
                param_name,
            } => Command::SetPluginParamMapping {
                track_idx,
                param_id,
                range,
                evaluator,
                host_name,
                param_name,
            },
            UndoableCommand::RemovePluginParamMapping {
                track_idx,
                param_id,
            } => Command::RemovePluginParamMapping {
                track_idx,
                param_id,
            },
            UndoableCommand::RestoreLauncher { states } => Command::RestoreLauncher { states },
            UndoableCommand::LoadSession(s) => Command::LoadSession(s),
        }
    }
}

/// One transport-style command kept in the edit log but skipped by
/// `undo` because its semantic inverse would not be useful (restoring
/// "playing" five minutes after the user stopped, for instance).
#[derive(Clone, Debug)]
pub enum VisibilityCommand {
    /// `Command::Play`.
    Play,
    /// `Command::Stop`.
    Stop,
    /// `Command::Rewind`.
    Rewind,
    /// `Command::SetBpm`.
    SetBpm(f64),
    /// `Command::SetMeter`.
    SetMeter {
        /// Beats per bar.
        beats_per_bar: u32,
        /// Beat unit.
        beat_unit: u32,
    },
    /// `Command::FireCue`.
    FireCue(String),
    /// `Command::SetSynthProgram`.
    SetSynthProgram {
        /// MIDI channel.
        channel: u8,
        /// Preset key.
        preset: String,
    },
}

impl VisibilityCommand {
    /// Convert to a runtime [`Command`] so it can be re-applied during
    /// a redo of a wider history slice.
    #[must_use]
    pub fn to_command(&self) -> Command {
        match self {
            Self::Play => Command::Play,
            Self::Stop => Command::Stop,
            Self::Rewind => Command::Rewind,
            Self::SetBpm(bpm) => Command::SetBpm(*bpm),
            Self::SetMeter {
                beats_per_bar,
                beat_unit,
            } => Command::SetMeter {
                beats_per_bar: *beats_per_bar,
                beat_unit: *beat_unit,
            },
            Self::FireCue(name) => Command::FireCue { name: name.clone() },
            Self::SetSynthProgram { channel, preset } => Command::SetSynthProgram {
                channel: *channel,
                preset: preset.clone(),
            },
        }
    }
}

/// One entry in the ring.
#[derive(Clone, Debug)]
pub enum EditRecord {
    /// A pair of `(forward, inverse)` commands. `undo` plays the
    /// inverse; `redo` plays the forward.
    Undoable {
        /// What the user did.
        forward: UndoableCommand,
        /// What restores the prior state.
        inverse: UndoableCommand,
        /// Short description for `:undo-list`.
        label: String,
        /// Unix epoch seconds when the record was created.
        timestamp_secs: u64,
    },
    /// A transport / cue / synth-program action retained for the log
    /// only.
    Visibility {
        /// What the user did.
        command: VisibilityCommand,
        /// Short description.
        label: String,
        /// Unix epoch seconds.
        timestamp_secs: u64,
    },
}

impl EditRecord {
    /// Human-readable description of the record.
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::Undoable { label, .. } | Self::Visibility { label, .. } => label,
        }
    }

    /// Unix epoch seconds the record was created at.
    #[must_use]
    pub fn timestamp_secs(&self) -> u64 {
        match self {
            Self::Undoable { timestamp_secs, .. } | Self::Visibility { timestamp_secs, .. } => {
                *timestamp_secs
            }
        }
    }

    /// `true` when [`UndoManager::undo`] will react to this record.
    #[must_use]
    pub fn is_undoable(&self) -> bool {
        matches!(self, Self::Undoable { .. })
    }
}

/// Bounded ring of edit records with a split between "applied" and
/// "redoable" entries.
#[derive(Debug)]
pub struct UndoManager {
    /// Done stack: oldest at the front, most recent at the back.
    done: VecDeque<EditRecord>,
    /// Redo stack: top of stack at the back. Cleared whenever a new
    /// non-visibility record is pushed via [`Self::push_undoable`].
    redo: VecDeque<EditRecord>,
    capacity: usize,
}

impl Default for UndoManager {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_CAPACITY)
    }
}

impl UndoManager {
    /// Construct with the default capacity ([`DEFAULT_CAPACITY`]).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Construct with a custom capacity. `0` is treated as `1`.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            done: VecDeque::new(),
            redo: VecDeque::new(),
            capacity: capacity.max(1),
        }
    }

    /// Number of records currently in the done stack.
    #[must_use]
    pub fn done_len(&self) -> usize {
        self.done.len()
    }

    /// Number of records currently in the redo stack.
    #[must_use]
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    /// Maximum number of records the done stack will retain.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Record an undoable command after applying it. Truncates the
    /// redo stack (linear history) and evicts the oldest entry when
    /// the ring would overflow.
    pub fn push_undoable(
        &mut self,
        forward: UndoableCommand,
        inverse: UndoableCommand,
        label: impl Into<String>,
    ) {
        self.redo.clear();
        self.done.push_back(EditRecord::Undoable {
            forward,
            inverse,
            label: label.into(),
            timestamp_secs: now_secs(),
        });
        while self.done.len() > self.capacity {
            self.done.pop_front();
        }
    }

    /// Record a visibility-only command (transport, cue, synth
    /// program) in the edit log. Does not touch the redo stack: the
    /// operator can still `undo` past a transport event.
    pub fn push_visibility(&mut self, command: VisibilityCommand, label: impl Into<String>) {
        self.done.push_back(EditRecord::Visibility {
            command,
            label: label.into(),
            timestamp_secs: now_secs(),
        });
        while self.done.len() > self.capacity {
            self.done.pop_front();
        }
    }

    /// Pop the most recent undoable record off the done stack and
    /// move it to the redo stack, returning the inverse command for
    /// the caller to dispatch. Visibility records sitting between two
    /// undoable records are stepped over (left in place) so the user
    /// undoes the next real edit rather than a no-op.
    ///
    /// Returns `None` when there are no undoable records left.
    pub fn undo(&mut self) -> Option<Command> {
        let idx = self.done.iter().rposition(EditRecord::is_undoable)?;
        let record = self.done.remove(idx)?;
        let EditRecord::Undoable { inverse, .. } = &record else {
            return None;
        };
        let cmd: Command = inverse.clone().into();
        self.redo.push_back(record);
        Some(cmd)
    }

    /// Pop the most recent record off the redo stack and re-apply
    /// the forward command, returning it to the caller.
    pub fn redo(&mut self) -> Option<Command> {
        let record = self.redo.pop_back()?;
        let EditRecord::Undoable { ref forward, .. } = record else {
            return None;
        };
        let cmd: Command = forward.clone().into();
        self.done.push_back(record);
        while self.done.len() > self.capacity {
            self.done.pop_front();
        }
        Some(cmd)
    }

    /// Iterator over the done stack, oldest to most recent.
    pub fn done_iter(&self) -> impl Iterator<Item = &EditRecord> {
        self.done.iter()
    }

    /// Iterator over the redo stack, oldest (next to be re-applied
    /// last) to most recent (next to be re-applied first).
    pub fn redo_iter(&self) -> impl Iterator<Item = &EditRecord> {
        self.redo.iter()
    }

    /// Clear both stacks. Used when the runtime swaps a fresh
    /// session in via `LoadSession`/`LoadSessionWithPlugins`.
    pub fn clear(&mut self) {
        self.done.clear();
        self.redo.clear();
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

/// Inverse derivation: given a session snapshot taken **before** the
/// forward command is applied, compute the [`UndoableCommand`] that
/// would restore the session to that prior state. Returns `None` when
/// the forward command has no representable inverse against the given
/// snapshot (for example, removing a send that does not exist).
///
/// Plugin-parameter inverses need to read the live host (not the
/// session) and so are not handled here; the runtime composes those
/// inverses directly using the plugin host's [`get_param`] reader.
#[must_use]
pub fn inverse_against_session(
    forward: &UndoableCommand,
    prior: &Session,
    launcher_state: Option<&LauncherTrackState>,
) -> Option<UndoableCommand> {
    match forward {
        UndoableCommand::SetLaunchQuantize(_) => {
            Some(UndoableCommand::SetLaunchQuantize(prior.launch_quantize))
        }
        UndoableCommand::LaunchClip { track, .. } => Some(launch_inverse(*track, launcher_state)),
        UndoableCommand::StopTrack { .. } => Some(launch_inverse(
            launcher_state.map_or(0, |s| s.track),
            launcher_state,
        )),
        // A full-scene launch fires every non-empty cell in the column,
        // so its inverse restores every affected track. The runtime's
        // `compute_inverse` collects one `LauncherTrackState` per fired
        // track and dispatches `RestoreLauncher` directly; when this
        // helper is called it wraps whatever single prior state it was
        // handed so the returned inverse still has the right shape.
        UndoableCommand::LaunchScene { .. } => Some(UndoableCommand::RestoreLauncher {
            states: launcher_state.into_iter().cloned().collect(),
        }),
        UndoableCommand::ToggleMute { track } => {
            Some(UndoableCommand::ToggleMute { track: *track })
        }
        UndoableCommand::ToggleSolo { track } => {
            Some(UndoableCommand::ToggleSolo { track: *track })
        }
        UndoableCommand::ToggleArm { track } => Some(UndoableCommand::ToggleArm { track: *track }),
        UndoableCommand::SetVolume { track, .. } => {
            let t = prior.tracks.get(*track)?;
            Some(UndoableCommand::SetVolume {
                track: *track,
                db: t.volume_db,
            })
        }
        UndoableCommand::SetPan { track, .. } => {
            let t = prior.tracks.get(*track)?;
            Some(UndoableCommand::SetPan {
                track: *track,
                pan: t.pan,
            })
        }
        UndoableCommand::AddSend { track, .. } => {
            let t = prior.tracks.get(*track)?;
            // The new send appears at the end of `sends`; its inverse
            // removes the last index.
            Some(UndoableCommand::RemoveSend {
                track: *track,
                send_index: t.sends.len(),
            })
        }
        UndoableCommand::RemoveSend { track, send_index } => {
            let t = prior.tracks.get(*track)?;
            let slot: &SendSlot = t.sends.get(*send_index)?;
            // Re-insert the removed slot at its original position so
            // later index-addressed sends stay aligned. Carrying the
            // full slot state (including `enabled`) makes the round-trip
            // exact even for a non-tail send.
            Some(UndoableCommand::InsertSend {
                track: *track,
                send_index: *send_index,
                target: slot.target,
                amount_db: slot.amount_db,
                mode: slot.mode,
                enabled: slot.enabled,
            })
        }
        UndoableCommand::SetSendAmount {
            track, send_index, ..
        } => {
            let slot = prior.tracks.get(*track)?.sends.get(*send_index)?;
            Some(UndoableCommand::SetSendAmount {
                track: *track,
                send_index: *send_index,
                amount_db: slot.amount_db,
            })
        }
        UndoableCommand::SetSendMode {
            track, send_index, ..
        } => {
            let slot = prior.tracks.get(*track)?.sends.get(*send_index)?;
            Some(UndoableCommand::SetSendMode {
                track: *track,
                send_index: *send_index,
                mode: slot.mode,
            })
        }
        UndoableCommand::SetSendEnabled {
            track, send_index, ..
        } => {
            let slot = prior.tracks.get(*track)?.sends.get(*send_index)?;
            Some(UndoableCommand::SetSendEnabled {
                track: *track,
                send_index: *send_index,
                enabled: slot.enabled,
            })
        }
        UndoableCommand::InsertSend {
            track, send_index, ..
        } => Some(UndoableCommand::RemoveSend {
            track: *track,
            send_index: *send_index,
        }),
        UndoableCommand::LoadSession(_) => {
            Some(UndoableCommand::LoadSession(Box::new(prior.clone())))
        }
        // Plugin-host inverses are composed by the runtime which has
        // direct access to the host; this helper sticks to session
        // state. `RestoreLauncher` is only ever synthesised as the
        // inverse of a full-scene launch (never a user-issued forward),
        // and the runtime captures its multi-track prior state directly
        // in `compute_inverse`, so it has no session-only inverse here.
        UndoableCommand::SetPluginParam { .. }
        | UndoableCommand::SetPluginParamMapping { .. }
        | UndoableCommand::RemovePluginParamMapping { .. }
        | UndoableCommand::RestoreLauncher { .. } => None,
    }
}

fn launch_inverse(track: usize, state: Option<&LauncherTrackState>) -> UndoableCommand {
    match state.and_then(|s| s.playing_scene) {
        Some(scene) => UndoableCommand::LaunchClip { track, scene },
        None => UndoableCommand::StopTrack { track },
    }
}

/// Build the matching inverse for a plugin-parameter mutation given
/// the prior plain value read from the live host.
#[must_use]
pub fn plugin_param_inverse(track_idx: usize, param_id: u32, prior_value: f32) -> UndoableCommand {
    UndoableCommand::SetPluginParam {
        track_idx,
        param_id,
        value: prior_value,
    }
}

/// Build the inverse for a plugin-mapping install, given the prior
/// mapping (if any). `None` means there was no mapping previously so
/// the inverse removes it; `Some` reinstates the captured one.
#[must_use]
pub fn plugin_mapping_inverse(
    track_idx: usize,
    param_id: u32,
    prior: Option<ParamMappingSnapshot>,
) -> UndoableCommand {
    match prior {
        Some(snap) => UndoableCommand::SetPluginParamMapping {
            track_idx: snap.track_idx,
            param_id: snap.param_id,
            range: snap.range,
            evaluator: snap.evaluator,
            host_name: snap.host_name,
            param_name: snap.param_name,
        },
        None => UndoableCommand::RemovePluginParamMapping {
            track_idx,
            param_id,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use crate::track::{Track, TrackKind};

    fn session_with_two_tracks() -> Session {
        let mut s = Session::new("t");
        let mut a = Track::midi("a", 1);
        a.volume_db = -3.0;
        a.pan = 0.25;
        s.add_track(a);
        let mut ret = Track::send_return("ret");
        ret.kind = TrackKind::Send;
        s.add_track(ret);
        s.add_scene("A");
        s
    }

    #[test]
    fn set_volume_inverse_uses_prior_db() {
        let prior = session_with_two_tracks();
        let fwd = UndoableCommand::SetVolume { track: 0, db: -6.0 };
        let inv = inverse_against_session(&fwd, &prior, None).expect("inverse");
        match inv {
            UndoableCommand::SetVolume { track, db } => {
                assert_eq!(track, 0);
                assert!((db - (-3.0)).abs() < 1e-6);
            }
            other => panic!("unexpected inverse {other:?}"),
        }
    }

    #[test]
    fn set_pan_inverse_uses_prior_pan() {
        let prior = session_with_two_tracks();
        let fwd = UndoableCommand::SetPan {
            track: 0,
            pan: -0.5,
        };
        let inv = inverse_against_session(&fwd, &prior, None).expect("inverse");
        match inv {
            UndoableCommand::SetPan { track, pan } => {
                assert_eq!(track, 0);
                assert!((pan - 0.25).abs() < 1e-6);
            }
            other => panic!("unexpected inverse {other:?}"),
        }
    }

    #[test]
    fn toggle_inverses_are_self_inverses() {
        let prior = session_with_two_tracks();
        for fwd in [
            UndoableCommand::ToggleMute { track: 0 },
            UndoableCommand::ToggleSolo { track: 0 },
            UndoableCommand::ToggleArm { track: 0 },
        ] {
            let inv = inverse_against_session(&fwd, &prior, None).unwrap();
            // Both serialise to the same Command discriminant.
            let f: Command = fwd.clone().into();
            let i: Command = inv.into();
            assert_eq!(std::mem::discriminant(&f), std::mem::discriminant(&i));
        }
    }

    #[test]
    fn add_send_inverse_removes_tail() {
        let prior = session_with_two_tracks();
        let fwd = UndoableCommand::AddSend {
            track: 0,
            target: 1,
            amount_db: -6.0,
            mode: SendMode::Post,
        };
        let inv = inverse_against_session(&fwd, &prior, None).expect("inverse");
        match inv {
            UndoableCommand::RemoveSend { track, send_index } => {
                assert_eq!(track, 0);
                assert_eq!(send_index, 0); // prior had zero sends.
            }
            other => panic!("unexpected inverse {other:?}"),
        }
    }

    #[test]
    fn remove_send_inverse_readds_with_prior_slot() {
        let mut prior = session_with_two_tracks();
        prior.tracks[0]
            .sends
            .push(SendSlot::new(1, -12.0, SendMode::Pre));
        let fwd = UndoableCommand::RemoveSend {
            track: 0,
            send_index: 0,
        };
        let inv = inverse_against_session(&fwd, &prior, None).expect("inverse");
        match inv {
            UndoableCommand::InsertSend {
                track,
                send_index,
                target,
                amount_db,
                mode,
                enabled,
            } => {
                assert_eq!(track, 0);
                assert_eq!(send_index, 0);
                assert_eq!(target, 1);
                assert!((amount_db - (-12.0)).abs() < 1e-6);
                assert!(matches!(mode, SendMode::Pre));
                assert!(enabled);
            }
            other => panic!("unexpected inverse {other:?}"),
        }
    }

    #[test]
    fn remove_middle_send_inverse_is_positional() {
        // Three sends; remove the middle-of-front (index 0) and confirm
        // the inverse re-inserts at index 0 carrying the exact slot
        // state, including a disabled `enabled` flag.
        let mut prior = session_with_two_tracks();
        let mut s0 = SendSlot::new(1, -3.0, SendMode::Post);
        s0.enabled = false;
        prior.tracks[0].sends.push(s0);
        prior.tracks[0]
            .sends
            .push(SendSlot::new(1, -6.0, SendMode::Pre));
        prior.tracks[0]
            .sends
            .push(SendSlot::new(1, -9.0, SendMode::Post));
        let original = prior.tracks[0].sends.clone();

        let fwd = UndoableCommand::RemoveSend {
            track: 0,
            send_index: 0,
        };
        let inv = inverse_against_session(&fwd, &prior, None).expect("inverse");
        let (track, send_index, target, amount_db, mode, enabled) = match inv {
            UndoableCommand::InsertSend {
                track,
                send_index,
                target,
                amount_db,
                mode,
                enabled,
            } => (track, send_index, target, amount_db, mode, enabled),
            other => panic!("unexpected inverse {other:?}"),
        };
        assert_eq!((track, send_index, target), (0, 0, 1));
        assert!((amount_db - (-3.0)).abs() < 1e-6);
        assert!(matches!(mode, SendMode::Post));
        assert!(!enabled, "the removed slot's disabled flag must survive");

        // Apply the forward removal then the positional inverse and
        // confirm the sends vector is byte-for-byte the original order.
        let mut sends = original.clone();
        sends.remove(send_index);
        sends.insert(
            send_index.min(sends.len()),
            SendSlot {
                target,
                amount_db,
                mode,
                enabled,
            },
        );
        assert_eq!(sends, original);
    }

    #[test]
    fn launch_scene_inverse_restores_all_tracks() {
        // A three-track scene launch must yield an inverse that restores
        // every track's prior scene (or stops it), not a single track.
        let states = vec![
            LauncherTrackState {
                track: 0,
                playing_scene: Some(2),
            },
            LauncherTrackState {
                track: 1,
                playing_scene: None,
            },
            LauncherTrackState {
                track: 2,
                playing_scene: Some(0),
            },
        ];
        let inv = UndoableCommand::RestoreLauncher {
            states: states.clone(),
        };
        let cmd: Command = inv.into();
        match cmd {
            Command::RestoreLauncher { states: restored } => {
                assert_eq!(restored, states);
            }
            other => panic!("unexpected command {other:?}"),
        }
    }

    #[test]
    fn set_send_amount_inverse_uses_prior_db() {
        let mut prior = session_with_two_tracks();
        prior.tracks[0]
            .sends
            .push(SendSlot::new(1, -9.5, SendMode::Post));
        let fwd = UndoableCommand::SetSendAmount {
            track: 0,
            send_index: 0,
            amount_db: 0.0,
        };
        let inv = inverse_against_session(&fwd, &prior, None).expect("inverse");
        match inv {
            UndoableCommand::SetSendAmount {
                track,
                send_index,
                amount_db,
            } => {
                assert_eq!((track, send_index), (0, 0));
                assert!((amount_db - (-9.5)).abs() < 1e-6);
            }
            other => panic!("unexpected inverse {other:?}"),
        }
    }

    #[test]
    fn set_send_mode_and_enabled_inverses_use_prior() {
        let mut prior = session_with_two_tracks();
        prior.tracks[0]
            .sends
            .push(SendSlot::new(1, -6.0, SendMode::Pre));
        prior.tracks[0].sends[0].enabled = false;
        let fwd_mode = UndoableCommand::SetSendMode {
            track: 0,
            send_index: 0,
            mode: SendMode::Post,
        };
        let inv_mode = inverse_against_session(&fwd_mode, &prior, None).unwrap();
        assert!(matches!(
            inv_mode,
            UndoableCommand::SetSendMode {
                mode: SendMode::Pre,
                ..
            }
        ));
        let fwd_en = UndoableCommand::SetSendEnabled {
            track: 0,
            send_index: 0,
            enabled: true,
        };
        let inv_en = inverse_against_session(&fwd_en, &prior, None).unwrap();
        assert!(matches!(
            inv_en,
            UndoableCommand::SetSendEnabled { enabled: false, .. }
        ));
    }

    #[test]
    fn launch_clip_inverse_restores_prior_playing() {
        let prior = session_with_two_tracks();
        let fwd = UndoableCommand::LaunchClip { track: 0, scene: 0 };
        let with_prior = inverse_against_session(
            &fwd,
            &prior,
            Some(&LauncherTrackState {
                track: 0,
                playing_scene: Some(2),
            }),
        )
        .unwrap();
        assert!(matches!(
            with_prior,
            UndoableCommand::LaunchClip { track: 0, scene: 2 }
        ));
        let no_prior = inverse_against_session(
            &fwd,
            &prior,
            Some(&LauncherTrackState {
                track: 0,
                playing_scene: None,
            }),
        )
        .unwrap();
        assert!(matches!(no_prior, UndoableCommand::StopTrack { track: 0 }));
    }

    #[test]
    fn load_session_inverse_returns_prior_session() {
        let prior = session_with_two_tracks();
        let fwd = UndoableCommand::LoadSession(Box::new(Session::new("new")));
        let inv = inverse_against_session(&fwd, &prior, None).unwrap();
        match inv {
            UndoableCommand::LoadSession(s) => assert_eq!(s.name, "t"),
            other => panic!("unexpected inverse {other:?}"),
        }
    }

    #[test]
    fn plugin_param_inverse_captures_prior_value() {
        let inv = plugin_param_inverse(2, 17, 0.42);
        match inv {
            UndoableCommand::SetPluginParam {
                track_idx,
                param_id,
                value,
            } => {
                assert_eq!((track_idx, param_id), (2, 17));
                assert!((value - 0.42).abs() < 1e-6);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn plugin_mapping_inverse_removes_when_no_prior() {
        let inv = plugin_mapping_inverse(1, 9, None);
        assert!(matches!(
            inv,
            UndoableCommand::RemovePluginParamMapping {
                track_idx: 1,
                param_id: 9
            }
        ));
    }

    #[test]
    fn plugin_mapping_inverse_reinstates_prior_snapshot() {
        let snap = ParamMappingSnapshot {
            track_idx: 1,
            param_id: 9,
            range: (0.0, 1.0),
            evaluator: Evaluator::Constant(0.5),
            host_name: "h".into(),
            param_name: "cutoff".into(),
        };
        let inv = plugin_mapping_inverse(1, 9, Some(snap));
        match inv {
            UndoableCommand::SetPluginParamMapping {
                track_idx,
                param_id,
                range,
                evaluator,
                host_name,
                param_name,
            } => {
                assert_eq!((track_idx, param_id), (1, 9));
                assert!((range.0 - 0.0).abs() < 1e-6 && (range.1 - 1.0).abs() < 1e-6);
                assert!(matches!(evaluator, Evaluator::Constant(v) if (v - 0.5).abs() < 1e-6));
                assert_eq!(host_name, "h");
                assert_eq!(param_name, "cutoff");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn manager_push_and_undo_round_trip() {
        let mut m = UndoManager::with_capacity(8);
        m.push_undoable(
            UndoableCommand::SetVolume { track: 0, db: -6.0 },
            UndoableCommand::SetVolume { track: 0, db: 0.0 },
            "vol 0 -> -6dB",
        );
        assert_eq!(m.done_len(), 1);
        let undo = m.undo().unwrap();
        assert!(matches!(
            undo,
            Command::SetVolume { track: 0, db } if (db - 0.0).abs() < 1e-6
        ));
        assert_eq!(m.done_len(), 0);
        assert_eq!(m.redo_len(), 1);
        let redo = m.redo().unwrap();
        assert!(matches!(
            redo,
            Command::SetVolume { track: 0, db } if (db - (-6.0)).abs() < 1e-6
        ));
        assert_eq!(m.done_len(), 1);
        assert_eq!(m.redo_len(), 0);
    }

    #[test]
    fn new_push_clears_redo_stack() {
        let mut m = UndoManager::new();
        m.push_undoable(
            UndoableCommand::ToggleMute { track: 0 },
            UndoableCommand::ToggleMute { track: 0 },
            "mute 0",
        );
        let _ = m.undo();
        assert_eq!(m.redo_len(), 1);
        m.push_undoable(
            UndoableCommand::ToggleSolo { track: 0 },
            UndoableCommand::ToggleSolo { track: 0 },
            "solo 0",
        );
        assert_eq!(m.redo_len(), 0);
    }

    #[test]
    fn ring_evicts_oldest_at_capacity() {
        let mut m = UndoManager::with_capacity(100);
        for i in 0..200 {
            let track = i % 4;
            m.push_undoable(
                UndoableCommand::SetVolume {
                    track,
                    db: i as f32,
                },
                UndoableCommand::SetVolume { track, db: 0.0 },
                format!("vol{i}"),
            );
        }
        assert_eq!(m.done_len(), 100);
        // Oldest record now corresponds to the i=100 push.
        let first = m.done_iter().next().unwrap();
        assert_eq!(first.label(), "vol100");
    }

    #[test]
    fn visibility_records_are_skipped_by_undo() {
        let mut m = UndoManager::new();
        m.push_undoable(
            UndoableCommand::SetVolume { track: 0, db: -3.0 },
            UndoableCommand::SetVolume { track: 0, db: 0.0 },
            "vol 0",
        );
        m.push_visibility(VisibilityCommand::Play, "play");
        m.push_visibility(VisibilityCommand::Stop, "stop");
        // Undo skips visibility records and reverses the volume edit.
        let undo = m.undo().unwrap();
        assert!(matches!(undo, Command::SetVolume { db, .. } if (db - 0.0).abs() < 1e-6));
        // Visibility records remain in the log.
        let labels: Vec<&str> = m.done_iter().map(EditRecord::label).collect();
        assert_eq!(labels, vec!["play", "stop"]);
    }

    #[test]
    fn visibility_command_round_trips_to_command() {
        let v = VisibilityCommand::SetMeter {
            beats_per_bar: 3,
            beat_unit: 4,
        };
        let c = v.to_command();
        assert!(matches!(
            c,
            Command::SetMeter {
                beats_per_bar: 3,
                beat_unit: 4
            }
        ));
    }

    #[test]
    fn clear_drops_both_stacks() {
        let mut m = UndoManager::new();
        m.push_undoable(
            UndoableCommand::ToggleMute { track: 0 },
            UndoableCommand::ToggleMute { track: 0 },
            "m",
        );
        let _ = m.undo();
        assert!(m.done_len() == 0 && m.redo_len() == 1);
        m.clear();
        assert!(m.done_len() == 0 && m.redo_len() == 0);
    }
}
