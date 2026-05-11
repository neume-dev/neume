# Architecture

The workspace is a layered set of crates. The arrows below mean
"depends on"; nothing goes the other way.

```text
neume-cli    neume-tui
     \       /
      \     /
   neume-live  ----> neume-synth ---->\
        |              |               \
        v              v                v
   neume-rt ---->  neume-dsp     neume-output
        |
   neume-dsl ----> neume-grammar
        |
   neume-lens, neume-genres, neume-devices, neume-features
        |
   neume-core (Pattern, Event, Ticks, BAR)
```

## Crates

| Crate | Role |
|---|---|
| `neume-core` | Pure-data primitives: `Pattern`, `Event`, `Ticks`, `BAR`. No I/O. |
| `neume-grammar` | Tree-sitter grammar + generated `parser.c` / `scanner.c`. Surfaces a `Parser` constructor. |
| `neume-dsl` | AST, parser walker, schedule evaluator, unparser. Lowers expressions to `panproto_expr` for arithmetic. |
| `neume-lens` | Pure pattern transforms: `transpose`, `octave`, `delay`, `repeat`, `channel`, `humanize`, `swing`, `fade_in`, `fade_out`, `strip`, `vinyl_drift`, `accent`, `ghost`, `grace`, `approach`, `phrase`, `noise`, `push_pull`, `velocity_arc`. Every public function is registered with the DSL evaluator's `apply_lens` dispatch table. |
| `neume-features` | Per-axis feature dimensions for genres. |
| `neume-genres` | Genre registry and pushout composer. |
| `neume-devices` | Device profile loader; TOML descriptors. |
| `neume-rt` | Real-time runtime: `Transport`, `Scheduler`, `Engine`, `AudioSink`, `AudioInput`, `MidiSink`, `OscSink`, `ClipPlayer`, plugin discovery, Ableton Link. |
| `neume-dsp` | Six stereo effects: EQ8, compressor, FDN reverb, delay, saturator, lookahead limiter. |
| `neume-synth` | `DefaultSynth`: 24 tonal voices + 12 drum voices + reverb + limiter. 13 presets + GM kit. |
| `neume-live` | Session / track / scene data model, launcher, mixer math, effect chains, `from_program`, `LiveRuntime`. |
| `neume-output` | File-format writers: SMF (MIDI), LilyPond, MusicXML, Reaper RPP. |
| `neume-cli` | `neume` binary: parse, unparse, export, genres, recipes, play. |
| `neume-tui` | `neume-tui` binary: ratatui interface, composition + improv modes. |

## Dataflow

### Authoring a `.neu` file

```text
source.neu
   |  neume-grammar parser
   v
tree-sitter::Tree
   |  neume_dsl::walk
   v
ast::Program       <-- AST of statements
   |  neume_dsl::schedule
   v
Schedule { bpm, ppq, voices: BTreeMap<String, Pattern>, sections: Vec<SectionPlan> }
   |  neume_live::from_program
   v
neume_live::Session
```

`schedule` runs `eval_pattern_expr` over every `let` and `voice`
body to produce a `Pattern`. `from_program` turns the schedule into
a `Session` (tracks + scenes + clips), assigning each track a
routing string from its bus declaration.

### Live playback

```text
LiveRuntime::start(session, options)
   |
   +--- builds Transport
   |
   +--- builds Engine (optionally with external MidiSink, OscSink)
   |
   +--- moves (engine, session, launcher) into block_fn
   |
   +--- AudioSink::open spawns the cpal callback thread

per cpal callback ("audio thread"):
   block_fn(frames):
      drain Command channel into apply_command
      compute (start, end) tick window
      launcher.flush(session, engine, start)
      batch = engine.pump_block_window(start, end, frames)
      for ev in batch where event_goes_to_synth(ev):
          DefaultSynth.{note_on,note_off,cc,pitch_bend}
      DefaultSynth.render_block(out, frames)
      publish atomic metrics
      return out
   AudioSink writes out into the cpal device buffer (channel-aware)
```

The audio thread holds: `Engine` (via `Arc`), the captured
`Launcher`, the captured `Session` (mutated in place by
`apply_command`), the captured `DefaultSynth`, the captured
`Receiver<Command>`. Nothing else has handles to these objects;
the UI thread communicates exclusively through the command channel
and reads telemetry from `Metrics`.

### File export

```text
source.neu --schedule--> Schedule
                              |
            select voice by --track-name
                              v
                            Pattern
                              |
              neume_output::midi / lilypond / musicxml / rpp
                              v
                           output file
```

## Real-time discipline

### What lives on the audio thread

- `Transport` (lock-free atomic state)
- `Engine` (shared via `Arc`; the scheduler is behind a `Mutex`,
  briefly locked once per block)
- `Session` (moved into the closure; only the audio thread mutates
  it via `apply_command`)
- `Launcher` (moved into the closure)
- `DefaultSynth` (moved into the closure)
- `Receiver<Command>` (drained per block via `try_recv`)
- Scratch buffers (preallocated, grown only when the block size
  exceeds the current capacity)

### What does not live on the audio thread

- `Vec<f32>` allocation for the block result: the closure returns
  `out_buf[..stereo_len].to_vec()` on every call. This is the one
  remaining heap allocation per block; see the
  [audio_out contract](runtime.md#audiosink) for why.
- `MidiSink`'s `connect` / `disconnect`: happens at construction
  time on the calling thread, not the audio thread.
- Tree-sitter parsing, AST walking, scheduling: all UI-thread work
  done before `LiveRuntime::start`.

### Communication channels

| Channel | Direction | Backing |
|---|---|---|
| `LiveRuntime::cmd_tx` -> `cmd_rx` | UI -> audio | `crossbeam_channel::bounded(256)` |
| Synth pending events | audio -> audio (inside closure) | `Vec<PendingEvent>`, sorted by frame offset each block |
| `MidiSink::send` -> sender thread | audio -> midir | `crossbeam_channel::bounded(4096)` |
| `Metrics` atomics | audio -> UI | `AtomicU{8,32,64,size}`, `AtomicBool`, `AtomicI64` |
| `Launcher.queue` | UI / audio -> audio | `Vec<PendingLaunch>` mutated only on the audio thread |

## Build / test invariants

- `cargo test --workspace` is expected to pass on every commit.
- `cargo clippy --workspace --all-targets` produces no warnings;
  warnings are fixed at source, not suppressed.
- Grammar regeneration: `cd crates/neume-grammar && tree-sitter
  generate` after editing `grammar.js`. The generated
  `parser.c` and `node-types.json` are checked in.

## Documentation conventions

This book uses the [Diátaxis](https://diataxis.fr) layout. The
[Implementation status](implementation-status.md) page is the
truth table for what is wired vs. specification-only.
