//! Command channel + live session helpers.
//!
//! All mutating operations the TUI wants to apply to the engine flow
//! through a [`Command`]. The audio thread drains the channel at
//! block boundaries; the UI thread enqueues without ever taking a
//! lock on engine state.

use std::sync::Arc;

use crossbeam_channel::{Receiver, Sender, TrySendError, bounded};
use neume_dsl::Program;
use neume_live::param_runtime::Evaluator;
use neume_live::{LaunchQuantize, LivePlugins, Session, from_program, live_plugins};

/// One mutating intent flowing UI -> audio thread.
#[derive(Clone, Debug)]
pub enum Command {
    /// Start playback.
    Play,
    /// Stop playback (keep play-head position).
    Stop,
    /// Rewind to bar 0.
    Rewind,
    /// Set tempo in BPM. Collapses any active tempo map to a constant.
    SetBpm(f64),
    /// Replace the active tempo automation map. Routed to
    /// `LiveRuntime::set_tempo_map`; the audio thread swaps the
    /// transport's `ArcSwap<TempoMap>` lock-free.
    SetTempoMap(neume_rt::TempoMap),
    /// Set time signature `(beats_per_bar, beat_unit)`.
    SetMeter(u32, u32),
    /// Replace the launch quantization.
    SetLaunchQuantize(LaunchQuantize),
    /// Launch a single clip at `(track, scene)`.
    LaunchClip {
        /// Track index.
        track: usize,
        /// Scene index.
        scene: usize,
    },
    /// Launch every non-empty clip in `scene`.
    LaunchScene {
        /// Scene index.
        scene: usize,
    },
    /// Stop all queued launches on `track`.
    StopTrack {
        /// Track index.
        track: usize,
    },
    /// Toggle mute on `track`.
    ToggleMute {
        /// Track index.
        track: usize,
    },
    /// Toggle solo on `track`.
    ToggleSolo {
        /// Track index.
        track: usize,
    },
    /// Toggle record-arm on `track`.
    ToggleArm {
        /// Track index.
        track: usize,
    },
    /// Set track volume, in dB.
    SetVolume {
        /// Track index.
        track: usize,
        /// dB value.
        db: f32,
    },
    /// Set track pan; `-1.0` left, `1.0` right.
    SetPan {
        /// Track index.
        track: usize,
        /// Pan value.
        pan: f32,
    },
    /// Append a send slot routing `track` to `target` at `amount_db`.
    AddSend {
        /// Source track index.
        track: usize,
        /// Destination return-track index.
        target: usize,
        /// Initial level in dB.
        amount_db: f32,
        /// Tap point in the source-track signal chain.
        mode: neume_live::SendMode,
    },
    /// Remove the send slot at `send_index` on `track`.
    RemoveSend {
        /// Source track index.
        track: usize,
        /// Index into `Track.sends`.
        send_index: usize,
    },
    /// Set the dB level of one send slot.
    SetSendAmount {
        /// Source track index.
        track: usize,
        /// Index into `Track.sends`.
        send_index: usize,
        /// New level in dB.
        amount_db: f32,
    },
    /// Switch a send slot's tap point.
    SetSendMode {
        /// Source track index.
        track: usize,
        /// Index into `Track.sends`.
        send_index: usize,
        /// New tap-point mode.
        mode: neume_live::SendMode,
    },
    /// Enable / disable a send slot without losing its amount.
    SetSendEnabled {
        /// Source track index.
        track: usize,
        /// Index into `Track.sends`.
        send_index: usize,
        /// `true` to engage; `false` to bypass.
        enabled: bool,
    },
    /// Replace the loaded program; the audio thread rebuilds its
    /// session view from this on its next safe boundary.
    LoadProgram {
        /// Arc-shared program AST.
        program: Arc<Program>,
        /// Display name (used as session name).
        name: String,
    },
    /// Set a plugin parameter on `track` to a constant value. The
    /// audio thread calls `host.set_param` and clamps to the
    /// parameter's plain range.
    SetPluginParam {
        /// Track index that owns the plugin host.
        track: usize,
        /// Plugin-stable parameter id.
        param_id: u32,
        /// Plain (non-normalized) parameter value.
        value: f32,
    },
    /// Install (or replace) a compiled parameter-mapping evaluator on
    /// `(track, param_id)`. The audio thread evaluates it per block
    /// and emits a `ParamValue` event into the plugin host.
    SetPluginParamMapping {
        /// Track index that owns the plugin host.
        track: usize,
        /// Plugin-stable parameter id.
        param_id: u32,
        /// Plain `(min, max)` range used to rescale the evaluator's
        /// output.
        range: (f32, f32),
        /// Compiled evaluator.
        evaluator: Evaluator,
        /// Display name of the owning bus / track.
        host_name: String,
        /// Plugin parameter name.
        param_name: String,
    },
    /// Remove the parameter mapping on `(track, param_id)`.
    RemovePluginParamMapping {
        /// Track index that owns the plugin host.
        track: usize,
        /// Plugin-stable parameter id.
        param_id: u32,
    },
    /// Swap the cpal output device by case-insensitive substring
    /// match. The UI dispatcher calls
    /// [`neume_live::LiveRuntime::switch_audio_device`] on the control
    /// side; the runtime preserves session, transport, synth, and
    /// recorder state across the swap.
    SwitchAudioDevice(String),
    /// Enable or disable the click track / metronome.
    SetClickEnabled(bool),
    /// Set the click volume in dB.
    SetClickVolume(f32),
    /// Set the click sine frequencies for regular and accent beats.
    SetClickFrequency {
        /// Regular-click frequency in Hz.
        regular: f32,
        /// Accent-click frequency in Hz.
        accent: f32,
    },
    /// Set the 1-based accent-beat index inside a bar.
    SetClickAccentOn(u32),
    /// Arm a count-in of N bars before the next play.
    ArmCountIn(u32),
    /// Quit the run-loop: the audio thread will release its sinks.
    Quit,
    /// Append a new VCA or submix group to the live session.
    AddGroup {
        /// Group descriptor.
        group: neume_live::session::Group,
    },
    /// Remove the group at `index`.
    RemoveGroup {
        /// Group index in `Session.groups`.
        index: usize,
    },
    /// Set the group's fader.
    SetGroupVolume {
        /// Group index.
        index: usize,
        /// New fader in dB.
        db: f32,
    },
    /// Set the group's pan.
    SetGroupPan {
        /// Group index.
        index: usize,
        /// Pan in `[-1, 1]`.
        pan: f32,
    },
    /// Toggle the group's mute flag.
    ToggleGroupMute {
        /// Group index.
        index: usize,
    },
    /// Toggle the group's solo flag.
    ToggleGroupSolo {
        /// Group index.
        index: usize,
    },
}

