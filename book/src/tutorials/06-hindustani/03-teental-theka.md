# Give the phrase a place in teental

A cycle of teental has sixteen *matras*, or counts, grouped
in fours. Mark the first count of each group. Clap at 1, 5,
and 13, and wave at 9. We call the return at 1 *sam* and
the beginning of the third group *khali*.
[Bauer, UCI Hindustani music outline](https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf) ·
[Bakan, Hindustani music chapter](https://music.arts.uci.edu/abauer/148_2018/readings/Bakan-world-music-traditions-transformations-Hindustani.pdf)

```neume
{{#include ../../../../examples/book/hindustani/lesson-03-teental.neu:theka}}
```

A *theka* is a recurring pattern of strokes for a cycle.
We'll use the registered one for teental and repeat the two
melodic bars to fill all sixteen counts. The example also
sets `@bars 4` and gives the drone four bars.

Try clapping and waving through the percussion by itself.
Note that waving at 9 still leaves you something to hear
from the drums. Put the melody back and try to find count 1
again. The motif starts with a rest, so you need to follow
the drums for the return.

```sh
neume play examples/book/hindustani/lesson-03-teental.neu --output /tmp/lesson-03-teental.wav --seconds 13
```

## Full scores

- [A plucked cyclical melody over the theka](https://github.com/neume-lang/neume/blob/main/examples/book/hindustani/03-teental-theka.neu)

[Give the next sam a new phrase](04-yaman-in-teental.md).
