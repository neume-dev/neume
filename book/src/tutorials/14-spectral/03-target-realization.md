# Play the opening with fixed MIDI notes

Suppose I give you a keyboard whose pitches are fixed in twelve-tone equal
temperament. You could play the reference pitch with MIDI note 45. To find
the closest keyboard note to the upper partial, compare the interval `3/2`
(about 702 cents) with seven semitones (700 cents). We'd play MIDI note 52.

Add `midi_approximation` to `exposing` and use it when you realize
`shaped`. We can give the resulting notes to a synth voice.

```neume
bus resonance : synth 'fm_organ'
notes = realize(shaped, with=midi_approximation(), seed=1405)
voice study on resonance = notes
```

```sh
neume inspect source-provenance examples/book/spectral/03-fixed-midi.neu \
  --binding notes --detail expanded
neume play examples/book/spectral/03-fixed-midi.neu \
  --output spectral-pair.wav --seconds 4
```

Read `signed_error_millicents` for note 52. The report gives `-1955`, so
the equal-tempered note is 1.955 cents flat relative to `3/2`. Look also
for `retuning_points`, which is still 2. Those points describe the
source, while the two sounding notes come from the approximation of its
opening.

If you change `turn` from tick 960 to tick 1440 and render again, the two
fixed pitches will sound the same. Keep that edit in mind for the next
example, where the time of the point affects what you hear.
[MIDI tuning options](https://midi.org/midi-tuning-updated-specification) ·
[Next, hear the longer process](04-render-and-listen.md)
