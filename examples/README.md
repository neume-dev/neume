# neume examples

A scannable map of the `.neu` programs and supporting files under
`examples/`. Each `small/` example is a complete, parseable
program demonstrating one feature in the smallest enclosing
context; `book/` contains canonical tutorial source; `compositions/`
contains full standalone pieces; `integrations/` contains examples whose
external dependencies make them machine-specific; `smoke/` and `golden/`
are tooling fixtures.

Every `.neu` file is verified to parse and resolve its imports with
`cargo run -p neume-cli -- parse <file> --json`. For a playable program,
omit `--json` to run the production composition root and scheduler as well.
Some `small/` and `smoke/` programs deliberately stop at a typed scheduling
diagnostic because they isolate syntax that is not itself a playable voice
body.

## Standalone language and theory studies

These compact programs at the root of `examples/` exercise reusable language
surfaces without belonging to one book tutorial or finished composition.

- `aksak.neu` - additive asymmetric meter
- `clave.neu` - oriented clave structure
- `colotomy.neu` - colotomic cycle roles
- `euclid_5_16.neu` - Euclidean onset distribution
- `gamaka.neu` - named ornament realization
- `gis_walk.neu` - package-owned tonal transformation plan
- `groove_dilla.neu` - displaced groove timing
- `irama.neu` - cyclic density levels
- `kotekan.neu` - complementary interlocking
- `modal_dorian.neu` - Dorian modal frame
- `modal_rast.neu` - Rast modal frame
- `modal_yaman.neu` - Yaman modal frame
- `objective_contour.neu` - objective-guided contour search
- `parallel_fifths.neu` - checker diagnostic fixture
- `piano_phase.neu` - phase-process study
- `refinement_chain.neu` - hierarchical constraint refinement
- `row.neu` - twelve-tone row operations
- `row_24edo.neu` - row operations in 24-EDO
- `sieve.neu` - modular sieve construction
- `solve.neu` - finite-domain constraint solving
- `theka_teental.neu` - teental theka cycle
- `walking_bass.neu` - package-owned tonal figuration plan

## `book/` - executable tutorial programs

Canonical programs included by tutorials in the Rust mdBook.
The `neume-dsl` `book_examples` integration test verifies that every file is
included by a tutorial, parses, schedules, and survives a parse/unparse
round-trip.

- `book/hindustani/` - five studies in Yaman, alap, teental, and ornament
- `book/javanese/` - three studies in layered colotomic structure
- `book/balinese/` - three studies in polos/sangsih interlocking
- `book/son-clave/` - four studies in clave orientation and ensemble roles
- `book/ottoman-aksak/` - four studies in asymmetric usul grouping
- `book/maqam-rast/` - four studies in Rast intonation, phrase poles, and sayr
- `book/fugue/` - four stages from subject and answer to a complete
  built-in-synth fugue, including a MIDI-effects gallery

## `small/` - one feature per file

### `small/directives/` - composition-level `@`-prefixed metadata

- `bpm_key_meter.neu` - the minimal four-line composition: `@bpm`, `@key`, one bus, one voice
- `directives_metadata.neu` - every metadata directive (`@title`, `@composer`, `@album`, `@scale`, `@root`, `@swing`, `@ppq`, `@bars`)
- `hooks_demo.neu` - lifecycle hooks (`@on_load`, `@on_save`, `@on_export`, `@on_compile`)
- `click_count_in.neu` - `@click on ...` and `@count-in N bars`
- `midi_clock.neu` - `@midi-clock master/slave` and clock-tuning settings
- `tempo_ramp.neu` - `@tempo from .. to .. over .. bars curve '...'` and `tempo at bar N ramp to ...`
- `tuning.neu` - named tuning selection and concert-pitch reference

### `small/bus/` - bus declarations and device profiles

