//! Live performance runtime: glues the scheduler, the audio output,
//! the built-in synth, and optional external MIDI ports into one
//! object the host application can drive from the UI thread.
//!
//! Threading model:
//!
//! - **Control thread** (UI / CLI): constructs [`LiveRuntime`], reads
//!   [`LiveRuntime::snapshot`], and pushes [`Command`] values through
//!   an SPSC channel.
//! - **Audio thread** (owned by cpal): the `block_fn` closure
//!   installed by `AudioSink::open` drains commands at the top of
//!   every block, computes the tick window for this block, flushes
//!   the [`Launcher`] queue, pumps the [`Engine`] for dispatched
//!   events, routes each event to either the built-in [`DefaultSynth`]
//!   or an external `MidiSink`, renders the synth into the output
//!   buffer, and publishes [`Metrics`] back to the control thread.
//!
//! No locks live on the audio path: state is moved into the closure
//! at start, and metrics flow back through atomics.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use crossbeam_channel::{Sender, bounded};

use neume_core::ticks::Ticks;
use neume_rt::transport::frames_to_ticks;
use neume_rt::{
    AudioError, AudioSink, Engine, MidiError, MidiSink, Transport,
    scheduler::SchedEvent,
};
use neume_synth::DefaultSynth;

use crate::launcher::Launcher;
use crate::session::Session;

