# Live runtime

`neume_live::LiveRuntime` bundles an `Engine`, a `DefaultSynth`,
and (optionally) one or more external `MidiSink`s into a single
object the host application drives from the control thread.

Source: `crates/neume-live/src/runtime.rs`.

## Threading model

- **Control thread** (UI, CLI): constructs `LiveRuntime`, reads
  `LiveRuntime::snapshot()`, pushes `Command` values.
- **Audio thread** (owned by cpal, spawned by `AudioSink::open`):
  the `block_fn` closure drains commands, computes the block's
  tick window, flushes the `Launcher`, calls
  `Engine::pump_block_window`, routes dispatched events, renders
  audio, publishes `Metrics`.

No locks live on the audio path; state is moved into the closure
at start. Metrics flow back through atomics.

## Construction

```rust
let session = neume_live::from_program(&program, "my-session")?;
let options = RuntimeOptions {
    external_midi_ports: vec!["IAC".into()],
    enable_builtin_synth: true,
    initial_bpm: 120.0,                // 0.0 keeps the transport default
    auto_start_arrangement: true,      // pre-queue session.arrangement
    loop_arrangement: false,           // wrap arrangement once if true
};
let runtime = LiveRuntime::start(session, &options)?;
```

When `auto_start_arrangement = true` (the default) and
`session.arrangement` is non-empty, `start` walks every
`ArrangementSection` and queues its scene at
`section.start_bar * BAR` into the `Launcher` before handing it to
the audio thread. `loop_arrangement = true` schedules a second
pass at `max(end_bar) * BAR`. Session-view scenes are left idle
until the caller fires them via `launch_scene` or `launch_clip`.

`start` opens the default cpal output (via `AudioSink::open`) and
attempts to open every requested MIDI port. When
`external_midi_ports` is empty, the runtime auto-derives the list
from `Track.output` strings that begin with `midi:`.

### External MIDI fallback

`MidiSink::open(["IAC"])` returns `Ok` even when no system port's
name contains "IAC". `LiveRuntime::start` inspects
`MidiSink::open_ports()` and treats an empty list the same as a
hard `MidiSink::open` failure: it leaves the engine without a MIDI
sink, sets `external_midi_open = false`, and the block_fn routes
`midi:*` destinations to `DefaultSynth` instead. The fallback
message is printed to stderr (`no MIDI port matched ...`).

## Commands

```rust
runtime.play();
runtime.stop();
runtime.rewind();

runtime.set_bpm(140.0);
runtime.set_meter(7, 8);
runtime.set_launch_quantize(LaunchQuantize::Bar);

runtime.launch_clip(track_idx, scene_idx);
runtime.launch_scene(scene_idx);
runtime.stop_track(track_idx);

runtime.toggle_mute(track_idx);
runtime.toggle_solo(track_idx);
runtime.toggle_arm(track_idx);
runtime.set_volume(track_idx, -3.0);   // dB
runtime.set_pan(track_idx, -0.5);      // -1..=1
runtime.set_synth_program(channel, "epiano");

runtime.load_session(new_session);     // swaps in a fresh Session

runtime.send(Command::Custom);         // raw enum forwarder
```

All command helpers `try_send` into a
`crossbeam_channel::bounded::<Command>(256)`. A full channel
silently drops the new command; the bound is sized for the worst-
case UI burst between two audio blocks.

`Command` variants:

```rust
pub enum Command {
    Play, Stop, Rewind,
    SetBpm(f64),
    SetMeter { beats_per_bar: u32, beat_unit: u32 },
    SetLaunchQuantize(LaunchQuantize),
    LaunchClip  { track: usize, scene: usize },
    LaunchScene { scene: usize },
    StopTrack   { track: usize },
    ToggleMute  { track: usize },
    ToggleSolo  { track: usize },
    ToggleArm   { track: usize },
    SetVolume   { track: usize, db:  f32 },
    SetPan      { track: usize, pan: f32 },
    SetSynthProgram { channel: u8, preset: String },
    LoadSession(Box<Session>),
}
```

`apply_command` in `runtime.rs` is the audio-thread interpreter.
Mute and solo affect the launcher (pending launches on a muted /
non-solo track are stopped). Volume / pan emit CC7 / CC10 into the
synth's channel; the synth's `ChannelState` honours both.

## Per-block work

Inside the `block_fn` closure:

1. Lazy-initialise `DefaultSynth` once the cpal callback's first
   call observes a nonzero `transport.sample_rate()`.
2. Drain every pending `Command` (`while let Ok(cmd) =
   cmd_rx.try_recv() { apply_command(...) }`).
3. Snapshot `start = transport.tick()`, `playing =
   transport.is_playing()`, derive `end` from
   `frames_to_ticks(frames, sr, bpm, ppq)` when playing.
4. `launcher.flush(&session, &engine, start)` if playing. Clips
   with `loop_ticks = Some(N)` re-queue themselves at
   `fire_at + N`; clips with `loop_ticks = None` (arrangement
   sections) fire once and stay drained.
5. `engine.pump_block_window(start, end, frames)` returns the
   block's `Vec<DispatchedEvent>`.
6. For each event whose destination passes `event_goes_to_synth`,
   call the matching `synth.note_on / note_off / cc` with the
   event's `frame_offset`.
7. `synth.render_block(&mut out_buf, frames)` writes interleaved
   stereo into the scratch.
8. Update atomic metrics.
9. Return `out_buf[..stereo_len].to_vec()` to cpal.

`event_goes_to_synth`:

| `destination` | `external_midi_open` | Routes to synth? |
|---|---|---|
| empty string | any | yes |
| `synth:...` | any | yes |
| `midi:...` | `true` | no (engine forwards to `MidiSink`) |
| `midi:...` | `false` | yes (fallback) |
| (`Osc` event) | any | no |

## Metrics

`RuntimeSnapshot` is built from a struct of atomics (`Metrics`).
Reads are lock-free. Each field is sampled independently, so a
snapshot can momentarily contain inconsistent values (acceptable
for meters and dashboards).

```rust
pub struct RuntimeSnapshot {
    pub playing: bool,
    pub transport_tick: Ticks,
    pub bpm: f64,
    pub voice_count: usize,
    pub peak_l: f32,
    pub peak_r: f32,
    pub block_count: usize,
    pub track_count: usize,
    pub tracks_playing: u64,         // bit i set iff track i is playing a scene
}
```

`block_count` strictly increases by 1 per audio block.

## Shutdown

Dropping `LiveRuntime` drops its `AudioSink`, which pauses the cpal
stream and joins the audio thread. Any in-flight notes are released
by the synth's voice envelopes (a few hundred milliseconds of
release tail). External MIDI ports are closed when the held
`MidiSink` drops, which joins the `neume-midi-tx` thread.
