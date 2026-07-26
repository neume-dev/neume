# Scheduling and real-time safety

The audio thread is a hard-real-time context. A glitch at 48 kHz is a deadline missed in 20.8 microseconds; an allocation, a lock, or a paged-in memory access can stall the thread past that budget and produce an audible click. This chapter describes how neume's runtime preserves the deadline.

## In plain terms

Three rules govern the audio thread:

1. **Bounded work per callback.** The audio callback always returns in (small constant + linear-in-buffer-size) time. No parsing, no plugin loading, no file I/O runs on the audio thread.
2. **The control side never stalls the audio thread.** The audio thread locks the shared [`AudioWorld`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/runtime.rs) mutex once per block for the whole render. The control (UI / CLI) side may take that same lock only for a handful of brief, bounded operations (device swaps, monitor-tap installs, the count-in read, computing command inverses), each holding it for a small fixed copy or swap. It never runs an arbitrary caller closure and never performs a slow plugin introspection call while holding the lock.
3. **UI-polled state is read lock-free.** The read-mostly plugin state the UI polls every frame (parameters, GUI-open flags, MIDI mappings) is published through an [`arc_swap::ArcSwap`] `WorldSnapshot`, so those reads never contend for the world lock. Commands from the UI travel the other way through a non-blocking channel that the audio thread drains at the top of each block.

Everything else (parsing, scheduling, plugin loading, file I/O, GUI updates) lives off the audio thread and feeds it through these seams.

## The schedule

The schedule produced by [`crates/neume-dsl/src/schedule.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/schedule.rs) is a `HashMap<String, Pattern<MidiEvent>>`. Each `Pattern` holds a `Vec<MidiEvent>` sorted by start tick. The whole structure is owned, immutable, and `Send`.

When the program changes (the source is reparsed), a new schedule is built off the audio thread, then atomically swapped into the runtime via `arc-swap`. The audio thread reads the schedule through an `Arc<Snapshot>`-style indirection: the read is a single atomic load, no lock contention.

## The audio callback

The cpal audio output thread calls the `block_fn` closure installed by `AudioSink::open` with a stereo buffer to fill. That closure locks the shared `AudioWorld` and calls `audio_tick` in [`crates/neume-live/src/runtime.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/runtime.rs):

```rust,ignore
fn audio_tick(
    world: &mut AudioWorld,
    deps: &AudioDeps,
    out: &mut [f32],
    window: BlockWindow,
);
```

The driver advances the transport before the call, so `window.start_tick` / `window.end_tick` are the authoritative tick range for this block; `audio_tick` never re-derives the range. The headless `render_offline` path drives the same `audio_tick` in a tight loop.

Inside `audio_tick`, the flow is:

1. **Drain commands**: `cmd_rx.try_recv()` is polled non-blocking until empty, applying each UI command (fader moves, mutes, plugin-parameter sets) to `world` before rendering.
2. **Pump the schedule**: `Engine::pump_block_window(start, end, block_size)` ([`crates/neume-rt/src/engine.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-rt/src/engine.rs)) locks the engine's scheduler mutex, calls `scheduler.dispatch(start, end, block_size, transport)` to select every event whose start tick falls in `[start, end)`, and returns the dispatched batch as a `Vec<DispatchedEvent>`. Selection is a binary-search per voice plus a linear walk.
3. **Dispatch events**: each dispatched event is delivered to its bus's host. For built-in synth voices, the event becomes a note-on in the synth's per-channel queue. For plugins, the event becomes a `PluginEvent` in the plugin's `pre_block` queue. For external MIDI, the event becomes a MIDI byte in the midir output buffer.
4. **Render audio**: each bus's host renders into its per-bus buffer. For the built-in synth this is a per-voice DSP pass (oscillator, envelope, filter, voice mix). For plugins, this is `process(in_buf, out_buf, n_frames)`. For external MIDI, no audio is produced; the events flow to the port.
5. **Mix**: the mix-down sums the per-bus buffers with their respective `gain`, `pan`, mute / solo state into the master.
6. **Process sends**: each FX send (reverb, delay, compressor) reads its source buffer, processes it through the effect's `process_block`, returns its wet output to the master at the route's `amount` dB.
7. **Publish and output**: metrics are published back to the control thread through atomics, the read-mostly plugin snapshot is refreshed through the `ArcSwap` when a command changed it, and the final stereo buffer is written to `out`.

The synth's voice pool, the mix-down's accumulator buffer, and every effect's delay line and biquad coefficients are preallocated. The per-block dispatch path still returns a `Vec<DispatchedEvent>`, so the callback is not yet fully allocation-free; the render steps above allocate nothing.

## How parameter changes reach the audio thread

The DSL's `param HOST.PARAM = EXPR` mappings (set up at parse time) become entries in a `ParamRuntime` ([`crates/neume-live/src/param_runtime.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/param_runtime.rs)). The ParamRuntime owns each parameter's evaluator (a constant, an LFO, an envelope, a CC-mapped value, a tempo-locked ramp). On each audio block:

