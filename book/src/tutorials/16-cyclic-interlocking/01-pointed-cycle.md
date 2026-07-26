# Point a sixteen-pulse melodic cycle

Time budget: about twenty minutes.

Start with one complete cycle before thinking about form or instrumentation.

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/cyclic_interlocking_tutorial.rs:bronze_cycle}}
```

`CycleForm::new` receives:

- 120 ticks per pulse;
- two groups of eight pulses;
- phase zero as the marked anchor;
- an anchor and a secondary stressed class.

At 480 PPQ and 96 BPM, one pulse lasts an eighth-note, one sixteen-pulse cycle
lasts 2.5 seconds, and the marked phase returns without changing tempo.

## Distinguish ring, grouping, and point

These three facts are related but not identical:

```text
ring       0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15
groups     [-------------] [---------------------]
point      ^
```

- The ring supplies phase arithmetic.
- `[8, 8]` supplies a two-part internal grouping.
- The anchor selects phase zero as a structural origin.

Rotating event data without rotating the point changes the relationship
between contour and boundary. Changing only the group vector changes
punctuation interpretation without changing event ticks.

## Author a contour, not one repeated key

The source contains sixteen changing pitch coordinates:

```text
69 71 70 73 71 74 73 70 | 71 73 74 76 74 73 71 70
```

They are not asserted to be Balinese notation. In the audio target, consecutive
key numbers index consecutive degrees of a representative seven-degree pelog
table, so these values become degree coordinates around reference key 69. In
the exported Standard MIDI File, they remain ordinary note numbers because
that file contains no tuning messages.

The contour rises toward phase 11 and returns before the next anchor. This
makes the eventual interlock melodic: complementary parts share one moving
line instead of alternating a single pitch.

## Keep pitch outside the cyclic carrier

`CycleForm` knows nothing about MIDI, pelog, harmony, or tuning. The separate
`Pattern<MidiEvent>` is a concrete authored cycle passed to the package's MIDI
adapter.

That boundary is intentional. A future tradition package could feed the same
cycle hierarchy with:

- instrument-key identities instead of MIDI pitches;
- performer gestures;
- unpitched drum strokes;
- frequency ratios;
- control messages;
- an analysis of a recorded performance.

The universal cyclic structure should not need a new type for each case.

## Why the source is not yet kotekan

Wayne Vitale's article explains that the fast layer elaborates a slower core
melody and is realized through complementary parts, often in patterns more
complex than simple alternation. Our sixteen events are only the unsplit
authored source for a target.

The later chapters will add:

- a slower four-tone core;
- two attack-owning roles;
- cycle and midpoint punctuation;
- a density arc;
- paired metallic realization.

Do not call the source array a kotekan by itself.

## Check invariants early

Construction rejects:

- zero pulse duration;
- empty or inconsistent grouping;
- an anchor outside the ring;
- source events starting outside the cycle.

The test asserts sixteen phases and source events. Later plan construction
will additionally prove that role ownership covers this grid exactly.

[Next: shape hierarchy and density](./02-hierarchy-and-density.md)

