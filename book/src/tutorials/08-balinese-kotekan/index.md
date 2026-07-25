# Balinese Kotekan: Complementary Parts Without Conflation

Time budget: about ninety minutes, divided into three chapters.

This tutorial uses Neume's existing `role` abstraction to build deterministic complementary parts. You will write a two-role polos/sangsih study, inspect a four-role partition, and place a slower core melody beside an interlocking elaboration.

The canonical programs are:

- [`01-polos-sangsih.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/balinese/01-polos-sangsih.neu)
- [`02-four-role-partition.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/balinese/02-four-role-partition.neu)
- [`03-core-and-interlock.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/balinese/03-core-and-interlock.neu)

Run any file with:

```text
cargo run -p neume-cli -- parse examples/book/balinese/01-polos-sangsih.neu
```

`parse` also invokes the scheduler, so success checks both the syntax and the named role lookup.

## Begin with the practice, not the algorithm

Whayan Christiana and I Komang Kusuma Adi's 2023 ISBI Bandung study, [“Garap Kotekan Gamelan Bali: Ngempat dan Neluin”](https://jurnal.isbi.ac.id/index.php/Prosiding/article/download/3167/1787), describes kotekan, also called candetan or ubit-ubitan, as interwoven pitches that fill one another. Polos and sangsih are guided by the course of the core melody, or pokok/bantang gending. The study identifies ngempat and neluin as two broad models involving four-note and three-note pitch materials, then emphasizes patterned two- or three-note motifs, heterophonic texture, dynamics, instrumental function, aesthetic judgment, and available musical space.

Wayne Vitale's detailed article, [“Kotekan: The Technique of Interlocking Parts in Balinese Music”](https://gamelan.org/wp-content/uploads/2025/08/v_4_2_Kotekan_the_technique_of_interlocking_parts_in_Balinese_music_Vitale.pdf), likewise describes complementary subsets whose attacks fit around one another. He warns against assuming that kotekan is the piece's underlying core. In the gong kebyar practice he discusses, it is generally an elaboration around a slower melody. He also describes instrument-specific damping and paired tuning as essential to the resulting articulation and shimmer.

Those accounts immediately exceed Neume's phase splitter. The software operation can preserve complementary timing and named roles. It cannot infer appropriate pitches from a bantang gending, choose ngempat or neluin garap, reproduce paired tuning, coordinate damping, embody inherited pattern vocabularies, or exercise a musician's aesthetic judgment.

## What the role schemes actually do

`kotekan_polos_sangsih` defines an eight-pulse cycle:

- `polos` retains phases 0, 2, 4, and 6;
- `sangsih` retains phases 1, 3, 5, and 7.

The parts are disjoint and their union reconstructs the source figure's eight phases.

`kotekan_empat` defines four roles:

- `polos_a` retains phases 0 and 4;
- `sangsih_a` retains phases 1 and 5;
- `polos_b` retains phases 2 and 6;
- `sangsih_b` retains phases 3 and 7.

This second scheme is a four-way computational partition. Its registry name is mnemonic. It must not be equated with the ngempat pitch and garap model described in the ISBI study. Chapter 2 makes that difference explicit.

## Why this is not Javanese colotomy

The previous tutorial uses a Javanese 32-pulse punctuation model and discusses gendhing, gongan structure, laya, and irama. Those are not Balinese names for polos and sangsih. This tutorial does not apply `punctuate(:colotomy_gendhing)` or present Neume's Javanese `irama` directive as a kotekan engine.

Both traditions can involve cycles, multiple temporal layers, and interdependent musicians. Those broad similarities do not make their concepts interchangeable. Separate named abstractions let code express the distinction instead of hiding it in a generic “gamelan” preset.

## Route through the tutorial

1. **[Split a complete figure](./01-split-the-figure.md)**. Derive complementary polos and sangsih phase sets.
2. **[Inspect four roles without renaming ngempat](./02-four-roles-and-ngempat.md)**. Use the existing four-way scheme while keeping its computational meaning separate from documented pitch practice.
3. **[Put the interlock around a core](./03-core-melody-and-limits.md)**. Add a slower core voice and use the gap between model and practice as a design guide.

These exercises are preparation for listening and collaboration. They are not a substitute for learning the instruments, repertory, embodied damping, paired tuning, and ensemble coordination with Balinese practitioners.
