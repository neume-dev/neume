# File formats

`neume export -i FILE -o PATH -f FORMAT` writes the program to one of four output formats. The writers live in [`crates/neume-output/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-output) and (for Lilypond) in [`crates/neume-foreign/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign).

## Standard MIDI File

```text
neume export -i FILE -o out.mid -f midi --track-name VOICE
```

Module: [`crates/neume-output/src/midi.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-output/src/midi.rs).

Writes a Type-0 Standard MIDI File (one merged track) by default. The MIDI events are the materialised `Pattern<MidiEvent>` of the named voice. Bus assignment encodes into the MIDI channel: drum bus (channel 10) gets channel 10 messages; other voices get their bus's pinned channel.

The MIDI clock division uses the program's `@ppq` directive (default 480). A single tempo meta event is written at tick 0 from the program's BPM; the writer does not emit tempo automation, so there is no per-point tempo ramp. A `TimeSignature` meta is written at tick 0 from the `@meter` directive (defaulting to 4/4), and when `@composer` or `@album` is present a `Copyright` meta carrying that text is written at tick 0. No section or marker meta events are written.

Note-on and note-off pairs are emitted for every event. Velocity 0 is treated as note-off per convention.

## MusicXML 4.0

```text
neume export -i FILE -o out.xml -f musicxml
```

Module: [`crates/neume-output/src/musicxml.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-output/src/musicxml.rs).

Writes a `<score-partwise>` MusicXML 4.0 document. One `<part>` per voice. Measure boundaries follow the `@meter` bar length; pitch and duration are written as `<note>` elements with `<pitch>`, `<duration>`, and `<voice>` sub-elements, and simultaneous notes (sharing a start tick) are written as a `<chord>` group. The per-measure `<attributes>` block writes a fixed 4/4 time signature and treble clef. Dynamics, articulations, slurs, and tempo are not emitted.

The writer has two entry points:

- `write_musicxml_with_composer(pattern, path, opts, composer)`: a single-part document for one voice's pattern, adding an `<identification><creator type="composer">` block when `composer` is non-empty. `write_musicxml` is the same call with an empty composer.
- `write_multi_voice_musicxml(voices, path, opts)`: a multi-part document, one `<part>` per voice.

The `neume export` CLI always calls the single-part `write_musicxml_with_composer` path: it exports exactly one selected voice per invocation. A multi-voice `.neu` file without `--track-name` fails with an ambiguous-voice error rather than emitting every part.

`MusicXmlOptions` carries the part name, part id, divisions, PPQ, bar length, and `work_title`. The composer name is a separate argument to `write_musicxml_with_composer`; there is no software-identifier field.

## Lilypond

```text
neume export -i FILE -o out.ly -f lilypond
```

Module: [`crates/neume-foreign/src/views/lilypond_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/lilypond_view.rs) plus emission helpers in [`crates/neume-foreign/src/bridges/lilypond_emit.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/bridges/lilypond_emit.rs).

The export goes through the foreign-language Lilypond view: it builds a panproto-schema `SchemaBuilder` over the registered Lilypond grammar and runs it through the grammar's `pretty_with_protocol` driver. The output is real Lilypond source: `\version "2.24.0"`, optional `\tempo 4 = N`, and one `\new Voice = "encoded-label" { music }` block per voice.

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
neume play FILE --output out.wav --seconds 252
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
| Drum notes | yes (ch 10) | as pitched notes | as `c,` line on drum staff | yes |
| Velocity | yes | not emitted | as `\f` `\mf` etc. | yes |
| Tempo | yes (meta) | not emitted | as `\tempo 4 = N` | yes (project header) |
| Tempo automation | not emitted (single tempo meta) | not emitted | not emitted | not emitted |
| Articulations | not emitted | not emitted | as `\staccato` etc. | not emitted |
| Bus / channel | MIDI channel | part assignment | voice label suffix | track |
| Transform chains | lost | lost | rejected by the stateless language view | lost |
| Sections | not emitted | not emitted | named `\score { }` blocks | not emitted |
| Sends / FX | not emitted | not emitted | not emitted | not emitted |

Reaper RPP and MIDI carry the note data plus per-track routing and tempo; MIDI has the highest cross-DAW portability; Lilypond has the best human readability.

## See also

- [Reference: CLI](./cli.md)
- [Reference: foreign-language bridges](./foreign-languages.md)
- [How-to: render to MIDI / MusicXML / Reaper RPP / Lilypond](../how-to/render-to-files.md)
- Implementation: [`crates/neume-output/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-output).
