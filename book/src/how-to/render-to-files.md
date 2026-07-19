# Render to MIDI / MusicXML / Reaper RPP / Lilypond

```text
neume export -i FILE.neu -o OUT.PATH -f FORMAT [--track-name VOICE] [--bpm N] [--ppq N]
```

`FORMAT` is one of `midi`, `lilypond`, `musicxml`, `rpp`.

## MIDI

```text
neume export -i microhouse.neu -o /tmp/microhouse.mid -f midi
neume export -i microhouse.neu -o /tmp/kick.mid       -f midi --track-name kick
```

Writes a Type-0 Standard MIDI File. `--track-name` restricts the export to one voice (useful for sound-design iteration); without it, every voice writes to the merged track with the bus channel as the MIDI channel.

## MusicXML

```text
neume export -i microhouse.neu -o /tmp/microhouse.xml -f musicxml
```

Writes a partwise MusicXML 4.0 document. One `<part>` per voice; measure boundaries follow `@meter`. Velocity becomes `<dynamics>`, tempo becomes `<sound tempo="...">`.

`MusicXmlOptions` allows setting work title, composer, software identifier via the CLI's `--title`, `--composer` flags (when implemented; check `--help` for the build's options).

## Lilypond

```text
neume export -i microhouse.neu -o /tmp/microhouse.ly -f lilypond
```

Goes through the foreign-language Lilypond view ([`crates/neume-foreign/src/views/lilypond_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/lilypond_view.rs)). The output is real Lilypond source: `\version "2.24.0"`, `\tempo 4 = N`, one `\new Voice = "name__bus" { music }` block per voice.

Pipe to `lilypond` to render a PDF:

```text
neume export -i microhouse.neu -o /tmp/microhouse.ly -f lilypond
lilypond /tmp/microhouse.ly
```

## Reaper RPP

```text
neume export -i microhouse.neu -o /tmp/microhouse.rpp -f rpp
```

Writes a Reaper project file with one track per voice. Each track holds a MIDI item with the voice's events. Open in Reaper for mix work.

## Render to WAV

The audio render goes through `neume play`, not `neume export`:

```text
neume play microhouse.neu --render-to /tmp/microhouse.wav --render-seconds 252
```

The 16-bit stereo 48 kHz WAV is the offline render of the full live runtime: synth voices, plugin chains, FX sends, mixer, master limiter. Useful for streaming masters or LUFS analysis (`neume meter --master /tmp/microhouse.wav`).

## Programmatic API

```rust
use neume_output::{write_midi, MidiWriteError};

let prog = neume_dsl::parse(&src)?;
let sched = neume_dsl::schedule(&prog)?;
let pattern = sched.voices.get("kick").unwrap();
write_midi(pattern, "/tmp/kick.mid", 120.0, 480, "kick", &[])?;
```

## See also

- [Reference: file formats](../reference/file-formats.md)
- [Reference: CLI (`export`)](../reference/cli.md)
- [Reference: foreign-language bridges](../reference/foreign-languages.md) for the Lilypond view's lens model.