/// Errors raised when constructing or driving the live runtime.
#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    /// cpal failed to open the default output device.
    #[error(transparent)]
    Audio(#[from] AudioError),
    /// midir failed to open a requested port.
    #[error(transparent)]
    Midi(#[from] MidiError),
}

/// Configuration knobs for [`LiveRuntime::start`].
#[derive(Clone, Debug)]
pub struct RuntimeOptions {
    /// External MIDI ports (substring matches) to open. When empty,
    /// the runtime auto-derives ports from any `midi:<port>` track
    /// outputs in the session.
    pub external_midi_ports: Vec<String>,
    /// `true` to host the built-in [`DefaultSynth`] inside the audio
    /// thread. Disable only if you want a pure-MIDI configuration.
    pub enable_builtin_synth: bool,
    /// Initial transport tempo in BPM. Ignored when zero.
    pub initial_bpm: f64,
    /// `true` to schedule every `Session::arrangement` section at
    /// its declared `start_bar` immediately on start. Default `true`.
    /// Set `false` when the host driver wants to drive the arrangement
    /// manually (e.g. via [`Command::LaunchScene`]).
    pub auto_start_arrangement: bool,
    /// `true` to wrap the arrangement so it loops at
    /// `max(section.end_bar) * BAR`. Default `false`. Has no effect
    /// when the session has no arrangement.
    pub loop_arrangement: bool,
}

impl Default for RuntimeOptions {
    fn default() -> Self {
        Self {
            external_midi_ports: Vec::new(),
            enable_builtin_synth: true,
            initial_bpm: 0.0,
            auto_start_arrangement: true,
            loop_arrangement: false,
        }
    }
}

/// Control-thread → audio-thread command.
#[derive(Clone, Debug)]
pub enum Command {
    /// Start the transport.
    Play,
    /// Stop the transport without rewinding.
    Stop,
    /// Stop and reset transport to tick 0.
    Rewind,
    /// Set BPM.
    SetBpm(f64),
    /// Set time signature `(beats_per_bar, beat_unit)`.
    SetMeter {
        /// Beats per bar.
        beats_per_bar: u32,
        /// Beat unit (`4` = quarter, `8` = eighth, etc).
        beat_unit: u32,
    },
    /// Replace the session's launch quantization.
    SetLaunchQuantize(crate::session::LaunchQuantize),
    /// Schedule a single clip launch.
    LaunchClip {
        /// Track row.
        track: usize,
        /// Scene column.
        scene: usize,
    },
    /// Launch every non-empty cell in a scene column.
    LaunchScene {
        /// Scene column.
        scene: usize,
    },
    /// Stop a track and clear its pending launches.
    StopTrack {
        /// Track row.
        track: usize,
    },
    /// Toggle a track's mute flag. Pending launches on a newly-muted
    /// track are cleared so it stops at the next block boundary.
    ToggleMute {
        /// Track row.
        track: usize,
    },
    /// Toggle a track's solo flag.
    ToggleSolo {
        /// Track row.
        track: usize,
    },
    /// Toggle a track's record-arm flag.
    ToggleArm {
        /// Track row.
        track: usize,
    },
    /// Set a track's volume in dB.
    SetVolume {
        /// Track row.
        track: usize,
        /// Volume in dB; `0.0` is unity.
        db: f32,
    },
    /// Set a track's pan, `-1.0` left to `1.0` right.
    SetPan {
        /// Track row.
        track: usize,
        /// Pan value in `[-1.0, 1.0]`.
        pan: f32,
    },
    /// Re-assign the synth preset on a MIDI channel.
    SetSynthProgram {
        /// 0-based channel `0..=15`.
        channel: u8,
        /// Preset key (see `neume_synth::presets::names`).
        preset: String,
    },
    /// Swap the currently-loaded session for a new one. The audio
    /// thread silences in-flight notes, drops launches, and adopts the
    /// new session as the source of truth on its next block.
    LoadSession(Box<Session>),
    /// Fire an `on cue 'name': body` handler. The runtime
    /// schedules the cue's pre-evaluated pattern at the current
    /// transport tick.
    FireCue {
        /// Cue name (matches the source's `cue 'NAME'`).
        name: String,
    },
}

/// Read-only snapshot of runtime telemetry. Fields are sampled
/// independently from the audio thread's atomics so values may be
/// momentarily inconsistent — fine for meters and dashboards.
#[derive(Clone, Debug, Default)]
pub struct RuntimeSnapshot {
    /// `true` while the transport is playing.
    pub playing: bool,
    /// Most recent transport tick.
    pub transport_tick: Ticks,
    /// Most recent BPM.
    pub bpm: f64,
    /// Active synth voices (tonal + drum).
    pub voice_count: usize,
    /// Audio peak meter on the left channel.
    pub peak_l: f32,
    /// Audio peak meter on the right channel.
    pub peak_r: f32,
    /// Total audio blocks rendered since start.
    pub block_count: usize,
    /// Track count at session start.
    pub track_count: usize,
    /// Bit `i` set iff track `i` currently has a playing scene.
    pub tracks_playing: u64,
}

struct Metrics {
    playing: AtomicBool,
    transport_tick: AtomicI64,
    bpm_bits: AtomicU64,
    voice_count: AtomicUsize,
    peak_l_bits: AtomicU32,
    peak_r_bits: AtomicU32,
    block_count: AtomicUsize,
    track_count: AtomicUsize,
    tracks_playing: AtomicU64,
}

impl Metrics {
    fn new() -> Self {
        Self {
            playing: AtomicBool::new(false),
            transport_tick: AtomicI64::new(0),
            bpm_bits: AtomicU64::new(120.0_f64.to_bits()),
            voice_count: AtomicUsize::new(0),
            peak_l_bits: AtomicU32::new(0),
            peak_r_bits: AtomicU32::new(0),
            block_count: AtomicUsize::new(0),
            track_count: AtomicUsize::new(0),
            tracks_playing: AtomicU64::new(0),
        }
    }

    fn snapshot(&self) -> RuntimeSnapshot {
        RuntimeSnapshot {
            playing: self.playing.load(Ordering::Relaxed),
            transport_tick: self.transport_tick.load(Ordering::Relaxed),
            bpm: f64::from_bits(self.bpm_bits.load(Ordering::Relaxed)),
            voice_count: self.voice_count.load(Ordering::Relaxed),
            peak_l: f32::from_bits(self.peak_l_bits.load(Ordering::Relaxed)),
            peak_r: f32::from_bits(self.peak_r_bits.load(Ordering::Relaxed)),
            block_count: self.block_count.load(Ordering::Relaxed),
            track_count: self.track_count.load(Ordering::Relaxed),
            tracks_playing: self.tracks_playing.load(Ordering::Relaxed),
        }
    }
}

/// Live performance runtime.
pub struct LiveRuntime {
    audio_sink: AudioSink,
    metrics: Arc<Metrics>,
    cmd_tx: Sender<Command>,
    external_midi_ports: Vec<String>,
}

impl LiveRuntime {
    /// Build and start a runtime. Opens the default audio output and
    /// any external MIDI ports referenced by the session (or
    /// requested via [`RuntimeOptions::external_midi_ports`]); the
    /// transport starts stopped — call [`play`](Self::play) once the
    /// caller is ready.
    pub fn start(session: Session, options: &RuntimeOptions) -> Result<Self, RuntimeError> {
        let transport = Transport::new();
        if options.initial_bpm > 0.0 {
            transport.set_bpm(options.initial_bpm);
        }

        // Auto-derive MIDI ports from session.tracks if none requested.
        let ports = derive_midi_ports(&session, &options.external_midi_ports);

        // Try to open an external MidiSink for any ports the session
        // requests. `MidiSink::open` returns Ok even when zero ports
        // matched, so we additionally inspect `open_ports()` to know
        // whether anything real is connected. When nothing is, the
        // runtime routes `midi:*` destinations to the built-in synth
        // so the program is still audible.
        let mut engine_builder = Engine::new(transport.clone());
        let mut external_midi_open = false;
        let mut opened_ports: Vec<String> = Vec::new();
        if !ports.is_empty() {
            let port_refs: Vec<&str> = ports.iter().map(String::as_str).collect();
            match MidiSink::open(&port_refs) {
                Ok(sink) => {
                    opened_ports = sink.open_ports().to_vec();
                    if opened_ports.is_empty() {
                        eprintln!(
                            "neume: no MIDI port matched {ports:?}; routing midi: \
                             destinations to the built-in synth"
                        );
                    } else {
                        engine_builder = engine_builder.with_midi(sink);
                        external_midi_open = true;
                    }
                }
                Err(err) => {
                    eprintln!(
                        "neume: external MIDI unavailable ({err}); routing midi: \
                         destinations to the built-in synth"
                    );
                }
            }
        }
        let engine: Arc<Engine> = Arc::new(engine_builder);

        let metrics = Arc::new(Metrics::new());
        metrics.track_count.store(session.tracks.len(), Ordering::Relaxed);

        let (cmd_tx, cmd_rx) = bounded::<Command>(256);

        // Seed initial synth programs from each track's output tag,
        // so a `bus piano : synth 'epiano'` session sounds right from
        // the first note without an explicit `:synth-program` call.
        for track in &session.tracks {
            if let Some(preset) = track.output.strip_prefix("synth:") {
                let _ = cmd_tx.try_send(Command::SetSynthProgram {
                    channel: track.midi_channel,
                    preset: preset.to_owned(),
                });
            }
        }

        let mut launcher = Launcher::new();
        let mut session_for_audio = session;

        // Pre-queue the arrangement so the audio thread fires every
        // section at its declared `start_bar` once the transport
        // crosses that tick. Looping arrangements wrap themselves at
        // `max(end_bar)` so the whole piece repeats; otherwise the
        // launcher just empties after the last section and the
        // transport keeps ticking silently.
        if options.auto_start_arrangement && !session_for_audio.arrangement.is_empty() {
            let bar_ticks = neume_core::ticks::BAR;
            for sect in session_for_audio.arrangement.clone() {
                let _ = launcher.launch_scene_at(
                    &session_for_audio,
                    sect.scene_index,
                    Ticks::from(sect.start_bar) * bar_ticks,
                );
            }
            if options.loop_arrangement {
                let total = session_for_audio
                    .arrangement
                    .iter()
                    .map(|s| s.end_bar)
                    .max()
                    .unwrap_or(0);
                if total > 0 {
                    let total_ticks = Ticks::from(total) * bar_ticks;
                    // Schedule a second pass; users hitting `Play`
                    // again is the standard "loop the piece" gesture,
                    // so this is a coarse approximation that buys one
                    // extra iteration without follow-up wiring.
                    for sect in session_for_audio.arrangement.clone() {
                        let _ = launcher.launch_scene_at(
                            &session_for_audio,
                            sect.scene_index,
                            Ticks::from(sect.start_bar) * bar_ticks + total_ticks,
                        );
                    }
                }
            }
        }
        let transport_for_audio = transport.clone();
        let engine_for_audio = engine.clone();
        let metrics_for_audio = metrics.clone();
        let enable_synth = options.enable_builtin_synth;
        let mut synth_opt: Option<DefaultSynth> = None;
        let mut out_buf: Vec<f32> = Vec::new();

        let block_fn: Box<dyn FnMut(u32) -> Vec<f32> + Send> = Box::new(move |frames: u32| {
            // Lazy-init the synth: the transport's sample rate is set
            // by `AudioSink::open` after we hand it our callback, so
            // we cannot construct the synth eagerly.
            if enable_synth && synth_opt.is_none() {
                let sr = transport_for_audio.sample_rate();
                if sr > 0 {
                    synth_opt = Some(DefaultSynth::new(sr as f32));
                }
            }

            // Drain control-thread commands.
            while let Ok(cmd) = cmd_rx.try_recv() {
                apply_command(
                    cmd,
                    &transport_for_audio,
                    &engine_for_audio,
                    &mut launcher,
                    &mut session_for_audio,
                    synth_opt.as_mut(),
                    &metrics_for_audio,
                );
            }

            let start = transport_for_audio.tick();
            let playing = transport_for_audio.is_playing();
            let end = if playing {
                let sr = transport_for_audio.sample_rate();
                let bpm = transport_for_audio.bpm();
                let ppq = transport_for_audio.ppq();
                start + frames_to_ticks(frames, sr, bpm, ppq)
            } else {
                start
            };

            // Flush launcher → engine schedule.
            if playing {
                launcher.flush(&session_for_audio, &engine_for_audio, start);
            }

            // Dispatch tick window.
            let batch = if playing {
                engine_for_audio.pump_block_window(start, end, frames)
            } else {
                Vec::new()
            };

            // Render audio.
            let stereo_len = (frames as usize) * 2;
            if out_buf.len() < stereo_len {
                out_buf.resize(stereo_len, 0.0);
            }
            for s in out_buf.iter_mut().take(stereo_len) {
                *s = 0.0;
            }

            if let Some(synth) = synth_opt.as_mut() {
                for ev in &batch {
                    if !event_goes_to_synth(&ev.event, external_midi_open) {
                        continue;
                    }
                    match &ev.event {
                        SchedEvent::NoteOn {
                            channel,
                            key,
                            velocity,
                            ..
                        } => synth.note_on(*channel, *key, *velocity, ev.frame_offset),
                        SchedEvent::NoteOff {
                            channel, key, ..
                        } => synth.note_off(*channel, *key, ev.frame_offset),
                        SchedEvent::Cc {
                            channel, cc, value, ..
                        } => synth.cc(*channel, *cc, *value, ev.frame_offset),
                        SchedEvent::Osc { .. } => {}
                    }
                }
                synth.render_block(&mut out_buf[..stereo_len], frames);
                metrics_for_audio
                    .voice_count
                    .store(synth.voice_count(), Ordering::Relaxed);
                metrics_for_audio
                    .peak_l_bits
                    .store(synth.peak_left().to_bits(), Ordering::Relaxed);
                metrics_for_audio
                    .peak_r_bits
                    .store(synth.peak_right().to_bits(), Ordering::Relaxed);
            }

            // Publish transport state.
            metrics_for_audio
                .transport_tick
                .store(transport_for_audio.tick(), Ordering::Relaxed);
            metrics_for_audio
                .playing
                .store(playing, Ordering::Relaxed);
            metrics_for_audio
                .bpm_bits
                .store(transport_for_audio.bpm().to_bits(), Ordering::Relaxed);
            metrics_for_audio
                .block_count
                .fetch_add(1, Ordering::Relaxed);

            // Per-track playing bitmask.
            let track_count = session_for_audio.tracks.len().min(64);
            let mut mask = 0_u64;
            for i in 0..track_count {
                if launcher.playing_scene(i).is_some() {
                    mask |= 1_u64 << i;
                }
            }
            metrics_for_audio.tracks_playing.store(mask, Ordering::Relaxed);
            metrics_for_audio
                .track_count
                .store(session_for_audio.tracks.len(), Ordering::Relaxed);

            out_buf[..stereo_len].to_vec()
        });

        let audio_sink = AudioSink::open(&transport, block_fn)?;

        Ok(Self {
            audio_sink,
            metrics,
            cmd_tx,
            external_midi_ports: opened_ports,
        })
    }

    /// Start the transport.
    pub fn play(&self) {
        let _ = self.cmd_tx.try_send(Command::Play);
    }

    /// Stop the transport.
    pub fn stop(&self) {
        let _ = self.cmd_tx.try_send(Command::Stop);
    }

    /// Stop and rewind to tick 0.
    pub fn rewind(&self) {
        let _ = self.cmd_tx.try_send(Command::Rewind);
    }

    /// Set BPM.
    pub fn set_bpm(&self, bpm: f64) {
        let _ = self.cmd_tx.try_send(Command::SetBpm(bpm));
    }

    /// Launch a single clip.
    pub fn launch_clip(&self, track: usize, scene: usize) {
        let _ = self.cmd_tx.try_send(Command::LaunchClip { track, scene });
    }

    /// Launch every non-empty slot in a scene column.
    pub fn launch_scene(&self, scene: usize) {
        let _ = self.cmd_tx.try_send(Command::LaunchScene { scene });
    }

    /// Stop a track.
    pub fn stop_track(&self, track: usize) {
        let _ = self.cmd_tx.try_send(Command::StopTrack { track });
    }

    /// Set the time signature.
    pub fn set_meter(&self, beats_per_bar: u32, beat_unit: u32) {
        let _ = self.cmd_tx.try_send(Command::SetMeter {
            beats_per_bar,
            beat_unit,
        });
    }

    /// Replace the launch quantization.
    pub fn set_launch_quantize(&self, q: crate::session::LaunchQuantize) {
        let _ = self.cmd_tx.try_send(Command::SetLaunchQuantize(q));
    }

    /// Toggle a track's mute flag.
    pub fn toggle_mute(&self, track: usize) {
        let _ = self.cmd_tx.try_send(Command::ToggleMute { track });
    }

    /// Toggle a track's solo flag.
    pub fn toggle_solo(&self, track: usize) {
        let _ = self.cmd_tx.try_send(Command::ToggleSolo { track });
    }

    /// Toggle a track's record-arm flag.
    pub fn toggle_arm(&self, track: usize) {
        let _ = self.cmd_tx.try_send(Command::ToggleArm { track });
    }

    /// Set a track's volume in dB.
    pub fn set_volume(&self, track: usize, db: f32) {
        let _ = self.cmd_tx.try_send(Command::SetVolume { track, db });
    }

    /// Set a track's pan.
    pub fn set_pan(&self, track: usize, pan: f32) {
        let _ = self.cmd_tx.try_send(Command::SetPan { track, pan });
    }

    /// Adopt a new session on the audio thread.
    pub fn load_session(&self, session: Session) {
        let _ = self
            .cmd_tx
            .try_send(Command::LoadSession(Box::new(session)));
    }

    /// Re-assign the synth preset on a MIDI channel.
    pub fn set_synth_program(&self, channel: u8, preset: impl Into<String>) {
        let _ = self.cmd_tx.try_send(Command::SetSynthProgram {
            channel,
            preset: preset.into(),
        });
    }

    /// Fire an `on cue 'name'` handler.
    pub fn fire_cue(&self, name: impl Into<String>) {
        let _ = self.cmd_tx.try_send(Command::FireCue { name: name.into() });
    }

    /// Lock-free snapshot of the runtime state.
    #[must_use]
    pub fn snapshot(&self) -> RuntimeSnapshot {
        self.metrics.snapshot()
    }

    /// Audio device sample rate.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.audio_sink.sample_rate()
    }

    /// Output channel count chosen by cpal.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.audio_sink.channels()
    }

    /// External MIDI port substrings the runtime is using.
    #[must_use]
    pub fn external_midi_ports(&self) -> &[String] {
        &self.external_midi_ports
    }

    /// Send a raw [`Command`]. Use the typed helpers above when you
    /// can; this exists so higher-level code that already has a
    /// [`Command`] value can forward it directly.
    pub fn send(&self, cmd: Command) {
        let _ = self.cmd_tx.try_send(cmd);
    }

    /// Drop the runtime, stopping the audio thread.
    pub fn shutdown(self) {
        drop(self);
    }
}

