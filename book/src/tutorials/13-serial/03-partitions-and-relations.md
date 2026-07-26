# Compose with partitions and relations

Time budget: about twenty minutes.

A complete row is often less interesting than the relationships exposed by
partitioning it. Consecutive trichords, tetrachords, and hexachords can act as
motives, harmonies, registral groups, or simultaneous voices. Cross-partitions
can make row order two-dimensional, connecting harmony and voice leading
rather than forcing a single melodic traversal. Brian Alegant's
[Cross-Partitions as Harmony and Voice Leading in Twelve-Tone Music](https://academic.oup.com/mts/article-abstract/23/1/1/995483)
develops this point through analyses of Webern, Schoenberg, and Dallapiccola.

Neume does not assume one preferred partition. It supplies exact set and
series relations so a composer can choose the musical use.

## Compare sets without inventing roots

The tetrachords `{0,1,4,6}` and `{0,1,3,7}` have the same interval-class
vector but are not related by transposition or inversion. They are therefore
Z-related.

```rust,ignore
{{#include ../../../../crates/neume-book-tests/tests/snippets.rs:serial_relations}}
```

`SetClassRelations::between` reports every supported exact relation:
transposition levels, inversion axes, complementarity, and Z-relation. It
also records common-tone count. It does not guess a root, chord symbol, or
functional-harmonic interpretation.

That restraint matters. A Z-relation says that two sets share an
interval-class vector despite belonging to different transposition/inversion
set classes. It does not say that they sound identical, substitute for one
another, or have equal perceptual salience.

## Find complementary hexachords

Two six-note segments are combinatorial when their union is the complete
twelve-class aggregate and their intersection is empty. The tutorial asks:

> Which checked transformations of this row produce an opening hexachord that
> completes the source row's opening hexachord?

`combinatorial_partners(6)` answers by enumerating the finite operation
carrier. It is not an unbounded heuristic search. Each result retains:

- the operation that produced the partner;
- the complete transformed series;
- both opening segment sets;
- evidence that the segments form the aggregate;
- any operation mapping the complete left series to the complete right series.

The test independently reconstructs the union and reapplies the reported
operation. Provenance is part of the result, not a comment beside a pitch
list.

## Turn one relation into texture

Choose one reported partner and try three realizations on paper:

1. **Successive:** play the source hexachord, then the complementary
   hexachord. Order is exposed clearly.
2. **Interlocking:** alternate notes from the two hexachords. Aggregate
   completion becomes a two-voice process.
3. **Vertical:** partition each hexachord into smaller simultaneities.
   Interval content and register become more prominent than row succession.

All three can realize the same combinatorial evidence. They are not the same
composition.

For the listening study, we choose a fourth option: the transformed answer
enters two beats after the prime phrase. The overlap produces temporary
verticals while each voice retains its ordered succession. The software can
verify each line's form and the aggregate relationship; the composer remains
responsible for whether the overlap is legible and musically useful.

## A useful diagnostic workflow

When a proposed partition does not behave as expected:

1. Check whether you are holding an `OrderedSeries` or a `PitchClassSet`.
2. Use `aggregate()` only when forgetting order is intended.
3. Inspect the set members and intersection.
4. Inspect the interval-class vector.
5. Ask for exact relations.
6. Only then make a claim such as “complementary” or “Z-related.”

Do not repair failed combinatoriality by deleting duplicates or silently
reducing segment length. Repetition and cardinality are evidence that the
proposal does not satisfy this particular relation. You may still keep the
music; change the analytical claim instead.

## Model limits

The current combinatorial helper examines equal six-position opening
segments. Other serial practices use different partitions, arrays, derived
rows, rotation, invariance, and multiple-row complexes. The library's generic
set and ordered-series carriers can support further abstractions, but this
helper does not claim to cover them.

This is the prerelease design posture in action: extend the architecture with
new typed relations and evidence when the musical concept differs. Do not
coerce every practice into a hexachord helper for the sake of preserving an
API.

[Previous: row forms](./02-row-forms.md) ·
[Next: realize a listening study](./04-compose-and-verify.md)
