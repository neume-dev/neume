# 1. Split a Complete Figure

Time budget: about twenty-five minutes.

You will derive two non-overlapping event streams from one eight-event figure. The source remains visible, and the named `role` scheme preserves the relation between the two outputs.

## Understand complementary timing

The ISBI Bandung study [“Garap Kotekan Gamelan Bali: Ngempat dan Neluin”](https://jurnal.isbi.ac.id/index.php/Prosiding/article/download/3167/1787) defines kotekan in terms of pitches filling and interweaving with one another in measured rhythmic, temporal, and melodic space. It says the practice is usually realized by two or sometimes three capable performers with different pitch arrangements. Its abstract adds that the tonal material comes from the main melody and is shaped through patterned motifs, harmony, dynamics, instrumental function, and aesthetic choice.

Vitale's [kotekan article in the American Gamelan Institute's *Balungan*](https://gamelan.org/wp-content/uploads/2025/08/v_4_2_Kotekan_the_technique_of_interlocking_parts_in_Balinese_music_Vitale.pdf) gives a useful visual description: one player may perform every other tone or groups of two or three, while other players fit complementary material into the spaces. That description supports the narrow mechanism in this chapter. It does not imply that alternating indexes are a complete account of kotekan.

## Write the canonical program

Canonical file: [`examples/book/balinese/01-polos-sangsih.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/balinese/01-polos-sangsih.neu)

```neume
{{#include ../../../../examples/book/balinese/01-polos-sangsih.neu}}
```

Validate the file:

```text
cargo run -p neume-cli -- parse examples/book/balinese/01-polos-sangsih.neu
```

The source figure has eight evenly spaced MIDI events. Both voices receive the same figure and ask the registry for a different named role.

## Trace the phase sets

The scheme uses an eight-pulse cycle. For this complete source:

| Source phase | MIDI pitch | Selected role |
| --- | --- | --- |
| 0 | 60 | `polos` |
| 1 | 62 | `sangsih` |
| 2 | 64 | `polos` |
| 3 | 65 | `sangsih` |
| 4 | 67 | `polos` |
| 5 | 69 | `sangsih` |
| 6 | 71 | `polos` |
| 7 | 72 | `sangsih` |

The resulting event sets are disjoint. If you merge their onset phases, you recover all eight source phases. This gives the software model a testable invariant: complementary extraction neither duplicates nor drops an eligible phase.

The two buses make the roles separately audible and inspectable. Distinct MIDI channels do not represent paired Balinese instruments or paired tuning. They simply keep the scheduled streams apart.

## Preserve the abstraction

You could manually write `"60 64 67 71"` and `"62 65 69 72"` as two unrelated voices. Do not do that here. The literal version discards three important facts:

1. both parts were derived from one complete figure;
2. selection follows a named phase scheme;
3. their complementarity can be checked automatically.

The `role` lens retains those facts in the source. That is useful for editors, analysis tools, and future scheme improvements. Wiring the registered operation also avoids scattering duplicated partition logic across compositions.

## Do not overread “polos” and “sangsih”

The even/odd table is a scheduler behavior, not a universal theory. The ISBI paper's diagrams and discussion include alternating and shared attacks, pitch relationships, and cases in which parts exchange position according to the course and stress of the core melody. Vitale describes varied groupings of notes rather than a single permanent alternation.

Therefore, do not conclude that:

- polos always means onbeat;
- sangsih always means offbeat;
- the parts never coincide;
- one role is always lower and the other higher;
- any complementary hocket is kotekan.

Neume's scheme has those specific phase sets because a deterministic registry needs a concrete rule. Its names indicate intended use, while the limitations prevent the rule from becoming a false definition.

## Timbre and embodiment are missing

Vitale describes gangsa damping as rhythmically exact work. A note must end at the right moment so it neither masks the following attack nor leaves an unwanted hole. He also connects kotekan's complementary polarity with the paired pengumbang and pengisep tuning whose frequency differences produce acoustic beating.

The default synth does not model either feature. MIDI note-off duration is not a player's damping gesture, and channel separation is not paired tuning. Even a more realistic synthesizer would still omit bodily coordination, ensemble sound, local instrument construction, and oral pedagogy.

Use this program to inspect phase complementarity. Use recordings, instruments, and teachers to learn kotekan.

[Next: inspect four roles without renaming ngempat](./02-four-roles-and-ngempat.md)
