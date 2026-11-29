# Compose with ordered series and pitch-class sets

Keep the order of a twelve-pitch-class series in mind as you play with
its rhythm. We can leave rests, move notes between registers, or change
accents while keeping that order. We'll derive related rows, look at
their intervals and partitions, then hear two of the resulting lines
in a MIDI study.

The result is not twelve chromatic notes played evenly up a keyboard. Its
source phrase has asymmetrical rhythm, accents, rests, leaps, and a registral
arc. An inversion enters before the prime phrase has finished; multiplication
changes the interval profile in the middle; retrograde supplies a recognizably
related return.

You will use two structural carriers:

- `OrderedSeries` when position matters;
- `PitchClassSet` when membership matters and order does not.

That distinction is the foundation of the tutorial. Robert Morris's concise
terminology distinguishes a row, an ordering without duplication, from an
unordered set, and notes that the classical operations are only one possible
transformation family. The
[Cambridge Introduction to Serialism excerpt](https://assets.cambridge.org/97805218/63414/excerpt/9780521863414_excerpt.htm)
likewise emphasizes the productive tension between series and set. Neume keeps
that distinction in the type system rather than relying on notation
conventions.

## Historical and technical scope

This tutorial studies twelve-pitch-class organization associated with
twentieth-century serial and post-tonal practice. It does **not** claim that
there is a single serial aesthetic. Historical composers differed in how
strictly they preserved order, how they partitioned rows, whether they extended
ordering to duration or dynamics, and how audible the row was meant to be.

That last point matters. The Arnold Schönberg Center's
[twelve-tone exhibition](https://schoenberg.at/en/exhibitions/online-exhibitions/composition-with-12tones-online)
describes the row as remaining in the background while characteristic musical
ideas are developed from it. Treating a row as a scale to run from beginning to
end therefore misses much of its compositional potential. In this tutorial,
the row constrains and relates material; rhythm, register, texture, and form
make it music.

The package is deliberately narrower than “serialism”:

- pitch classes are integers modulo twelve, with octave and enharmonic spelling
  forgotten;
- `OrderedSeries` permits segments and repeated values, while
  `is_twelve_tone_row()` checks the stricter aggregate condition;
- set analysis covers normal order, prime form, interval-class vectors,
  transposition/inversion relations, complements, and Z-relations;
- series operations cover transposition, inversion, retrograde, and invertible
  multiplication;
- it does not model duration rows, dynamic rows, orchestration, total
  serialism, or the practice of any one composer.

Those limits are productive. They prevent a pitch-class model from pretending
to answer questions about voicing, perception, or style.

## What you will build

Work through the four chapters in order:

1. [Keep order distinct from membership](./01-order-and-set.md)
2. [Derive row forms through checked actions](./02-row-forms.md)
3. [Compose with partitions and relations](./03-partitions-and-relations.md)
4. [Realize a contrapuntal listening study](./04-compose-and-verify.md)

The complete study is
`examples/book/serial/ordered-crossing-lines.neu`. Every Neume excerpt is
included from that file. The executable contract parses, elaborates, denotes,
transforms, realizes, schedules, unparses, reparses, renders, and inspects the
same source. Before starting, run:

```text
cargo test -p neume-book-tests --test serial_dsl_tutorial -- --nocapture
```

This command constructs distinct ordered and unordered carriers, checks the
declared row forms and partitions, realizes four explicit pitch and rhythm
targets, writes a temporary Standard MIDI File, and verifies retained
structural provenance.

## Listening before labeling

When you audition the final study, listen for relationships rather than trying
to name every pitch:

- Does the overlapping inversion sound like a response or merely duplication?
- Which interval characters survive multiplication by five?
- Does the return feel like reversal even though rhythm and register are not
  themselves reversed?
- Can you hear each six-note partition as a phrase region or sonority?

The code can prove exact pitch-class relationships. It cannot prove what a
listener will group, hear as salient, or experience as coherent. The final
chapter keeps that claim boundary visible.

## Research trail

The tutorial's practical terminology and scope draw on:

- the Arnold Schönberg Center's
  [Composition with Twelve Tones](https://schoenberg.at/en/exhibitions/online-exhibitions/composition-with-12tones-online)
  exhibition for historical documents and the relation between basic shape
  and composed idea;
- Open Music Theory's
  [twelve-tone analysis](https://openmusictheory.github.io/twelveTone.html)
  and [set-class introduction](https://openmusictheory.github.io/setClassAndPrimeForm2.html)
  for common analytical labels;
- Arnold Whittall's
  [Cambridge Introduction to Serialism excerpt](https://assets.cambridge.org/97805218/63414/excerpt/9780521863414_excerpt.htm)
  for the series/set distinction;
- Brian Alegant's
  [Cross-Partitions as Harmony and Voice Leading in Twelve-Tone Music](https://academic.oup.com/mts/article-abstract/23/1/1/995483)
  for the compositional and analytical importance of two-dimensional
  partitions;
- Stephen Heinemann's
  [Pitch-Class Set Multiplication in Theory and Practice](https://academic.oup.com/mts/article-pdf/20/1/72/3932405/20-1-72.pdf)
  for the fact that multiplication appears in several technically distinct
  practices.

The tutorial uses those sources to choose careful concepts, not to simulate a
specific copyrighted score.
