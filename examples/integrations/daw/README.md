# Hand a Neume score to a DAW

Suppose you'd like to keep the mix from Yaman in Teental but rewrite the
melody. Use the synchronized audio as a listening reference and open the note
export to do the rewrite. Keep the Neume source so you can still trace the
tuning, cycle, and roles that produced the result.

```sh
output=$(mktemp -d)
python3 examples/integrations/daw/prepare.py --neume /path/to/neume "$output/transfer"
```

The script creates a new directory for Cycle Flower and Yaman in Teental.
For each score, it generates the original source, SMF, MPE, an RPP with one
MIDI item per voice, a rendered master, aligned stereo stems, and a
DAWproject for the rendered contributions. The MIDI and RPP exports cover
the work. The audio is a three-second excerpt at 48 kHz starting at frame
zero. `handoff.json` records file hashes, track counts, and exporter
diagnostics. The two original files remain the owners of the score.

## Choose the transfer

- Import `score.mid` with the initial tempo and track layout. Cycle Flower
  uses one Type 0 track. Yaman uses three voice tracks and a Type 1 conductor
  track. Choose `score.mpe.mid` when you have a receiver configured for
  the exported MPE channel layout and bend range.
- Open `score.rpp` to start with one MIDI item per voice in REAPER. Add your
  own instruments. The RPP uses the initial tempo and meter.
- Import `stems.dawproject` in a DAWproject host for stereo contribution
  clips, all at the same origin. The archive carries the initial tempo and
  meter and the exact WAV bytes. Device automation has already contributed
  to the rendered signal. For the original final mix, use `master.wav`.

The generated project and metadata XML for both scores pass the
[DAWproject 1.0 schemas](https://github.com/bitwig/dawproject/tree/ee4dcdde75940f30e14e55401a26955a58b8322b).
Check playback, clip placement, and tuning in the specific DAW and version
you use. The repo records vendor import and clock acceptance in the
[interchange issue](https://github.com/neume-dev/neume/issues/37).

On macOS, the [AudioToolbox and CoreMIDI probes](macos/README.md) check MIDI
decoding and clock output independently of the file generators.
