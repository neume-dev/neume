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
| `@title`, `@composer`, `@album`                                                | Wired    | Populate `Schedule.title`, `Schedule.composer`, `Schedule.album` for downstream renderers (LilyPond / MusicXML titles, file metadata). |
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
| Lens functions `grace`, `approach`, `phrase`, `noise`, `push_pull`, `velocity_arc` | Wired | Registered in `apply_lens`. Symbol-typed args (`:above`, `:breathe`, `:velocity`) parse into the matching neume-lens enum; `push_pull` takes a `[(beat_idx, offset), ...]` list literal. |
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
| `section ... theory axis : expr`                                              | Wired    | Lands on `SectionPlan.theory_override` as a `(axis, recipe)` tuple for downstream tooling that rebinds theory state at section boundaries. |
| `improv kernel ...` handlers                                                  | Wired    | `neume_dsl::kernel::interpret_kernel` reduces state initialisers and handler-clause bodies as a free monad over the kernel's effect signature; `check_kernels` validates `perform`/`commit` at schedule time. `neume_live::kernel_runtime::RuntimeKernel` lifts each declaration into a beat-driven live dispatcher: the audio thread steps every kernel once per block and merges the resulting `NoteOn` / `Cc` events into the dispatched batch routed to the first bound voice's destination. |
| `theory axis : recipe`                                                        | Wired    | `neume_dsl::theory_check::check_theory_decls` resolves the recipe name against the matching `neume-genres` registry at schedule time; unknown recipes surface as `ScheduleError::UnknownRecipe`. |
| `lens name = ...` user-defined lenses (short form)                            | Wired    | `Stmt::LensDecl { body: LensBody::Short }` registers the body in a lens environment; `apply_lens` evaluates it with `__in__` bound to the input pattern when the user pipes through the lens. |
| `lens name : src -> tgt { get; put }` (long form with laws)                   | Wired    | `lens_laws::check_lens_laws` enforces the GetPut/PutGet/PutPut static preconditions; `apply_lens` rewrites pitches by rule lookup at runtime (numeric-pitch rules; identifier-keyed scale-degree rules remain no-ops until a recipe registry supplies the mapping). |
| `constraint name(...) = body`                                                 | Wired    | `neume_dsl::constraint_check::check_constraints` rejects constraint bodies whose free variables are not in the param list (and not the reserved `__in__`). |
| `macro name(...) = body`                                                      | Wired    | `neume_dsl::macros::expand_macros` is a pre-evaluation pass that substitutes macro calls with their bodies. Hygienic with respect to inner `let` shadowing; bounded recursion depth.  |
| `module name extends ... exports ... body end`                                | Wired    | `neume_dsl::theory_check::check_module_pushouts` computes the panproto pushout; `neume_dsl::module_merge::merge_modules` lifts the module body's `exports`-filtered declarations into the host scope. |
| `import 'src' [as alias]`                                                     | Wired    | `crates/neume-dsl/src/resolver.rs::resolve_imports` reads the referenced file relative to the host, merges its top-level declarations, and surfaces `ResolverError::CircularImport` on cycles via a visited-set guard. Aliases are accepted by the parser but currently ignored. |
| `export name1, name2`                                                         | Wired    | `neume_dsl::resolver` filters every imported declaration by the source file's top-level export list (empty list = everything exported). |
| `on cue 'name': body`                                                         | Wired    | Handler bodies evaluated at schedule time into `Schedule.cues`; `Command::FireCue { name }` schedules the pattern through the engine. TUI `:cue NAME` and `LiveRuntime::fire_cue` are the entry points. |
| `cue 'name' = trigger_expr`                                                   | Wired    | Schedule evaluates the trigger expression into `Schedule.cue_triggers`; the live-runtime audio thread walks each trigger pattern per block and auto-fires the matching `on cue 'name'` handler. |
| `do ... end` improv blocks                                                    | Wired    | `eval_pattern_expr` evaluates `do { let; yield; bare }` blocks inside any pattern context (voice body, lens body, cue body, …). `kernel::eval` continues to handle them inside improv kernels. |
| `branch / commit`                                                             | Wired    | `eval_pattern_expr` takes a `branch :tag body` deterministically (body), and treats stray `commit :tag` as silence outside a kernel. The kernel-side checker rejects unmatched commits inside kernels. |
| `perform :op(args)`                                                           | Wired    | Inside an improv kernel, dispatches through the kernel's handler table. Outside a kernel, evaluates to silence (no handler scope). |
| `automate :curve ...`                                                         | Wired    | Lifted into `AutomationPlan` at schedule time; from_program produces a `Clip::Automation` whose CC stream the launcher fires when the clip is triggered. Curves: linear, exp, log, cos, sine; span units: bars, beats, ms, ticks. |
| `mod name = lfo ...`                                                          | Wired    | Parses into `ModulationPlan { freq_hz, shape, depth, cc, channel }`; the live-runtime audio thread samples the LFO once per block and emits `SchedEvent::Cc` (shapes: sine, saw, triangle, square, random sample-and-hold). |
| `loop forever`, `cycle`                                                       | Wired    | Bounded expansion in `eval_pattern_expr` (16 repetitions for `loop forever`, 4 for `cycle`). Lazy stream semantics await a future runtime pass. |
| `weighted_choice [(w, expr), ...]`                                            | Wired    | Seeded ChaCha8 draw against cumulative weights; the seed comes from the enclosing voice's name so the same source program always produces the same pattern. |
| `random`, `probability`                                                       | Wired    | `random([alts])` picks one alternative uniformly; `probability(p, body)` is a Bernoulli draw between `body` and empty. Both seeded from the enclosing voice name for reproducibility. |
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
| CLAP / VST3 audio processing                                       | Wired    | `crates/neume-rt/src/plugin_host.rs`, `crates/neume-rt/src/clap_host.rs`, `crates/neume-rt/src/vst3_host.rs` define `PluginHost` and the phase-1 `ClapHost` / `Vst3Host`. `EffectChain::push_clap` / `push_vst3` integrate them into per-track chains; phase-1 hosts pass audio through unchanged while lifecycle and event plumbing are in place. Routing CLAP / VST3 buffers through their live DSP is a focused follow-up. |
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
| Send / return tracks                                               | Wired    | `Track.sends` is a `Vec<SendSlot>` carrying target index, dB amount, `Pre`/`Post` tap mode, and an enabled flag. The audio thread accumulates a per-return send bus, runs each return through its own effect chain + fader + pan, and supports return-to-return chains (forward only, like Ableton). TUI commands `:send`, `:send-add`, `:send-remove`, `:send-mode`, `:send-enable`. Pre vs Post is now audibly enforced: `:send-mode pre` taps before the channel fader/pan/mute so a `-inf dB` fader still feeds the return; `:send-mode post` taps after, so a fader cut silences the send along with the dry channel. |
| VCA / submix groups                                                | Wired    | `group <name> [submix] { m1 m2 ... } [volume DB] [pan P] [mute] [solo]` declares a VCA bus (default) or submix bus aggregating any number of track or sub-group members. VCA gains multiply through every member; submix groups sum members' post-fader signal through a routable bus that itself drives `send <group> -> <return>` chains. `from_program` resolves transitive membership and reports `FromProgramError::CircularGroup` on cycles. TUI commands `:group new`, `:group vol`, `:group pan`, `:group mute`, `:group solo`, `:group rm`, `:groups`. |

