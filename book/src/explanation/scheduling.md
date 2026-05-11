# Scheduling

The schedule maps the parsed AST to `Pattern`s, and the runtime
maps `Pattern`s to audible events at specific times. This page is
about the two time domains involved and how they connect.

## Two clocks

| Domain | Unit | Owner | Mutated by |
|---|---|---|---|
| Musical | tick (`Ticks = i64`) | `Transport.tick_clock` | `Transport::advance`, `Transport::rewind` |
| Wall | sample frame (`u64`) | `Transport.frame_clock` | `Transport::advance` |

Both are atomic counters inside `Transport`. The conversion
function is `neume_rt::transport::frames_to_ticks`:

```rust
ticks = round(frames * (bpm / 60) * ppq / sample_rate)
```

With the runtime defaults (BPM 120, PPQ 480, sample rate 48000):

- 1 quarter note = 480 ticks = 24 000 frames = 500 ms
- 1 bar (4/4) = `BAR` = 1920 ticks = 96 000 frames = 2 s
- 1 audio block of 256 frames at the default tempo = 5.12 ticks

Tempo changes do not retroactively renumber existing scheduled
events; their tick remains the truth, and the next call to
`advance(frames)` uses the new tempo for the conversion.

## Block-level dispatch

The audio thread, on each cpal callback:

```text
start = transport.tick()
end   = start + frames_to_ticks(frames, sr, bpm, ppq)     if playing
        start                                              if stopped

launcher.flush(session, engine, start)
batch = engine.pump_block_window(start, end, frames)
```

`Scheduler::dispatch(start, end, block_size, &transport)`:

1. Find every event whose tick lies in `[start, end)`.
2. For each event at absolute tick `t`, compute the sub-block
   frame offset:

   ```rust
   off = (t - start) * block_size / (end - start)
   ```

   Linear, integer arithmetic. Frame offsets are clamped to
   `block_size - 1` so an event whose tick rounds up to `end - 1`
   still fires inside the block.
3. Remove the events from the queue and return them as
   `Vec<DispatchedEvent>`.

`pump_block_window` is the variant that does **not** advance the
transport. The cpal callback advances by `block_frames` after
`block_fn` returns; calling `pump_block` inside `block_fn` would
double-advance.

## Sub-block accuracy

Events are placed at sub-block frame offsets so a note scheduled
for a tick that falls inside a block fires at the right sample
within that block. The synth honours this: every `note_on`,
`note_off`, `cc`, and `pitch_bend` call takes a `frame_offset`
argument, and `DefaultSynth::render_block` sorts pending events by
offset before applying them.

However, voice rendering itself is monolithic: once an event
applies, the voice runs for the full remainder of the block, with
no slot-by-slot reset. This means a note that fires at `frame
128` of a 256-frame block plays for 128 frames in the block, not
some interpolated fraction. The trade-off is buying real audio
thread efficiency at the cost of slot granularity smaller than the
block.

## Launching, looping, and quantisation

`Launcher` (`crates/neume-live/src/launcher.rs`) holds:

- `playing: HashMap<track_idx, scene_idx>`
- `queue: Vec<PendingLaunch { track, scene, fire_at }>`

`launch_clip` and `launch_scene` queue launches with `fire_at`
computed by `LaunchQuantize::next_boundary(now, ppq)`. The
quantize variants:

| Variant | Boundary |
|---|---|
| `None` | `now` (fire immediately at the next `flush`). |
| `Sixteenth` | next `BAR / 16` = 120 tick boundary. |
| `Beat` | next `BAR / 4` = 480 tick boundary. |
| `HalfBar` | next `BAR / 2` = 960 tick boundary. |
| `Bar` | next `BAR` = 1920 tick boundary (default). |

`flush(session, engine, now)` fires every queued launch with
`fire_at <= now`. After firing, if the clip has a positive
`loop_ticks`, a follow-up `PendingLaunch { fire_at: fire_at +
loop_ticks }` is requeued so the clip self-loops until
`stop_track` clears it.

Clip loop length:

| Clip kind | `loop_ticks` |
|---|---|
| `Clip::Midi` from a `loop` declaration | `Some(ceil_bar(pattern.duration_ticks().max(BAR)))`. |
| `Clip::Midi` from a `section` declaration | `None`. The launcher fires once and never requeues. |
| `Clip::Midi` from audition mode | `Some(ceil_bar(pattern.duration_ticks().max(BAR)))`. |
| `Clip::Audio` | `Some((frames / sample_rate) * BPM * PPQ / 60)` when `looping = true`, otherwise `None`. |

`ceil_bar` rounds up to the nearest bar so a 4-bar fugue subject
loops every 4 bars even if the last note ends a tick early. See
[Arrangement vs session](arrangement-vs-session.md) for the full
picture.

## Stopping

`Launcher::stop_track(track_idx)`:

- removes the track from `playing`,
- removes every queued launch for that track,
- does **not** cancel events already scheduled into `Engine`. Held
  notes continue until their scheduled `NoteOff` fires.

`Engine::pump_block_window` does not have a "cancel" operation;
`Scheduler::truncate_before(cutoff)` exists for tempo-jump cases
where stale events should be dropped wholesale.

`Command::Stop` calls `transport.stop()` (so future `advance`
calls return `(start, start)`) and `synth.all_notes_off()` (which
sends an internal AllNotesOff to every channel, releasing every
voice's amp envelope). Note-offs scheduled in `Engine` do not
fire while stopped because `pump_block_window` is never called
with a `start < end`.

## Time atoms

`neume-core` exports:

```rust
pub type Ticks = i64;
pub const BAR: Ticks = 1920;       // 4 quarter notes at PPQ 480
```

Patterns store `Event { start_tick, duration_ticks, pitch,
velocity, channel }`. `Pattern::duration_ticks()` returns
`max(events.end_tick())`, used by `from_program` to derive a clip's
loop length.

## What is **not** here

- Subsample audio scheduling: events fire on frame boundaries.
- Tempo curves: tempo changes are step-function. Smooth tempo
  ramps would need to integrate the tempo curve into the
  tick / frame conversion; the current `frames_to_ticks` is
  evaluated once per block at the block's instantaneous BPM.
- Sample-accurate tempo lock with Ableton Link: the `link` module
  exposes `LinkSnapshot::beat / phase` for query, but the
  transport does not yet drive its tick clock from Link's
  beat-time. Treat the two as advisory until that wiring lands;
  see [Implementation status](implementation-status.md#runtime).