- The audio thread asks the ParamRuntime for the current parameter values.
- The ParamRuntime evaluates the LFOs / envelopes / ramps against the transport tick.
- The values are written into the corresponding host's parameter slots.

The ParamRuntime is itself lock-free; its internal state is per-parameter, per-evaluator, and updates happen in the audio thread (the evaluators are pure functions of the tick).

Runtime parameter changes from the UI (e.g. user moving a fader) flow through the command channel:

- UI thread sends a `Command::SetVolume(track, db)` through a `crossbeam-channel::Sender`.
- Audio thread (or a runtime pump on a dedicated thread) calls `runtime.try_recv()` non-blocking on each iteration.
- When a command arrives, the runtime updates the relevant atomic / arc-swapped slot.

The pattern: any *state* the audio thread reads is in an atomic or `arc-swap` pointer; any *event* the UI sends is a small struct in a bounded SPSC or MPSC channel.

## Plugin hosting

CLAP and VST3 plugins are subject to the same constraints. A well-behaved plugin's `process()` callback is allocation-free; a misbehaving plugin will glitch the audio. The hosting wrappers in `clack-host` and the `vst3` crate wrap the plugin's `process()` to enforce buffer alignment and to translate event types, but they cannot make a malloc-on-process plugin real-time-safe.

The `crates/neume-rt/src/plugin_host.rs` traits expose a `process(events, in_buf, out_buf, n_frames)` interface that mirrors CLAP / VST3 conventions; the engine pumps each plugin's queue and audio block in the audio thread.

## Sample-rate and PPQ

The runtime defaults are 48 kHz sample rate and 480 ticks per quarter note. The conversion between ticks and audio samples uses fixed-point arithmetic to avoid floating-point drift over long sessions. The helper functions:

```rust,ignore
fn frames_to_ticks(frames: u32, sample_rate: u32, bpm: f64, ppq: u32) -> Ticks;
fn ticks_to_frames(ticks: Ticks, sample_rate: u32, bpm: f64, ppq: u32) -> u64;
```

live in [`crates/neume-rt/src/scheduler.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-rt/src/scheduler.rs). The `ticks_per_second` depends on tempo: at 120 BPM with 480 PPQ, $\mathrm{ticks/sec} = 120 \cdot 480 / 60 = 960$.

## Drift, jitter, latency

The system targets sub-millisecond jitter. The dominant latencies are:

- **Audio buffer size**: 256 frames at 48 kHz is 5.3 ms; 128 frames is 2.7 ms. This is the round-trip MIDI-to-audio latency for events scheduled inside the buffer.
- **MIDI clock PLL**: when slaving to external MIDI clock, the PLL ([`crates/neume-rt/src/midi_clock.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-rt/src/midi_clock.rs)) has a tunable bandwidth (default 0.1) that trades responsiveness against jitter.
- **Plugin latency**: each plugin reports a per-process latency in samples; the engine compensates by pre-rolling.

## Verification

The audio thread's behaviour is verified by:

1. **Property tests** in [`crates/neume-live/tests/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-live/tests) that compare offline renders against expected event traces.
2. **Golden WAVs** in [`crates/neume-live/tests/golden_wav.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/tests/golden_wav.rs) that bit-compare the render of a fixed `.neu` file against a checked-in reference.
3. **Manual latency / jitter measurement** through the `meter --realtime` mode, which streams sub-100 ms meter reports to stderr; consistent timings indicate a stable audio thread.

## See also

- [Reference: TUI](../reference/tui.md) for the inspectors that monitor the runtime.
- Implementation: [`crates/neume-rt/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-rt), [`crates/neume-live/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-live).
- [Explanation: architecture](./architecture.md) for the full stage-by-stage dataflow.
