# Keep the cycle and double the density

Suppose we give two players the same phrase and one plays it
twice as fast. To last as long as the other player, they can
play the notes of each bar twice in the time of one bar. This
is an increase in *density*, which we can specify here with
`laya`.

```neume
{{#include ../../../../examples/book/javanese/lesson-02-density.neu:density}}
```

I've transposed the upper line by five MIDI key numbers so
the two versions are easier to hear apart. Remove just
`laya` and leave `transpose(5)` where it is. You'll hear
fewer notes in the upper line and the same punctuation
throughout. The gong still has the full eight bars to get
back to the boundary.

We'll use this relation between density and span in the next
lesson. For what else changes with *irama*, look at Sumarsam's
account of the players' technique and how they respond to one
another.
[Sumarsam, *Temporal and Density Flow*](https://sumarsam.faculty.wesleyan.edu/files/2023/01/4_Temporal_and_Density_Flow.pdf)

```sh
neume play examples/book/javanese/lesson-02-density.neu --output /tmp/lesson-02-density.wav --seconds 27
```

## Full scores

- [Lanterns Across a Fixed Cycle](https://github.com/neume-lang/neume/blob/main/examples/book/javanese/02-fixed-cycle-density.neu)

[Give the players a shared transition](03-tempo-density-and-irama.md).
