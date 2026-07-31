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
- Type 1 multi-voice MIDI with a conductor track and one named track per
  voice.
- Typed continuous pitch realization for ordinary MIDI with explicit channel
  scope and Pitch Bend Sensitivity RPN setup.
- Type 0 MPE with independent member-channel allocation and validated bend
  ranges. The CLI's unfiltered multi-voice path combines every voice into
  this one expressive track.
- Stable evidence for every typed pitch gesture realization.
- MusicXML partwise output with one part per supplied voice and source-meter
  measure boundaries.
- Reaper `.rpp` project generation with one MIDI track per supplied voice.
- Explicit writer options and validated output errors.

## Use

The CLI passes either one selected scheduled voice or the complete ordered
voice set to the target-appropriate writer:

```sh
cargo run -p neume-cli -- export \
  -i examples/modal_dorian.neu \
  -o /tmp/modal.mid \
  -f midi
cargo test -p neume-output
```

## Boundaries

Lilypond emission is grammar-driven and therefore lives in `neume-foreign`.
The CLI Lilypond score export accepts one selected scheduled voice; the
separate foreign language view can represent several translatable voice
blocks. MusicXML intentionally omits dynamics, articulations, slurs, and
tempo. Reaper output intentionally omits device chains, automation, sends,
and explicit track routing.
Audio rendering lives in the runtime and synth crates.

## Documentation

See [Render to files](../../book/src/how-to/render-to-files.md),
[continuous pitch gestures](../../book/src/reference/pitch-gestures.md), and
the [file-format reference](../../book/src/reference/file-formats.md).
