//! Persistent, event-sourced live-performance command logs.

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use neume_core::ticks::Ticks;
use neume_core::{MidiEvent, Pattern};
use neume_rt::{DEFAULT_PPQ, Engine, SchedEvent, TempoMap, Transport};
use serde::{Deserialize, Serialize};

use crate::launcher::Launcher;
use crate::param_runtime::Evaluator;
use crate::runtime::{Command, apply_headless_command};
use crate::session::{Group, LaunchQuantize};
use crate::track::SendMode;
use crate::undo::LauncherTrackState;

/// Immutable metadata captured when recording begins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogHeader {
    /// SHA-256 of the `.neu` source at recording start.
    pub source_hash: String,
    /// Content hash of the initial project snapshot.
    pub project_hash: String,
    /// Seed used by deterministic draws.
    pub seed: u64,
    /// Active history revision, when session history is enabled.
    pub head_revision: Option<String>,
    /// Unix epoch timestamp in nanoseconds.
    pub created_ns: u64,
}

impl LogHeader {
    /// Construct a header stamped with the current wall-clock epoch.
    #[must_use]
    pub fn new(
        source_hash: impl Into<String>,
        project_hash: impl Into<String>,
        seed: u64,
        head_revision: Option<String>,
    ) -> Self {
        Self {
            source_hash: source_hash.into(),
            project_hash: project_hash.into(),
            seed,
            head_revision,
            created_ns: epoch_ns(),
        }
    }
}

/// One successfully-delivered deterministic runtime command.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    /// Transport tick sampled on the control thread after delivery.
    pub tick: Ticks,
    /// Monotonic nanoseconds since recording began.
    pub wall_ns: u64,
    /// Serializable command word.
    pub cmd: LoggedCommand,
}

/// Serializable mirror of the deterministic [`Command`] subset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
#[allow(missing_docs)]
pub enum LoggedCommand {
    Play,
    Stop,
    Rewind,
    SeekToBar {
        bar: u32,
    },
    SeekToTick {
        tick: Ticks,
    },
    SetBpm {
        bpm: f64,
    },
    SetTempoMap {
        map: TempoMap,
    },
    SetMeter {
        beats_per_bar: u32,
        beat_unit: u32,
    },
    SetLaunchQuantize {
        quantize: LaunchQuantize,
    },
    LaunchClip {
        track: usize,
        scene: usize,
    },
    LaunchScene {
        scene: usize,
    },
    StopTrack {
        track: usize,
    },
    RestoreLauncher {
        states: Vec<LauncherTrackState>,
    },
    ToggleMute {
        track: usize,
    },
    ToggleSolo {
        track: usize,
    },
    ToggleArm {
        track: usize,
    },
    SetMute {
        track: usize,
        mute: bool,
    },
    SetSolo {
        track: usize,
        solo: bool,
    },
    SetArm {
        track: usize,
        arm: bool,
    },
    ClearSends {
        track: usize,
    },
    SetSendEnabledByLast {
        track: usize,
        enabled: bool,
    },
    SetVolume {
        track: usize,
        db: f32,
    },
    SetPan {
        track: usize,
        pan: f32,
    },
    AddSend {
        track: usize,
        target: usize,
        amount_db: f32,
        mode: SendMode,
    },
    RemoveSend {
        track: usize,
        send_index: usize,
    },
    InsertSend {
        track: usize,
        send_index: usize,
        target: usize,
        amount_db: f32,
        mode: SendMode,
        enabled: bool,
    },
    SetSendAmount {
        track: usize,
        send_index: usize,
        amount_db: f32,
    },
    SetSendMode {
        track: usize,
        send_index: usize,
        mode: SendMode,
    },
    SetSendEnabled {
        track: usize,
        send_index: usize,
        enabled: bool,
    },
    SetSynthProgram {
        channel: u8,
        preset: String,
    },
    FireCue {
        name: String,
    },
    SetPluginParam {
        track_idx: usize,
        param_id: u32,
        value: f32,
    },
    SetPluginParamMapping {
        track_idx: usize,
        param_id: u32,
        range: (f32, f32),
        evaluator: Evaluator,
        host_name: String,
        param_name: String,
    },
    RemovePluginParamMapping {
        track_idx: usize,
        param_id: u32,
    },
    AddGroup {
        group: Group,
    },
    RemoveGroup {
        index: usize,
    },
    SetGroupVolume {
        index: usize,
        db: f32,
    },
    SetGroupPan {
        index: usize,
        pan: f32,
    },
    ToggleGroupMute {
        index: usize,
    },
    ToggleGroupSolo {
        index: usize,
    },
    SetClickEnabled {
        enabled: bool,
    },
    SetClickVolume {
        db: f32,
    },
    SetClickFrequency {
        regular: f32,
        accent: f32,
    },
    SetClickAccentOn {
        beat: u32,
    },
    ArmCountIn {
        bars: u32,
    },
    MidiPanic,
}

