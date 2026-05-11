# Real-time safety

The audio thread budget is fixed by the host: a typical cpal
callback on a 48 kHz / 256-frame buffer is `256 / 48_000 ≈
5.3 ms`. To stay under that budget reliably, the audio thread does
not block on locks held by other threads, does not allocate on the
heap during normal operation, and does not perform I/O that could
stall on the kernel.

This page enumerates the disciplines the codebase follows and the
known exceptions.

## What the audio thread holds

Inside the cpal `block_fn` closure (`crates/neume-live/src/runtime.rs`):

| Owner | What | How it stays cheap |
|---|---|---|
| `Arc<Engine>` | Transport (atomic counters), scheduler (mutex). | Scheduler lock is held only briefly inside `pump_block_window` to dispatch one block's worth of events. The mutex contends only with `Engine::schedule(...)` from the UI thread, which is rare and brief. |
| `Launcher` | `playing: HashMap`, `queue: Vec<PendingLaunch>`. | Both grow only when launches are queued; `flush` operates in-place. The HashMap holds at most one entry per track. |
| `Session` | The full track / scene / clip matrix. | Moved into the closure at start; only the audio thread mutates it (via `apply_command`). |
| `DefaultSynth` | Preallocated voices, drum voices, FX state. | `new` allocates everything up front. `render_block` writes into in-place scratch. |
| `Receiver<Command>` | Lock-free SPSC ring (`crossbeam_channel::bounded(256)`). | `try_recv` is wait-free in the common case. |
| Scratch buffer | `Vec<f32>` for synth output. | Grown only when the cpal block size exceeds current capacity (one-time). |

## Atomic state

`Transport` exposes atomics for tick, frame, BPM (as `u64` bits),
PPQ, sample rate, meter, and play state. All mutators use `SeqCst`
ordering; reads use `Relaxed` where consistency between fields is
not required and `SeqCst` where it is.

`Metrics` (in `runtime.rs`) is the audio-thread-writes /
UI-thread-reads channel for telemetry. Each field is an atomic:

```rust
playing:        AtomicBool
transport_tick: AtomicI64
bpm_bits:       AtomicU64
voice_count:    AtomicUsize
peak_l_bits:    AtomicU32
peak_r_bits:    AtomicU32
block_count:    AtomicUsize
track_count:    AtomicUsize
tracks_playing: AtomicU64    // bitmask, max 64 tracks
```

`RuntimeSnapshot::snapshot` reads each independently with
`Relaxed`. The reader can observe a snapshot whose `transport_tick`
predates the `bpm` it sees by one block; this is acceptable for
meters and dashboards. Callers that need atomicity across fields
should sample the audio thread's `block_count` before and after
and discard the read if it changed.

## Per-block heap allocations

The `block_fn` closure returns `Vec<f32>`, which costs one
allocation + memcpy per audio block. This is the only routine
allocation on the audio path; everything else either reuses a
preallocated scratch or operates in place. The cost is bounded:
at 48 kHz / 256 frames that's ~187 allocations per second of
~`2048` bytes each (`256 * 2 channels * 4 bytes`), well below
what jemalloc / mimalloc / the system allocator can sustain.

Removing this allocation would require changing the `BlockFn`
contract to take `&mut [f32]` instead of returning `Vec<f32>`.
That is a deliberate non-change for now; the existing contract
makes silence (`silent_block_fn`) and mocking easy.

`DefaultSynth::render_block` performs no heap allocation. It uses
its preallocated scratch (`self.scratch: Vec<f32>`), growing only
when the block size grows; that growth happens once for typical
fixed-size cpal devices.

## What MIDI does

`MidiSink::send` `try_send`s into a
`crossbeam_channel::bounded::<MidiMessage>(4096)`. The ring is
lock-free SPSC; `try_send` is wait-free in the common case
(returns `Err(TrySendError::Full)` when the ring is saturated).
The audio thread does not call `midir` directly; that work happens
on the `neume-midi-tx` thread, which receives messages with a
50 ms timeout and writes raw MIDI bytes through midir.

`MidiSink::open` and `MidiSink::Drop` do block on midir for port
enumeration / connection / disconnection, but both happen at
construction or shutdown, not on the audio thread.

## What MIDI does **not** do

There is no priority inversion path: the sender thread does not
share a lock with the audio thread. The audio thread only
`try_send`s; the sender thread only `recv`s. If the ring fills
(say, 4096 NoteOff events in one block), `try_send` fails and
those messages are dropped, but the audio callback never blocks.

## What the launcher does not do

`Launcher::flush` and `launch_clip` operate on the `Vec<PendingLaunch>`
queue and the `playing: HashMap`. Both can allocate when they
grow (Vec push, HashMap insert), so theoretically they are not
strictly real-time-safe. In practice the queue holds at most one
launch per track at a time and the map holds one entry per active
track, so growth happens once at session start and not again. A
strictly bounded launcher would replace both with arrays sized to
`MAX_TRACKS`, which is a known follow-up.

## The link thread

The Ableton Link instance is `!Send + !Sync`, so it lives on a
dedicated `neume-link` thread. `LinkSync` exposes commands through
a `crossbeam_channel::bounded(64)` channel; the audio thread never
touches the Link instance. Link's beat / phase information reaches
the audio thread only via `LinkState` (an atomic snapshot the link
thread updates).

## Locks summary

| Lock | Held by | Held for | Contended by |
|---|---|---|---|
| `Engine::scheduler: Mutex<Scheduler>` | the audio thread (during `pump_block_window`), the UI thread (during `Engine::schedule_pattern`) | one block's worth of dispatch | the UI thread launches clips at human-rate; contention is rare. |
| `Scheduler::events: BTreeMap` | the scheduler mutex | per-call only | n/a |

The scheduler mutex is the only shared lock on the audio path. A
follow-up will replace it with an SPSC-friendly structure (a
sorted ring of events the UI pushes into, the audio drains from);
that work is not yet on a branch.

## Verifying

`cargo bench` is not yet wired for the audio path; profiling has
been done with `cargo instruments -t Allocations` on macOS to
check that `render_block` does not show up in the allocation
trace. The recommended manual smoke test:

```bash
cargo run -p neume-cli --release -- play crates/neume-tui/examples/dsl/fugue_a_minor.neu
```

If audio underruns, cpal logs them on stderr (`neume audio output
error: ...`); a clean run should produce none for the duration of
the test.
