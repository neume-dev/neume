# 1. Hear the two sides

Time budget: about ten minutes.

In this chapter you will run two files that differ in one symbol. Listen first,
then inspect the code.

## Orientation, not a new bag of hits

A son clave cycle has a side containing three strokes and a side containing two.
The labels 3-2 and 2-3 say which side aligns with the beginning of the notated
phrase. The two labels therefore describe orientation. They are not names for
two unrelated rhythms.

Díaz describes orientation as an alignment established by recurring accents,
phrase beginnings, harmonic changes, or other musical cues. He also cautions
that musicians do not all apply one rigid alignment test, and that authoritative
arrangements may realign the perceived downbeat without changing the sounding
clave
([Díaz 2024](https://doi.org/10.5406/21567417.68.2.05)).
For this first exercise, we isolate only the struck pattern.

## Run 3-2

The complete first program is:

```neume
{{#include ../../../../examples/book/son-clave/01-son-clave-3-2.neu}}
```

Parse it:

```text
cargo run -p neume-cli -- parse examples/book/son-clave/01-son-clave-3-2.neu
```

Then play it:

```text
cargo run -p neume-cli -- play examples/book/son-clave/01-son-clave-3-2.neu
```

Tap one steady pulse while it loops. Do not try to count every subdivision yet.
Notice the asymmetric succession of a denser side and a more open side.

The empty string is intentional. `punctuate` is a pattern-generating lens, so
it replaces the empty input with the strokes stored under
`son_clave_3_2`. The voice uses an explicit channel-10 bus because the registry
maps the stroke name `claves` to the General MIDI claves note.

## Run 2-3

Now audition the companion file:

```neume
{{#include ../../../../examples/book/son-clave/02-son-clave-2-3.neu}}
```

```text
cargo run -p neume-cli -- play examples/book/son-clave/02-son-clave-2-3.neu
```

The only musical change is the registry symbol
`son_clave_2_3`. The phrase begins on the two-stroke side and proceeds to the
three-stroke side. Tap the same steady pulse. The set of relationships belongs
to one cycle, but the start of the phrase now points to its other side.

## A first checkpoint

Without looking at the filenames, alternate the two examples and answer:

- Which half sounds denser?
- Where do you feel the return?
- Does changing the first side alter your sense of beginning even though the
  cycle remains five strokes long?

There is no claim here that a listener can infer the orientation of an actual
son recording from an isolated clave track. In an ensemble, orientation is
carried by phrasing and alignment across parts. Vurkaç's article treats clave
as a regulative musical concept rather than only a struck pattern
([Current Musicology](https://journals.library.columbia.edu/index.php/currentmusicology/article/view/5234)).

## Why this is specifically son

Neume also has named rumba-clave entries. This chapter deliberately does not
substitute them. Son and rumba patterns, genres, and performance settings are
not one generic "Afro-Cuban rhythm." Likewise, the fact that comparative
scholarship studies timeline relationships across the African diaspora does not
make their names or practices interchangeable.

Next, you will trace how the son name reaches the existing generic lens in
[Use the punctuation registry](./02-use-the-registry.md).
