# Your first sound

Suppose we want two kicks in a bar, one on beat 1 and one on beat 3.
We'll need something that tells us *when* to play and something that
supplies the sound. In Neume the first of these is a *voice*. I'll use the
built-in drum kit for the second. [Install Neume](../how-to/install.md)

## Play one kick

For now, save a single kick as `hello.neu`.

```neume
@bpm 120

percussion drums = kit :default
voice kick on drums = "bd"
```

Read `voice kick on drums` as “play the voice I've called `kick` on the
kit I've called `drums`.” The pattern to the right of the equals sign is
written in *mini-notation*, a little language for fitting events into
time. Our entire pattern is one event, `bd`, which the kit plays as a
bass drum.

```console
neume play hello.neu --output hello.wav --seconds 2
```

You can open `hello.wav` in an audio player. At 120 beats per minute,
each beat takes half a second, so the file lasts four beats (one bar in
the default meter). The kick sounds right at the start.

## Put a gap between two kicks

We want the second kick halfway through the bar. I'll split the bar
into four equal parts and give the second and fourth to a *rest*,
written `~`. Replace the line beginning with `voice`.

```neume
voice kick on drums = "bd ~ bd ~"
```

Run the same command and count “one, two, three, four” over the file.
You should hear the kicks on “one” and “three.” Try moving each rest
to the left of its kick. We still divide the bar into four, so where
would you expect the kicks to fall? Restore the first version for the
next lesson.

If you get an error before the audio is written, `neume parse hello.neu`
will show where the parser got stuck.

[Two kicks in one bar](https://github.com/neume-lang/neume/blob/main/examples/book/foundations/01-first-sound.neu) ·
[Your first track](02-first-track.md) ·
[Mini-notation reference](../reference/mini-notation.md)
