# 2. Four Roles and the Ngempat Boundary

Time budget: about thirty minutes.

You will use Neume's four-role `kotekan_empat` scheme. The central lesson is semantic discipline: a four-way phase partition is not the same thing as the ngempat model of pitch interweaving documented by Balinese music researchers.

## What the source says about ngempat

Christiana and Adi's [ISBI Bandung study](https://jurnal.isbi.ac.id/index.php/Prosiding/article/download/3167/1787) distinguishes ngempat and neluin as broad models. Ngempat involves four-note material, while neluin involves three-note material. The paper goes on to discuss patterned motifs, relations to the core melody, alternating and shared strokes, harmonic relationships, dynamics, instrumental resources, and garap.

That description is about more than the number of performers or scheduler lanes. “Empat” means four, but the shared numeral does not make every four-part algorithm an implementation of ngempat.

Neume's `kotekan_empat` currently takes one eight-phase source and distributes its phases across four names. It does not analyze four-note pitch material. It does not choose notes from a pokok or bantang gending. It does not implement ngempat-ngempyung harmony. Its exact, defensible name is “the registered four-role phase partition.”

## Write the canonical program

Canonical file: [`examples/book/balinese/02-four-role-partition.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/balinese/02-four-role-partition.neu)

```neume
{{#include ../../../../examples/book/balinese/02-four-role-partition.neu}}
```

Schedule it:

```text
cargo run -p neume-cli -- parse examples/book/balinese/02-four-role-partition.neu
```

The program is intentionally redundant at the voice level. Each voice shows the same source, same scheme, and distinct role. This makes the partition inspectable without introducing a second mechanism.

## Inspect the registered partition

The four roles select:

| Role | Retained phases | Retained pitches in this source |
| --- | --- | --- |
| `polos_a` | 0, 4 | 60, 67 |
| `sangsih_a` | 1, 5 | 62, 69 |
| `polos_b` | 2, 6 | 64, 71 |
| `sangsih_b` | 3, 7 | 65, 72 |

All four sets are disjoint. Their union is the complete eight-phase source. Extensionally, these four phase sets equal the result of a conceptual two-stage split: divide the original into even and odd phases, then divide each set again. The running program does not perform or record that derivation. It calls the registered four-role scheme directly, so the schedule carries the resulting phase membership but no nested-split provenance.

Inspect the live registry with:

```text
cargo run -p neume-cli -- genres role-schemes show kotekan_empat
```

This is particularly important if the scheme evolves. The tutorial describes the implementation shipped with this version, not an eternal definition.

## Why use four roles at all?

As software, the four-way split is useful for:

- assigning complementary phase subsets to distinct buses;
- comparing the direct partition extensionally with a conceptual nested split;
- testing that roles cover a complete figure without overlap;
- giving future ensemble operations explicit inputs;
- preserving derivation instead of copying four literal mini-notation strings.

None of those purposes requires claiming ethnographic completeness.

The abstraction also creates a clean extension point. A future tradition-specific operation could combine a phase partition with pitch constraints derived from a named core melody, authenticated ngempat or neluin pattern vocabularies, instrument ranges, shared-attack rules, and damping plans. It should build on the role machinery rather than delete it. The current role scheme already solves identity, partition, and composition concerns.

## A model-name warning

Names influence users. Because the registry uses `kotekan_empat`, documentation must say what the function does and what it does not do. Renaming the musical concept away would avoid responsibility but also discard the intended connection. Treating the connection as complete would spread misinformation. The better approach is to wire the abstraction, cite the practice, and maintain a visible boundary.

For this chapter:

- “four-role partition” refers to the Neume operation;
- “ngempat” refers to the Balinese pitch and garap model discussed by Christiana and Adi;
- the program demonstrates the former and makes the gap from the latter explicit.

## An experiment that reveals the gap

Listen to each bus separately, then all four together. The merged stream reconstructs the scalar MIDI figure. That result is mathematically neat, but its pitch motion was chosen before any role extraction. The roles exercise no melodic agency.

Now read the [ISBI paper's abstract](https://jurnal.isbi.ac.id/index.php/Prosiding/article/download/3167/1787) again. It says material comes from the main melody and is processed with attention to harmonic system, heterophonic texture, dynamics, instrumental ornamentation, aesthetic taste, technique vocabulary, and available space and time. Nearly every item lies outside the current scheduler rule. The comparison turns a limitation into a concrete design backlog rather than a vague disclaimer.

[Next: put the interlock around a core](./03-core-melody-and-limits.md)
