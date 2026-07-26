# neume-output

`neume-output` writes materialized Neume patterns to standard interchange and
production formats.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to export Standard MIDI Files, MPE MIDI, MusicXML 4.0, Reaper
projects, and downstream control-pattern data.

## Highlights

- Type 0 and Type 1 Standard MIDI File writers.
- Typed continuous pitch realization for ordinary MIDI with explicit channel
  scope and Pitch Bend Sensitivity RPN setup.
- Independent MPE member-channel allocation with validated bend ranges.
- Stable evidence for every typed pitch gesture realization.
- MusicXML partwise output.
- Reaper `.rpp` project generation.
- Explicit writer options and validated output errors.

## Use

The CLI selects one scheduled voice and invokes the appropriate writer:

```sh
cargo run -p neume-cli -- export \
  -i examples/modal_dorian.neu \
  -o /tmp/modal.mid \
  -f midi
cargo test -p neume-output
```

## Boundaries

Lilypond emission is grammar-driven and therefore lives in `neume-foreign`.
Audio rendering lives in the runtime and synth crates.

## Documentation

See [Render to files](../../book/src/how-to/render-to-files.md),
[continuous pitch gestures](../../book/src/reference/pitch-gestures.md), and
the [file-format reference](../../book/src/reference/file-formats.md).