impl LoggedCommand {
    /// Convert a runtime command when it belongs to the deterministic subset.
    #[must_use]
    pub fn from_command(command: &Command) -> Option<Self> {
        Some(match command {
            Command::Play => Self::Play,
            Command::Stop => Self::Stop,
            Command::Rewind => Self::Rewind,
            Command::SeekToBar { bar } => Self::SeekToBar { bar: *bar },
            Command::SeekToTick { tick } => Self::SeekToTick { tick: *tick },
            Command::SetBpm(bpm) => Self::SetBpm { bpm: *bpm },
            Command::SetTempoMap(map) => Self::SetTempoMap { map: map.clone() },
            Command::SetMeter {
                beats_per_bar,
                beat_unit,
            } => Self::SetMeter {
                beats_per_bar: *beats_per_bar,
                beat_unit: *beat_unit,
            },
            Command::SetLaunchQuantize(quantize) => Self::SetLaunchQuantize {
                quantize: *quantize,
            },
            Command::LaunchClip { track, scene } => Self::LaunchClip {
                track: *track,
                scene: *scene,
            },
            Command::LaunchScene { scene } => Self::LaunchScene { scene: *scene },
            Command::StopTrack { track } => Self::StopTrack { track: *track },
            Command::RestoreLauncher { states } => Self::RestoreLauncher {
                states: states.clone(),
            },
            Command::ToggleMute { track } => Self::ToggleMute { track: *track },
            Command::ToggleSolo { track } => Self::ToggleSolo { track: *track },
            Command::ToggleArm { track } => Self::ToggleArm { track: *track },
            Command::SetMute { track, mute } => Self::SetMute {
                track: *track,
                mute: *mute,
            },
            Command::SetSolo { track, solo } => Self::SetSolo {
                track: *track,
                solo: *solo,
            },
            Command::SetArm { track, arm } => Self::SetArm {
                track: *track,
                arm: *arm,
            },
            Command::ClearSends { track } => Self::ClearSends { track: *track },
            Command::SetSendEnabledByLast { track, enabled } => Self::SetSendEnabledByLast {
                track: *track,
                enabled: *enabled,
            },
            Command::SetVolume { track, db } => Self::SetVolume {
                track: *track,
                db: *db,
            },
            Command::SetPan { track, pan } => Self::SetPan {
                track: *track,
                pan: *pan,
            },
            Command::AddSend {
                track,
                target,
                amount_db,
                mode,
            } => Self::AddSend {
                track: *track,
                target: *target,
                amount_db: *amount_db,
                mode: *mode,
            },
            Command::RemoveSend { track, send_index } => Self::RemoveSend {
                track: *track,
                send_index: *send_index,
            },
            Command::InsertSend {
                track,
                send_index,
                target,
                amount_db,
                mode,
                enabled,
            } => Self::InsertSend {
                track: *track,
                send_index: *send_index,
                target: *target,
                amount_db: *amount_db,
                mode: *mode,
                enabled: *enabled,
            },
            Command::SetSendAmount {
                track,
                send_index,
                amount_db,
            } => Self::SetSendAmount {
                track: *track,
                send_index: *send_index,
                amount_db: *amount_db,
            },
            Command::SetSendMode {
                track,
                send_index,
                mode,
            } => Self::SetSendMode {
                track: *track,
                send_index: *send_index,
                mode: *mode,
            },
            Command::SetSendEnabled {
                track,
                send_index,
                enabled,
            } => Self::SetSendEnabled {
                track: *track,
                send_index: *send_index,
                enabled: *enabled,
            },
            Command::SetSynthProgram { channel, preset } => Self::SetSynthProgram {
                channel: *channel,
                preset: preset.clone(),
            },
            Command::FireCue { name } => Self::FireCue { name: name.clone() },
            Command::SetPluginParam {
                track_idx,
                param_id,
                value,
            } => Self::SetPluginParam {
                track_idx: *track_idx,
                param_id: *param_id,
                value: *value,
            },
            Command::SetPluginParamMapping {
                track_idx,
                param_id,
                range,
                evaluator,
                host_name,
                param_name,
            } => Self::SetPluginParamMapping {
                track_idx: *track_idx,
                param_id: *param_id,
                range: *range,
                evaluator: evaluator.clone(),
                host_name: host_name.clone(),
                param_name: param_name.clone(),
            },
            Command::RemovePluginParamMapping {
                track_idx,
                param_id,
            } => Self::RemovePluginParamMapping {
                track_idx: *track_idx,
                param_id: *param_id,
            },
            Command::AddGroup { group } => Self::AddGroup {
                group: (**group).clone(),
            },
            Command::RemoveGroup { index } => Self::RemoveGroup { index: *index },
            Command::SetGroupVolume { index, db } => Self::SetGroupVolume {
                index: *index,
                db: *db,
            },
            Command::SetGroupPan { index, pan } => Self::SetGroupPan {
                index: *index,
                pan: *pan,
            },
            Command::ToggleGroupMute { index } => Self::ToggleGroupMute { index: *index },
            Command::ToggleGroupSolo { index } => Self::ToggleGroupSolo { index: *index },
            Command::SetClickEnabled(enabled) => Self::SetClickEnabled { enabled: *enabled },
            Command::SetClickVolume(db) => Self::SetClickVolume { db: *db },
            Command::SetClickFrequency { regular, accent } => Self::SetClickFrequency {
                regular: *regular,
                accent: *accent,
            },
            Command::SetClickAccentOn(beat) => Self::SetClickAccentOn { beat: *beat },
            Command::ArmCountIn(bars) => Self::ArmCountIn { bars: *bars },
            Command::MidiPanic => Self::MidiPanic,
            Command::SetClockAuthority(_)
            | Command::EnableLink
            | Command::DisableLink
            | Command::SetClockQuantum(_)
            | Command::ApplyDelta { .. }
            | Command::AddEffect { .. }
            | Command::RemoveEffect { .. }
            | Command::SetEffectEnabled { .. }
            | Command::ClearEffects { .. }
            | Command::SetSynthTuning { .. }
            | Command::LoadSession(_)
            | Command::LoadSessionWithPlugins { .. } => return None,
        })
    }

