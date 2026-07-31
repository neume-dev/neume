# Render to MIDI / MusicXML / Reaper RPP / Lilypond

```text
neume export -i FILE.neu -o OUT.PATH -f FORMAT [--track-name VOICE] [--bpm N] [--ppq N]
```

`FORMAT` is one of `midi`, `mpe`, `lilypond`, `musicxml`, `rpp`.

## MIDI

```text
neume export -i microhouse.neu -o /tmp/microhouse.mid -f midi
neume export -i microhouse.neu -o /tmp/kick.mid       -f midi --track-name kick
```

For a multi-voice source, the first command writes a Type 1 Standard MIDI File
with a conductor track and one track per voice. `--track-name` restricts the
export to one voice and writes the single-track Type 0 form. The MIDI output
includes the source meter, cycle markers, and a tempo-meta staircase when the
composition has a tempo timeline.

## MPE

```text
neume export -i microhouse.neu -o /tmp/microhouse-mpe.mid -f mpe
neume export -i microhouse.neu -o /tmp/pad-mpe.mid -f mpe --track-name pad
```

Without a filter, Neume combines all scheduled notes and controls into one
Type 0 MPE track. Overlapping notes receive exclusive member channels and
channel-local pitch bends under the active tuning. Use `--track-name` when
you need one source voice rather than the combined MPE performance.

## MusicXML

```text
neume export -i microhouse.neu -o /tmp/microhouse.xml -f musicxml
```

Writes a partwise MusicXML 4.0 document with one `<part>` per voice. Measure
boundaries and the initial time signature follow `@meter`. Notes, rests,
durations, and simultaneous chord groups are retained. Velocity, dynamics,
articulations, slurs, tempo, and later meter changes are not emitted. The CLI
reads work-title metadata from the source; there are no `--title` or
`--composer` export flags.

## Lilypond

```text
neume export -i microhouse.neu -o /tmp/microhouse-pad.ly -f lilypond --track-name pad
```

The score-export command writes one selected scheduled pattern as a Lilypond
expression block with pitches, rests, and durations. A multi-voice source
requires `--track-name`; tempo, metadata, bus labels, and other voices are not
included.

This differs from the program-level Lilypond language view
([`crates/neume-foreign/src/views/lilypond_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/lilypond_view.rs)).
`neume convert --from neume --to lilypond` can emit a translatable program as
several encoded `\new Voice` blocks with a version preamble and optional
tempo. Use `convert` for a multi-voice language projection and `export` for a
single scheduled score pattern.

Pipe to `lilypond` to render a PDF:

```text
neume export -i microhouse.neu -o /tmp/microhouse-pad.ly -f lilypond --track-name pad
lilypond /tmp/microhouse-pad.ly
```

## Reaper RPP

```text
neume export -i microhouse.neu -o /tmp/microhouse.rpp -f rpp
```

Writes a Reaper project file with one track per voice. Each track holds a MIDI item with the voice's events. Open in Reaper for mix work.

## Render to WAV

The audio render goes through `neume play`, not `neume export`:

```text
neume play microhouse.neu --output /tmp/microhouse.wav --seconds 252
```

The 16-bit stereo 48 kHz WAV is the offline render of the full live runtime: synth voices, plugin chains, FX sends, mixer, master limiter. Useful for streaming masters or LUFS analysis (`neume meter --master /tmp/microhouse.wav`).

## Programmatic API

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:render_to_midi}}
```

## See also

- [Reference: file formats](../reference/file-formats.md)
- [Reference: CLI (`export`)](../reference/cli.md)
- [Reference: foreign-language bridges](../reference/foreign-languages.md) for the Lilypond view's lens model.