## Synth

| Feature                                                            | Status   | Anchor                                                                    |
|---|---|---|
| `DefaultSynth` (24 tonal voices + 12 drum voices)                  | Wired    | `crates/neume-synth/src/synth.rs`                                         |
| Voice: dual osc + sub + noise, ADSR amp + filter env, TPT-SVF, LFO | Wired    | `voice.rs`, `osc.rs`, `env.rs`, `filter.rs`, `lfo.rs`                     |
| GM-style drum kit on MIDI channel 10                               | Wired    | `drums.rs`, `synth::DRUM_CHANNEL`                                         |
| 13 presets + drum kit                                              | Wired    | `presets.rs` (`default`, `piano`, `epiano`, `organ`, `strings`, `brass`, `pad`, `lead`, `bass`, `pluck`, `bell`, `choir`, `synth`) |
| Global reverb send + master limiter                                | Wired    | `synth.rs` (uses `neume_dsp::Reverb`, `neume_dsp::Limiter`)               |
| Wavetable / sample-based voices                                    | Wired    | `voice::VoiceKind::{Wavetable,Sample}`, `wavetable.rs`, `sample.rs`       |
| FM / additive presets beyond the FM partials in drums              | Wired    | `presets::harmonic_bell` + `sawtooth_pad` (wavetable additive partials)   |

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
| `neume parse`                         | Wired  | Walks and reports per-feature counts: declarations, metadata (title/composer/album), theory annotations, theory overrides per section, automation plans, LFO modulations, cue table. Parse / schedule failures are rendered as Rust-style diagnostics with row, column, source snippet, and "help: did you mean …?" hints. `--json` dumps the AST. |
| `neume unparse`                       | Wired  | Round-trips canonical source.                      |
| `neume export -f midi/lilypond/musicxml/rpp` | Wired  | Renders a scheduled voice to a file format. |
| `neume genres list / show / compose`  | Wired  |                                                    |
| `neume recipes -a AXIS list / show`   | Wired  |                                                    |
| `neume play FILE [--midi PORT] [--bpm N] [--scene NAME] [--loop] [--no-loop] [--no-synth] [--list-devices]` | Wired | Auto-detects arrangement vs scene mode; `--loop` / `--no-loop` override; `--scene` accepts a name or index. The startup banner surfaces title / composer / album, plus counts for cues (with auto-fire), LFO modulations, automations, and theory overrides. |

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
| `:audio-device <name>` (live switch)    | Wired   | Calls [`LiveRuntime::switch_audio_device`](https://docs.rs/neume-live/latest/neume_live/runtime/struct.LiveRuntime.html#method.switch_audio_device); preserves session, transport, and synth state across the swap. |
| `:synth-program TRACK PRESET`           | Wired   |                                                                |
| `:genres`, `:recipes`                   | Wired   | Library browser overlay.                                       |
| `:send`, `:send-add`, `:send-remove`, `:send-mode`, `:send-enable` | Wired | Adjust per-track sends (see Send / return tracks row).         |
| `:group new`, `:group vol`, `:group pan`, `:group mute`, `:group solo`, `:group rm`, `:groups` | Wired | VCA / submix group management at runtime (see VCA / submix groups row). |
| `:cue NAME`                             | Wired   | Manually fires the `on cue 'NAME'` handler.                    |
| `:meta`                                 | Wired   | Status-message summary of `@title` / `@composer` / `@album` / `@key` / `@scale` / `@root` / `@meter`. |
| `:cues`                                 | Wired   | Lists every declared cue, flagged `auto` if the source has a matching `cue 'name' = trigger_expr`. |
| `:mods`                                 | Wired   | Lists every `mod name = lfo ...` with its shape, frequency, depth, CC, and channel. |
| `:automation`                           | Wired   | Lists every `automate :curve ...` voice with from/to/span/CC. |
| `:sends`                                | Wired   | Per-track send slots with target name, dB amount, pre/post mode, enabled state. |
| `:constraints`, `:macros`               | Wired   | Lists declared `constraint name(params)` / `macro name(params)` for navigation. |
| `:theory-overrides`                     | Wired   | Lists every section's `theory axis : recipe` override.        |
| `:tracks`                               | Wired   | Per-track kind / fader / pan / mute-solo-arm flags / send count. |
| Help overlay (F1)                       | Wired   | Multi-tab reference (Getting Started / Composition / Improv / Mixer / Sends / Inspection / Cheat Sheet) with ←/→ tab nav and ↑/↓ / PgUp / PgDn scroll. |
| Tutorial overlay (`--tutorial`)         | Wired   | 8-step interactive walkthrough. Activates from `neume-tui --tutorial` or `:tutorial`. Enter / → advance, ← / Backspace back, Esc dismiss. |
| Diagnostic pane (F3 / `:errors`)        | Wired   | Rust-style compile-error overlay: `error[CODE]: msg`, `--> file:row:col`, source snippet with caret marker, and "help: did you mean …?" hints (Levenshtein-matched against known lens / function names). Auto-opens on load failures. |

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
