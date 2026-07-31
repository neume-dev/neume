# 2. Weave Four Computational Threads

Time budget: about forty-five minutes.

`Four Threads, One Flower` distributes each evolving eight-pulse source among
four electronic lanes. The slower core and final boundary prevent the result
from becoming an abstract phase test. The lesson is both compositional and
semantic: Neume's four-role scheme is useful, but it is not the documented
ngempat practice.

## Keep ngempat larger than the numeral four

Christiana and Adi's
[ISBI study](https://jurnal.isbi.ac.id/index.php/Prosiding/article/download/3167/1787)
discusses ngempat and neluin as pitch and *garap* models involving four-note
and three-note material. Their account includes motivic vocabulary,
relationship to the pokok or bantang gending, alternating and shared attacks,
harmonic relation, dynamics, instrumental resources, musical space, and
aesthetic judgment.

`kotekan_empat` does none of that. It maps phases 0/4, 1/5, 2/6, and 3/7 to
four named outputs. “Empat” is mnemonic for the number of lanes; it does not
turn the algorithm into ngempat.

## Read and play the composition

Canonical file:
[`examples/book/balinese/02-four-role-partition.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/balinese/02-four-role-partition.neu)

```neume
{{#include ../../../../examples/book/balinese/02-four-role-partition.neu}}
```

Play it:

```text
cargo run --release -p neume-cli -- play examples/book/balinese/02-four-role-partition.neu --audio-profile /path/to/studio.toml
```

On the first pass, listen to the composite sparkle. On the second, choose one
position in the stereo field and hear that its stream contains only two
attacks per bar. On the third, follow `core_path` and the final long bell.

## Trace one bar through the scheme

Every `flower_*` binding is constructed as one explicit bar. Four `role`
transforms derive four sparse views:

| Role | Registered phases | Stereo area |
| --- | --- | --- |
| `polos_a` | 0, 4 | far left |
| `sangsih_a` | 1, 5 | far right |
| `polos_b` | 2, 6 | center-left |
| `sangsih_b` | 3, 7 | center-right |

The four phase sets are disjoint and cover the source. The code repeats this
derivation for each changing bar, then concatenates like roles into phrase
lanes. This is more verbose than copying four finished patterns, but it
retains the facts that all lanes share a source and that one registered
scheme owns the partition.

Inspect the executable registry:

```text
cargo run -p neume-cli -- genres role-schemes show kotekan_empat
```

## Make sparse parts cohere perceptually

Four two-attack lanes can sound like isolated pings. The arrangement gives
them common direction:

- all derive from the same four source contours;
- all receive related four-bar swell shapes;
- paired left/right placement reveals the interleaving;
- the slower core outlines the same departure and return;
- one distinct boundary bell closes the phrase.

The presets distinguish attacks without implying instruments:

- `fm_marimba` and `fm_bell` form the outer pair;
- `micro_pluck` and `glass_bell` form the inner pair;
- per-bus gain keeps the glassy tails from masking the dry attacks;
- a short wide room binds the composite while retaining articulation.

The result should feel like one changing surface assembled from sparse
threads. If it sounds like four metronomes, reduce the listening problem:
solo two adjacent roles, then restore the core, then all four.

## What this composition still cannot say

The source flowers were authored independently of the core. No constraint
selects pitch material from a bantang gending. There are no shared high-role
attacks, no documented ngempat pattern, no damping plan, and no paired
instrument tuning.

Vitale's
[kotekan article](https://gamelan.org/wp-content/uploads/2025/08/v_4_2_Kotekan_the_technique_of_interlocking_parts_in_Balinese_music_Vitale.pdf)
shows that real patterns involve much more than lane count, including melodic
direction and pattern-specific relationships. The four-way example should
therefore be described exactly as an original electronic composition using a
registered phase partition.

## Why preserve the abstraction

The role scheme already solves identity, phase ownership, derivation, and
coverage. A future ngempat-aware operation should build around it with
sourced pitch vocabularies, shared-attack rules, core-derived constraints,
instrument ranges, damping, and provenance. Replacing it with four literals
would make the current sound easier to copy but the future model harder to
extend.

[Next: develop the core-and-interlock relationship over eight bars](./03-core-melody-and-limits.md)