- `bus_synth.neu` - `bus NAME : synth 'preset'`
- `bus_projection.neu` - `bus NAME = <expr>` projection form
- `bus_attrs.neu` - `bus NAME @ ch=10 : ...` attribute block
- `bus_midi.neu` - `: midi 'Port Name'` target
- `bus_audio_target.neu` - raw PCM-audio sink target
- `bus_osc_target.neu` - `: osc '/addr'` target
- `bus_cv_target.neu` - `: cv <pin>` target
- `bus_device_target.neu` - `device ... { ... }` + `bus ... : device 'profile'`
- `bus_vst3_clap.neu` - `: vst3 '/path' plugin '...'` and `: clap '/path' plugin '...'`
- `device_decl.neu` - standalone `device NAME = profile { ... }` declarations

### `small/voices/` - voice declarations and pattern atoms

- `voice_simple.neu` - minimal `voice NAME on BUS = <expr>`
- `pitch_atoms.neu` - scientific-pitch atoms inside mini-strings

### `small/sections/` - arrangement and session views

- `section_bars.neu` - multi-section `bars N..M` arrangement
- `section_cycles.neu` - `cycles N..M` ranges for cycle-counted traditions
- `section_free.neu` - `free` sections without a fixed range
- `section_modifiers.neu` - `strategy`, `scene`, `intensity` modifiers
- `section_theory_override.neu` - per-section `theory <axis> : <value>` override
- `section_and_loops.neu` - mixing arrangement sections with session loops
- `loops_session.neu` - session-view `loop 'X' voices ...`

### `small/transforms/` - groove transforms and cross-tradition bridges

- `transform_short_in.neu` - short-form `transform NAME = __in__ |> ...`
- `transform_long_bridge.neu` - long-form `transform NAME : src -> tgt where ... complement ...`
- `transform_pipeline.neu` - layered transform pipeline over a tradition import

### `small/routing/` - groups, sends, surfaces, MIDI input

- `send_decl_route.neu` - `send NAME : <chain>` return + `send src -> ret amount=...`
- `group_vca_submix.neu` - VCA `group { ... }` and `submix` form
- `mapping_surface.neu` - `surface` declaration plus `mapping :=` with binding and event rules
- `midi_input_route.neu` - `input NAME : midi '...'` and `route` to bus / param / command / scene / launch

### `small/theory/` - theory axis inhabitations and imports

- `theory_decl.neu` - `theory pitch : ...`, `theory rhythm : ...`
- `imports_demo.neu` - `import '../../modules/genres/...'` with optional `as` alias; the referenced modules live under `examples/modules/`

## `modules/` - importable declarations

- `modules/genres/dub.neu` - reusable dub genre declarations
- `modules/genres/techno.neu` - reusable techno genre declarations
- `modules/tradition/carnatic.neu` - reusable Carnatic tradition declarations

### `small/mod-and-automation/` - modulation sources and parameter automation

- `mod_sources.neu` - the four canonical sources: `lfo`, `env`, `env.follow`, `cc`
- `automate_expr.neu` - `automate :ramp from .. to .. over .. bars`
- `arc_curve.neu` - `arc [..] curve :ease`

### `small/expressions/` - expression-language forms

- `let_in_expr.neu` - `let NAME = .. in ..`
- `if_expr.neu` - `if .. then .. else ..`
- `match_expr.neu` - `match .. with` indented patterns
- `do_block.neu` - `do` block with let / yield
- `binops_demo.neu` - arithmetic, comparison, equality, logical operators
- `tuples_lists.neu` - `(a, b, c)` and `[a, b, c]`
- `units_suffix.neu` - number literals with unit suffixes (`120bpm`, `2.5s`, `440hz`)
- `stack_parallel.neu` - `||` parallel stacking of expressions
- `weighted_choice.neu` - `weighted_choice [...]` stochastic pick
- `loop_cycle_exprs.neu` - `loop forever <e>` and `cycle <e>`
- `quote_into.neu` - `quote name.ref into <transform>`
- `at_selector.neu` - `<expr> at <zoom-selector>` region constraint

