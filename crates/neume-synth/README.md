# neume-synth

`neume-synth` is Neume's built-in polyphonic, multi-timbral instrument and
drum engine.

> **Status:** Neume is prerelease. Public APIs and presets may change without
> compatibility layers.

## Purpose

Use this crate for zero-setup audible output in tutorials, offline renders,
live sessions, and tests.

## Highlights

- Polyphonic subtractive synthesis.
- Six-operator FM, wavetable, and sample-playback voices.
- GM-style drum kit plus dedicated electronic drum patches.
- Per-channel patch selection and a curated preset library.
- Validated per-channel pitch-bend ranges for continuous gesture realization.
- Preallocated voices and real-time-safe rendering.

## Use

Render a composition without external plugins:

```sh
cargo run -p neume-cli -- play \
  examples/book/fugue/04-complete-fugue.neu \
  --output /tmp/fugue.wav --seconds 30
cargo test -p neume-synth
```

## Boundaries

The synth consumes materialized MIDI-shaped events. It does not interpret
abstract musical structure or own session routing.

## Documentation

See [Play with the built-in synth](../../book/src/how-to/play-with-builtin-synth.md),
[continuous pitch gestures](../../book/src/reference/pitch-gestures.md), and
the [preset reference](../../book/src/reference/synth-presets.md).
