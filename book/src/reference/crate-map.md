# Crate map

The neume workspace is twenty-two crates. The functional split is by *layer* (algebraic core / surface language / lenses and history / runtime / foreign and output / command surface), not by component. Each crate is a thin Cargo package; together they form a single conceptual library plus two binaries (`neume` and `neume-tui`).

For per-crate Rust API documentation, run `cargo doc --workspace --open` in the workspace root, or browse the source under [`crates/`](https://github.com/aaronstevenwhite/neume/tree/main/crates) on GitHub.

## Algebraic core

The data types that compose into music: events, patterns, voices, sections, compositions, plus the categorical algebras and registries that compose them.

| Crate | One-line role |
| --- | --- |
| [`neume-core`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-core) | Immutable `Event`, `Pattern<E>`, `Voice<E>`, `Section<E>`, `Composition<E>`, `Album<E>`, ticks / meter, plus the panproto Schema definitions for each and the migrations between them. |
| [`neume-cat`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-cat) | Categorical primitives presented twice: as a `panproto_gat::Theory` (axioms checked by `check_model`) and as a Rust trait (monomorphic surface for runtime carriers). Bundled instances (`Zn`, `Z12`, `NShruti<N>`, free abelian lattices, temporal media operad, wiring diagram operad, ...) are mathematical only. |
| [`neume-bus`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-bus) | Wiring-diagram-typed buses: `TypedBus` as an operad value, `PortKind` for typed ports, `TypedBusOperad` implementing `neume_cat::Operad`. |
| [`neume-effect`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-effect) | The unified `Effect` Theory with seven families (`sched`, `lens`, `bridge`, `schema`, `kernel`, `recipe`, `bus`), the free-monad `Term<R>`, and the `Handler` trait. |
| [`neume-features`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-features) | Per-axis `Features` structs (pitch / rhythm / groove / motif / form / control / space / timbre / interaction) carrying the parameters that recipes and genres bind to. |
| [`neume-recipe`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-recipe) | Recipes as a Grothendieck fibration over Genre; the `lift` / `project` / `pushout` operations as `panproto_gat::Theory` operations with check-model-verified axioms. |
| [`neume-genres`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-genres) | The genre registry: `Genre` data type, conflict policies, certified default-mediated pushout algebra, per-axis recipe lookup tables (`PITCH_RECIPES`, `RHYTHM_RECIPES`, ...). |
| [`neume-hierarchy`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-hierarchy) | The free hierarchy `FreeHierarchy<E>`, plus analytical reductions (GTTM time-span, GTTM prolongational, Schenkerian prolongation, Narmour implication-realisation, nested-cyclic). |
| [`neume-olog`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-olog) | Spivak ologs as panproto Schemas: union, slice, rename, intersect, reverse, transitive closure, DOT rendering. |

## Surface language

The `.neu` text-to-AST pipeline plus the AST.

| Crate | One-line role |
| --- | --- |
| [`neume-grammar`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-grammar) | The tree-sitter grammar for `.neu` files. Ships the `LANGUAGE` constant, the precompiled `parser.c`, and `highlights.scm`. The single `unsafe` block in the workspace lives here (the C FFI shim). |
| [`neume-dsl`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-dsl) | The DSL frontend: AST (`Program`, `Stmt`, `Expr`), tree-sitter walker, canonical unparser, schedule pass (`Program -> HashMap<voice_name, Pattern<MidiEvent>>`), the `Effect` handlers (`DslSchedHandler`, `DslLensHandler`, `DslBridgeHandler`, `DslKernelHandler`), constraint and lens-law checks, mini-notation parser, module merge, macro expansion. |

## Lenses and history

The lens registry and the panproto-vcs facade.

| Crate | One-line role |
| --- | --- |
| [`neume-lens`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-lens) | Every built-in lens (`humanize`, `swing`, `strip`, `fade_in`, `fade_out`, `velocity_arc`, `vinyl_drift`, `ghost`, `grace`, `accent`, `approach`, `phrase`, `noise`, `push_pull`, `color`, `density`, `glide`, ...) plus the runtime `LensRegistry` keyed on `LensArg` dispatch. |
| [`neume-history`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-history) | Facade over `panproto-vcs` for composition history: commit, branch, three-way schema merge, blame, bisect, merge-base, is-ancestor, schema-at, olog-of-revision. |

## Real-time runtime

The audio thread plus everything it needs to make sound.

| Crate | One-line role |
| --- | --- |
| [`neume-rt`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-rt) | Sample-accurate real-time runtime: transport, scheduler, audio in / out via cpal, MIDI in / out via midir, OSC out, Link sync, click track, clip player, CLAP + VST3 hosting + plugin discovery + plugin window management. |
| [`neume-synth`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-synth) | The built-in polyphonic multi-timbral synth: subtractive voices, 6-operator FM, sample player, wavetable, GM drum kit + Kick909 / Snare909 / 808 drum patches, plus the preset library. |
| [`neume-dsp`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-dsp) | Real-time-safe stereo audio effects: EQ8, compressor, FDN reverb, delay, saturator, limiter, bit-crush, coarse pitch, formant filter, LUFS meter, spectrum, automation, chain. |
| [`neume-live`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-live) | Session-view live runtime: tracks × scenes matrix, mixer, launch quantization, undo, project save / load, plugin host wiring, runtime command channel, MIDI clock master / slave. |
| [`neume-devices`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-devices) | External device profiles: USB identity, port roles, channel layouts, CC tables, capability projection, profile composition by pushout. |

## Foreign and output

Cross-language bridges and file-format writers.

| Crate | One-line role |
| --- | --- |
| [`neume-foreign`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign) | Foreign-DSL AST bridges: Lilypond, ABC, SuperCollider, Csound, Tidal Cycles (full + mini). Each is a `panproto_lens::Lens<NeumeAst, ForeignAst>`. Plus the per-language `view` (the source-text projection the TUI uses for language-view switching) and the per-voice byte-span extractor for playback highlighting. |
| [`neume-output`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-output) | File-format writers: Standard MIDI File (Type 0 and Type 1), MusicXML 4.0 partwise, Reaper RPP project, plus control-pattern emission for downstream tooling. Lilypond emission lives in `neume-foreign` because it goes through the panproto-parse pretty driver, not a string writer. |

## Command surface

The two binaries.

| Crate | One-line role |
| --- | --- |
| [`neume-cli`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-cli) | The `neume` command-line binary: `parse`, `unparse`, `export`, `play`, `meter`, `meta`, `save-project`, `load-project`, `diff-project`, `genres`, `recipes`, `lenses`, `plugin`, `midi`, `history`, `olog`, `gui`. |
| [`neume-tui`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-tui) | The `neume-tui` terminal user interface binary: composition mode + improv mode, source pane with playback highlighting, ex-style command registry, language-view picker, instrument / effect / preset pickers, scope / spectrum / LUFS / MIDI-monitor inspectors. |

## See also

- [Reference: CLI](./cli.md) for the CLI's full surface.
- [Reference: TUI](./tui.md) for the TUI's full surface.
- [Explanation: architecture](../explanation/architecture.md) for the dataflow across crates.