    /// Convert back to the runtime command consumed by headless replay.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn to_command(&self) -> Command {
        match self {
            Self::Play => Command::Play,
            Self::Stop => Command::Stop,
            Self::Rewind => Command::Rewind,
            Self::SeekToBar { bar } => Command::SeekToBar { bar: *bar },
            Self::SeekToTick { tick } => Command::SeekToTick { tick: *tick },
            Self::SetBpm { bpm } => Command::SetBpm(*bpm),
            Self::SetTempoMap { map } => Command::SetTempoMap(map.clone()),
            Self::SetMeter {
                beats_per_bar,
                beat_unit,
            } => Command::SetMeter {
                beats_per_bar: *beats_per_bar,
                beat_unit: *beat_unit,
            },
            Self::SetLaunchQuantize { quantize } => Command::SetLaunchQuantize(*quantize),
            Self::LaunchClip { track, scene } => Command::LaunchClip {
                track: *track,
                scene: *scene,
            },
            Self::LaunchScene { scene } => Command::LaunchScene { scene: *scene },
            Self::StopTrack { track } => Command::StopTrack { track: *track },
            Self::RestoreLauncher { states } => Command::RestoreLauncher {
                states: states.clone(),
            },
            Self::ToggleMute { track } => Command::ToggleMute { track: *track },
            Self::ToggleSolo { track } => Command::ToggleSolo { track: *track },
            Self::ToggleArm { track } => Command::ToggleArm { track: *track },
            Self::SetMute { track, mute } => Command::SetMute {
                track: *track,
                mute: *mute,
            },
            Self::SetSolo { track, solo } => Command::SetSolo {
                track: *track,
                solo: *solo,
            },
            Self::SetArm { track, arm } => Command::SetArm {
                track: *track,
                arm: *arm,
            },
            Self::ClearSends { track } => Command::ClearSends { track: *track },
            Self::SetSendEnabledByLast { track, enabled } => Command::SetSendEnabledByLast {
                track: *track,
                enabled: *enabled,
            },
            Self::SetVolume { track, db } => Command::SetVolume {
                track: *track,
                db: *db,
            },
            Self::SetPan { track, pan } => Command::SetPan {
                track: *track,
                pan: *pan,
            },
            Self::AddSend {
                track,
                target,
                amount_db,
                mode,
            } => Command::AddSend {
                track: *track,
                target: *target,
                amount_db: *amount_db,
                mode: *mode,
            },
            Self::RemoveSend { track, send_index } => Command::RemoveSend {
                track: *track,
                send_index: *send_index,
            },
            Self::InsertSend {
                track,
                send_index,
                target,
                amount_db,
                mode,
                enabled,
            } => Command::InsertSend {
                track: *track,
                send_index: *send_index,
                target: *target,
                amount_db: *amount_db,
                mode: *mode,
                enabled: *enabled,
            },
            Self::SetSendAmount {
                track,
                send_index,
                amount_db,
            } => Command::SetSendAmount {
                track: *track,
                send_index: *send_index,
                amount_db: *amount_db,
            },
            Self::SetSendMode {
                track,
                send_index,
                mode,
            } => Command::SetSendMode {
                track: *track,
                send_index: *send_index,
                mode: *mode,
            },
            Self::SetSendEnabled {
                track,
                send_index,
                enabled,
            } => Command::SetSendEnabled {
                track: *track,
                send_index: *send_index,
                enabled: *enabled,
            },
            Self::SetSynthProgram { channel, preset } => Command::SetSynthProgram {
                channel: *channel,
                preset: preset.clone(),
            },
            Self::FireCue { name } => Command::FireCue { name: name.clone() },
            Self::SetPluginParam {
                track_idx,
                param_id,
                value,
            } => Command::SetPluginParam {
                track_idx: *track_idx,
                param_id: *param_id,
                value: *value,
            },
            Self::SetPluginParamMapping {
                track_idx,
                param_id,
                range,
                evaluator,
                host_name,
                param_name,
            } => Command::SetPluginParamMapping {
                track_idx: *track_idx,
                param_id: *param_id,
                range: *range,
                evaluator: evaluator.clone(),
                host_name: host_name.clone(),
                param_name: param_name.clone(),
            },
            Self::RemovePluginParamMapping {
                track_idx,
                param_id,
            } => Command::RemovePluginParamMapping {
                track_idx: *track_idx,
                param_id: *param_id,
            },
            Self::AddGroup { group } => Command::AddGroup {
                group: Box::new(group.clone()),
            },
            Self::RemoveGroup { index } => Command::RemoveGroup { index: *index },
            Self::SetGroupVolume { index, db } => Command::SetGroupVolume {
                index: *index,
                db: *db,
            },
            Self::SetGroupPan { index, pan } => Command::SetGroupPan {
                index: *index,
                pan: *pan,
            },
            Self::ToggleGroupMute { index } => Command::ToggleGroupMute { index: *index },
            Self::ToggleGroupSolo { index } => Command::ToggleGroupSolo { index: *index },
            Self::SetClickEnabled { enabled } => Command::SetClickEnabled(*enabled),
            Self::SetClickVolume { db } => Command::SetClickVolume(*db),
            Self::SetClickFrequency { regular, accent } => Command::SetClickFrequency {
                regular: *regular,
                accent: *accent,
            },
            Self::SetClickAccentOn { beat } => Command::SetClickAccentOn(*beat),
            Self::ArmCountIn { bars } => Command::ArmCountIn(*bars),
            Self::MidiPanic => Command::MidiPanic,
        }
    }

    /// Stable human-readable transcript label.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Play => "play".to_owned(),
            Self::Stop => "stop".to_owned(),
            Self::Rewind => "rewind".to_owned(),
            Self::SeekToBar { bar } => format!("seek bar {bar}"),
            Self::SeekToTick { tick } => format!("seek tick {tick}"),
            Self::SetBpm { bpm } => format!("bpm {bpm}"),
            Self::SetTempoMap { .. } => "tempo map".to_owned(),
            Self::SetMeter {
                beats_per_bar,
                beat_unit,
            } => format!("meter {beats_per_bar}/{beat_unit}"),
            Self::SetLaunchQuantize { quantize } => format!("quantize {quantize:?}"),
            Self::LaunchClip { track, scene } => format!("launch clip {track}:{scene}"),
            Self::LaunchScene { scene } => format!("launch scene {scene}"),
            Self::StopTrack { track } => format!("stop track {track}"),
            Self::RestoreLauncher { .. } => "restore launcher".to_owned(),
            Self::ToggleMute { track } => format!("toggle mute {track}"),
            Self::ToggleSolo { track } => format!("toggle solo {track}"),
            Self::ToggleArm { track } => format!("toggle arm {track}"),
            Self::SetMute { track, mute } => format!("mute {track} {mute}"),
            Self::SetSolo { track, solo } => format!("solo {track} {solo}"),
            Self::SetArm { track, arm } => format!("arm {track} {arm}"),
            Self::ClearSends { track } => format!("clear sends {track}"),
            Self::SetSendEnabledByLast { track, enabled } => {
                format!("last send {track} enabled {enabled}")
            }
            Self::SetVolume { track, db } => format!("volume {track} {db} dB"),
            Self::SetPan { track, pan } => format!("pan {track} {pan}"),
            Self::AddSend { track, target, .. } => format!("send add {track} -> {target}"),
            Self::RemoveSend { track, send_index } => {
                format!("send remove {track}:{send_index}")
            }
            Self::InsertSend {
                track, send_index, ..
            } => {
                format!("send insert {track}:{send_index}")
            }
            Self::SetSendAmount {
                track, send_index, ..
            } => format!("send amount {track}:{send_index}"),
            Self::SetSendMode {
                track, send_index, ..
            } => format!("send mode {track}:{send_index}"),
            Self::SetSendEnabled {
                track,
                send_index,
                enabled,
            } => format!("send enabled {track}:{send_index} {enabled}"),
            Self::SetSynthProgram { channel, preset } => {
                format!("synth program {channel} {preset}")
            }
            Self::FireCue { name } => format!("cue {name}"),
            Self::SetPluginParam {
                track_idx,
                param_id,
                value,
            } => format!("plugin param {track_idx}:{param_id} {value}"),
            Self::SetPluginParamMapping {
                track_idx,
                param_id,
                ..
            } => format!("plugin map {track_idx}:{param_id}"),
            Self::RemovePluginParamMapping {
                track_idx,
                param_id,
            } => format!("plugin unmap {track_idx}:{param_id}"),
            Self::AddGroup { group } => format!("group add {}", group.name),
            Self::RemoveGroup { index } => format!("group remove {index}"),
            Self::SetGroupVolume { index, db } => format!("group volume {index} {db} dB"),
            Self::SetGroupPan { index, pan } => format!("group pan {index} {pan}"),
            Self::ToggleGroupMute { index } => format!("group mute {index}"),
            Self::ToggleGroupSolo { index } => format!("group solo {index}"),
            Self::SetClickEnabled { enabled } => format!("click {enabled}"),
            Self::SetClickVolume { db } => format!("click volume {db} dB"),
            Self::SetClickFrequency { regular, accent } => {
                format!("click frequency {regular}/{accent} Hz")
            }
            Self::SetClickAccentOn { beat } => format!("click accent {beat}"),
            Self::ArmCountIn { bars } => format!("count-in {bars} bars"),
            Self::MidiPanic => "midi panic".to_owned(),
        }
    }
}

