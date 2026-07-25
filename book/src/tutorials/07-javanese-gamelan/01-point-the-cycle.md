# 1. Point the Cycle

Time budget: about twenty-five minutes.

You will create a complete program that realizes Neume's registered 32-pulse colotomic scaffold. Along the way you will distinguish a cycle's formal points from a generic drum pattern and learn how the named punctuation preserves an existing abstraction.

## Hear the form before coding it

Listen to the opening of [Ladrang Sri Widada in the Smithsonian recording](https://asia-archive.si.edu/podcast/javanese-gamelan-music/). The accompanying notes identify the piece as a ladrang with 32 beats in each gongan. They explain that the gong ageng marks the largest cycle and smaller gongs such as kenong and kempul articulate subdivisions. This is a formal relationship among layers, not merely “a gong loop.”

Sumarsam's [gongan-structure discussion](https://sumarsam.faculty.wesleyan.edu/files/2023/01/2_Theorizing_About_Music.pdf) groups gong ageng, kenong, kempul, kethuk, and kempyang at the ensemble's lowest density level and says that their accents delineate the form. It also notes that “colotomic” is Western scholarly terminology. That provenance matters: the term is useful for analysis, but it should not be treated as the musicians' complete theory of gendhing.

## Write the canonical program

Canonical file: [`examples/book/javanese/01-colotomic-cycle.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/javanese/01-colotomic-cycle.neu)

```neume
{{#include ../../../../examples/book/javanese/01-colotomic-cycle.neu}}
```

Save the program at `examples/book/javanese/01-colotomic-cycle.neu`, then run:

```text
cargo run -p neume-cli -- parse examples/book/javanese/01-colotomic-cycle.neu
```

The empty mini-notation string is deliberate. `punctuate` does not need a prewritten note stream. The registered punctuation supplies its own named strokes and locations over its registered cycle. This is preferable to copying 32 hand-authored note or rest tokens because the musical relationship remains visible in the source and centrally maintained in the genre registry.

## Read the program as a model

The three directives establish a label, a base tempo, and a one-bar arrangement span. The channel-10 bus selects the engine's percussion route. The voice expression then asks the scheduler to look up `colotomy_gendhing` and realize its stroke assignments.

The current registry contains these phase rules:

| Registered stroke | Phases in the 32-pulse model | Velocity |
| --- | --- | --- |
| `ketuk` | 0, 2, 4, ..., 30 | 76 |
| `kempul` | 0, 4, 8, ..., 28 | 86 |
| `kenong` | 0, 8, 16, 24 | 100 |
| `gong` | 0 | 120 |

Several strokes coincide at phase 0. That is how the pointed hierarchy is represented: the cycle boundary can carry lower-level subdivisions as well as its unique highest-level marker. The arrangement is not flattened to “one hit wins.”

Neume derives the kenong phases through its existing cyclic-tower abstraction. This is one reason to use `punctuate(:colotomy_gendhing)` instead of replacing it with a literal pattern. The registry connects named musical data to a checked cycle representation, and later improvements to stroke binding or visualization can reuse that structure.

## Inspect rather than assume

The CLI can show the registered punctuation:

```text
cargo run -p neume-cli -- genres punctuations show colotomy_gendhing
```

Use that command whenever a tutorial and your installed Neume version disagree. The registry is executable truth for the software. The source literature is the authority for claims about the musical practice. Neither should silently substitute for the other.

A useful listening exercise is to count four groups of eight while the program runs. Treat the final count as the approach to the cycle boundary, even though the registry represents its gong at phase 0. This avoids a common notation trap: a cyclic boundary is simultaneously the close of one traversal and the opening of the next. Phase numbering is a computational convention, not a statement about how musicians verbally count the form.

## Deliberate limitations

This file should not be labeled “a gendhing.” It has no authenticated balungan, pathet, laras, kendhangan, instrumental garap, vocal layer, formal sections, or transition practice. It is a 32-pulse punctuation study.

The [Smithsonian notes](https://asia-archive.si.edu/podcast/javanese-gamelan-music/) themselves demonstrate why the limitation matters. They contrast a 32-beat ladrang with a 16-beat ketawang, long cycles up to 128 beats, and a short 4-beat srepegan. One hard-coded 32-pulse map cannot stand for all of them. Even within the 32-pulse family, actual instrumentation and stroke placement require more specificity than this registry entry currently exposes.

The synthesized timbres are also diagnostic stand-ins. Channel 10 maps names to general MIDI-like percussion pitches. It does not reproduce a gong ageng's spectrum, the decay and damping of the instruments, an ensemble's tuning, or the physical balance of a shared set of instruments.

## A responsible extension

Do not “improve” the example by adding arbitrary pentatonic notes and naming the result sléndro. Instead, preserve this punctuation voice and add a second voice only when you can state where its musical material came from and what its limitations are. Chapter 2 uses an explicitly artificial MIDI seed for that reason. It demonstrates a scheduler transformation without presenting the notes as repertory.

The abstraction boundary is now clear:

- `punctuate` answers where this registered model places named structural strokes;
- the cycle registry answers how phases are organized;
- neither answers how a Javanese ensemble realizes a gendhing in performance.

[Next: hold the cycle and change density](./02-density-within-the-cycle.md)
