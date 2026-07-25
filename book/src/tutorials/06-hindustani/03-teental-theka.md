# Enter teental through theka

This chapter introduces measured rhythm. The key design decision is to keep three things distinct: the tala cycle, its performed hand structure, and the tabla theka that outlines it.

## Count the cycle with your hands

Teental has 16 matras divided into four vibhags of four. Amy Bauer's [UCI Hindustani music outline](https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf) gives the division and the standard bol sequence. Michael Bakan's [textbook chapter](https://music.arts.uci.edu/abauer/148_2018/readings/Bakan-world-music-traditions-transformations-Hindustani.pdf) describes the common hand-cycle: claps on matras 1, 5, and 13, a wave on matra 9, and finger touches on the other matras.

Count the following aloud before running code:

| Vibhag | Matras | Gesture at its start | Structural name |
| --- | --- | --- | --- |
| 1 | 1 2 3 4 | clap | sam and tali |
| 2 | 5 6 7 8 | clap | tali |
| 3 | 9 10 11 12 | wave | khali |
| 4 | 13 14 15 16 | clap | tali |

Sam is the first matra of the new cycle and the point where the preceding cycle resolves. Khali marks a contrasting, "empty" division with a wave. It is not four matras of silence. The standard theka continues sounding bols in that division.

Clap on 1, 5, and 13. Wave on 9. Repeat until the return to 1 feels inevitable.

## Run cycle and punctuation together

```neume
{{#include ../../../../examples/book/hindustani/03-teental-theka.neu}}
```

Two existing abstractions do different jobs:

- `@cycle hindustani_teental` selects a 16-matra cyclic form grouped 4 + 4 + 4 + 4, with sam at the beginning and khali at matra 9.
- `punctuate(:theka_teental)` places the registered tabla strokes over that form.

That distinction follows the musical sources. Bakan defines theka as the skeletal drum pattern that outlines a tala's structure. The theka is not identical to tala. In performance, tabla players elaborate far beyond an unvaried skeleton while its organizing function remains available underneath.

Keeping the abstractions separate pays off in code. A melody can share the teental cycle without becoming tabla. A different realization can articulate the same cycle without redefining its grouping. The theka can remain a named, inspectable punctuation rather than a hand-copied string of generic drum hits.

## Follow the standard bol path

The [UCI outline](https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf) transcribes this common teental theka:

`dha dhin dhin dha | dha dhin dhin dha | na tin tin ta | ta dhin dhin dha`

Use that line as a listening map, not as a promise that a generic General MIDI synth will produce authentic tabla articulation. The tutorial sends the tabla bus to channel 10, but timbre depends on your renderer and sound source. Neume's punctuation registry preserves named strokes, phases, and velocities. A downstream mapping must decide what those names become acoustically.

While the file plays:

1. Speak one bol per matra.
2. Clap or wave at each vibhag boundary.
3. Give matra 1 a clear verbal emphasis.
4. Notice that matra 9 has sound even though your hand waves.

If you hear khali as a rest, return to the hand cycle and the bols. "Empty" names a structural contrast, not event absence.

## Inspect the layers

The file declares one bus and one voice. The empty source string in the voice is intentional. The event content comes from `punctuate(:theka_teental)`, which wires the named theka to its named cycle.

This arrangement is stronger than duplicating the 16 strokes in tutorial text:

- the cycle registry remains the authority for cardinality, grouping, sam, and khali;
- the punctuation registry remains the authority for stroke placement;
- the voice remains responsible for routing;
- the tutorial remains responsible for interpretation and scope.

## What Neume models

Neume models:

- a 16-matra cyclic form;
- four additive groups of four;
- sam at cycle phase 0 and khali at phase 8;
- an existing teental theka as named strokes at named phases;
- repeatable alignment between structural cycle and punctuation.

Neume simplifies:

- embodied claps, waves, finger touches, and social timekeeping into metadata;
- expressive bol production into MIDI events and velocity;
- tempo fluctuation and interaction into a fixed BPM;
- tabla improvisation into a skeletal realization;
- the many performance contexts of teental into one tutorial loop.

## Checkpoint

Without looking at the table, answer:

- Which matra begins khali?
- Does khali mean silence?
- Is `theka_teental` the cycle itself?
- Which abstraction would a non-tabla melody share?

The answers are: 9, no, no, and `hindustani_teental`.

Next, [bind melody and cycle](04-yaman-in-teental.md).
