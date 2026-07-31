# 1. Put Complementary Motion Around a Core

Time budget: about forty minutes.

`Two Hands Around a Core` is a four-bar phrase. A low, slow path gives the
listener orientation; two bright parts interlock around it; a final bell
marks the destination. Every bar changes direction, and the four bars form
one departure-and-return gesture rather than a scalar exercise.

## Hear the practice before the algorithm

Vitale's
[kotekan article](https://gamelan.org/wp-content/uploads/2025/08/v_4_2_Kotekan_the_technique_of_interlocking_parts_in_Balinese_music_Vitale.pdf)
describes complementary parts as an elaboration around a slower melodic core.
It includes varied groupings, relations between pitch and stress, and
convergence; polos cannot be reduced to “always onbeat” and sangsih to
“always offbeat.”

Bakan's
[account of Balinese music pedagogy](https://music.arts.uci.edu/abauer/148_2018/readings/Bakan-Lessons-From-A-World.pdf)
likewise calls kotekan embellishing flowers around a slow-moving pokok. The
metaphor matters: an isolated rapid line is not the musical foundation.

## Read and play the composition

Canonical file:
[`examples/book/balinese/01-polos-sangsih.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/balinese/01-polos-sangsih.neu)

```neume
{{#include ../../../../examples/book/balinese/01-polos-sangsih.neu}}
```

Run:

```text
cargo run -p neume-cli -- parse examples/book/balinese/01-polos-sangsih.neu
cargo run --release -p neume-cli -- play examples/book/balinese/01-polos-sangsih.neu --audio-profile /path/to/studio.toml
```

Listen first to the center: `core_path` moves only twice per bar and returns
to key 50. Then listen across the stereo field. Polos is left, sangsih right;
the complete quick figure exists perceptually between them.

## Compose the source before splitting it

The four `flower_*` bindings are not scales. Each eight-pulse bar changes
contour:

- `flower_a` circles a small region and rises late;
- `flower_b` reaches the phrase's first high point and turns back;
- `flower_c` starts in the middle, crests later, and descends;
- `flower_d` contracts and repeats the final pitch to prepare rest.

Each source uses `bar("...")`. That constructor is important because the role
scheme owns an eight-pulse local cycle. Deriving each role from a one-bar
source keeps those eight registered phases aligned with the intended local
figure. The resulting `polos_*` and `sangsih_*` fragments are then joined with
`>>` into four-bar phrases.

The ergonomic `voices from ... using roles` form remains ideal for exposing
several roles from one figure. Here the composition needs four different
figures before concatenation, so named `role(:scheme, :role)` transforms make
each local derivation explicit and keep the same registry abstraction.

## What the role scheme guarantees

For every source bar:

- `polos` selects phases 0, 2, 4, and 6;
- `sangsih` selects phases 1, 3, 5, and 7;
- their selected phase sets are disjoint;
- their union covers the eight registered positions.

The source pitch on each retained phase passes through unchanged. The scheme
therefore guarantees temporal complementarity, not idiomatic Balinese pitch
choice. The phrase contour was composed first.

## Shape the ensemble, not just the notes

`phrase(:swell, 4, ...)` gives both high streams a four-bar arc. Sangsih uses
a slightly stronger contour but lower gain. Stereo separation makes the
gaps audible without turning the pair into unrelated soloists.

Preset roles are deliberately distinct:

- `harmonic_bell` keeps the core round and slower;
- `fm_marimba` makes polos dry and articulate;
- `fm_bell` gives sangsih a brighter edge;
- `evolving_bell` reserves a longer tail for the final boundary.

The shared reverb is short and damped. Send amounts are low enough that
interlocking attacks remain clear. These are electronic mixing decisions.
The [Grinnell gangsa documentation](https://omeka-s.grinnell.edu/s/MusicalInstruments/item/3437)
explains why they are not a substitute for instrument technique: real bright,
sustaining keys require precisely timed left-hand damping after right-hand
strikes.

## Model boundary

The program does not infer its flowers from `core_path`; you composed both.
It has no shared attacks, damping gestures, paired beating, angsel, kendang
leadership, or authenticated pattern vocabulary. Even/odd selection is the
current software rule, not a definition of polos and sangsih.

The pedagogical achievement is narrower and audible: a changing four-bar
composite line surrounds a slower core and arrives at a boundary.

[Next: make a four-way partition audible without conflating it with ngempat](./02-four-roles-and-ngempat.md)
