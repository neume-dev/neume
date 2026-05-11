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
| `@key`, `@scale`, `@meter`, `@swing`, `@root`                                  | Wired    | Populate `Schedule.key`, `Schedule.scale`, `Schedule.meter` (`(beats, unit)`), `Schedule.swing`, `Schedule.root`. `@meter 4/4` is parsed as a `Fraction`. |
| `@title`, `@composer`, `@album`                                                | Partial  | Parsed, ignored by the schedule (file-metadata only).                 |
| `bus name : (midi \| osc \| device \| cv \| synth) 'value'`                   | Wired    | `from_program::collect_buses`                                         |
| `bus name @ attrs : target`                                                   | Wired    | `ch=N` overrides MIDI channel; other attrs walked but ignored.        |
| `bus name = expr` (projection chain)                                          | Wired    | `from_program::collect_buses` walks the projection expression to its first declared bus identifier and inherits that bus's route; unknown targets fall back to the synth. |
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
| Lens functions `humanize`, `swing`, `fade_in`, `fade_out`, `strip`, `vinyl_drift`, `accent`, `ghost` | Wired | Registered in `apply_lens`. Arguments are constant-folded through `eval_numeric_const`. |
| Lens functions `grace`, `approach`, `phrase`, `noise`, `push_pull`, `velocity_arc` | Spec | Rust functions in `neume-lens` exist but use richer arg types (enums, hashmaps) the schedule evaluator does not yet parse. |
| Constructor function `rest(bars)`                                             | Wired    | `apply_function`                                                      |
| Constructor function `mini("source")`                                         | Wired    | `apply_function`                                                      |
| `section 'name' bars N..M voices [list]`                                      | Wired    | Arrangement entry; clips are one-shot (`loop_ticks = None`). Fired at `start_bar * BAR`. |
| `section 'name' bars N..M voices all`                                         | Wired    | Every track gets a clip in the arrangement section.                   |
| `loop 'name' voices [list]`                                                   | Wired    | Session-view scene; clips loop (`loop_ticks = Some(period)`).         |
| `loop 'name' voices all`                                                      | Wired    | Every track gets a clip in the looping scene.                         |
| Audition mode (no sections, no loops)                                         | Wired    | `from_program` synthesises a `'default'` looping scene.               |
| `section ... strategy id`                                                     | Wired    | Lands on `ArrangementSection.strategy`. Strategy registries are themselves still Spec; the field is opaque pass-through until a registry honors it. |
| `section ... scene id`                                                        | Wired    | Lands on `ArrangementSection.scene_tag` for downstream tooling.       |
| `section ... intensity expr`                                                  | Wired    | Constant-folded at schedule time; the launcher scales each fired clip's event velocities by the intensity factor (clamped `[0.0, 2.0]`). |
| `section ... theory axis : expr`                                              | Spec     | Theory rebinding is part of the semantics; the schedule discards it. |
| `improv kernel ...` handlers                                                  | Partial  | `neume_dsl::kernel::interpret_kernel` reduces state initialisers and handler-clause bodies as a free monad over the kernel's effect signature; `check_kernels` validates `perform`/`commit` at schedule time. Live-runtime dispatch from voice contexts is the remaining work. |
| `theory axis : recipe`                                                        | Wired    | `neume_dsl::theory_check::check_theory_decls` resolves the recipe name against the matching `neume-genres` registry at schedule time; unknown recipes surface as `ScheduleError::UnknownRecipe`. |
| `lens name = ...` user-defined lenses (short form)                            | Wired    | `Stmt::LensDecl { body: LensBody::Short }` registers the body in a lens environment; `apply_lens` evaluates it with `__in__` bound to the input pattern when the user pipes through the lens. |
| `lens name : src -> tgt { get; put }` (long form with laws)                   | Partial  | `neume_dsl::lens_laws::check_lens_laws` enforces the GetPut/PutGet/PutPut static preconditions on rules+complement at schedule time. Sample-based execution of the rules through neume-lens is the remaining work. |
| `constraint name(...) = body`                                                 | Spec     | Parsed; no checker enforces it.                                       |
| `macro name(...) = body`                                                      | Spec     | Parsed; no expander runs.                                             |
| `module name extends ... exports ... body end`                                | Partial  | `neume_dsl::theory_check::check_module_pushouts` computes the panproto `colimit_by_name` pushout for every module's parents at schedule time; failures surface as `ScheduleError::ModulePushoutFailed`. Body merging at the value level is the remaining work. |
| `import 'src' [as alias]`                                                     | Wired    | `crates/neume-dsl/src/resolver.rs::resolve_imports` reads the referenced file relative to the host, merges its top-level declarations, and surfaces `ResolverError::CircularImport` on cycles via a visited-set guard. Aliases are accepted by the parser but currently ignored. |
| `export name1, name2`                                                         | Partial  | Parsed; the resolver merges every imported declaration unconditionally for now. Visibility filtering is a follow-up. |
| `on cue 'name': body`                                                         | Wired    | Handler bodies evaluated at schedule time into `Schedule.cues`; `Command::FireCue { name }` schedules the pattern through the engine. TUI `:cue NAME` and `LiveRuntime::fire_cue` are the entry points. |
| `cue 'name' = trigger_expr`                                                   | Partial  | Walked into the AST; the trigger expression is not yet evaluated automatically. Use `:cue NAME` (or `runtime.fire_cue(name)`) to fire handlers explicitly. |
| `do ... end` improv blocks                                                    | Partial  | Evaluated by `neume_dsl::kernel::eval` inside improv kernels (let/yield/bare steps thread state, last value returned). Stand-alone do-blocks outside kernels are still not executed. |
| `branch / commit`                                                             | Partial  | `neume_dsl::kernel` walks `branch :tag body` and validates that each `commit :tag` has an enclosing branch; the runtime branch-selection policy is deterministic (first branch taken). |
| `perform :op(args)`                                                           | Partial  | Inside improv kernels, `perform op(args)` dispatches to the matching handler clause and recursively evaluates its body. `check_kernels` rejects unresolved ops at schedule time. |
| `automate :curve ...`                                                         | Spec     | Parsed.                                                               |
| `mod name = lfo ...`                                                          | Spec     | Parsed.                                                               |
| `loop forever`, `cycle`                                                       | Wired    | Bounded expansion in `eval_pattern_expr` (16 repetitions for `loop forever`, 4 for `cycle`). Lazy stream semantics await a future runtime pass. |
| `weighted_choice [(w, expr), ...]`                                            | Wired    | Seeded ChaCha8 draw against cumulative weights; the seed comes from the enclosing voice's name so the same source program always produces the same pattern. |
| `random`, `probability`                                                       | Spec     | Parsed; not yet evaluated. Use `weighted_choice` for now.             |
| Arithmetic / numeric `Expr` reduction                                         | Wired    | `eval_numeric_const` folds literal arithmetic in lens / function / directive / intensity arguments. `transpose(5 + 2)`, `octave(-2)`, `intensity 0.5 * 0.7` all evaluate. |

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
| Per-track audio gain / pan in the rendered signal                  | Wired    | `neume_live::routing::MixDown` splits the synth into a per-MIDI-channel bank via `DefaultSynth::render_block_per_channel`, then runs every track through its own effect chain, fader (`volume_db`), and equal-power pan into the master mix. `mute`, `solo`, and a Master-kind track's own effect chain / fader / pan all apply on the rendered signal. |
| Track mute / solo (suppresses launches)                            | Wired    | `apply_command` in `runtime.rs`                                           |
| Track record-arm                                                   | Wired    | `LiveRuntime` opens an `AudioInput` lazily, drains it into a `LoopRecorder` for the armed track, and on disarm finalises a `Clip::Audio` back into the track's first empty slot via a SPSC `FinishedRecording` channel that the UI drains each frame. |
| `from_program` lifting Program -> Session                          | Wired    | `crates/neume-live/src/from_program.rs`                                   |
| `LiveRuntime` (engine + synth + cpal + optional MidiSink)          | Wired    | `crates/neume-live/src/runtime.rs`                                        |
| Lock-free `RuntimeSnapshot` via atomic metrics                     | Wired    | `Metrics` in `runtime.rs`                                                 |
| `LoadSession` mid-stream rebind                                    | Wired    | `apply_command`                                                           |
| Send / return tracks                                               | Wired    | `Track.sends` is a `Vec<SendSlot>` carrying target index, dB amount, `Pre`/`Post` tap mode, and an enabled flag. The audio thread accumulates a per-return send bus, runs each return through its own effect chain + fader + pan, and supports return-to-return chains (forward only, like Ableton). TUI commands `:send`, `:send-add`, `:send-remove`, `:send-mode`, `:send-enable`. |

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
| `:rec`                                  | Wired   | Arms / disarms the target track. On disarm, the audio thread finalises a `Clip::Audio` of the captured input and pushes it into the track's first empty clip slot. |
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
| `panproto.check_morphism` / `check_model` enforcement at parse time | Wired  | `neume_dsl::theory_check::check_program_theory` builds the program's theory via `crate::theory::theory` and runs `panproto_gat::check_model` against the empty model at the top of `schedule()`; violations surface as `ScheduleError::TheoryCheckFailed`. |
| Theory morphisms on `theory axis : recipe`                         | Wired  | `check_theory_decls` resolves each recipe against the matching `neume-genres` registry.                                                |
| Module pushout colimits                                            | Wired  | `check_module_pushouts` accumulates a left-fold of `colimit_by_name` over each module's parents using the empty theory as the shared object (disjoint-sum semantics). |
| Free-monad interpretation of improv kernels                        | Wired  | `neume_dsl::kernel::interpret_kernel` interprets `perform`, `branch`, `commit`, `do`, `let`, `yield`, `if/then/else`, list/tuple, and arithmetic forms; `check_kernels` is the schedule-time static validator. |
| Lens GetPut / PutGet / PutPut law checks                           | Wired  | `neume_dsl::lens_laws::check_lens_laws` enforces the three static preconditions on each long-form lens's rules and complement list.    |

## What this means for the semantics chapters

The valuation functions in [`explanation/semantics/`](semantics/00-overview.md)
define the intended meaning of every surface form. For forms tagged
**Spec** above, the document defines the meaning, but the executor
behaviour is to either ignore the construct or raise
`UnschedulableVoiceBody`. The semantics specifies what the
implementation must produce when it lands; the runtime is the
ground truth for what it produces today.
