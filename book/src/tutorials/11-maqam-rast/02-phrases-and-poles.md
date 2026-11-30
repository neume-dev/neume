# Put a generator behind the phrase

We chose each degree in the first part. Suppose we supply
the frame to a generator and let it pick a succession of
degrees for a second part. `mode_walk` does this in steps.
I want the comparison to be repeatable, so put `@seed 19`
among the score's directives.

```neume
{{#include ../../../../examples/book/maqam-rast/lesson-02-seeded-walk.neu:walk}}
```

Raise `shadow.gain` to pick out the walk in the mix, then try
another seed. Notice that the pitches from the walk can change
even while the plucked part stops on the same tonic, an ending
we chose ourselves. Take the flute back down to its original
level so you can follow the plucked part when we give it a
different region to visit. [MaqamWorld, *Maqam*](https://www.maqamworld.com/en/maqam.php)

```sh
neume play examples/book/maqam-rast/lesson-02-seeded-walk.neu --output /tmp/lesson-02-seeded-walk.wav --seconds 8
```

## Full scores

- [Four-bar authored phrase with a seeded shadow](https://github.com/neume-lang/neume/blob/main/examples/book/maqam-rast/02-directed-walk.neu)

[Write a departure and a return](03-direction-and-sayr.md).
