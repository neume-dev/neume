# neume-output

The format writers take events that have already been scheduled. Use
`write_multi_voice_midi` to give each voice a named track alongside a
conductor track. Use `write_multi_voice_musicxml` when you need one
notated part per voice with measures drawn from the source meter. There
are also a Reaper project writer, single-track MIDI, and control-pattern
types for downstream applications.

From a checkout, export a score and open the result in a MIDI sequencer.

```sh
cargo run --locked -p neume-cli -- export \
  -i examples/modal_dorian.neu -o /tmp/modal.mid -f midi
```

If a voice carries pitch gestures, the ordinary MIDI writer can set
Pitch Bend Sensitivity with an RPN and keep the bend within its channel.
The `mpe` feature is on by default. Its Type 0 writer assigns member
channels to give notes independent bends and reports the chosen
realization. The CLI combines all voices into this track when an MPE
export selects no single voice.

MusicXML writes notes and measures with a limited set of expressive
markings. Reaper export gives you MIDI tracks to work with in Reaper.
See the format reference for which details to add in the destination.
LilyPond is exported through the separate language bridge in
`neume-foreign`. This crate ships as part of Neume's applications.
[File formats and export limits](../../book/src/reference/file-formats.md) ·
[Render to files](../../book/src/how-to/render-to-files.md) ·
[Pitch gesture options](../../book/src/reference/pitch-gestures.md)

[MIT license](../../LICENSE)
