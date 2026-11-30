# Shape a Yaman motif

I want to write a phrase in terms of Ni, Re, and Ga, so that
we can read how they relate to Sa directly from the source.
A *degree* is a position in the active pitch frame. For
instance, `^7` refers to the seventh position. The root,
frame, and tuning together determine what pitch sounds for
that position.

```neume
{{#include ../../../../examples/book/hindustani/lesson-01-motif.neu:frame}}
```

I'll use `^8` as our middle Sa. Thus `^7` is the Ni below
it, while `^9` and `^10` give us Re and Ga on the other side
of Sa. The `sruti_22` table gives us a fixed way to sound
these choices in the example.

```neume
{{#include ../../../../examples/book/hindustani/lesson-01-motif.neu:phrase}}
```

Listen for the last tone each time the figure comes around.
That's Ga. If you replace the initial rest with `^10`, you'll
also hear Ga *before* the approach begins. Do you hear that as
part of the approach, or as the end of the preceding phrase?
Keep the rest in your working copy for the next example.
[Darbar, *Yaman*](https://darbar.org/raga/yaman/)

```sh
neume play examples/book/hindustani/lesson-01-motif.neu --output /tmp/lesson-01-motif.wav --seconds 10
```

## Full scores

- [Yaman motif with a drone and four-bar contour](https://github.com/neume-lang/neume/blob/main/examples/book/hindustani/01-yaman-frame.neu)

[Give the arrival more of the bar](02-alap-space.md).
