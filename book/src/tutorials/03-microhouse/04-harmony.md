# 4. Voice four chords

Suppose I ask a keyboardist to play D minor seventh. I've specified a
chord, but the keyboardist still has to decide which D, F, A, and C
to play and where to put them. A *voicing* is one such choice. We'll
ask Neume to make that choice so we can change the chord names and
keep the same approach to register.

## Add one chord

We'll take two operations from the Western tonal package. Put the
`use` declaration below `@bpm`, the instrument and chord definitions
above the voices, and the pad voice at the end.

```neume
use org.neume.tonal.western as tonal exposing [chord_symbol, keyboard_voicing_plan]

instrument keys = synth :warm_pad

d_minor = chord_symbol('Dm7')
pad_plan = keyboard_voicing_plan([d_minor], texture=:drop2)

voice pad on keys = pad_plan
```

`d_minor` is the chord value and `pad_plan` is the voicing request.
I'm using a *drop-2 voicing* here, which lowers the second-highest
note of a close voicing by an octave. The plan takes a list of
chords, even when there is only one. Listen to where the pad stops.
We've given it only the first bar.

```console
neume play microhouse.neu --output one-chord.wav --seconds 8
```

## Ask for four bars of harmony

Give the pad a chord for each bar. Keep `d_minor` and replace the
`pad_plan` line with the block below.

```neume
c_major_nine = chord_symbol('Cmaj9')
g_major = chord_symbol('G')
changes = [d_minor, c_major_nine, g_major, d_minor]
pad_plan = keyboard_voicing_plan(changes, texture=:drop2)
```

I'm moving from Dm7 to Cmaj9 to G before going back to Dm7. Listen
for the B natural in G against the D in the bass. It's the major
sixth above D, the interval I'm after in this D Dorian example.

```console
neume play microhouse.neu --output four-chords.wav --seconds 8
neume inspect source-provenance microhouse.neu --binding pad_plan
```

The step from the chord sequence to notes we can play is
*realization*. The second command lets you see what Neume selected
for `pad_plan`. Notice which part of the request you would change
to move the pad higher. The `low` and `high` bounds describe the
available register. `changes` still gives the four chords.

[Harmony checkpoint on GitHub](https://github.com/neume-lang/neume/blob/main/examples/book/foundations/microhouse-04-harmony.neu) ·
[Next, take the drums out](05-arrangement.md) ·
[Package activation](../../reference/package-activation.md)