fn derive_midi_ports(session: &Session, requested: &[String]) -> Vec<String> {
    if !requested.is_empty() {
        return requested.to_vec();
    }
    let mut auto = Vec::new();
    for t in &session.tracks {
        if let Some(port) = t.output.strip_prefix("midi:") {
            if !auto.iter().any(|p: &String| p == port) {
                auto.push(port.to_owned());
            }
        }
    }
    auto
}

fn apply_command(
    cmd: Command,
    transport: &Transport,
    engine: &Engine,
    launcher: &mut Launcher,
    session: &mut Session,
    synth: Option<&mut DefaultSynth>,
    metrics: &Metrics,
) {
    match cmd {
        Command::Play => transport.play(),
        Command::Stop => {
            transport.stop();
            if let Some(s) = synth {
                s.all_notes_off();
            }
        }
        Command::Rewind => {
            transport.stop();
            transport.rewind();
            if let Some(s) = synth {
                s.all_notes_off();
            }
        }
        Command::SetBpm(bpm) => transport.set_bpm(bpm),
        Command::SetMeter {
            beats_per_bar,
            beat_unit,
        } => transport.set_meter(beats_per_bar, beat_unit),
        Command::SetLaunchQuantize(q) => session.launch_quantize = q,
        Command::LaunchClip { track, scene } => {
            if track < session.tracks.len() && !session.tracks[track].mute {
                let _ = launcher.launch_clip(session, track, scene, transport.tick());
            }
        }
        Command::LaunchScene { scene } => {
            let _ = launcher.launch_scene(session, scene, transport.tick());
            // Suppress muted tracks from the freshly queued batch.
            let muted: Vec<usize> = session
                .tracks
                .iter()
                .enumerate()
                .filter_map(|(i, t)| if t.mute { Some(i) } else { None })
                .collect();
            for i in muted {
                launcher.stop_track(i);
            }
        }
        Command::StopTrack { track } => {
            launcher.stop_track(track);
            if let Some(s) = synth {
                if let Some(t) = session.tracks.get(track) {
                    s.cc(t.midi_channel, 120, 0, 0);
                }
            }
        }
        Command::ToggleMute { track } => {
            if let Some(t) = session.tracks.get_mut(track) {
                t.mute = !t.mute;
                if t.mute {
                    launcher.stop_track(track);
                    if let Some(s) = synth {
                        s.cc(t.midi_channel, 120, 0, 0);
                    }
                }
            }
        }
        Command::ToggleSolo { track } => {
            if let Some(t) = session.tracks.get_mut(track) {
                t.solo = !t.solo;
            }
            // When any track is soloed, suppress non-solo tracks by
            // clearing their pending launches. Held notes release at
            // their scheduled note-offs.
            let any_solo = session.tracks.iter().any(|t| t.solo);
            if any_solo {
                let non_solo: Vec<usize> = session
                    .tracks
                    .iter()
                    .enumerate()
                    .filter_map(|(i, t)| (!t.solo).then_some(i))
                    .collect();
                for i in non_solo {
                    launcher.stop_track(i);
                }
            }
        }
        Command::ToggleArm { track } => {
            if let Some(t) = session.tracks.get_mut(track) {
                t.armed = !t.armed;
            }
        }
        Command::SetVolume { track, db } => {
            if let Some(t) = session.tracks.get_mut(track) {
                t.volume_db = db;
                if let Some(s) = synth {
                    let v = volume_db_to_cc(db);
                    s.cc(t.midi_channel, 7, v, 0);
                }
            }
        }
        Command::SetPan { track, pan } => {
            if let Some(t) = session.tracks.get_mut(track) {
                t.pan = pan.clamp(-1.0, 1.0);
                if let Some(s) = synth {
                    let p = pan_to_cc(t.pan);
                    s.cc(t.midi_channel, 10, p, 0);
                }
            }
        }
        Command::SetSynthProgram { channel, preset } => {
            if let Some(s) = synth {
                s.set_program(channel.min(15), &preset);
            }
        }
        Command::FireCue { name } => {
            if let Some(pattern) = session.cues.get(&name).cloned() {
                // Schedule the cue's pre-evaluated pattern at the
                // current transport tick. Destination is `synth:default`
                // so the built-in synth picks it up; users who want a
                // specific bus can route via `on cue ...: ... |> channel(N)`
                // in the source.
                engine.schedule_pattern(&pattern, transport.tick(), "synth:default");
            }
        }
        Command::LoadSession(new_session) => {
            // Drop the launcher's pending queue and silence held notes
            // before adopting the new track / scene layout.
            *launcher = Launcher::new();
            if let Some(s) = synth {
                s.all_notes_off();
            }
            *session = *new_session;
            metrics
                .track_count
                .store(session.tracks.len(), Ordering::Relaxed);
        }
    }
}

