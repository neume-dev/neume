# Author the twenty-four-bar harmonic route

Time budget: about twenty minutes.

The composition starts with chord identity and relation, not MIDI notes.
`ChordSymbol::parse` retains spelling and alterations in `TonalChord`. The
piece uses minor ninths, thirteenths, major ninths, a secondary dominant, a
fully diminished connector, a half-diminished predominant, and an altered
dominant. None of those symbols dictates register or voicing.

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/tonal_jazz_tutorial.rs:afterglow_form}}
```

## Read the form as three sentences

Bars 1-8 establish the main sentence:

```text
Dm9 | G13 | Cmaj9 | A7(b9) |
Dm9 | G13 | Cmaj9 | A7(b9) |
```

The first three bars make a ii-V-I route in C. `A7(b9)` then points back
toward D minor as an applied dominant. The broad `Dominant` enum value records
what this piece asks the chord to do; it does not erase the more specific
secondary relation, nor does it claim a single possible hearing.

Bars 9-16 vary the sentence. `C#dim7` connects C-major space to D minor by
chromatic voice-leading before two tonic bars create room:

```text
Dm9 | G13 | Cmaj9 | C#dim7 |
Dm9 | G13 | Cmaj9 | Cmaj9  |
```

Bars 17-24 move briefly through E minor, continue around the cycle, intensify
the final dominant, and settle:

```text
F#hdim7 | B7(b9)     | Em9   | A13   |
Dm9      | G7(b9,#5) | Cmaj9 | Cmaj9 |
```

This is an original route assembled from familiar harmonic materials. It is
not a reharmonization or transcription of a standard.

## Why build a graph for an authored form?

The graph may look elaborate when every node has one outgoing edge, but it
keeps options open at the correct layer:

- a later revision can add weighted alternate endings without changing chord
  or voicing types;
- every edge can carry a functional interpretation or an executable tonal
  transform;
- a seed path makes a branched walk reproducible;
- chord identity, relation, and realization stay separately inspectable.

The recipe scope says exactly what it claims: an original electronic study
with broad functional labels in C major. The scope is metadata, not a
classifier.

## Inspect before realizing

The test asserts twenty-four chords and twenty-three traversed relations.
Try printing the canonical symbols:

```rust,ignore
let form = afterglow_form()?;
let symbols = form
    .iter()
    .cloned()
    .map(ChordSymbol::from)
    .map(|symbol| symbol.emit())
    .collect::<Vec<_>>();
```

Now inspect pitch-class realization separately:

```rust,ignore
let pcs = form[0].realize().pitch_classes();
assert_eq!(pcs, [0, 2, 4, 5, 9].into());
```

That set answers “which 12-EDO pitch classes does `Dm9` make available?” It
does not answer “which notes should a pianist play?”, “which tone belongs on
top?”, or “how should the chord enter rhythmically?” The next chapter answers
only the keyboard-placement part.

## Research connection

Berklee's
[jazz-piano course outline](https://online.berklee.edu/courses/jazz-piano)
places ii-V-I interpretation, tensions, voice leading, bass lines, comping,
melodic interpretation, and arranging in distinct lessons. Neume's type
boundaries reflect the same practical warning: a chord label is not yet an
arrangement or a performance.

[Previous: tutorial overview](./index.md) ·
[Next: select a global keyboard path](./02-global-voicing.md)

