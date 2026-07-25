# Establish a Yaman frame

The first step is intentionally narrow. You will hear a line constrained by Neume's Yaman pitch frame, then identify why that frame is only a starting condition.

## Hear the problem before the abstraction

It is tempting to describe a raga as a scale and stop there. The scholarly introduction in [*The Raga Guide*](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf) warns against exactly that reduction. It describes raga identity through a pitch collection together with melodic movement, note hierarchy, intonation, ornamentation, relative emphasis, duration, and characteristic approaches. Two ragas can share a scale and remain musically distinct.

The same source presents Yaman as a foundational Hindustani raga, commonly taught early. In its account of present-day Yaman, Sa and Pa may be omitted in ascent, the ascent may begin from low Ni or Dha, and Ga and Ni form an important pair. These observations are not a universal phrase generator. They are evidence that a list of allowed notes is insufficient.

Neume therefore begins with a deliberately partial abstraction: `yaman` is a directed modal frame over the `sruti_22` pitch model. It gives the scheduler a certified set of frame degrees and named degree roles. It does not claim to encode every accepted Yaman chalan, pakad, nyas, intonational treatment, or lineage-specific decision.

## Run the pitch-frame study

Open and render the canonical program:

```neume
{{#include ../../../../examples/book/hindustani/01-yaman-frame.neu}}
```

Listen once without editing. Then follow the line with three questions:

1. Where does the line feel like it turns?
2. Which tones receive more time merely because of their position in the written sequence?
3. Does the result sound like a complete raga exposition, or like raw material?

The honest answer to the third question should be "raw material." That is the intended checkpoint.

## Read the program by responsibility

`@scale 'yaman'` selects the existing modal frame for pitched voices. `@tuning 'sruti_22'` selects Neume's unequal 22-position tuning table. The voice then supplies numeric pitch events and applies `quantize(:yaman)` explicitly.

The explicit lens may appear redundant because the scale directive already establishes a modal context. Keeping it here makes the tutorial's first operation visible: the source notes are projected into the named frame before they reach the renderer. Later chapters can add rhythm and ornament without reimplementing that projection.

This is a useful separation of concerns:

| Layer | What it controls |
| --- | --- |
| source pattern | order, density, repetition, and rests |
| `yaman` frame | admissible directed pitch degrees and stored roles |
| `sruti_22` table | renderer offsets for the tuning model |
| synthesizer | audible timbre |

None of these layers alone supplies raga identity.

## Change one variable

Make a temporary copy of the program and reverse the numeric pitch sequence. Keep both `@scale 'yaman'` and `quantize(:yaman)` unchanged. Parse, schedule, and listen again.

The reversed line still remains inside the same computational frame, but its melodic sense changes. That contrast demonstrates the central lesson from *The Raga Guide*: membership in a pitch collection is not enough. Direction, approach, emphasis, and phrase shape matter.

Restore the canonical sequence before continuing. The next chapter will change density and pacing, not the modal abstraction.

## What Neume models

Neume models:

- a reusable Yaman-labelled modal frame;
- direction-aware frame data and selected degree roles;
- deterministic projection of source events into that frame;
- a selectable unequal tuning table.

Neume simplifies:

- the diversity of Yaman practice into one registered frame;
- fluid, context-dependent intonation into a fixed table;
- phrase grammar into whatever numeric sequence you write;
- artist, gharana, voice, instrument, and performance context into parameters outside this example.

The intonation caveat is important. [*The Raga Guide*](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf) notes that actual pitch positions can vary by raga and musician. `sruti_22` is a useful computational resource, not a claim that all performers use one identical 22-step mapping.

## Checkpoint

You are ready to continue when you can explain this sentence in your own words:

> `quantize(:yaman)` can keep events inside Neume's Yaman frame, but it cannot make an arbitrary event sequence into an idiomatic Yaman performance.

Next, [make space for alap](02-alap-space.md).
