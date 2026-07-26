# neume

Composable composition and live-performance environment, expressed as a panproto-native Rust workspace.

See `book/` for the design and reference docs (mdBook).
See [CONTRIBUTING.md](CONTRIBUTING.md) before changing APIs, syntax, schemas,
or crate boundaries.

## Layout

- `crates/neume-core` algebraic spine: Event, Pattern, Voice, Section, Composition, Album.
- `crates/neume-structure` theory-neutral identities and structural music carriers for contexts, diagrams, regions, analyses, and derivations.
- `crates/neume-cat` categorical primitives: theories, Rust traits, and bounded law checkers for groups, categories, projections, admissible lifts, operads, functors, monads, and related algebras. Each certificate states its finite carrier boundary.
- `crates/neume-analysis` registered feature analyzers over patterns and structural analysis carriers.
- `crates/neume-constraint` reusable hard and soft multi-voice constraints.
- `crates/neume-solve` finite-domain solving and reusable constraint-search machinery.
- `crates/neume-stoch` reproducible stochastic carriers, kernels, and walks.
- `crates/neume-features` the nine UPT axis feature structs (pitch, rhythm, groove, motif, form, control, space, timbre, interaction) and the shared algebraic-domain primitives.
- `crates/neume-transform` typed structural transform terms, execution classes, lawful focus, and derivation traces.
- `crates/neume-realize` candidate generation, global path optimization, correspondences, realization evidence, and materialization plans.
- `crates/neume-package` certified external-package contracts and immutable registry snapshots.
- `crates/neume-tonal`, `crates/neume-serial`, `crates/neume-spectral`, `crates/neume-modal`, and `crates/neume-cyclic` opt-in structural packages with tradition-specific vocabulary, transformations, constraints, policies, and realizers.
- `crates/neume-ornament` tuning-aware ornament gestures and realization helpers.
- `crates/neume-grammar` tree-sitter grammar for the `.neu` DSL, packaged for direct use from Rust.
- `crates/neume-dsl` abstract syntax tree, tree-sitter walker, and canonical unparser for `.neu`.
- `crates/neume-foreign` foreign-DSL AST-to-AST bridges: Lilypond, ABC, SuperCollider, Csound, and Tidal-mini parsers, plus Panproto protolens descriptions and round-trip fixtures.
- `crates/neume-pattern-transform` pattern transforms (humanize, swing, fade, ghost, approach, accent, grace, phrase, groove, vinyl drift, dynamic shapes) over `neume-core`.
- `crates/neume-ext` fuel-metered WebAssembly component extensions for pattern transforms.
- `crates/neume-effect` Effect Theory, a free-monad-shaped `Term`, and handler composition for effectful evaluation.
- `crates/neume-rt` sample-accurate real-time runtime: transport, scheduler, audio / MIDI / OSC I/O.
- `crates/neume-synth` built-in polyphonic multi-timbral instrument: subtractive voices, FM ops, GM-style drum kit, and a preset library.
- `crates/neume-dsp` built-in audio effects: EQ, compressor, reverb, delay, saturator, limiter.
- `crates/neume-live` session-view live-performance runtime: tracks, scenes, clips, mixer, launch quantization.
- `crates/neume-devices` device profiles: identity, port roles, channel layout, CC tables, and capability projection.
- `crates/neume-bus` wiring-diagram-typed buses: typed ports, substitution-tree routing, and a bounded-law-checked colored-operad instance.
- `crates/neume-genres` genre and tradition recipe data: groove templates, bass cells, position patterns.
- `crates/neume-recipe` recipe resolution and bridges: a checked `project(lift(g)) = g` section and merge-homomorphism law. Morphism-level realization lifts live in `neume-cat`.
- `crates/neume-hierarchy` free labelled hierarchy over events: `FreeHierarchy<E>` recursive tree, catamorphic folds, and tested reductions.
- `crates/neume-olog` Spivak-style olog presentations as panproto Schemas with structural union over registered concepts.
- `crates/neume-history` composition revisions, branches, merges, and schema-element blame.
- `crates/neume-panproto` the central Panproto bridge for structural schemas, wire adapters, and law-checking models.
- `crates/neume-corpus` validated repertoire ingestion and pooled feature distributions.
- `crates/neume-steer` deterministic objective-guided exploration of transform chains.
- `crates/neume-output` file-format writers: MIDI, MusicXML, and RPP.
- `crates/neume-cli` the `neume` command line: authoring ergonomics, checking, inspection, playback, conversion, export, history, and project tools.
- `crates/neume-tui` terminal user interface: composition and improv modes.
- `crates/neume-py` Python bindings for composition, parsing, and analysis workflows.
- `crates/neume-book-tests` executable contracts for the mdBook's Rust and `.neu` examples.

## Status

Active development across 42 workspace crates spanning the algebraic core,
structural and categorical layers, tradition packages, foreign bridges,
real-time engine, and interfaces. Neume is prerelease: APIs, schemas, and
source syntax may change cleanly without compatibility layers.

Current architectural planning:

- [Generalized musical structure and tradition ergonomics](plans/generalized-musical-architecture.md)
- [Implementation backlog](plans/generalized-musical-architecture-backlog.md)
