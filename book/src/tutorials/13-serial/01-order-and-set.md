# Keep order distinct from membership

Time budget: about fifteen minutes.

Begin with the tutorial row:

\\[
\langle 0,1,4,2,7,6,9,8,3,5,11,10\rangle.
\\]

Pitch class 0 denotes every C, 1 every C-sharp/D-flat, and so on through
11 for B. Octave equivalence is useful here because it lets one transformation
act independently of register. It also discards information: a pitch-class
integer does not say whether 1 should be spelled C-sharp or D-flat, which
octave should sound, or which instrument should play it.

Angle brackets conventionally remind an analyst that order matters. Curly
braces conventionally describe a set whose membership matters but whose order
does not. Neume makes the distinction stronger than punctuation:
`ordered_series` and `pitch_class_set` construct different package sorts
backed by different Rust types.

## Construct both carriers

The following source is compiled and executed by `neume-book-tests`:

```neume
{{#include ../../../../examples/book/serial/ordered-crossing-lines.neu:serial_carriers}}
```

There are several important details in this short example.

First, `ordered_series` does not silently reduce invalid integers modulo
twelve. A pitch class outside `0..12` is an elaboration error at the package
boundary. Once constructed, the typed value can pass through checked
operations without revalidating every member.

Second, a complete aggregate is a property rather than a constructor
restriction. An ordered trichord, a six-note segment, and a series with
repetition are all useful compositional objects. The carrier therefore admits
them. The predicate states the stronger claim that this particular value is a
permutation of the complete twelve-class aggregate.

Third, the repeated 0 in the set constructor disappears. This is not
deduplication as a convenience; it is the meaning of an unordered set. By
contrast, an `OrderedSeries` would preserve both the repeated value and its
position.

## Do not confuse two “prime forms”

Twelve-tone row labels and set-class prime form use the word *prime* in
different ways.

- **P0**, **P7**, and similar labels name transposition levels of the chosen
  prime row. P0 retains its order.
- `PitchClassSet::prime_form()` produces a canonical representative of an
  unordered set class under transposition and inversion. It deliberately
  forgets the source order.

The Rust API offers an explicit `aggregate()` bridge from the ordered carrier
to the unordered one. The language does not perform that conversion
implicitly. Membership alone cannot reconstruct a lost order.

This distinction heads off a common analytical error. If two row partitions
share a set-class prime form, they have an exact unordered relationship, but
they need not have the same internal order or melodic behavior.

## Read the interval-class vector

The set `{0,1,4,6}` has one occurrence of every interval class, so its vector
is `[1,1,1,1,1,1]`. The six positions count unordered distances:

| Position | Interval class | Includes |
|---:|---:|---|
| 1 | 1 | semitone / major seventh |
| 2 | 2 | whole tone / minor seventh |
| 3 | 3 | minor third / major sixth |
| 4 | 4 | major third / minor sixth |
| 5 | 5 | perfect fourth / fifth |
| 6 | 6 | tritone |

An interval-class vector describes the interval inventory of an unordered
collection. It does not describe order, spacing, register, voicing, or
perceptual prominence. Brian Robison's
[discussion of registral proximity](https://www.mtosmt.org/classic/mto.94.0.10/mto.94.0.10.robison.html)
is a useful reminder that ordinary pitch-class abstraction deliberately
collapses registrally different realizations.

## Make one compositional decision

Write the row on paper or in a notebook and draw boundaries after positions
4 and 8:

\\[
\langle 0,1,4,2\rangle\ |\ \langle 7,6,9,8\rangle\ |\
\langle 3,5,11,10\rangle.
\\]

Now compare two views:

1. Read each tetrachord left to right as a possible gesture.
2. Forget each tetrachord's order and imagine it as a possible sonority.

You have not changed the source material. You have changed the question asked
of it. That is why one all-purpose “list of pitch classes” is too weak an
abstraction for serious composition software.

## Checkpoint

Run only this tutorial module:

```text
cargo test -p neume-book-tests --test serial_dsl_tutorial
```

The test proves the aggregate condition, the set's canonical members, its
prime form, and its interval-class vector.

[Next: derive row forms](./02-row-forms.md)
