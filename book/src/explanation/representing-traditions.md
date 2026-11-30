# Representing musical traditions without flattening them

Software needs finite data. Musical traditions are learned, situated
practices. Neume is useful only if it keeps that mismatch visible.

This page explains the design choices behind the tradition tutorials. It is
not a tutorial and it does not prescribe a single compositional workflow.

## A registered object is a model, not a culture

Names such as `rast`, `theka_teental`, `colotomy_gendhing`,
`kotekan_polos_sangsih`, and `son_clave_3_2` identify small computational
objects. They do not identify whole cultures, genres, or performance
practices.

For example, the `rast` modal frame can record:

- a tuning registry key;
- allowed degrees in ascent and descent;
- structural roles such as tonic and ghammaz;
- constituent pitch regions;
- characteristic interval signatures.

It cannot record a performer's enculturation, touch, phrasing, audience,
regional intonation, or the social meaning of a performance. Calling the
object a *frame* is intentional. It bounds a computational operation while
leaving most of the musical practice outside the type.

The same caution applies to rhythm. A punctuation table can place strokes at
cycle phases. It cannot reduce teental, a gendhing, a son performance, or an
Ottoman usul to those phases.

## Shared abstractions should expose differences

The workspace uses shared abstractions where their laws are genuinely shared:

- `CycleForm` represents an ordered, grouped cycle;
- `Punctuation` labels phases without owning a scheduler;
- `OnsetSet<N>` supplies rotation and Boolean operations on cyclic positions;
- the `role` transform partitions one source into complementary named parts;
- `ModalFrame` presents directed degrees to the general `quantize` and
  `mode_walk` transforms;
- `Signal`, `StreamSource`, and `SearchPlan` describe behavior independent of
  a genre registry.

This reuse is not a claim that the musical objects are interchangeable.
Instead, domain data remain named and inspectable at the boundary. A
`theka_teental` punctuation and a `son_clave_3_2` punctuation can both be
scheduled by `punctuate`, while retaining different cycle lengths, stroke
names, grouping, provenance, and tutorial context.

The alternative would be one function per tradition. That would hide the
common scheduling law and make testing inconsistent. The opposite
alternative, a single anonymous "world rhythm" generator, would erase the
differences that matter. Neume chooses a shared mechanism with distinct,
registry-backed data.

## Direction matters more than pitch membership

A scale-like list says which pitches are available. Many modal practices also
care about hierarchy, direction, characteristic phrases, and routes between
regions.

That is why `ModalFrame` has separate ascent and descent carriers and named
roles. It is also why a successful `quantize(:rast)` or `quantize(:yaman)`
call proves very little about idiomatic music. The transform guarantees membership
in the registered carrier. It does not certify a maqam's sayr or a raga's
pakad.

The tutorials therefore treat `mode_walk` as a sketch generator. A
deterministic walk is valuable for testing and exploration precisely because
its limitations are audible.

## Equal divisions are explicit approximations

Digital output requires a pitch realization. The tutorial examples name
their tuning:

- `maqam_24edo` for the Rast study;
- `sruti_22` for the Hindustani study;
- ordinary MIDI 12-EDO where pitch is not the lesson.

These names make the approximation reviewable. They do not assert that a
tradition uses equal divisions in performance. Intonation can depend on
region, lineage, instrument, melodic direction, and local phrase context.

A future tuning implementation can improve the realization without changing
the modal-transform contract. This separation is another reason to wire existing
abstractions instead of baking tuning assumptions into each genre adapter.

## Determinism is an engineering property

Seeds, canonical registry order, and stable scheduling make examples
reproducible. Reproducibility lets tests catch drift and lets two readers hear
the same computational result.

It does not confer authenticity. A fixed seed can reproduce a poor phrase
perfectly. The book tests syntax, scheduling, round-trip behavior, and
registry integration. The tutorial's listening exercises ask different
questions:

- Is the cycle's grouping audible?
- Do complementary parts interlock rather than duplicate?
- Is a structural pole established and revisited?
- Does the result preserve the distinction the model was meant to expose?
- What important musical information remains outside the representation?

Those questions require ears, sources, and often a teacher or practitioner.

## Documentation carries provenance and limits

Each tradition tutorial:

1. links claims to institutional, scholarly, or practitioner-authored
   sources;
2. distinguishes neighboring practices instead of merging them into a broad
   regional label;
3. names what the current Neume object models;
4. names what it omits;
5. includes one canonical executable program for each stage.

The source links are not decorative. They make the tutorial's framing
auditable and give readers a route beyond the software.

## What tests can and cannot say

`cargo test -p neume-dsl --test book_examples` verifies every canonical
program under `examples/book/`. Each one must be included by a new tutorial,
parse, schedule, unparse, and parse again.

That contract prevents dead examples. It cannot evaluate style, attribution,
historical accuracy, or cultural responsibility. Those remain documentation
and review obligations.

## Related pages

- [Tutorials](../tutorials/index.md) for worked musical paths.
- [How to verify book examples](../how-to/verify-book-examples.md) for the
  executable documentation workflow.
- [Generative music reference](../reference/generative-surfaces.md) for
  signatures and registry boundaries.
- [Genre merge algebra](./genre-merge.md) for composition of descriptive
  genre data.
- [Recipe sections and merge](./recipe-section-merge.md) for the bridge between
  descriptive and executable objects.