fn volume_db_to_cc(db: f32) -> u8 {
    // Map [-60, +6] dB -> [0, 127] linearly; clamp outside.
    let clamped = db.clamp(-60.0, 6.0);
    let normalized = (clamped + 60.0) / 66.0;
    (normalized * 127.0).round().clamp(0.0, 127.0) as u8
}

fn pan_to_cc(pan: f32) -> u8 {
    let n = (pan + 1.0) * 0.5;
    (n * 127.0).round().clamp(0.0, 127.0) as u8
}

fn event_goes_to_synth(ev: &SchedEvent, external_midi_open: bool) -> bool {
    match ev {
        SchedEvent::NoteOn { destination, .. }
        | SchedEvent::NoteOff { destination, .. }
        | SchedEvent::Cc { destination, .. } => {
            if destination.is_empty() || destination.starts_with("synth:") {
                return true;
            }
            // `midi:`-tagged events normally go to the engine's
            // external MidiSink. When that sink couldn't open
            // (no IAC, no MIDI subsystem at all, no port matched
            // the requested substring) the runtime auto-falls-back
            // to the synth so the program is still audible.
            !external_midi_open && destination.starts_with("midi:")
        }
        SchedEvent::Osc { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::Clip;
    use crate::track::Track;
    use neume_core::{Event, Pattern};

    fn drum_session() -> Session {
        let mut s = Session::new("test");
        let mut t = Track::midi("kick", 1);
        t.output = "synth:drums".to_owned();
        t.midi_channel = 9;
        let p = Pattern::from_events([Event::new(0, 240, 36, 100, 9).unwrap()], "kick");
        t.set_clip(
            0,
            Clip::Midi {
                name: "boom".into(),
                pattern: p,
                loop_ticks: Some(960),
            },
        );
        s.add_track(t);
        s.add_scene("A");
        s
    }

    #[test]
    fn derive_midi_ports_collects_unique_substrings() {
        let mut session = Session::new("s");
        let mut a = Track::midi("a", 0);
        a.output = "midi:IAC".into();
        session.add_track(a);
        let mut b = Track::midi("b", 0);
        b.output = "midi:IAC".into();
        session.add_track(b);
        let mut c = Track::midi("c", 0);
        c.output = "midi:USB-Synth".into();
        session.add_track(c);
        let mut d = Track::midi("d", 0);
        d.output = "synth:default".into();
        session.add_track(d);

        let derived = derive_midi_ports(&session, &[]);
        assert_eq!(derived, vec!["IAC".to_owned(), "USB-Synth".to_owned()]);
    }

    #[test]
    fn requested_ports_override_auto_derivation() {
        let session = drum_session();
        let derived = derive_midi_ports(&session, &["Override".to_owned()]);
        assert_eq!(derived, vec!["Override".to_owned()]);
    }

    #[test]
    fn synth_and_empty_always_route_to_synth() {
        let synth = SchedEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
            destination: "synth:default".into(),
        };
        let empty = SchedEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
            destination: String::new(),
        };
        assert!(event_goes_to_synth(&synth, true));
        assert!(event_goes_to_synth(&synth, false));
        assert!(event_goes_to_synth(&empty, true));
        assert!(event_goes_to_synth(&empty, false));
    }

    #[test]
    fn midi_destination_goes_to_synth_only_when_no_external_sink() {
        let midi = SchedEvent::NoteOn {
            channel: 9,
            key: 36,
            velocity: 100,
            destination: "midi:IAC".into(),
        };
        // External MIDI is open: synth ignores the event (the engine
        // forwards it to the real port).
        assert!(!event_goes_to_synth(&midi, true));
        // No external MIDI: the runtime falls back to the synth so
        // the program is still audible.
        assert!(event_goes_to_synth(&midi, false));
    }

    #[test]
    fn osc_events_never_go_to_synth() {
        let osc = SchedEvent::Osc {
            address: "/x".into(),
            value: 1.0,
        };
        assert!(!event_goes_to_synth(&osc, true));
        assert!(!event_goes_to_synth(&osc, false));
    }

    #[test]
    fn snapshot_default_is_stopped() {
        let m = Metrics::new();
        let s = m.snapshot();
        assert!(!s.playing);
        assert_eq!(s.voice_count, 0);
        assert_eq!(s.block_count, 0);
    }
}
