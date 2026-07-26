# Express authorship, range, and rule family

Time budget: about twenty-five minutes.

Now state which pitches belong to which structural voices.

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/satb_counterpoint_tutorial.rs:canticle_anchors}}
```

The soprano and bass are fully authored. They carry the phrase contour and
foundation. The tenor is also authored as a continuous melodic scaffold. The
alto is authored at formal boundaries but left open at positions 1, 5, 9, and
13. Those four gaps make the example small enough to inspect while still
requiring nontrivial candidate selection.

This is mixed-initiative composition, not an all-or-nothing harmonizer:

| Voice | Authorship in this tutorial |
|---|---|
| soprano | all sixteen structural notes |
| alto | twelve notes fixed, four selected globally |
| tenor | all sixteen notes |
| bass | all sixteen notes |

You can move that boundary. Delete more inner anchors to explore a larger
space, or add an alto anchor when you know exactly which line you want.
`ManualVoiceAnchor` remains the same abstraction in both cases.

## Build the plan

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/satb_counterpoint_tutorial.rs:canticle_plan}}
```

The helper constructs four explicit inclusive domains:

```text
bass       G2-G3     MIDI 43-55
tenor      C3-E4     MIDI 48-64
alto       G3-C5     MIDI 55-72
soprano    C5-A5     MIDI 72-81
```

These are deliberately narrower than `SatbRanges::choral()`. They keep a
small tutorial search in a useful register. They are not claims about every
human singer.

Open Music Theory gives conventional pedagogical ranges and treats range,
spacing, crossing, construction, and doubling as distinct SATB concerns in
its [SATB-style overview](https://viva.pressbooks.pub/openmusictheory/chapter/chords-in-satb-style/).
Neume follows that separation: ranges constrain candidate domains, while the
named rule set checks relationships inside and between selected frames.

## Read the chorale rule family precisely

`CounterpointSpec::chorale` selects
`CounterpointTradition::ChoraleVoiceLeading`. The plan registers the existing
`satb_rule_set("chorale_voice_leading", ...)`, augmented with the requested
voice ranges. Its current hard checks are:

- no parallel perfect fifth or octave;
- no hidden perfect fifth or octave under the checker's explicit similar-motion
  and upper-leap condition;
- no leap larger than twelve semitones;
- no adjacent sounding-pitch gap larger than twelve semitones;
- no whole-sonority L2 displacement above twelve semitones per transition;
- no reversal of established voice ordering;
- every voice inside its declared range.

These are executable package semantics. They are not a complete codification
of eighteenth-century practice. In particular, the tutorial does not
algorithmically check tendency-tone resolution, chord doubling, phrase
cadence type, suspension grammar, text accent, or melodic climax.

The University of Puget Sound describes
[voice leading](https://musictheory.pugetsound.edu/mt21c/VoiceLeading.html)
as the melodic motion of voices involved in harmonic progressions. That is
why Neume projects the *full history* of each candidate into the checker.
Testing each vertical chord alone would miss every parallel, hidden interval,
and leap.

## Do not substitute the species rule family

`CounterpointSpec::fux(ranges)` is available, but it means something different.
Its named rules reduce the maximum leap, require contrary stepwise resolution
after larger leaps, and check dissonance preparation. Those rules support a
species-counterpoint adapter. They do not turn this homophonic half-note
exercise into a faithful traversal of Fux's five pedagogical stages.

The [1725 primary source](https://imslp.org/wiki/Gradus_ad_Parnassum_%28Fux%2C_Johann_Joseph%29)
and the [Puget Sound overview](https://musictheory.pugetsound.edu/mt21c/SpeciesCounterpoint.html)
are useful starting points before authoring a species tutorial. Keep the
package enum split; do not delete it and apply one universal “counterpoint”
boolean.

## Tune preference without weakening legality

`global_motion_weight = 2` multiplies the exact soft cost for summed voice
displacement. It can change which legal alto notes win. It cannot make an
illegal path acceptable.

That separation is essential:

```text
hard rule failure        candidate is removed
soft motion difference  candidate stays; exact cost affects ranking
```

Try setting the weight to `0`. The engine still returns a legal path, but a
deterministic tie break may select different open alto pitches. Restore `2`
before continuing.

[Previous: write melody and harmony](./01-melody-and-harmonic-frames.md) ·
[Next: select the global path](./03-global-realization.md)
