# Build one continuous glide and realize it three ways

Suppose we hold middle C for two bars. We could stop it and play C
sharp, or we could bend it the whole way there. I'd like to hear the
bend against a recording of the unchanged note. Start with the file
that plays MIDI 60 on its own.

```sh
neume play examples/book/pitch-gesture/01-steady-note.neu \
  --output steady-note.wav --seconds 7
```

## Add a pitch curve

A *pitch gesture* gives the change in pitch relative to the note the
voice is already playing. I'll use `:meend` with a depth of one degree.
The file uses `12tet`, so this moves from C to C sharp. Replace the
voice declaration with the following. Use the same bus and section.

```neume
voice continuous_glide on lead = "60" |> ornament(:meend, depth=1)
```

```sh
neume play examples/book/pitch-gesture/continuous-glide.neu \
  --output continuous-glide.wav --seconds 7
```

Play the steady note and then the glide. Where in the glide do you
hear the pitch moving fastest? The curve starts and ends with a slope
of zero, so the change should be easier to hear near the middle.

## Export the same note

For MIDI, we have to express the change using a *pitch bend* message,
whose values are relative to a channel's configured range. The same
one-semitone bend uses half that range when the receiver is set to
bend up two semitones. You can export both ordinary MIDI and MIDI
Polyphonic Expression (MPE) from the curve we just wrote.

```sh
neume export -i examples/book/pitch-gesture/continuous-glide.neu \
  -o continuous-glide.mid -f midi
neume export -i examples/book/pitch-gesture/continuous-glide.neu \
  -o continuous-glide-mpe.mid -f mpe
```

Imagine trying to hold a second note steady while the C bends. In
ordinary MIDI, every sounding note on the same channel gets the same
bend. With MPE, the gliding note has a member channel of its own, so
notes assigned elsewhere can stay put. For an isolated note like this
one, both can play the glide once the receiving synth is set up for
the messages it gets.

To follow what Neume sends in each case, read the focused test. It
checks the built-in synth, MIDI with an isolated channel, and MPE
allocation using the same curve. It also checks the error you get
if the gesture asks for a bend beyond the configured range.

```sh
cargo test -p neume-book-tests --test pitch_gesture_tutorial
```

[Complete glide source](https://github.com/neume-lang/neume/blob/main/examples/book/pitch-gesture/continuous-glide.neu) ·
[Pitch gesture reference](../../reference/pitch-gestures.md) ·
[Next, retune two components in the spectral tutorial](../14-spectral/index.md)
