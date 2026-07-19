# File formats

`neume export -i FILE -o PATH -f FORMAT` writes the program to one of four output formats. The writers live in [`crates/neume-output/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-output) and (for Lilypond) in [`crates/neume-foreign/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign).

## Standard MIDI File

```text
neume export -i FILE -o out.mid -f midi --track-name VOICE
```

Module: [`crates/neume-output/src/midi.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-output/src/midi.rs).

Writes a Type-0 Standard MIDI File (one merged track) by default. The MIDI events are the materialised `Pattern<MidiEvent>` of the named voice. Bus assignment encodes into the MIDI channel: drum bus (channel 10) gets channel 10 messages; other voices get their bus's pinned channel.

The MIDI clock division uses the program's `@ppq` directive (default 480). The tempo is a single tempo-meta-event at tick 0; for `@tempo`-automated programs, multiple tempo events are written at their respective tick positions.

Note-on and note-off pairs are emitted for every event. Velocity 0 is treated as note-off per convention.

## MusicXML 4.0

```text
neume export -i FILE -o out.xml -f musicxml
```

Module: [`crates/neume-output/src/musicxml.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-output/src/musicxml.rs).

Writes a `<score-partwise>` MusicXML 4.0 document. One `<part>` per voice. Measure boundaries follow the `@meter` time signature; pitch + duration are written as proper `<note>` elements with `<pitch>`, `<duration>`, and `<voice>` sub-elements.

The implementation has two entry points:

- `write_musicxml(pattern, opts)` — single-part document for one voice's pattern.
- `write_multi_voice_musicxml(voices, opts)` — multi-part document, one part per voice.

The CLI calls `write_multi_voice_musicxml` when the source has more than one voice and `--track-name` is unset.

`MusicXmlOptions` carries metadata (work title, composer name, software identifier).

## Lilypond

```text
neume export -i FILE -o out.ly -f lilypond
```

Module: [`crates/neume-foreign/src/views/lilypond_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/lilypond_view.rs) plus emission helpers in [`crates/neume-foreign/src/bridges/lilypond_emit.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/bridges/lilypond_emit.rs).

The export goes through the foreign-language Lilypond view: it builds a panproto-schema `SchemaBuilder` over the registered Lilypond grammar and runs it through the grammar's `pretty_with_protocol` driver. The output is real Lilypond source: `\version "2.24.0"`, optional `\tempo 4 = N`, one `\new Voice = "name__bus" { music }` block per voice.

Bus assignment encodes in the voice label with `__` as separator (parsed back on the reverse lens).

## Reaper RPP

```text
neume export -i FILE -o out.rpp -f rpp
```

Module: [`crates/neume-output/src/rpp.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-output/src/rpp.rs).

Writes a Reaper `.rpp` project file. One track per voice; each track holds a MIDI item with the voice's events. The track's name carries the voice name; the channel routing is set per voice.

Useful for handing the composition to a Reaper-using collaborator for final mix work or to load on a different system for live performance.

## 16-bit stereo WAV (offline render)

```text
neume play FILE --render-to out.wav --render-seconds 252
```

Not via `neume export`; the `play` subcommand handles the offline render path. The runtime runs in tight-loop mode at 48 kHz with a 512-frame block size and writes a 16-bit stereo WAV using [`hound`](https://crates.io/crates/hound).

Useful for streaming-delivery masters (the WAV is what you'd feed to `neume meter --master` for LUFS check, then to a streaming-platform ingestion).

## Control patterns (JSON)

```text
neume export -i pattern.json -o out.mid -f midi
```

The `export` subcommand also accepts JSON-shaped `Pattern<MidiEvent>` on stdin or as a file. This is useful when you build a pattern programmatically (in Rust, Python via FFI, etc.) and want to render it without going through the `.neu` source.

Module: [`crates/neume-output/src/control.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-output/src/control.rs) for the related control-pattern serialisation used by foreign-view bridges.

## Format compatibility matrix

| Feature | MIDI | MusicXML | Lilypond | Reaper RPP |
| --- | --- | --- | --- | --- |
| Pitched notes | yes | yes | yes | yes |
| Drum notes | yes (ch 10) | as percussion staff | as `c,` line on drum staff | yes |
| Velocity | yes | as `<dynamics>` | as `\f` `\mf` etc. | yes |
| Tempo | yes (meta) | as `<sound tempo="..."/>` | as `\tempo 4 = N` | yes |
| Tempo automation | yes (multiple meta events) | as multiple sound tempos | as multiple `\tempo` | yes |
| Articulations | velocity / channel proxy | yes (`<staccato/>` etc.) | yes (`\staccato` etc.) | velocity proxy |
| Bus / channel | MIDI channel | part assignment | voice label suffix | track |
| Lens chains | lost | lost | as `\neumeExpression` sentinel | lost |
| Sections | track markers | rehearsal mark elements | named `\score { }` blocks | regions |
| Sends / FX | lost | lost | lost | as track sends + JS effects |

The format with the highest information density is Reaper RPP; the one with the highest cross-DAW portability is MIDI; the one with the best human readability is Lilypond.

## See also

- [Reference: CLI](./cli.md)
- [Reference: foreign-language bridges](./foreign-languages.md)
- [How-to: render to MIDI / MusicXML / Reaper RPP / Lilypond](../how-to/render-to-files.md)
- Implementation: [`crates/neume-output/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-output).
