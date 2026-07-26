# Derive row forms through checked actions

Time budget: about twenty minutes.

The familiar twelve-tone operations are exact transformations, not string
labels attached after the fact:

- **Tn** adds `n` modulo twelve to every pitch class;
- **In** maps each pitch class `x` to `n - x` modulo twelve;
- **R** reverses tuple order without altering pitch classes;
- **Mn** multiplies each pitch class by `n` modulo twelve.

Neume represents a complete affine/order operation with `SerialOperation`.
Applying it to `OrderedSeries` delegates to the checked group action in
`neume-cat`. That gives operations identities, composition, and inverses
rather than a bag of unrelated array functions.

## Derive a family

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/snippets.rs:serial_row_forms}}
```

The composite operation combines translation, inversion, retrograde, and a
multiplicative unit. The assertion

```text
row.apply(g).apply(g.inverse()) == row
```

is an executable structural claim. It is stronger than comparing labels and
more general than writing a bespoke “undo” function for each transform.

For the tutorial row, three directly audible relatives begin:

| Form | Opening pitch classes | What changes |
|---|---|---|
| P0 | `0, 1, 4, 2 …` | source order and level |
| I3 | `3, 2, 11, 1 …` | ordered intervals reverse direction about sum 3 |
| M5 | `0, 5, 8, 10 …` | each pitch class is multiplied by 5 |
| R | `10, 11, 5, 3 …` | positions reverse |

The inversion parameter is an axis expressed as a pitch-class sum. This
convention is exact and computationally convenient, but it is not a claim
about a physical mirror line on a staff.

## Why multiplication is partial

Multiplication only stays invertible when its multiplier is a unit modulo
twelve: `1`, `5`, `7`, or `11`. Multiplying by 6 would collapse several
different pitch classes onto the same result. The package rejects that request
as a `NonUnitMultiplier` instead of pretending it belongs to the same group of
reversible operations.

This does not mean that non-invertible mappings are musically forbidden. It
means they are a different transform class with different laws. A future
many-to-one projection should say so in its type and diagnostics rather than
being smuggled into an invertible action.

Stephen Heinemann's
[study of pitch-class multiplication](https://academic.oup.com/mts/article-pdf/20/1/72/3932405/20-1-72.pdf)
distinguishes several compositional practices gathered under the word
“multiplication.” The operation here is specifically element-wise
multiplication modulo twelve by an invertible unit. It does not claim to
implement every procedure discussed in that literature.

## Transform structure before realization

At this stage, the values still contain no MIDI pitches, note onsets, or
velocities. That is intentional.

Suppose the opening 0 eventually sounds as middle C. `I3` beginning on pitch
class 3 could be realized as E-flat below, E-flat above, or several E-flats in
different voices. The structural operation determines the pitch-class
relationship. A realization policy later decides which concrete pitches make
sense for an instrument, register, and texture.

Keeping those stages separate has two practical benefits:

1. You can change orchestration without re-authoring the row logic.
2. You can verify that a MIDI result realizes the intended form instead of
   treating the MIDI numbers as the only source of truth.

## Avoid the row-form parade

A weak demonstration plays P, I, R, and RI as four evenly timed scales. It
proves that array functions work but says little about composition. Before
moving on, assign each form a role:

- P0: the source phrase;
- I3: an overlapping answer;
- M5: a contrasting central region;
- R: a return that remembers the source by reversal.

Those roles will determine overlap, rhythm, register, and dynamics in the
final chapter. The relationship remains exact, but the forms do not have to
appear as isolated twelve-note blocks.

## Experiment

Change the composite operation in a local copy:

```rust,ignore
let operation = SerialOperation::new(2, false, true, 7)?;
```

Keep the inverse assertion. If the operation constructs, round-trip recovery
must still hold. Then try multiplier 6 and observe that construction fails
before any musical structure is mutated.

[Previous: order and set](./01-order-and-set.md) ·
[Next: partitions and relations](./03-partitions-and-relations.md)
