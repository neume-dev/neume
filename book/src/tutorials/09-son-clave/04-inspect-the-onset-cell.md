# 4. Inspect the onset cell

Time budget: about fifteen minutes.

`punctuate` is the right entry point when you want the project's named
punctuation data. `onsets` is the right entry point when you want to inspect,
transform, or compare an explicit Boolean phase ring. This final chapter uses
the second view.

## Run the analytical cell

```neume
{{#include ../../../../examples/book/son-clave/04-onset-map.neu}}
```

The mask `1001001000101000` contains five `1` values in sixteen phases. Its
successive cyclic intervals are 3, 3, 4, 2, and 4, the son-clave interval
string used in Díaz's timeline analysis
([Díaz 2017](https://journal.iftawm.org/previous/vol6no1/diaz/)).
Read it as two eight-phase sides:

```text
10010010 | 00101000
three    | two
```

This compact cell is a common analytical encoding of 3-2 son clave. It is
useful for comparing rotations and onset sets. It does not preserve instrument
technique, microtiming, ensemble function, or the social knowledge through
which son is learned.

Play and export it:

```text
cargo run -p neume-cli -- play examples/book/son-clave/04-onset-map.neu
cargo run -p neume-cli -- export -i examples/book/son-clave/04-onset-map.neu -o /tmp/son-clave-onsets.mid -f midi
```

## Derive the opposite orientation

Rotating the cell by eight phases exchanges its sides:

```text
00101000 | 10010010
two      | three
```

In a scratch copy of the complete example, replace the mask with
`0010100010010010`. Parse and play again. This operation is useful
mathematically, but the label 2-3 becomes musically meaningful only when the
rest of a phrase establishes that orientation.

## Choose the abstraction by intent

Use `punctuate(:son_clave_3_2)` when:

- The named son-clave registry entry is part of the composition's meaning.
- You want the source stroke vocabulary and registry inspection.
- You want registry improvements to reach the composition.

Use `onsets("1001001000101000", note, velocity)` when:

- The Boolean phase set is the thing you are teaching or transforming.
- You need a visible mask for analysis.
- You are making an explicitly labeled reduction.

Do not copy the registry into a private event list merely to avoid the
abstraction. The named data exists so multiple consumers can agree.

## Limits you should carry forward

This tutorial has not taught Cuban son performance. It has taught how Neume
represents one named rhythmic relationship. Keep these limits attached to any
piece you build from it:

- Son is music and dance, not a five-bit identity. UNESCO's description
  foregrounds performers, dancers, improvisation, oral transmission, and
  community
  ([UNESCO](https://ich.unesco.org/en/RL/the-practice-of-cuban-son-02299)).
- Son clave is not a synonym for rumba clave, a bell pattern, salsa as a whole,
  or every African-diasporic timeline.
- 3-2 and 2-3 are orientation concepts. A rotated mask alone does not explain
  how an ensemble phrases.
- Formal alignment rules are models, not grounds for declaring localized
  practice defective. Díaz explicitly argues for plural clave theories
  ([Ethnomusicology 68.2](https://doi.org/10.5406/21567417.68.2.05)).
- Historical claims about son's origin are contested and more complex than a
  single rural-to-urban story
  ([Manuel 2009](https://academicworks.cuny.edu/jj_pubs/315/)).

## Where to go next

Build a two-bar study in a scratch file and add one musical voice at a time.
For each addition, ask whether you are merely placing notes near clave strokes
or whether you have evidence for an idiomatic relationship. For the latter,
work with recordings, teachers, dancers, and tradition-specific scholarship.

For Neume mechanics, continue with:

- [Reference: lenses](../../reference/lenses.md)
- [Reference: mini-notation](../../reference/mini-notation.md)
- [Explanation: representing traditions](../../explanation/representing-traditions.md)

Return to [Son clave as a two-sided cycle](./index.md).
