# neume

Composable composition and live-performance environment, expressed as a panproto-native Rust workspace.

See `book/` for the design and reference docs (mdBook).
See [CONTRIBUTING.md](CONTRIBUTING.md) before changing APIs, syntax, schemas,
or crate boundaries.

## Layout

- `crates/neume-core` algebraic spine: Event, Pattern, Voice, Section, Composition, Album.
- `crates/neume-structure` theory-neutral identities and structural music carriers for contexts, diagrams, regions, analyses, and derivations.
- `crates/neume-cat` categorical primitives: Theories and Rust traits for Group, GroupAction, Gis, Lattice, CyclicTower, Operad, Functor, Applicative, Monad, Comonad, Coalgebra, and Colimit.
- `crates/neume-features` the nine UPT axis feature structs (pitch, rhythm, groove, motif, form, control, space, timbre, interaction) and the shared algebraic-domain primitives.
- `crates/neume-grammar` tree-sitter grammar for the `.neu` DSL, packaged for direct use from Rust.
- `crates/neume-dsl` abstract syntax tree, tree-sitter walker, and canonical unparser for `.neu`.
- `crates/neume-foreign` foreign-DSL AST-to-AST bridges: Lilypond, ABC, SuperCollider, Csound, and Tidal-mini parsers as panproto Lenses.
- `crates/neume-lens` pattern transforms (humanize, swing, fade, ghost, approach, accent, grace, phrase, groove, vinyl drift, dynamic shapes) over `neume-core`.
- `crates/neume-effect` Effect Theory, free-monad Term, and Handler trait for the unified DSL evaluator.
- `crates/neume-rt` sample-accurate real-time runtime: transport, scheduler, audio / MIDI / OSC I/O.
- `crates/neume-synth` built-in polyphonic multi-timbral instrument: subtractive voices, FM ops, GM-style drum kit, and a preset library.
- `crates/neume-dsp` built-in audio effects: EQ, compressor, reverb, delay, saturator, limiter.
- `crates/neume-live` session-view live-performance runtime: tracks, scenes, clips, mixer, launch quantization.
- `crates/neume-devices` device profiles: identity, port roles, channel layout, CC tables, and capability projection.
- `crates/neume-bus` wiring-diagram-typed buses: typed Port and TypedBus operad routing.
- `crates/neume-genres` genre and tradition recipe data: groove templates, bass cells, position patterns.
- `crates/neume-recipe` Grothendieck fibration over Genre: lift, project, and pushout with certified round-trip and colimit-preservation axioms.
- `crates/neume-hierarchy` free hierarchy over events: `FreeHierarchy<E>` recursive tree, catamorphic folds, reduction lenses.
- `crates/neume-olog` Spivak ologs as a panproto Schema coproduct over neume's registered concepts.
- `crates/neume-history` composition revisions, branches, merges, and schema-element blame.
- `crates/neume-panproto` the central Panproto bridge for structural schemas, wire adapters, and law-checking models.
- `crates/neume-output` file-format writers: MIDI, MusicXML, and RPP.
- `crates/neume-cli` the `neume` command line: parse, unparse, convert, and export.
- `crates/neume-tui` terminal user interface: composition and improv modes.

## Status

Active development across 34 workspace crates spanning the algebraic core, structural and categorical layers, foreign bridges, real-time engine, and interfaces.

Current architectural planning:

- [Generalized musical structure and tradition ergonomics](plans/generalized-musical-architecture.md)
- [Implementation backlog](plans/generalized-musical-architecture-backlog.md)
