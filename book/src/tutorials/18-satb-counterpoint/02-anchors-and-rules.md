# Hold on to the outer voices

Keep C5 and D5 in the soprano. In the bass I'll go from C3 down a
semitone to B2. This gives us *contrary motion*, one voice moving
up while the other moves down. Listen to the two notes that change
together. Can you follow how the interval between them opens up?

```sh
neume play examples/book/satb-counterpoint/02-hold-outer-voices.neu \
  --output canticle-outer.wav --seconds 4
```

Let's tell the package to keep these notes when it supplies the rest.
An *anchor* fixes one voice's pitch at one position. Add `anchor` and
`ranges` to the import and set the pitch ranges and the four anchors.

```neume
domains = ranges(bass=[43, 55], tenor=[48, 64], alto=[55, 72], soprano=[72, 81])
authorship = [anchor(:soprano, 0, 72), anchor(:soprano, 1, 74), anchor(:bass, 0, 48), anchor(:bass, 1, 47)]
```

We're still listening to the soprano and bass as written. When we
ask for all the voices on the next page, we'll give the package these
bindings and choose `:chorale` as our rule family. If you did want to
write an E for the alto yourself, one way would be to add an anchor
at position zero with pitch `64`, which lies in that voice's range.
[Open Music Theory on voice leading](https://musictheory.pugetsound.edu/mt21c/VoiceLeading.html)

[Previous, write two frames](01-melody-and-harmonic-frames.md) ·
[Next, fill in the inner voices](03-global-realization.md)