/// Sender half of the command channel.
pub type CommandTx = Sender<Command>;

/// Receiver half of the command channel.
pub type CommandRx = Receiver<Command>;

/// Construct a bounded command channel sized for the worst-case UI
/// burst between two audio blocks.
#[must_use]
pub fn channel() -> (CommandTx, CommandRx) {
    bounded(256)
}

/// Build a [`Session`] from a parsed `Program`. Mirrors
/// [`neume_live::from_program`] but returns `anyhow::Error` for
/// uniform command-bar reporting.
///
/// This entry point is used by snapshot / view consumers that do not
/// need plugin hosts (e.g. the AST inspector or mixer-peak vector
/// sizing). Audio-thread consumers must use
/// [`session_and_plugins_from_program`] so that VST3 / CLAP buses get
/// their hosts wired and their `param ... = ...` mappings compiled.
pub fn session_from_program(program: &Program, name: &str) -> Result<Session, anyhow::Error> {
    let session = from_program(program, name)?;
    Ok(session)
}

/// Build a [`Session`] **and** its [`LivePlugins`] sidecar. The
/// returned `LivePlugins` owns the plugin-instrument hosts for any
/// `bus name : vst3 ...` / `bus name : clap ...` declaration and the
/// compiled `param host.param = expr` mappings. Pass the pair to
/// [`neume_live::LiveRuntime::start_with_plugins`].
pub fn session_and_plugins_from_program(
    program: &Program,
    name: &str,
) -> Result<(Session, LivePlugins), anyhow::Error> {
    let mut session = from_program(program, name)?;
    let plugins = live_plugins::from_program(program, &mut session);
    Ok((session, plugins))
}

/// Send a command non-blockingly; full / disconnected channels are
/// reported but never panic.
pub fn try_send(tx: &CommandTx, command: Command) -> Result<(), CommandSendError> {
    match tx.try_send(command) {
        Ok(()) => Ok(()),
        Err(TrySendError::Full(_)) => Err(CommandSendError::Full),
        Err(TrySendError::Disconnected(_)) => Err(CommandSendError::Disconnected),
    }
}

/// Why a command could not be enqueued.
#[derive(Debug, thiserror::Error)]
pub enum CommandSendError {
    /// The command channel is currently full; the UI should retry on
    /// the next tick.
    #[error("command channel is full")]
    Full,
    /// The audio thread has shut down.
    #[error("command channel is disconnected")]
    Disconnected,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_roundtrip() {
        let (tx, rx) = channel();
        try_send(&tx, Command::Play).unwrap();
        assert!(matches!(rx.recv().unwrap(), Command::Play));
    }

    #[test]
    fn session_from_simple_program() {
        let src = "voice kick on drums = \"bd ~ bd ~\"\n";
        let prog = neume_dsl::parse(src).unwrap();
        let session = session_from_program(&prog, "test").unwrap();
        assert_eq!(session.name, "test");
        assert_eq!(session.track_count(), 1);
    }
}
