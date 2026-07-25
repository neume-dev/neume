# Bind melody and cycle

You now have two independently useful layers: a Yaman-labelled pitch frame and a teental cycle with a theka realization. This chapter wires them into one measured study.

## Move from unbound to bound organization

The [UCI Hindustani outline](https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf) distinguishes unbound, unmeasured organization from bound, measured organization. [*The Raga Guide*](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf) likewise describes a common performance trajectory from non-metrical alap to one or more compositions and rhythmic improvisation, while noting that genre and individual style affect order and emphasis.

This tutorial makes a small version of that formal change. Chapter 2 withheld tabla and used a sparse timing scaffold. The new file declares teental and places both melody and theka inside the scheduled span.

## Run the combined study

```neume
{{#include ../../../../examples/book/hindustani/04-yaman-in-teental.neu}}
```

Listen first for alignment, not authenticity:

- Can you follow the 16-matra cycle through the tabla voice?
- Does the melody's second half feel different because it contains rests?
- Can you recognize the return to sam?
- Do the two voices remain distinct in routing and function?

The program is labelled `Yaman in Teental`, not "a complete Yaman performance." It is a compact test of shared structure.

## Trace each abstraction

The pitch side is unchanged:

- `@scale 'yaman'` selects the modal frame.
- `@tuning 'sruti_22'` selects the tuning table.
- `quantize(:yaman)` projects the melody into that frame.

The rhythm side is unchanged:

- `@cycle hindustani_teental` selects the cycle form.
- `punctuate(:theka_teental)` realizes its skeletal tabla pattern.

The new work happens in routing and coexistence:

- `melody` and `tabla` are separate buses;
- the tabla bus uses channel 10;
- `gat` supplies a finite measured melody;
- `theka` supplies cycle punctuation;
- both voices schedule under the same global span.

No abstraction needs to be flattened into the other. Pitch framing does not manufacture rhythm. Cycle structure does not invent melodic grammar. Punctuation does not become the tala definition.

## Practice sam as relationship

Matra 1 is more than the first index in an array. Bakan's [chapter on Hindustani music](https://music.arts.uci.edu/abauer/148_2018/readings/Bakan-world-music-traditions-transformations-Hindustani.pdf) emphasizes that sam begins one cycle while completing the preceding cycle. That double role makes it a point of arrival and renewal.

Try this listening exercise:

1. Loop the combined example.
2. Speak "sam" only at each return to matra 1.
3. During the first pass, follow only tabla.
4. During the second, follow only the melody.
5. During the third, listen for their relationship at the return.

The source phrase does not implement a sophisticated tihai or improvised cadence. The exercise simply trains cycle awareness. If you later revise the melody, design its arrival consciously rather than assuming bar boundaries will create musical resolution by themselves.

## Compare with a performer

Darbar's archive describes a [Yaman performance by Shahid Parvez with Ojas Adhiya](https://player.darbar.org/darbar-festival-20th-year-special/videos/divine-layakari-raag-yaman-ustad-shahid-parvez-ojas-adhiya-music-of-india) whose medium-tempo gat uses 16-beat teental and rhythmic play. Listen for how little an unvarying code loop captures:

- the tabla responds and elaborates;
- melodic and rhythmic tension change over time;
- layakari plays against a known cycle;
- timbre and articulation carry structural information.

Use the reference to calibrate the model's limits, not to claim equivalence.

## Make one safe extension

In a temporary copy, change only the melody source:

1. Keep both buses.
2. Keep `@cycle hindustani_teental`.
3. Keep `punctuate(:theka_teental)`.
4. Keep `quantize(:yaman)`.
5. Replace one internal melody pitch with `~`.

Render the result and determine whether the new space clarifies or weakens your sense of the cycle. This is the tutorial's core compositional method: vary one responsibility while preserving the abstractions that still express the intended structure.

## What Neume models

Neume models:

- two voices sharing one scheduled cyclic context;
- separate melodic and percussion routing;
- Yaman frame projection for the pitched voice;
- teental structure and theka punctuation for the tabla voice;
- deterministic returns over a finite two-bar study.

Neume simplifies:

- gat or bandish into a short numeric pattern with no text or compositional lineage;
- interactive accompaniment into parallel deterministic tracks;
- layakari into regular scheduling;
- sam as a phase index rather than a negotiated musical arrival;
- Yaman grammar into frame membership plus a hand-written phrase.

## Checkpoint

You are ready for the final chapter when you can point to one line responsible for pitch framing, one for cycle structure, one for tabla realization, and one for routing. None should be doing all four jobs.

Next, [treat oscillation as a model](05-kampita-study.md).
