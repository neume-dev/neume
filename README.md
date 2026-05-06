# neume

Composable composition and live-performance environment, expressed as a panproto-native Rust workspace with Python bindings.

This repository is the in-progress Rust rewrite of [neume](https://github.com/aaronstevenwhite/neume). See `notes/rust-rewrite-plan.md` for the full plan, and `book/` for the design and reference docs (mdBook).

## Layout

- `crates/neume-core` algebraic spine: events, patterns, voices, sections.
- `crates/neume-theory` the nine UPT axis sub-theories and their colimit.
- `crates/neume-genres` recipe data and genre composition.
- `crates/neume-grammar` tree-sitter-neu source plus a `build.rs` that compiles it.
- `crates/neume-dsl` parser, walker, unparser for `.neu`.
- `crates/neume-bridges` hand-rolled foreign-DSL bridges.
- `crates/neume-improv` algebraic-effects kernel runtime.
- `crates/neume-lens` profunctor optics on top of `panproto-lens`.
- `crates/neume-vcs` thin facade over `panproto-vcs`.
- `crates/neume-rt` real-time scheduler.
- `crates/neume-live` clock, scheduler, controllers, scenes.
- `crates/neume-devices` device profiles and capability projection.
- `crates/neume-output` MIDI / MusicXML / LilyPond / ALS / RPP writers.
- `crates/neume-ableton` Link plus AbletonOSC plus LOM facade.
- `crates/neume-max` Max OSC plus pattrstorage codegen.
- `crates/neume-cli` the `neume` command line.
- `crates/neume-py` the single PyO3 binding crate (the published `neume` PyPI wheel).

## Status

Bootstrap. Workspace skeleton plus first crates landing.
