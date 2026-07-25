# 3. Mark orientation

Time budget: about fifteen minutes.

An isolated clave can loop without telling a new listener where an arrangement
asserts its beginning. This chapter adds two quiet landmarks, one at the start
of each side. They are analytical clicks, not an idiomatic bass or percussion
part.

## Run the landmark study

```neume
{{#include ../../../../examples/book/son-clave/03-orientation-landmarks.neu}}
```

Play it:

```text
cargo run -p neume-cli -- play examples/book/son-clave/03-orientation-landmarks.neu
```

The `son_clave` voice still comes from the named punctuation registry. The
`side_landmarks` voice comes from a 16-character Boolean mask:

- `1` means emit an onset.
- `0` means leave that phase silent.
- The first `1` marks phase 0.
- The second `1` marks phase 8, the beginning of the other side.

Because the file is one 4/4 analytical cycle, each phase is one sixteenth of
the rendered span. `onsets` derives the grid from the active span rather than
from a hard-coded tick count.

## Listen in three passes

1. Follow only the low landmarks. Hear two equal spans.
2. Follow only the claves sound. Hear the unequal distribution of five
   strokes.
3. Hear the two together. Name the first span "three side" and the second
   "two side" for this 3-2 example.

Now change the punctuation name to `son_clave_2_3`, leaving the landmarks
untouched. The side boundary stays in the same place, but the two-stroke side
aligns with phase 0.

## What the guide does not prove

The low notes do not make the example "in clave." They only expose the
analytical boundary. In an actual arrangement, repeated relationships among
melody, bass, harmony, percussion, singing, and dance establish orientation.
Vurkaç surveys proposed alignment rules, but also notes the importance of
clave as a concept that organizes musical flow
([Vurkaç 2012](https://journals.library.columbia.edu/index.php/currentmusicology/article/view/5234)).

The guide also does not authorize a blanket rule that every strong accent must
land on a clave stroke. Díaz documents disagreement, temporary tension, and
realignment in authoritative repertoire
([Díaz 2024](https://doi.org/10.5406/21567417.68.2.05)).

## Add a visual check

Export the study to MIDI:

```text
cargo run -p neume-cli -- export -i examples/book/son-clave/03-orientation-landmarks.neu -o /tmp/son-clave-landmarks.mid -f midi --track-name son_clave
```

Open the MIDI file in an editor. The low guide notes divide the cycle into two
equal spans. The claves track distributes five events asymmetrically around
that division.

This is the smallest useful visual model of orientation: a pointed cycle, a
side boundary, and a named direction. It is intentionally not a generic Cuban
rhythm generator.

Next, [Inspect the onset cell](./04-inspect-the-onset-cell.md) makes the phase
mask itself the main object.
