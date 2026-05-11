# neume

A composable composition and live-performance environment. The
repo is a Rust workspace; the binary entry points are `neume` (CLI)
and `neume-tui` (terminal interface).

This book uses the [Diátaxis](https://diataxis.fr) layout:
tutorials for learning, how-to guides for tasks, reference for
look-up, explanation for understanding.

## Quickstart

```bash
git clone <repo>
cd neume-rust
cargo build -p neume-cli --release
./target/release/neume play examples/dsl/fugue_a_minor.neu
```

For a step-by-step walkthrough see
[Tutorials > First sound](tutorials/02-first-sound.md).

## Scope

- A textual DSL (`.neu`) with `let`, sequential / parallel
  composition operators, lens application, multi-bar mini-notation
  literals, and bus declarations that route to MIDI, OSC, CV,
  device profiles, or the built-in synth.
- A real-time runtime (`neume-rt`) built on cpal, midir, and
  rosc. Lock-free transport, sub-block-accurate scheduler,
  optional Ableton Link sync, CLAP / VST3 plugin discovery.
- A polyphonic, multi-timbral built-in synth (`neume-synth`):
  24 tonal voices + 12 drum voices, 13 presets, GM drum kit,
  global reverb and master limiter.
- A live-performance runtime (`neume-live`): sessions, tracks,
  scenes, launcher with bar-quantised launches and looping,
  mixer math, effect chains.
- File-format export (`neume-output`): Standard MIDI File,
  LilyPond, MusicXML, Reaper RPP.
- Genre and recipe libraries (`neume-genres`, `neume-features`)
  with pushout composition.

The runtime crates ship with what is described in
[Reference > Runtime](reference/runtime.md) and
[Reference > Live runtime](reference/live-runtime.md). The DSL
exposes a full surface (modules, improv kernels, theory
declarations, macros, constraints, automation, LFO modulation,
cue triggers, long-form lenses) whose denotational semantics is
documented in the
[denotational semantics chapter](explanation/semantics/00-overview.md);
every surface form is evaluated by the schedule layer or the live
runtime today, with a handful of axes (e.g. CLAP/VST3 audio
hosting, lazy stream semantics) tracked in the
[Implementation status](explanation/implementation-status.md) page.

## Layout

The crates and their responsibilities are in
[Explanation > Architecture](explanation/architecture.md). The
end-to-end dataflow (`.neu` source -> AST -> `Schedule` ->
`Session` -> audio thread) is on that same page.