/// Complete append-only performance word.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PerformanceLog {
    /// Recording metadata.
    pub header: LogHeader,
    /// Commands in successful delivery order.
    pub entries: Vec<LogEntry>,
}

impl PerformanceLog {
    /// Construct an empty armed log.
    #[must_use]
    pub const fn new(header: LogHeader) -> Self {
        Self {
            header,
            entries: Vec::new(),
        }
    }

    /// Persist this log as deterministic pretty JSON.
    pub fn save(&self, path: &Path) -> Result<(), PerfLogError> {
        let writer = BufWriter::new(File::create(path)?);
        serde_json::to_writer_pretty(writer, self)?;
        Ok(())
    }

    /// Read a `.neume-perf` JSON file.
    pub fn load(path: &Path) -> Result<Self, PerfLogError> {
        let reader = BufReader::new(File::open(path)?);
        Ok(serde_json::from_reader(reader)?)
    }
}

/// Deterministic headless replay result.
#[derive(Clone, Debug)]
pub struct ReplayResult {
    pattern: Pattern<MidiEvent>,
    bpm: f64,
    end_tick: Ticks,
    transcript: Vec<String>,
}

impl ReplayResult {
    /// Write replayed notes through the existing Standard MIDI File writer.
    pub fn write_midi(&self, path: &Path) -> Result<(), PerfLogError> {
        neume_output::write_midi(
            &self.pattern,
            path,
            self.bpm,
            DEFAULT_PPQ,
            "performance",
            &[],
            Some(self.end_tick.max(1)),
        )?;
        Ok(())
    }

