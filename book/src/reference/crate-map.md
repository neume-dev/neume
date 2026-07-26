# Crate map

The neume workspace currently contains 37 crates. The functional split is by
layer rather than by musical tradition. This page describes the tree as it
exists during the prerelease architecture migration; the target boundaries are
listed separately below so temporary crates are not mistaken for permanent
public APIs.

For per-crate Rust API documentation, run `cargo doc --workspace --open` in the workspace root, or browse the source under [`crates/`](https://github.com/aaronstevenwhite/neume/tree/main/crates) on GitHub.

## Algebraic core

The data types that compose into music: events, patterns, voices, sections, compositions, plus the categorical algebras and registries that compose them.

| Crate | One-line role |
| --- | --- |
| [`neume-core`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-core) | Immutable `Event`, `Pattern<E>`, `Voice<E>`, `Section<E>`, `Composition<E>`, `Album<E>`, ticks / meter, plus the panproto Schema definitions for each and the migrations between them. |
| [`neume-structure`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-structure) | Theory-indexed structural IDs, explicit musical contexts, diagrams, regions, analyses, and derivation carriers. |
| [`neume-cat`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-cat) | Pure categorical traits and bounded checkers, including ordinary categories, exact weighted paths, generalized correspondences, projection functors, and explicit admissible/cocartesian realization lifts. Older direct Panproto theory adapters are migration sources moving to `neume-panproto`. |
| [`neume-analysis`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-analysis) | Registered feature analyzers over materialized patterns; carrier types are moving to `neume-structure`. |
| [`neume-constraint`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-constraint) | Existing multi-voice constraint rules being adapted into the generalized realization layer. |
| [`neume-solve`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-solve) | Existing finite-domain solver whose reusable search machinery is moving behind realization APIs. |
| [`neume-stoch`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-stoch) | Reproducible stochastic carriers, kernels, and walks. |
| [`neume-bus`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-bus) | Wiring-diagram-typed substitution trees and `PortKind` validation. `TypedBusOperad` implements the checked `ColoredOperad` interface with identities and profiles for every port kind. |
| [`neume-effect`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-effect) | The unified Effect Theory with nine families, a free-monad-shaped `Term<R>`, and handler composition. |
| [`neume-features`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-features) | Per-axis `Features` structs (pitch / rhythm / groove / motif / form / control / space / timbre / interaction) carrying the parameters that recipes and genres bind to. |
| [`neume-recipe`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-recipe) | Recipe resolution and bridges with checked section and merge-homomorphism equations; morphism-level lifts live in `neume-cat`. |
| [`neume-genres`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-genres) | The genre registry: `Genre` data type, conflict policies, bounded-law-checked default-mediated merge, and per-axis recipe lookup tables (`PITCH_RECIPES`, `RHYTHM_RECIPES`, ...). |
| [`neume-transform`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-transform) | Qualified transform sorts, conservative execution classes, validated free typed terms, and immutable trace declarations. |
| [`neume-realize`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-realize) | Hard and soft realization policy, requests, rejection evidence, correspondences, derivations, assignments, and validated results; candidate generation and optimization remain pending. |
| [`neume-harmony`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-harmony) | Existing chordal objects and progression grammars being split between generalized structure and tonal packages. |
| [`neume-hierarchy`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-hierarchy) | The free hierarchy `FreeHierarchy<E>`, plus analytical reductions (GTTM time-span, GTTM prolongational, Schenkerian prolongation, Narmour implication-realisation, nested-cyclic). |
| [`neume-ornament`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-ornament) | Tuning-aware ornament gestures being split between generic transforms and package vocabulary. |
| [`neume-olog`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-olog) | Spivak ologs as Panproto schemas: generalized architecture projection and named paths, union, slice, rename, intersect, reverse, transitive closure, and DOT rendering. |
| [`neume-panproto`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-panproto) | Central structural-schema and strict identity-preserving wire boundary into Panproto; current codecs cover identities, contexts, diagrams, regions, analyses, typed transforms, and realization evidence. |

## Surface language

The `.neu` text-to-AST pipeline plus the AST.

| Crate | One-line role |
| --- | --- |
| [`neume-grammar`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-grammar) | The tree-sitter grammar for `.neu` files. Ships the `LANGUAGE` constant, the precompiled `parser.c`, and `highlights.scm`. The single `unsafe` block in the workspace lives here (the C FFI shim). |
| [`neume-dsl`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-dsl) | The DSL frontend: AST (`Program`, `Stmt`, `Expr`), tree-sitter walker, canonical unparser, schedule pass (`Program -> HashMap<voice_name, Pattern<MidiEvent>>`), effect handlers (`DslSchedHandler`, `DslTransformHandler`, `DslBridgeHandler`, `DslKernelHandler`), constraint and transform-declaration checks, mini-notation parser, module merge, macro expansion. |

## Pattern transforms and history

The one-way pattern-transform registry and the panproto-vcs facade.

| Crate | One-line role |
| --- | --- |
| [`neume-pattern-transform`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-pattern-transform) | Every built-in one-way pattern transform (`humanize`, `swing`, `strip`, `fade_in`, `fade_out`, `velocity_arc`, `vinyl_drift`, `ghost`, `grace`, `accent`, `approach`, `phrase`, `noise`, `push_pull`, `color`, `density`, `glide`, ...) plus the runtime `PatternTransformRegistry` keyed on typed `PatternTransformArg` dispatch. |
| [`neume-ext`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-ext) | Fuel-metered WebAssembly component extensions for pattern transforms. |
| [`neume-history`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-history) | Facade over `panproto-vcs` for composition history: commit, branch, three-way schema merge, blame, bisect, merge-base, is-ancestor, schema-at, olog-of-revision. |

## Real-time runtime

The audio thread plus everything it needs to make sound.

| Crate | One-line role |
| --- | --- |
| [`neume-rt`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-rt) | Sample-accurate real-time runtime: transport, scheduler, audio in / out via cpal, MIDI in / out via midir, OSC out, Link sync, click track, clip player, CLAP + VST3 hosting + plugin discovery + plugin window management. |
| [`neume-synth`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-synth) | The built-in polyphonic multi-timbral synth: subtractive voices, 6-operator FM, sample player, wavetable, GM drum kit + Kick909 / Snare909 / 808 drum patches, plus the preset library. |
| [`neume-dsp`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-dsp) | Real-time-safe stereo audio effects: EQ8, compressor, FDN reverb, delay, saturator, limiter, bit-crush, coarse pitch, formant filter, LUFS meter, spectrum, automation, chain. |
| [`neume-live`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-live) | Session-view live runtime: tracks × scenes matrix, mixer, launch quantization, undo, project save / load, plugin host wiring, runtime command channel, MIDI clock master / slave. |
| [`neume-devices`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-devices) | External device profiles: USB identity, port roles, channel layouts, CC tables, capability projection, and default-mediated profile merge. |

## Foreign and output

Cross-language bridges and file-format writers.

| Crate | One-line role |
| --- | --- |
| [`neume-foreign`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign) | Foreign-DSL AST bridges: Lilypond, ABC, SuperCollider, Csound, Tidal Cycles (full + mini). Each is a `panproto_lens::Lens<NeumeAst, ForeignAst>`. Plus the per-language `view` (the source-text projection the TUI uses for language-view switching) and the per-voice byte-span extractor for playback highlighting. |
| [`neume-output`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-output) | File-format writers: Standard MIDI File (Type 0 and Type 1), MusicXML 4.0 partwise, Reaper RPP project, plus control-pattern emission for downstream tooling. Lilypond emission lives in `neume-foreign` because it goes through the panproto-parse pretty driver, not a string writer. |
| [`neume-corpus`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-corpus) | Validated repertoire ingestion and pooled feature distributions. |
| [`neume-steer`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-steer) | Deterministic objective-guided exploration of transform chains. |

## Command surface

The two binaries.

| Crate | One-line role |
| --- | --- |
| [`neume-cli`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-cli) | The `neume` command-line binary: `parse`, `unparse`, `export`, `play`, `meter`, `meta`, `save-project`, `load-project`, `diff-project`, `genres`, `recipes`, `transforms`, `plugin`, `midi`, `history`, `olog`, `gui`. |
| [`neume-tui`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-tui) | The `neume-tui` terminal user interface binary: composition mode + improv mode, source pane with playback highlighting, ex-style command registry, language-view picker, instrument / effect / preset pickers, scope / spectrum / LUFS / MIDI-monitor inspectors. |
| [`neume-py`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-py) | Python bindings for composition, parsing, and analysis workflows. |

## Documentation support

| Crate | One-line role |
| --- | --- |
| `neume-book-tests` | Compiles and runs the Rust API snippets included by the mdBook's how-to and reference chapters. |

## Target semantic boundaries

Because the project is unreleased, the current crate list is not a
compatibility contract. The clean target replaces overlapping historical
boundaries rather than wrapping them:

| Target crate | Owns |
| --- | --- |
| `neume-core` | Representation-independent events, time, patterns, execution primitives, and stable semantic IDs. |
| `neume-structure` | Theory-indexed diagrams, contexts, regions, analyses, correspondences, and structural provenance. |
| `neume-cat` | Panproto-independent categorical traits, declarations, and finite law utilities. |
| `neume-transform` | Typed transform terms, evaluation classes, lawful focus, handlers, and traces. |
| `neume-analysis` | Algorithms that produce structural analysis carriers. |
| `neume-realize` | Constraints, candidate generation, weighted search, correspondences, realization, and materialization. |
| `neume-package` | The external package contract and explicit registry. |
| `neume-packages` | Bundled tonal, serial, tuning, modal, cyclic, interlocking, and production packages. |
| `neume-dsl` | Parsing, resolution, type checking, expansion, formatting, and semantic compilation against an injected registry. |
| `neume-panproto` | Every semantic bridge into Panproto schemas, theories, models, migrations, and protocol values. |
| `neume-view` | Bidirectional structural and notation views. |
| `neume-output` | One-way concrete file exports. |

The old `neume-harmony`, `neume-genres`, `neume-recipe`, `neume-pattern-transform`,
`neume-effect`, `neume-constraint`, `neume-solve`, `neume-features`,
`neume-hierarchy`, `neume-ornament`, and `neume-foreign` public boundaries
are migration sources, not facades to preserve. Reusable abstractions move to
their target owners; obsolete duplicate APIs are then deleted.

## See also

- [Reference: CLI](./cli.md) for the CLI's full surface.
- [Reference: TUI](./tui.md) for the TUI's full surface.
- [Explanation: architecture](../explanation/architecture.md) for the dataflow across crates.
