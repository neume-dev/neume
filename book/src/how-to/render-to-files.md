# Render to MIDI / MusicXML / Reaper RPP / Lilypond

Start with a piece you can already schedule. I'll use the book's
microhouse example because its voices make it easy to see what
each writer carries. In the checkout, copy it to `microhouse.neu`
or substitute your own source path in the commands below.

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
neume export -i microhouse.neu -o /tmp/pad-mpe.mid -f mpe --track-name pad
```

Overlapping notes receive exclusive member channels and channel-local
pitch bends under the active tuning. Without a voice selector, Neume
combines all scheduled notes and controls into one Type 0 MPE track.
A dense passage can exhaust the member channels. The full microhouse
arrangement reaches that limit, so we'll export just its pad line.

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
lilypond -o /tmp/microhouse-pad /tmp/microhouse-pad.ly
```

The export writes an expression block for one selected pattern.
Notes and rests use supported reciprocal durations and overlapping
events are written in event order. A multi-voice source requires
`--track-name` for this path. The command above was exercised with
LilyPond 2.24.4 on macOS.

When you want a complete score with separate voices or simultaneous
notation, use the semantic score conversion. Save this small finite
example as `route_score.neu`.

```neume
@bpm 120
voice lead on synth = "c4 e4 g4 b4"
```

```console
neume convert --from neume --to lilypond --capability score route_score.neu --output route_score.ly
lilypond route_score.ly
```

The score adapter applies its target loss policy as it translates the
document. See the [score route](../reference/foreign-languages.md#score-route)
for the supported forms.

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
