# Compose *Bronze Flower*, a cyclic interlocking ensemble

In this tutorial you will compose a thirty-second electronic ensemble study
whose activity opens, flowers, and recedes over twelve complete cycles. Two
parts share the fast attacks without collision. A slower core melody and two
levels of boundary punctuation make the hierarchy audible. The built-in synth
renders a metallic, unequally tuned, paired texture to WAV; the same target
events are exported as a Standard MIDI File.

The study is informed by Balinese gong kebyar and Wayne Vitale's account of
*kotekan*, but it is not a Balinese composition, transcription, or virtual
gamelan. Its title, *Bronze Flower*, acknowledges Vitale's account of a
Balinese metaphor: fast elaboration as flowers, slower core melody as
branches, and punctuating gong and bass tones as the trunk.

The universal package remains tradition-neutral. Through its concise language
surface you will use:

- `CycleForm` for a grouped pulse ring with a marked phase;
- `CycleHierarchy` for nested, complete-cycle sections;
- exact `DensityLevel` values inside a fixed cycle;
- `EnsembleOp` for stable role identities;
- `ComplementaryRole` for collision-checked phase ownership;
- `BoundaryStroke` for levelled punctuation;
- `ensemble_capabilities` to declare the target's global part capacity;
- `realize(..., with=ensemble())`, which invokes the existing
  `RealizationEngine` and selects the complete ensemble assignment before
  creating concrete events.

## Research before abstraction

Wayne Vitale's
[“Kotekan: The Technique of Interlocking Parts in Balinese Music”](https://gamelan.org/wp-content/uploads/2025/08/v_4_2_Kotekan_the_technique_of_interlocking_parts_in_Balinese_music_Vitale.pdf),
published by the American Gamelan Institute, is the tutorial's central
technical source. It describes complementary subsets that form a continuous
figuration, but it also rejects the beginner's temptation to treat kotekan as
the whole music: the rapid layer elaborates a slower core melody and meets it
at structural points.

The [Bali 1928 Archives](https://bali1928.net/recordings/) provide restored
historical recordings made while kebyar was emerging. Smithsonian Folkways'
[Bali: Court Music and Banjar Music](https://folkways.si.edu/bali-court-music-and-banjar-music/world/music/album/smithsonian)
provides another listening path and foregrounds collective musical work.

Listen to those sources before and after the synthetic artifact. The
difference is part of the lesson.

## Why this is not an interlocking drill

An isolated odd/even rhythm would demonstrate attack partition and little
else. *Bronze Flower* has four simultaneous temporal levels:

```text
form         opening           center                 return
cycles       3                 6                      3
density      1/2               1                      1/2
core         four slow tones per cycle
interlock    polos + sangsih own complementary attacks
boundary     midpoint marker + cycle anchor
```

The listener can hear increasing activity without the cycle getting shorter,
and can hear the cycle remain pointed while the melodic contour moves.

## What the audio target adds

The package treats MIDI pitches and channels as output coordinates, not
universal musical structure. The listening target adds:

- Neume's built-in `fm_bell`, `glass_bell`, `fm_bell_chain`, `bell`, and
  `evolving_bell` presets;
- the built-in representative `pelog` tuning table;
- a lower and upper copy of each interlocking role;
- a seven-hertz split at the reference key to make paired beating audible;
- a slower core layer and four seconds of resonance after the last cycle.

The National Museum of Asian Art's
[discussion of an American gamelan's acoustic design](https://asia.si.edu/research/essays/baumbusch/)
is useful because it treats tuning as a compositional and instrument-building
decision rather than a universal table.

Our target remains approximate. Real Balinese ensembles are tuned as sets by
specialists; tunings vary; paired beating rates and stretched registers are
not captured by cloning one software table and changing two reference
frequencies.

## Follow the tutorial

1. [Point a sixteen-pulse melodic cycle](./01-pointed-cycle.md)
2. [Shape a density arc with complete cycles](./02-hierarchy-and-density.md)
3. [Split roles and realize the whole ensemble](./03-roles-and-realization.md)
4. [Render the cycle flower](./04-render-and-listen.md)

The main composition fragments are included from
`examples/book/cyclic-interlocking/cycle-flower.neu`. Advanced target-design
fragments remain included from
`crates/neume-book-tests/tests/cyclic_interlocking_tutorial.rs`.

Run both executable contracts:

```text
cargo test -p neume-book-tests --test cyclic_interlocking_dsl_tutorial
cargo test -p neume-book-tests --test cyclic_interlocking_tutorial
```

## Model and authenticity limits

The package validates finite authored cycles, rational density, phase
ownership, hierarchy, boundary placement, target capacity, and structural
correspondence. It does not model:

- named kotekan types or their derivation rules;
- damping and mallet technique;
- actual gangsa, reyong, kendang, or gong acoustics;
- performer cueing, rehearsal, leadership, or interpersonal timing;
- dance, ceremony, banjar organization, repertoire, or cultural meaning;
- one ensemble's tuning, register stretch, or ombak profile;
- the relationship between compositional form and a particular performance
  context.

The internal names `polos` and `sangsih` point to the research context, but the
implemented rule is only an even/odd attack partition. Passing its tests does
not authenticate a kotekan.