    /// Human-readable applied-command transcript.
    #[must_use]
    pub fn transcript(&self) -> &[String] {
        &self.transcript
    }

    /// Replayed note pattern.
    #[must_use]
    pub fn pattern(&self) -> &Pattern<MidiEvent> {
        &self.pattern
    }
}

/// Performance-log persistence or replay failure.
#[derive(Debug, thiserror::Error)]
pub enum PerfLogError {
    /// File access failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Invalid JSON log.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// Invalid neume source or session.
    #[error("cannot replay source: {0}")]
    Source(String),
    /// Source bytes do not match the recording header.
    #[error("source hash mismatch: log expects {expected}, got {actual}")]
    SourceHash {
        /// Header hash.
        expected: String,
        /// Supplied source hash.
        actual: String,
    },
    /// MIDI writer failure.
    #[error(transparent)]
    Midi(#[from] neume_output::MidiWriteError),
    /// A scheduled note could not be represented.
    #[error("cannot materialize replay event: {0}")]
    Event(String),
}

/// Replay a command word against the existing headless runtime abstractions.
pub fn replay(log: &PerformanceLog, source: &str) -> Result<ReplayResult, PerfLogError> {
    let actual_hash = crate::sha256_hex(source.as_bytes());
    if !log.header.source_hash.is_empty() && log.header.source_hash != actual_hash {
        return Err(PerfLogError::SourceHash {
            expected: log.header.source_hash.clone(),
            actual: actual_hash,
        });
    }

    let program =
        neume_dsl::parse(source).map_err(|errors| PerfLogError::Source(format!("{errors:?}")))?;
    let schedule =
        neume_dsl::schedule(&program).map_err(|error| PerfLogError::Source(error.to_string()))?;
    let mut session = crate::from_program(&program, "performance replay")
        .map_err(|error| PerfLogError::Source(error.to_string()))?;
    let transport = Transport::new();
    transport.set_ppq(DEFAULT_PPQ);
    transport.set_meter(session.meter.beats_per_bar, session.meter.beat_unit);
    transport.set_cycle_ticks(session.bar_ticks(transport.ppq()));
    transport.set_bpm(schedule.bpm);
    let engine = Engine::new(transport.clone());
    let mut launcher = Launcher::new();
    let mut transcript = Vec::with_capacity(log.entries.len());

    let max_logged_tick = log
        .entries
        .iter()
        .map(|entry| entry.tick.max(0))
        .max()
        .unwrap_or(0);
    let final_is_stop = log.entries.last().is_some_and(|entry| {
        matches!(
            entry.cmd,
            LoggedCommand::Stop | LoggedCommand::Rewind | LoggedCommand::MidiPanic
        )
    });
    let end_tick = if final_is_stop {
        max_logged_tick.saturating_add(1)
    } else {
        max_logged_tick.saturating_add(session.bar_ticks(DEFAULT_PPQ))
    };

    let mut cursor = 0;
    let mut index = 0;
    while index < log.entries.len() {
        let tick = log.entries[index].tick.max(0);
        flush_launches_before(&mut launcher, &session, &engine, tick, &mut cursor);
        transport.set_tick(tick);
        while index < log.entries.len() && log.entries[index].tick.max(0) == tick {
            let entry = &log.entries[index];
            apply_headless_command(
                entry.cmd.to_command(),
                &transport,
                &engine,
                &mut launcher,
                &mut session,
            );
            transcript.push(format!(
                "{:>10}  +{:>10}ns  {}",
                entry.tick,
                entry.wall_ns,
                entry.cmd.label()
            ));
            index += 1;
        }
        launcher.flush(&session, &engine, tick);
        cursor = cursor.max(tick);
    }
    flush_launches_through(&mut launcher, &session, &engine, end_tick, &mut cursor);

    let dispatched = engine.pump_block_window(0, end_tick.saturating_add(1), u32::MAX);
    let pattern = dispatched_to_pattern(dispatched, end_tick)?;
    Ok(ReplayResult {
        pattern,
        bpm: schedule.bpm,
        end_tick,
        transcript,
    })
}

fn flush_launches_before(
    launcher: &mut Launcher,
    session: &crate::Session,
    engine: &Engine,
    before: Ticks,
    cursor: &mut Ticks,
) {
    while let Some(next) = launcher.next_pending_tick() {
        if next >= before {
            break;
        }
        launcher.flush(session, engine, next);
        *cursor = (*cursor).max(next);
    }
}

fn flush_launches_through(
    launcher: &mut Launcher,
    session: &crate::Session,
    engine: &Engine,
    through: Ticks,
    cursor: &mut Ticks,
) {
    while let Some(next) = launcher.next_pending_tick() {
        if next > through {
            break;
        }
        launcher.flush(session, engine, next);
        *cursor = (*cursor).max(next);
    }
}

fn dispatched_to_pattern(
    mut dispatched: Vec<neume_rt::DispatchedEvent>,
    end_tick: Ticks,
) -> Result<Pattern<MidiEvent>, PerfLogError> {
    type NoteKey = (String, u8, u8);

    dispatched.sort_by_key(|event| event.tick);
    let mut active: HashMap<NoteKey, VecDeque<(Ticks, u8)>> = HashMap::new();
    let mut notes = Vec::new();
    for event in dispatched {
        match event.event {
            SchedEvent::NoteOn {
                channel,
                key,
                velocity,
                destination,
            } if velocity > 0 => {
                active
                    .entry((destination.to_string(), channel, key))
                    .or_default()
                    .push_back((event.tick, velocity));
            }
            SchedEvent::NoteOff {
                channel,
                key,
                destination,
                ..
            }
            | SchedEvent::NoteOn {
                channel,
                key,
                velocity: 0,
                destination,
            } => {
                let note_key = (destination.to_string(), channel, key);
                let Some(queue) = active.get_mut(&note_key) else {
                    continue;
                };
                let Some((start, velocity)) = queue.pop_front() else {
                    continue;
                };
                notes.push(
                    MidiEvent::new(
                        start,
                        event.tick.saturating_sub(start).max(1),
                        key,
                        velocity,
                        channel,
                    )
                    .map_err(|error| PerfLogError::Event(error.to_string()))?,
                );
            }
            _ => {}
        }
    }
    for ((_, channel, key), queue) in active {
        for (start, velocity) in queue {
            notes.push(
                MidiEvent::new(
                    start,
                    end_tick.saturating_sub(start).max(1),
                    key,
                    velocity,
                    channel,
                )
                .map_err(|error| PerfLogError::Event(error.to_string()))?,
            );
        }
    }
    Ok(Pattern::from_events(notes, "performance"))
}

fn epoch_ns() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    u64::try_from(nanos).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const SOURCE: &str = "@bpm 120\nvoice lead on default = \"60 62\"\n";

