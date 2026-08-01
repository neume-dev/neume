# neume-live

`neume-live` provides Neume's session-view playback, mixer, project, and
performance runtime.

> **Status:** Neume is prerelease. Public APIs and project formats may change
> without compatibility layers.

## Purpose

Use this crate to turn a scheduled composition into tracks, scenes, clips,
groups, sends, mixer state, launch commands, and deterministic performance
logs.

## Highlights

- Track-by-scene clip matrix and launch quantization.
- Mixer, groups, submixes, sends, automation, and undo.
- Runtime command channel over `neume-rt`.
- Project snapshots with bounded identity-checked CLAP and VST3 native state,
  plus recorded performance replay.
- Bounded OSC control input over the owner-backed endpoint namespace.
- Offline and live rendering through built-in or hosted instruments.
- Sample-aligned offline stem taps from exact mixer stages, captured during
  the existing master traversal.

## Use

Most users enter through the CLI or TUI:

```sh
cargo run -p neume-cli -- play examples/modal_dorian.neu --audio-profile /path/to/studio.toml
cargo run -p neume-cli -- play examples/golden/synth_groups.neu \
  --output renders/master.wav --stems renders/stems
cargo test -p neume-live
```

## Boundaries

This crate owns mutable session state, not source parsing or abstract musical
models. It receives validated programs and materialized plans.

## Documentation

See [Arrangement versus session](../../book/src/explanation/arrangement-vs-session.md)
and [Save and load a project](../../book/src/how-to/save-load-project.md).
The [offline stem reference](../../book/src/reference/offline-stems.md) defines
every capture stage, the manifest, and the nonlinear recombination boundary.
The [OSC control input reference](../../book/src/reference/osc-control-input.md)
defines network authorization, type mapping, timetags, fixed limits, and
overload telemetry.
