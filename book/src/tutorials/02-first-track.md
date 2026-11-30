# Your first track

We left two beats empty in [our first bar](01-first-sound.md). Suppose
we fill those beats with a snare and play the whole thing four times.
We already know how to make a second pattern. What's new here is
that two voices can play patterns at the same time. Make a copy of
`hello.neu` called `first-track.neu` so you can compare the two.

## Repeat a bar

I want to use the same kick bar more than once, so I'll give it a
name with `let`. Replace the previous voice line with these two lines.

```neume
let kick_bar = "bd ~ bd ~"
voice kick on drums = kick_bar |> repeat(4)
```

The `|>` operator passes the pattern on its left to the operation on
its right. Thus `repeat(4)` gets our one bar and returns four bars.
Run this once and see if you can hear where one bar ends and the next
one begins.

```console
neume play first-track.neu --output kick.wav --seconds 8
```

## Put a snare between the kicks

Our kick leaves beats 2 and 4 open. I'll put the snare on those beats
by putting `sd` where the kick had a rest. Add a separate voice with
the same destination, `drums`.

```neume
voice snare on drums = "~ sd ~ sd" |> repeat(4)
```

Now there are two voices to listen for in any given bar. If you move a
rest in the snare pattern, which kicks change? Try it, then restore the
alternation.

Here's another way of getting some regular attacks. Add a voice for
the closed hi-hat.

```neume
voice hats on drums = "hh*8" |> repeat(4)
```

There is one slot in the quoted pattern, so the slot takes the whole
bar. `hh*8` divides it into eight equal attacks. `repeat(4)` then
copies that bar four times. You can hear the difference by changing
only the 8 to a 4, which gives you a hat on every beat.

## Play a pitched part

For the bass, I want A on the first two offbeats and a different pitch
on each of the last two. We can write pitches directly into a pattern.
For instance, `a2` is A in octave 2. Put the instrument declaration
above the voices and add the new voice at the end.

```neume
instrument bass_synth = synth :bass
voice bass on bass_synth = "~ a2 ~ a2 ~ c3 ~ e3" |> repeat(4)
```

Note that we now have eight tokens in the bass bar, so its rests and
notes each take up half a beat. Try counting the same four beats you
counted in the kick file. Each bass note sounds with a hat that falls
between two beats.

```console
neume parse first-track.neu
neume play first-track.neu --output first-track.wav --seconds 8
```

We'll use the same arrangement of independent voices in the next
piece. In particular, we'll be able to change the sound of one drum
while the other drums stay on their original kit.
[Four-bar score](https://github.com/neume-lang/neume/blob/main/examples/book/foundations/02-first-track.neu) ·
[Microhouse in D Dorian](03-microhouse/index.md)
