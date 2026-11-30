# Hear the punctuation of a larger cycle

I'm going to start with the part that lets us find our place.
One pulse is a quarter note in this example, so 32 pulses take
eight bars. The punctuation gives us strokes at several points
within that time. You can hear it on its own by leaving the
`low_outline` voice out of the download for one pass.

```neume
{{#include ../../../../examples/book/javanese/lesson-01-gongan.neu:cycle}}
```

For the part we'll add, choose the five-pitch sléndro teaching
table. Put the directive with the tempo and bar count.

```neume
{{#include ../../../../examples/book/javanese/lesson-01-gongan.neu:tuning}}
```

In the first note below, `43` selects a MIDI key number. The
table gives that number a pitch, so it can sound at a different
frequency from MIDI 43 on an ordinary piano. I'll use a low
note on the first beat of every bar to make the eight bars
easy to count.

```neume
{{#include ../../../../examples/book/javanese/lesson-01-gongan.neu:outline}}
```

Here's what to listen for in the two parts together. The low
outline has the same kind of attack at each bar, while the
punctuation distinguishes positions within the longer cycle.
See if you can hear the stroke that tells you you've come all
the way around. The longer example draws its sléndro sanga
material from the documented context described in its source.

```sh
neume play examples/book/javanese/lesson-01-gongan.neu --output /tmp/lesson-01-gongan.wav --seconds 27
```

## Full scores

- [At the Gongan Boundary](https://github.com/neume-lang/neume/blob/main/examples/book/javanese/01-colotomic-cycle.neu)

[Fit more notes in the same amount of time](02-density-within-the-cycle.md).
