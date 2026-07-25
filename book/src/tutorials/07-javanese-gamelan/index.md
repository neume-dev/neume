# Javanese Gamelan: Cycles, Density, and Honest Models

Time budget: about ninety minutes, divided into three chapters.

This tutorial builds three small, runnable studies of Central Javanese gamelan concepts. The goal is not to make a laptop impersonate a gamelan. The goal is to learn how Neume can represent three limited, inspectable relationships:

1. a pointed 32-pulse cycle with named punctuation;
2. a melodic seed elaborated at greater density while its cycle stays fixed;
3. a density transformation paired with a tempo directive.

The finished programs are:

- [`01-colotomic-cycle.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/javanese/01-colotomic-cycle.neu)
- [`02-fixed-cycle-density.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/javanese/02-fixed-cycle-density.neu)
- [`03-cycle-and-tempo-study.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/javanese/03-cycle-and-tempo-study.neu)

Each file is a complete program. Run one with:

```text
cargo run -p neume-cli -- parse examples/book/javanese/01-colotomic-cycle.neu
```

The `parse` command also schedules the program. A zero exit status therefore verifies both syntax and schedulability.

## Start with the musical distinction

The [Smithsonian's program notes for a Yogyakarta gamelan performance](https://asia-archive.si.edu/podcast/javanese-gamelan-music/) describe *gendhing* as formally organized compositions whose repeating cycles are mutually subdivided by gong instruments. The largest cycle is a *gongan*, marked by the gong ageng, while instruments such as kenong and kempul articulate subdivisions. Those notes give a concrete comparison: a ladrang may have 32 beats in a gongan, while longer forms may reach 128.

Sumarsam's open teaching text, [*Theorizing About Music: The Case of Gamelan*](https://sumarsam.faculty.wesleyan.edu/files/2023/01/2_Theorizing_About_Music.pdf), sharpens the vocabulary. Gong ageng, kenong, kempul, kethuk, and kempyang delineate formal gongan structure. “Colotomic” is a term commonly used by Western scholars for that structure, not a claim that Javanese musicians reduce a performance to a mechanical grid. The same text explains that kendhang regulates temporal flow and temporal density, or *irama*, and cues transitions.

These ideas are related but not interchangeable:

| Idea | Question it helps answer | Neume scaffold in this tutorial |
| --- | --- | --- |
| Gendhing and gongan structure | Where are formally significant points in a cycle? | `punctuate(:colotomy_gendhing)` |
| Laya | How fast is temporal flow? | `@bpm` and, narrowly, the `laya` density lens |
| Irama | How do tempo, density, elaboration, and performance practice relate? | `irama(level)` as a tempo-directive model |

The last column is intentionally cautious. Neume's names are interfaces in a software model. They are not definitions of the musical concepts.

## What Neume models, and what it does not

The built-in `colotomy_gendhing` punctuation has one fixed 32-pulse topology. It places `ketuk` every 2 pulses, `kempul` every 4, `kenong` every 8, and `gong` at phase 0. That makes a useful pointed-cycle study, but it is not a catalog of Javanese forms. It does not capture the different structures of ladrang, ketawang, lancaran, mérong, inggah, or regional and repertorial variation.

Likewise, the MIDI pitches in these examples are neutral event labels. A default synthesizer in twelve-tone equal temperament does not reproduce the ensemble-specific tunings of sléndro or pélog, the spectra and decay of bronze instruments, damping technique, pathet, cèngkok, garap, kendhang leadership, vocal parts, or the social practice through which musicians learn and coordinate. Sumarsam explicitly warns that even treating *balungan* as a simple principal melody is a reification: it is a useful reference and learning aid, but gendhing's melodic organization is more complex and depends on collective interpretation.

The tutorial therefore uses `balungan_seed` as a programming name for a short MIDI sequence, not as a claim that the sequence is an authentic balungan or that all other parts can be derived from it.

## Why this is not a kotekan tutorial

Kotekan is taught separately in [Balinese Kotekan: Complementary Parts Without Conflation](../08-balinese-kotekan/index.md). This tutorial does not apply the Balinese `role(:kotekan_polos_sangsih, ...)` scheme to Javanese gendhing. Javanese colotomic articulation, gendhing structure, laya, and irama are not alternative names for Balinese polos and sangsih interlocking. Keeping those abstractions in separate worked examples prevents a convenient software operation from erasing a meaningful musical distinction.

## Route through the tutorial

1. **[Point a cycle](./01-point-the-cycle.md)**. Build and inspect the 32-pulse punctuation model.
2. **[Hold the cycle, change density](./02-density-within-the-cycle.md)**. Use `laya(2, 1)` and learn exactly what the lens transforms.
3. **[Pair density with a tempo directive](./03-tempo-density-and-irama.md)**. Add `irama(2)`, compare it with documented Javanese practice, and identify the model boundary.

The best next step after completing the code is not another lens. Listen to the complete Smithsonian performance, follow one gong cycle at a time, and, if possible, learn from a Javanese musician or ensemble. The programs become more useful when they support attentive listening rather than standing in for it.
