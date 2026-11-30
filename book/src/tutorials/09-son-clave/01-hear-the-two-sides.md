# Hear both orientations

We call the arrangement of the two sides its *orientation*. In
3-2 we hear the three strokes first. I'm going to write that
version and leave everything else out for now. The code lays out
all sixteen pulses in one 4/4 bar, with the second half starting
on the third beat.
[Berklee PULSE](https://pulse.berklee.edu/?id=4&lesson=14) ·
[Vurkaç 2012](https://journals.library.columbia.edu/index.php/currentmusicology/article/view/5234)

```neume
{{#include ../../../../examples/book/son-clave/lesson-01-clave.neu:clave}}
```

`@cycle` selects the grid and `punctuation` places the registered
strokes on it. Play the phrase and count the strokes on each
side of that third beat. Now change both occurrences of
`:son_clave_3_2` to `:son_clave_2_3`. You should hear two strokes
on the first side this time. Keep a copy of 3-2 for the next example.

```sh
neume play examples/book/son-clave/lesson-01-clave.neu --output /tmp/lesson-01-clave.wav --seconds 3
```

## Full scores

- [Four-bar 3-2 ensemble](https://github.com/neume-lang/neume/blob/main/examples/book/son-clave/01-son-clave-3-2.neu)
- [Four-bar 2-3 ensemble](https://github.com/neume-lang/neume/blob/main/examples/book/son-clave/02-son-clave-2-3.neu)

[Put a bass pickup against the strokes](02-use-the-registry.md).

[Put a bass pickup against the strokes](02-use-the-registry.md).

[Put a bass pickup against the strokes](02-use-the-registry.md).

[Put a bass pickup against the strokes](02-use-the-registry.md).