    fn demo_log() -> PerformanceLog {
        PerformanceLog {
            header: LogHeader {
                source_hash: crate::sha256_hex(SOURCE.as_bytes()),
                project_hash: "project".to_owned(),
                seed: 7,
                head_revision: Some("revision".to_owned()),
                created_ns: 1,
            },
            entries: vec![
                LogEntry {
                    tick: 0,
                    wall_ns: 0,
                    cmd: LoggedCommand::Play,
                },
                LogEntry {
                    tick: 0,
                    wall_ns: 1,
                    cmd: LoggedCommand::SetLaunchQuantize {
                        quantize: LaunchQuantize::None,
                    },
                },
                LogEntry {
                    tick: 0,
                    wall_ns: 2,
                    cmd: LoggedCommand::LaunchClip { track: 0, scene: 0 },
                },
                LogEntry {
                    tick: 480,
                    wall_ns: 3,
                    cmd: LoggedCommand::SetVolume { track: 0, db: -6.0 },
                },
                LogEntry {
                    tick: 960,
                    wall_ns: 4,
                    cmd: LoggedCommand::Stop,
                },
            ],
        }
    }

    #[test]
    fn json_round_trip_preserves_command_word() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("demo.neume-perf");
        let log = demo_log();
        log.save(&path).unwrap();
        assert_eq!(PerformanceLog::load(&path).unwrap(), log);
    }

    #[test]
    fn replay_is_byte_identical_across_runs() {
        let directory = tempdir().unwrap();
        let first = directory.path().join("a.mid");
        let second = directory.path().join("b.mid");
        let log = demo_log();

        replay(&log, SOURCE).unwrap().write_midi(&first).unwrap();
        replay(&log, SOURCE).unwrap().write_midi(&second).unwrap();

        assert_eq!(
            std::fs::read(first).unwrap(),
            std::fs::read(second).unwrap()
        );
    }

    #[test]
    fn replay_reuses_command_application_and_produces_notes() {
        let result = replay(&demo_log(), SOURCE).unwrap();
        assert!(!result.pattern().events().is_empty());
        assert_eq!(result.transcript().len(), 5);
    }

    #[test]
    fn runtime_audio_callback_section_does_not_reference_performance_logging() {
        let source = include_str!("runtime.rs");
        let callback = source
            .split_once("fn audio_tick(")
            .and_then(|(_, tail)| tail.split_once("fn apply_command_with_recording"))
            .map(|(body, _)| body)
            .expect("audio callback is present");
        assert!(!callback.contains("perf_log"));
        assert!(!callback.contains("PerformanceLog"));
    }

    #[test]
    fn runtime_audio_callback_has_no_search_schema_or_materialization_path() {
        let source = include_str!("runtime.rs");
        let callback = source
            .split_once("fn audio_tick(")
            .and_then(|(_, tail)| tail.split_once("fn apply_command_with_recording"))
            .map(|(body, _)| body)
            .expect("audio callback is present");
        for forbidden in [
            "panproto",
            "check_model",
            "parse(",
            "RealizationEngine",
            ".realize(",
            ".materialize(",
            "CandidateGenerator",
            "AnytimeSolver",
        ] {
            assert!(
                !callback.contains(forbidden),
                "audio callback contains forbidden control-plane operation `{forbidden}`"
            );
        }
    }

    #[test]
    fn device_callback_uses_nonblocking_single_owner_world_token() {
        let source = include_str!("runtime.rs");
        let callback = source
            .split_once("fn make_block_fn(")
            .and_then(|(_, tail)| tail.split_once("fn apply_due_schedule_swaps"))
            .map(|(body, _)| body)
            .expect("device callback wrapper is present");
        assert!(callback.contains("world.try_lock()"));
        assert!(!callback.contains("world.lock()"));
        assert!(callback.contains("out.fill(0.0)"));
    }
}
