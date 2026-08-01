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
- Explicit profile-owned physical maps for named tracks, submix groups, sends,
  master, and input capture routes, resolved against existing mixer owners.
- Application-polled audio-fault coordination that stops and silences on
  failure, classifies exact reappearance or changed configuration, and returns
  a complete state-preservation and gap report after recovery.

Performance recording uses the same bounded command word for transport and
live changes. The runtime records accepted and rejected source revisions,
sparse or full-reload classification, queue and coalescing decisions, the
actual audio-boundary commit revision, full-reload transfer reports, and edge
adapter lifecycle. Sparse evidence retains the prepared cut or crossfade
steps, while full reload evidence retains the exact prepared session and tempo
projection. Audio callbacks publish only fixed-size atomic receipts. Session
serialization and log growth remain on the control side.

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

The runtime exposes recovery decisions but does not choose application policy.
The CLI and TUI automatically reopen only the same persistent device identity
with the exact retained configuration. Explicit same-shape approval remains a
separate application action. Device discovery and stream rebuilding stay on
the control thread.

## Documentation

See [Arrangement versus session](../../book/src/explanation/arrangement-vs-session.md)
and [Save and load a project](../../book/src/how-to/save-load-project.md).
The [offline stem reference](../../book/src/reference/offline-stems.md) defines
every capture stage, the manifest, and the nonlinear recombination boundary.
The [OSC control input reference](../../book/src/reference/osc-control-input.md)
defines network authorization, type mapping, timetags, fixed limits, and
overload telemetry.
The [audio profile reference](../../book/src/reference/audio-profiles.md)
defines multichannel bus bindings, mono and stereo laws, polarity, and the
unchanged default output policy, plus the fault-recovery transaction.
