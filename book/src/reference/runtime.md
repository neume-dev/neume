# Runtime

The `neume-rt` crate provides the real-time runtime. Four layers:

1. [`Transport`](#transport): lock-free tempo and tick / frame state.
2. [`Scheduler`](#scheduler): tick-sorted event queue with sub-block
   frame offsets.
3. I/O sinks: [`AudioSink`](#audiosink), [`AudioInput`](#audioinput),
   [`MidiSink`](#midisink), [`OscSink`](#oscsink).
4. [`Engine`](#engine): coordinator that owns a transport, a
   scheduler, and any attached MIDI / OSC sinks.

`crates/neume-rt/src/lib.rs` re-exports the public types.

## Constants

| Constant | Value | Defined in |
|---|---|---|
| `DEFAULT_BPM` | `120.0` | `transport.rs` |
| `DEFAULT_PPQ` | `480` | `transport.rs` |
| `DEFAULT_SAMPLE_RATE` | `48_000` | `transport.rs` |
| `DEFAULT_QUANTUM` | `4.0` | `link.rs` |

`neume_core::ticks::BAR = 1920` (4 quarter notes at PPQ 480).

## `Transport`

`crates/neume-rt/src/transport.rs`.

Atomic transport state. Cloning a `Transport` shares its inner
`Arc<TransportInner>`; every clone observes the same play state.

```rust
let t = Transport::new();                  // 120 BPM, 480 PPQ, 48 kHz, 4/4, stopped
t.set_bpm(140.0);
t.set_meter(7, 8);
t.set_sample_rate(44_100);
t.play();
let (start, end) = t.advance(256);         // window in ticks for a 256-frame block
let now: Ticks = t.tick();
let frames: u64 = t.frame();
t.rewind();
```

Mutators (`set_bpm`, `set_meter`, `set_sample_rate`, `set_ppq`,
`play`, `stop`, `rewind`) use `SeqCst` and are safe from any
thread, including the audio callback. `advance(frames)` is the only
operation that mutates the tick / frame counters: it returns the
half-open `[start_tick, end_tick)` window covered by the block and
atomically commits the new state.

Helpers:

```rust
pub fn frames_to_ticks(frames: u32, sample_rate: u32, bpm: f64, ppq: u32) -> Ticks;
pub fn ticks_to_frames(ticks: Ticks, sample_rate: u32, bpm: f64, ppq: u32) -> u64;
```

Both are pure; they round to the nearest tick / frame.

## `Scheduler`

`crates/neume-rt/src/scheduler.rs`.

A `BTreeMap<Ticks, Vec<SchedEvent>>` indexed by absolute tick.

`SchedEvent` variants:

```rust
pub enum SchedEvent {
    NoteOn  { channel: u8, key: u8, velocity: u8, destination: String },
    NoteOff { channel: u8, key: u8, velocity: u8, destination: String },
    Cc      { channel: u8, cc:  u8, value:    u8, destination: String },
    Osc     { address: String, value: f32 },
}
```

`destination` is the routing string described in
[Bus targets](bus-targets.md). Empty string means "broadcast to
every open MidiSink port".

API:

```rust
scheduler.schedule(tick, event);
scheduler.schedule_many(iter_of_pairs);
scheduler.schedule_pattern(&pattern, base_tick, destination);
scheduler.truncate_before(cutoff_tick);          // drop stale events
let batch: Vec<DispatchedEvent> = scheduler.dispatch(start, end, block_size, &transport);
```

`dispatch` removes every event whose tick lies in `[start, end)`,
mapping each to a `DispatchedEvent { frame_offset, tick, event }`
where `frame_offset < block_size`. Frame offsets are computed by
linear interpolation `(tick - start) * block_size / (end - start)`.

## `Engine`

`crates/neume-rt/src/engine.rs`.

```rust
pub struct Engine { /* transport, scheduler (Mutex), midi, osc */ }

let engine = Engine::new(transport)
    .with_midi(MidiSink::open(&["IAC"])?)
    .with_osc(OscSink::new("127.0.0.1:9000")?);

engine.schedule(tick, event);
engine.schedule_pattern(&pattern, base_tick, "synth:default");

let batch = engine.pump_block(block_size);                // also advances transport
let batch = engine.pump_block_window(start, end, block_size);  // does not advance
```

`pump_block_window` is the variant the audio thread calls inside an
`AudioSink` block function (which advances the transport itself).
`pump_block` is the convenience that does both.

Internal routing inside `pump_block_window`:

- `NoteOn` / `NoteOff` / `Cc` -> `self.midi.send(...)` (if attached).
- `Osc` -> fanned to every attached `OscSink`.

Events whose destination does not match any open MIDI port get
filtered out by the sink itself (see [`MidiSink`](#midisink)).
The full batch is also returned to the caller so an audio thread
host (the synth, a plugin) can inspect every event.

## `AudioSink`

`crates/neume-rt/src/audio_out.rs`.

Wraps a `cpal::Stream` driving the default output device.

```rust
pub type BlockFn = Box<dyn FnMut(u32) -> Vec<f32> + Send + 'static>;

let sink = AudioSink::open(&transport, block_fn)?;
sink.channels();     // device output channels
sink.sample_rate();  // device sample rate
sink.set_muted(true);
sink.block_count();  // monotonic counter
```

The cpal callback runs:

```text
samples = block_fn(block_frames)
transport.advance(block_frames)
write_block(device_buf, &samples, device_channels)
```

The user `block_fn` returns interleaved **stereo** samples (length
`2 * block_frames`). `write_block` maps that stereo pair to
channels 0-1 of every device frame, zeroing the remaining channels
for multi-channel devices (5.1, 7.1, aggregate devices). Mono
devices receive an equal-power `(L + R) / 2` mixdown.

`silent_block_fn()` returns a `BlockFn` that always emits zeros; use
it when only the MIDI / OSC sinks should be active and you still
want the transport to tick.

## `AudioInput`

`crates/neume-rt/src/audio_in.rs`.

Opens the default input device and pushes every frame into a
lock-free `ringbuf::HeapRb<f32>`. Supports `F32`, `I16`, and `U16`
sample formats.

```rust
let (input, cons) = AudioInput::open(8192)?;   // ring sized for 8192 frames
let sr = input.sample_rate();
let mut rec = LoopRecorder::new(cons, sr);

rec.start();
loop { rec.pump(); /* periodically drain the ring */ }
let clip_source: ClipSource = rec.stop()?;
```

The ring is sized at `buffer_frames * channels * 4` samples; when
full, the producer drops the oldest samples rather than blocking
(real-time-safe overflow).

`LoopRecorder` is single-consumer. `pump` is a no-op when the
recorder is not started. `stop` consumes the buffered samples and
returns a `ClipSource` ready for the
[`ClipPlayer`](#clipplayer).

## `MidiSink`

`crates/neume-rt/src/midi_out.rs`.

```rust
let sink = MidiSink::open(&["IAC", "USB MIDI"])?;
sink.open_ports();                    // names of ports that actually matched
sink.send(MidiMessage::note_on(0, 60, 100, "IAC").with_offset(64))?;

let names: Vec<String> = list_output_ports();
```

Threading: the audio thread calls `send`, which `try_send`s the
message into a `crossbeam_channel::bounded::<MidiMessage>(4096)`.
A dedicated `neume-midi-tx` thread receives messages and dispatches
the raw bytes through midir.

Port filtering: messages whose `destination` is empty are
broadcast to every open port; otherwise the sender forwards to
ports whose name contains the destination substring
(case-insensitive). A `MidiSink::open` call with a substring that
matches no port still returns `Ok`; the caller should inspect
`open_ports()` and either fall back or surface an error. See
[LiveRuntime: external MIDI fallback](live-runtime.md#external-midi-fallback).

## `OscSink`

`crates/neume-rt/src/osc_out.rs`.

UDP-only. `OscSink::new("127.0.0.1:9000")?` binds a sender socket
and resolves the target address; subsequent `send(OscMessage)`
calls encode and transmit immediately. `Engine` may hold multiple
`OscSink`s; an `Osc` event is fanned to all of them.

## `ClipPlayer`

`crates/neume-rt/src/clip_player.rs`.

```rust
let source = ClipSource::new(samples, channels, source_sample_rate)?;
let player = ClipPlayer::new(source, host_sample_rate);
player.set_looping(true);
player.set_loop_region(start_frame, end_frame);
player.set_playback_rate(1.05);     // 0.0625..=16.0
player.start_at(host_frame);
let mut buf_l = vec![0.0; n];
let mut buf_r = vec![0.0; n];
player.render(&mut buf_l, &mut buf_r);
```

Resampling: 4-point Hermite, Q20 fixed-point cursor. The player
mix-adds into the supplied buffers; it does not zero them. `render`
is real-time-safe.

## `link`

`crates/neume-rt/src/link.rs`.

Ableton Link integration via the `ableton-link` C++ wrapper. The
`Link` instance is `!Send + !Sync`, so it lives on a dedicated
`neume-link` thread; the public `LinkSync` handle forwards
commands through a `crossbeam_channel::Sender<LinkCmd>`.

```rust
let link = LinkSync::new(120.0)?;
link.enable();
link.set_bpm(128.0);
link.set_quantum(8.0);

let snap: LinkSnapshot = link.snapshot();
snap.peer_count();
snap.beat();
snap.phase();
```

## `plugin`

`crates/neume-rt/src/plugin.rs`.

Unified CLAP + VST3 discovery. The host cannot yet **process audio**
through these plugins; only the descriptor walk is implemented.

```rust
let descriptors = discover_plugins();          // both CLAP and VST3
let clap_descs = clap_load_entry("/path/to/plugin.clap")?;
let vst3_descs = vst3_load_entry("/path/to/plugin.vst3")?;
let paths = default_clap_search_paths();
let paths = default_vst3_search_paths();
let paths = default_search_paths();            // both
let descs = scan_directory(&path);
```

`PluginDescriptor::format` is a `PluginFormat::{Clap, Vst3}` tag.
See [Implementation status: Runtime](../explanation/implementation-status.md#runtime)
for what is and is not wired beyond discovery.
