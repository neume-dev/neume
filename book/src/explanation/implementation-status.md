# Implementation status

The neume DSL and runtime ship with a working subset of the surface
described elsewhere in this book. This page is the authoritative
truth table of what is wired, what is partial, and what is
specification-only. Cross-references in the rest of the book point
back to the rows in this table.

Symbols:

- **Wired**: the feature has a complete code path, tests, and is
  exercised by `cargo test --workspace`.
- **Partial**: parsed and walked into the AST, but the schedule /
  runtime ignores the body or only handles a subset.
- **Spec**: documented in the semantics chapter as the intended
  meaning, but no code path materialises it yet.

## DSL surface

| Feature                                                                       | Status   | Anchor                                                                |
|---|---|---|
| `@bpm`, `@ppq`, `@bars` directives                                            | Wired    | [`schedule.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/schedule.rs) |
| `@key`, `@scale`, `@meter`, `@swing`, `@root`, `@title`, `@composer`, `@album`| Partial  | Parsed, ignored by the schedule.                                      |
| `bus name : (midi \| osc \| device \| cv \| synth) 'value'`                   | Wired    | `from_program::collect_buses`                                         |
| `bus name @ attrs : target`                                                   | Wired    | `ch=N` overrides MIDI channel; other attrs walked but ignored.        |
| `bus name = expr` (projection chain)                                          | Partial  | Walked into `BusBody::Projection`, defaults to synth at runtime.      |
| `voice name on bus = mini-string`                                             | Wired    | `from_program`                                                        |
| `voice name on bus = identifier`                                              | Wired    | Resolves a `let`-bound pattern.                                       |
| `voice name on bus = expr >> expr` (sequential concat)                        | Wired    | `eval_pattern_expr::Compose`                                          |
| `voice name on bus = expr \|\| expr` (parallel layer)                         | Wired    | `eval_pattern_expr::Stack`                                            |
| `voice name on bus = expr \|> lens(args)`                                     | Wired    | Known lenses: `transpose`, `octave`, `delay`, `repeat`, `channel`.    |
| `let name = expr`                                                             | Wired    | Pattern-typed; unknown body forms surface as `UnschedulableVoiceBody`.|
| Lens function `transpose(n)`                                                  | Wired    | `apply_lens`                                                          |
| Lens function `octave(n)`                                                     | Wired    | `apply_lens`                                                          |
| Lens function `delay(bars)`                                                   | Wired    | `apply_lens`                                                          |
| Lens function `repeat(n)`                                                     | Wired    | `apply_lens`                                                          |
| Lens function `channel(n)`                                                    | Wired    | `apply_lens`                                                          |
| Lens function `humanize`, `swing`, `accent`, etc. from `neume-lens`           | Spec     | Lens primitives exist as Rust functions but are not registered with the DSL evaluator. |
| Constructor function `rest(bars)`                                             | Wired    | `apply_function`                                                      |
| Constructor function `mini("source")`                                         | Wired    | `apply_function`                                                      |
| `section 'name' bars N..M voices [list]`                                      | Wired    | Arrangement entry; clips are one-shot (`loop_ticks = None`). Fired at `start_bar * BAR`. |
| `section 'name' bars N..M voices all`                                         | Wired    | Every track gets a clip in the arrangement section.                   |
| `loop 'name' voices [list]`                                                   | Wired    | Session-view scene; clips loop (`loop_ticks = Some(period)`).         |
| `loop 'name' voices all`                                                      | Wired    | Every track gets a clip in the looping scene.                         |
| Audition mode (no sections, no loops)                                         | Wired    | `from_program` synthesises a `'default'` looping scene.               |
| `section ... strategy id`                                                     | Partial  | Walked, stored on `SectionPlan`, ignored at runtime.                  |
| `section ... scene id`                                                        | Partial  | Walked, ignored.                                                      |
| `section ... intensity expr`                                                  | Partial  | Walked, ignored.                                                      |
| `section ... theory axis : expr`                                              | Spec     | Theory rebinding is part of the semantics; the schedule discards it. |
| `improv kernel ...` handlers                                                  | Spec     | Parsed; the runtime has no improv handler dispatcher.                 |
| `theory axis : recipe`                                                        | Spec     | Parsed; no theory layer reacts to it.                                 |
| `lens name = ...` user-defined lenses                                         | Spec     | Parsed; the eval registers no new lens names.                         |
| `constraint name(...) = body`                                                 | Spec     | Parsed; no checker enforces it.                                       |
| `macro name(...) = body`                                                      | Spec     | Parsed; no expander runs.                                             |
| `module name extends ... exports ... body end`                                | Spec     | Parsed; no module resolver / pushout composer.                        |
| `import 'src' [as alias]`                                                     | Partial  | Parsed; the schedule ignores it (no file resolution).                 |
| `export name1, name2`                                                         | Partial  | Parsed; no symbol-table effect (no resolver).                         |
| `cue / on cue`                                                                | Spec     | Parsed.                                                               |
| `do ... end` improv blocks                                                    | Spec     | Parsed.                                                               |
| `branch / commit`                                                             | Spec     | Parsed.                                                               |
| `perform :op(args)`                                                           | Spec     | Parsed.                                                               |
| `automate :curve ...`                                                         | Spec     | Parsed.                                                               |
| `mod name = lfo ...`                                                          | Spec     | Parsed.                                                               |
| `loop forever`, `cycle`                                                       | Spec     | Parsed.                                                               |
| `random`, `probability`, weighted choice                                      | Spec     | Parsed.                                                               |
| Arithmetic / numeric `Expr` reduction                                         | Partial  | Lowered to `panproto_expr` (see `to_panproto.rs`); the schedule does not evaluate it. |

## Runtime

| Feature                                                            | Status   | Anchor                                                                    |
|---|---|---|
| Lock-free `Transport` (atomic tick/frame state)                    | Wired    | `crates/neume-rt/src/transport.rs`                                        |
| `Scheduler` with sub-block frame offsets                           | Wired    | `crates/neume-rt/src/scheduler.rs`                                        |
| `Engine::pump_block` / `pump_block_window`                         | Wired    | `crates/neume-rt/src/engine.rs`                                           |
| `AudioSink` (cpal output, stereo + channel-aware mixdown)          | Wired    | `crates/neume-rt/src/audio_out.rs`                                        |
| `AudioInput` + `LoopRecorder`                                      | Wired    | `crates/neume-rt/src/audio_in.rs`                                         |
| `MidiSink` (midir, lock-free SPSC, dedicated sender thread)        | Wired    | `crates/neume-rt/src/midi_out.rs`                                         |
| `OscSink` (UDP)                                                    | Wired    | `crates/neume-rt/src/osc_out.rs`                                          |
| `ClipPlayer` with Hermite resampling                               | Wired    | `crates/neume-rt/src/clip_player.rs`                                      |
| CLAP plugin discovery (`clap_load_entry`)                          | Wired    | `crates/neume-rt/src/plugin.rs`                                           |
| VST3 plugin discovery (`vst3_load_entry`)                          | Wired    | `crates/neume-rt/src/plugin.rs`                                           |
| CLAP / VST3 audio processing                                       | Spec     | Discovery returns descriptors; the engine has no plugin host yet.         |
| Ableton Link sync                                                  | Wired    | `crates/neume-rt/src/link.rs`                                             |

## Live runtime

| Feature                                                            | Status   | Anchor                                                                    |
|---|---|---|
| `Session`, `Track`, `Scene`, `ArrangementSection` data model       | Wired    | `crates/neume-live/src/{session,track,clip}.rs`                           |
| `Launcher` with bar-quantised launches; per-clip looping policy    | Wired    | `crates/neume-live/src/launcher.rs`. `loop_ticks: Option<Ticks>` per clip; `launch_scene_at` for exact-tick arrangement firing. |
| Mixer math (`db_to_gain`, `pan_law`, `mix_block`)                  | Wired    | `crates/neume-live/src/mixer.rs`                                          |
| Per-track audio gain / pan in the rendered signal                  | Partial  | The synth applies channel-7 / channel-10 CC for vol/pan, but there is no per-track audio bus. |
| Track mute / solo (suppresses launches)                            | Wired    | `apply_command` in `runtime.rs`                                           |
| Track record-arm                                                   | Partial  | Flag is settable; no recorder is auto-attached.                           |
| `from_program` lifting Program -> Session                          | Wired    | `crates/neume-live/src/from_program.rs`                                   |
| `LiveRuntime` (engine + synth + cpal + optional MidiSink)          | Wired    | `crates/neume-live/src/runtime.rs`                                        |
| Lock-free `RuntimeSnapshot` via atomic metrics                     | Wired    | `Metrics` in `runtime.rs`                                                 |
| `LoadSession` mid-stream rebind                                    | Wired    | `apply_command`                                                           |
| Send / return tracks                                               | Spec     | The `Send` `TrackKind` variant exists; the audio path has no send bus.    |

## Synth

| Feature                                                            | Status   | Anchor                                                                    |
|---|---|---|
| `DefaultSynth` (24 tonal voices + 12 drum voices)                  | Wired    | `crates/neume-synth/src/synth.rs`                                         |
| Voice: dual osc + sub + noise, ADSR amp + filter env, TPT-SVF, LFO | Wired    | `voice.rs`, `osc.rs`, `env.rs`, `filter.rs`, `lfo.rs`                     |
| GM-style drum kit on MIDI channel 10                               | Wired    | `drums.rs`, `synth::DRUM_CHANNEL`                                         |
| 13 presets + drum kit                                              | Wired    | `presets.rs` (`default`, `piano`, `epiano`, `organ`, `strings`, `brass`, `pad`, `lead`, `bass`, `pluck`, `bell`, `choir`, `synth`) |
| Global reverb send + master limiter                                | Wired    | `synth.rs` (uses `neume_dsp::Reverb`, `neume_dsp::Limiter`)               |
| Wavetable / sample-based voices                                    | Spec     | Not modelled; subtractive only.                                           |
| FM / additive presets beyond the FM partials in drums              | Spec     | Not surfaced.                                                             |

## DSP

| Feature                              | Status | Anchor                                              |
|---|---|---|
| `EqEight` (TPT-SVF, 8 bands)         | Wired  | `crates/neume-dsp/src/eq.rs`                        |
| `Compressor` (feedforward, soft knee) | Wired  | `crates/neume-dsp/src/compressor.rs`                |
| `Reverb` (8-tap FDN with Hadamard)   | Wired  | `crates/neume-dsp/src/reverb.rs`                    |
| `Delay` (cross-feed, filtered)       | Wired  | `crates/neume-dsp/src/delay.rs`                     |
| `Saturator` (tanh + 2x oversampling) | Wired  | `crates/neume-dsp/src/saturator.rs`                 |
| `Limiter` (lookahead + smoothing)    | Wired  | `crates/neume-dsp/src/limiter.rs`                   |
| Per-track effect chain               | Wired  | `crates/neume-live/src/effect.rs::EffectChain`      |

## CLI

| Subcommand                            | Status | Notes                                              |
|---|---|---|
| `neume parse`                         | Wired  | Walks and reports counts; `--json` dumps the AST.  |
| `neume unparse`                       | Wired  | Round-trips canonical source.                      |
| `neume export -f midi/lilypond/musicxml/rpp` | Wired  | Renders a scheduled voice to a file format. |
| `neume genres list / show / compose`  | Wired  |                                                    |
| `neume recipes -a AXIS list / show`   | Wired  |                                                    |
| `neume play FILE [--midi PORT] [--bpm N] [--scene NAME] [--loop] [--no-loop] [--no-synth] [--list-devices]` | Wired | Auto-detects arrangement vs scene mode; `--loop` / `--no-loop` override; `--scene` accepts a name or index. |

## TUI

| Feature                                 | Status  | Notes                                                          |
|---|---|---|
| Composition mode (source editor)        | Wired   |                                                                |
| Improv mode (session grid + transport)  | Wired   |                                                                |
| Live runtime owned by `App`             | Wired   | Started on file load.                                          |
| `:play`, `:stop`, `:rewind`, `:bpm`     | Wired   | Forwarded to `LiveRuntime`.                                    |
| `:meter`, `:quantize`                   | Wired   |                                                                |
| `:launch`, `:stop-track`                | Wired   |                                                                |
| `:mute`, `:solo`, `:vol`, `:pan`        | Wired   | Audio mixer effect is partial (see Live runtime row above).    |
| `:rec`                                  | Partial | Toggles the arm flag; no actual recording binding yet.         |
| `:tap`                                  | Wired   | Tap-tempo.                                                     |
| `:save-snapshot`, `:load-snapshot`      | Wired   |                                                                |
| `:audio-device list`                    | Wired   |                                                                |
| `:audio-device <name>` (live switch)    | Spec    | Returns an error; switching requires runtime restart.          |
| `:synth-program TRACK PRESET`           | Wired   |                                                                |
| `:genres`, `:recipes`                   | Wired   | Library browser overlay.                                       |

## Theory layer (panproto integration)

| Feature                                                            | Status | Notes                                                                |
|---|---|---|
| Lower `ast::Expr` to `panproto_expr::Expr`                         | Wired  | `crates/neume-dsl/src/to_panproto.rs`; numeric and string forms.     |
| Genre registry + pushout composition                               | Wired  | `crates/neume-genres`                                                |
| Recipe registries per axis                                         | Wired  | `crates/neume-features`, `crates/neume-genres`                       |
| `panproto.check_morphism` / `check_model` enforcement at parse time | Spec   | The schedule does not call these.                                   |
| Theory morphisms on `theory axis : recipe`                         | Spec   |                                                                      |
| Module pushout colimits                                            | Spec   |                                                                      |
| Free-monad interpretation of improv kernels                        | Spec   |                                                                      |
| Lens GetPut / PutGet / PutPut law checks                           | Spec   |                                                                      |

## What this means for the semantics chapters

The valuation functions in [`explanation/semantics/`](semantics/00-overview.md)
define the intended meaning of every surface form. For forms tagged
**Spec** above, the document defines the meaning, but the executor
behaviour is to either ignore the construct or raise
`UnschedulableVoiceBody`. The semantics specifies what the
implementation must produce when it lands; the runtime is the
ground truth for what it produces today.