### `small/effects/` - algebraic effects and improv kernels

- `effects_branch_commit.neu` - `perform`, `branch :tag`, `commit :tag`
- `improv_kernel.neu` - `improv kernel KIND on V1, V2 where state ... handler ...`

### `small/structure/` - declarations that introduce new names or scopes

- `record_decl.neu` - `record NAME where` field block
- `module_decl.neu` - `module NAME(...) extends ... exports ... where ...`
- `macro_decl.neu` - short macro and macro-with-controls forms
- `constraint_decl.neu` - `constraint NAME(params) = <body>`
- `cue_demo.neu` - `cue 'name' = <trigger>` + `on cue 'name' : <body>`
- `scene_decl.neu` - `scene 'name' = mute/unmute/set` actions
- `zoom_block.neu` - `zoom <selector> where` scoped block
- `album_decl.neu` - `album NAME = <expr>`

### `small/drums/` - drum-kit recipe demos

Drum-machine and acoustic-kit recipe coverage. One file per
lineage; each is a small parseable composition that targets the
voices the corresponding drum recipe exposes.

- `drums_808.neu` - TR-808 lineage (bridged-T resonators + 6-osc FM)
- `drums_909.neu` - TR-909 lineage
- `drums_acoustic.neu` - sampled acoustic kit
- `drums_african.neu` - djembe / dundun / shekere family
- `drums_asian.neu` - taiko / gong / temple-block family
- `drums_tabla_doumbek.neu` - tabla and doumbek
- `drums_latin.neu` - conga / bongo / timbales family
- `drums_genre_modern.neu` - modern genre presets
- `drums_tuned.neu` - tuned-percussion variant
- `drums_vintage.neu` - vintage-lineage presets
- `drums_pair_test.neu` - two-voice pair sanity check
- `drums_solo_test.neu` - solo-voice sanity check
- `drums_per_voice_mods.neu` - per-voice `param` mod coverage

## `compositions/` - full worked pieces

- `microhouse_d_dorian.neu` - 128-bar microhouse piece in D Dorian, with
  package-owned structural harmony and independently realized pad, air, and
  stab roles
- `night_axis/` - the multi-movement Night Axis composition and exported MIDI

## `integrations/` - machine-specific hosts and devices

- `integrations/pure-data/neume-vanilla.pd` - editable Pure Data vanilla
  `0.56-5` patch driven by Neume's existing OSC event output
- `integrations/pure-data/score.neu` - checked bidirectional OSC reference
  score with exact endpoint identities and explicit loss reporting
- `integrations/pure-data/mapping.json` - deterministic version, port,
  identity, lifecycle, and unsupported-capability contract
- `integrations/supercollider/score.neu` - four-voice checked reference with
  three existing OSC event buses and one built-in Neume synth
- `integrations/supercollider/adapter/neume-supercollider.scd` - readable
  SuperCollider `3.14.1` start and attach support with explicit synth and node
  mappings
- `integrations/supercollider/adapter/profile.json` - locked release, network,
  tuning, gesture, latency, lifecycle, and loss contract
- `integrations/supercollider/project.neume-spec.toml` - existing project-owner
  configuration for the exact score and adapter directory
- `integrations/vst3/prophet5-fugue/score.neu` - the fugue material routed
  through three Arturia Prophet-5 V instances
- `integrations/vst3/prophet5-fugue/parameters.txt` - captured Prophet-5 V
  parameter map used while building the routing study

## `smoke/`

- `full_surface.neu` - intentionally exercises the broadest cross-section of the DSL surface in one file; used as a parser/lowerer smoke test.

## `golden/`

Renderer golden masters: each `.neu` is paired with a `.wav` produced by the
audio backend, kept in lockstep so regressions in the rendering pipeline
produce a binary diff.

- `click_only.neu`
- `multi_voice_arrangement.neu`
- `synth_groups.neu`
- `synth_simple.neu`
- `synth_with_send.neu`
- `tempo_ramp.neu`
