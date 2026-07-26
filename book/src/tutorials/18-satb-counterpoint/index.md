# Compose *Evening Canticle* with checked SATB voice leading

In this tutorial you will compose *Evening Canticle*, an original eight-bar
four-part study. You will author harmonic frames, a soprano melody, a bass
line, and a tenor scaffold. Four alto notes remain open. Neume must select
those notes as part of one legal path, materialize all four structural voices,
and render a synthetic-choir listening target.

```text
bars 1-4    C-G7 | C-G | Dm-Am | G-C
bars 5-8    Am-Dm | G-F | Em-Dm | G7-C
```

Every harmonic frame lasts a half note at the target. The final tonic lasts a
whole note, giving the piece an audible close rather than ending at the instant
of selection.

This tutorial uses the counterpoint package's `satb_plan` notation, which
constructs the existing `CounterpointPlan` rather than a bespoke harmonizer:

```text
authored pitch-class frames + voice anchors + named tradition
                              ↓
                  bounded voice candidates
                              ↓
        named hard rules + exact whole-path motion cost
                              ↓
        selected concrete entities and correspondences
                              ↓
        provenance-aware SATB MIDI materializer
                              ↓
       target dynamics + built-in choir synth + WAV/MIDI
```

## Begin with historical and modeling discipline

SATB is both a practical scoring label and a pedagogical abstraction. Open
Music Theory's
[SATB-style chapter](https://viva.pressbooks.pub/openmusictheory/chapter/chords-in-satb-style/)
describes four-part writing in terms of chord membership, range, spacing,
crossing, and doubling. Its conventional ranges motivate this tutorial's
finite MIDI domains, while its discussion also shows that “a chord” and “four
singable lines” are different problems.

The package keeps two rule families separate:

- `CounterpointTradition::ChoraleVoiceLeading` checks the homophonic SATB path
  used here;
- `CounterpointTradition::FuxSpecies` selects a different named rule set with
  stricter leap resolution and dissonance preparation.

That distinction is historical as well as technical. Johann Joseph Fux's
1725 *Gradus ad Parnassum* teaches species counterpoint through deliberately
restricted rhythmic relationships. The
[original public-domain edition](https://imslp.org/wiki/Gradus_ad_Parnassum_%28Fux%2C_Johann_Joseph%29)
is a primary source; the University of Puget Sound's
[species-counterpoint introduction](https://musictheory.pugetsound.edu/mt21c/SpeciesCounterpoint.html)
summarizes the staged one-against-one, two-against-one, and related exercises.
A later homophonic chorale exercise is not interchangeable with that method.
Neume therefore exposes both abstractions instead of calling every forbidden
parallel “Fux.”

Nor does this tutorial claim to generate a Bach chorale. The DCML
[Bach chorales corpus](https://dcmlab.github.io/bach_chorales/) is valuable
versioned research data, but its maintainers explicitly document provenance
from Ulrich Kaiser's engravings and warn that file conversion introduced
incorrect accidentals. Their
[format guide](https://dcmlab.github.io/bach_chorales/introduction) separates
score, note, measure, chord, harmony, and metadata tables. That is a useful
lesson for software: source identity, editorial state, analysis, and sounding
material should not be collapsed into one “style” payload.

*Evening Canticle* is newly authored for this tutorial. Its passing tests
establish consistency with one explicit rule set; they do not establish
historical authenticity, textual prosody, vocal comfort for a particular
choir, or likeness to Bach.

## What you will learn

You will:

1. represent harmony as prescribed pitch-class frames without choosing
   register;
2. attach pitches to stable bass, tenor, alto, and soprano identities;
3. choose a named tradition and explicit ranges;
4. invoke the registered `satb()` realizer through the generic language form;
5. inspect full voice history and four-branch correspondence;
6. materialize MIDI without losing structural provenance;
7. keep dynamics, articulation, tempo, and synthesis in a target layer.

The complete authored study is
`examples/book/satb-counterpoint/evening-canticle.neu`. Every Neume excerpt
below is included from that file. The executable contract parses, elaborates,
denotes, transforms, realizes, schedules, unparses, reparses, renders, and
inspects the same source. The final target chapter also includes the tested
Rust adapter that shapes dynamics and renders the built-in choir:

```text
cargo test -p neume-book-tests --test satb_counterpoint_tutorial
```

## Follow the tutorial

1. [Write melody and harmonic frames](./01-melody-and-harmonic-frames.md)
2. [Express authorship, range, and rule family](./02-anchors-and-rules.md)
3. [Select and materialize one global path](./03-global-realization.md)
4. [Shape the listening target and render it](./04-render-and-listen.md)

## Verification boundary

The executable contract verifies finite domains, anchor consistency, hard-rule
acceptance, exact path selection, correspondence cardinality, provenance,
validated MIDI events, and valid output files. It cannot evaluate diction,
breath, vowel balance, intonation, conducting, theology, liturgical use,
historical style, or how four people experience singing the lines.
