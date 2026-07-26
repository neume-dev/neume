# Correspondence and changing cardinality

A correspondence records which source entities are represented by which target
entities. It is a relation, not an array zip and not necessarily a function.

That distinction lets Neume describe continuity when material splits, merges,
enters, exits, doubles, or changes instrumentation.

## In plain terms

If four voices become five, there is no correct way to pair them by position.
The new voice may be:

- a split from one old voice;
- an independent entry;
- a doubling of an existing structural role; or
- the concrete expression of an abstract entity that previously had no
  sounding representative.

A correspondence records those choices explicitly. Downstream tools can then
highlight origins, compute continuity costs, or explain why an entity
appeared.

## A finite labelled relation

The mathematical carrier in `neume-cat` is `FiniteCorrespondence<I, L>`.
It contains:

- a finite source `EntitySet<I>`;
- a finite target `EntitySet<I>`; and
- labelled `Branch<I, L>` values from source members to target members.

The label algebra supplies:

- zero for no branch;
- one for identity;
- sequential combination; and
- alternative combination.

Composition joins branches through shared middle entities and combines their
labels. Parallel middle paths are combined through the alternative operation.
The correspondence category derives identities and composition from that
algebra.

The realization-facing `CorrespondenceRecord` stores the same structural
facts with musical typed IDs, diagram scopes, package-defined evidence, and
provenance. `to_finite_correspondence` adapts it into a selected registered
label algebra.

## Continuation, split, merge, entry, and exit

The branch shape explains cardinality change:

| Situation | Relation shape |
| --- | --- |
| Continuation | one source has one target branch |
| Split or doubling | one source has several target branches |
| Merge | several sources have branches to one target |
| Entry | a target member has no incoming branch |
| Exit | a source member has no outgoing branch |

Entry and exit do not require null or sentinel entities. They are visible
because the correspondence stores the complete canonical source and target
sets independently of its sparse branches.

An isolated member is therefore meaningful. Dropping it from the carrier
would erase the distinction between “present but unmatched” and “not part of
this correspondence.”

## Why a map is insufficient

A map `source -> target` permits at most one target per source. It cannot
represent split. A reverse map cannot represent merge. A pair of optional maps
still struggles to preserve several alternatives and their evidence.

A relation handles all of them uniformly. Stronger behavior can be recovered
when it is actually present:

- a total single-valued relation can be viewed as a function;
- a bijective relation can support an inverse;
- a fixed four-continuation relation models SATB voice continuity.

Those are constrained cases, not assumptions in the universal carrier.

## Labels carry evidence and cost

A branch label may retain:

- the kind of continuity;
- a source role and target role;
- registral displacement;
- instrument reassignment;
- a package-specific admissibility witness; or
- exact cost.

`WitnessAlgebra` retains sets of typed witnesses under sequential and
alternative composition. `WeightedCorrespondenceAlgebra` combines another
correspondence algebra with weighted-path cost.

The algebra must match the intended meaning. A lossy label that keeps only one
middle path may be useful for a particular optimizer, but it cannot then be
presented as complete correspondence provenance.

## Composition needs a shared middle carrier

For correspondences

\[
A \xrightarrow{R} B \xrightarrow{S} C,
\]

composition is defined only when the target carrier of \(R\) exactly matches
the source carrier of \(S\). Matching cardinality alone is insufficient. The
stable entity sets must agree.

The implementation canonicalizes entity and branch order, rejects duplicate
members and branches, and rejects endpoints outside their carrier. These
checks keep identity and composition deterministic.

The bounded category-law checker can then examine:

- source and target preservation;
- left and right identity; and
- associativity

over a supplied finite object and morphism carrier.

## Correspondence is not transformation

A transformation creates or derives a target. A correspondence says how
identified source and target entities relate after that target exists.

Neither determines the other:

- two realizers may create the same concrete values with different identity
  continuity;
- one transform may admit several correspondences;
- a correspondence may compare two independently authored diagrams without
  generating either.

`RealizationResult` therefore stores both a concrete diagram and a
`CorrespondenceRecord`, plus transform traces and derivation nodes.

## Correspondence is not analysis

An analysis asserts something about a region. A correspondence tracks identity
across structures or stages. A chord label does not explain which concrete
voice realizes which abstract member; that requires correspondence evidence.

Likewise, a one-to-many branch does not assert that a split is aesthetically
appropriate. Hard constraints and policy decide admissibility and preference;
provenance records the decision.

## Motion analysis follows identity, not event order

The old `VoiceLeadingSmoothness` analyzer averaged pitch intervals between
adjacent entries in one flattened event vector. That was not voice leading:
adjacent entries can be simultaneous members of a sonority, and the same
voice can reappear after several unrelated entries.

The clean replacement is `CorrespondenceMotion`. A package supplies separate
source and target coordinates in an explicitly named unit, and the analyzer
measures only the branches of a `FiniteCorrespondence`. For example, a package
may supply semitone coordinates for a tonal voicing, cents for a tuning
realization, ratio-lattice exponents, staff positions, or physical locations.
The universal analyzer assigns none of those interpretations itself.

The summary retains exact total and mean displacement, maximum displacement,
and separate continuation, split, merge, entry, and exit counts. Entry and
exit do not receive an invented distance penalty; a package's realization
policy decides what they cost. A regression fixture uses two three-member
sonorities and verifies that only the three declared voice-continuation
branches contribute motion. Within-sonority storage adjacency contributes
nothing.

## Implemented guarantees

The current APIs implement:

- canonical finite entity sets and labelled relations;
- sparse branches with complete source and target carriers;
- identity and relational composition under a supplied label algebra;
- weighted correspondence adaptation;
- category-law checks over declared finite carriers;
- a realization-facing record validated against source and target diagrams;
- correspondence-aware exact motion statistics with no flattened-event
  fallback;
- scope, endpoint, duplicate, and tamper checks; and
- result validation tying branches to concrete-entity traces.

The tests include fixed-cardinality continuation, divisi-style split,
cardinality change with entries/merges/exits, deterministic ordering,
associative decoration/cost composition, and deliberate negative law
witnesses.

## Integration boundary

`neume-realize` now performs bounded candidate generation and deterministic
global path selection for registered packages. Each chosen
`RealizationResult` carries its validated correspondence, and the structural
inspector exposes that evidence without reconstructing it from MIDI.
Panproto schemas round-trip the realization and correspondence records, while
the DSL keeps source-to-core and materialization provenance.

These integrations do not claim completeness. A package enumerates only the
candidates and branches declared by its registered provider; passing the
finite carrier laws does not prove that every musically relevant
correspondence for a tradition was considered.

## See also

- [Theory-indexed diagrams and explicit context](./theory-indexed-diagrams.md)
- [Analysis is not material](./analysis-and-material.md)
- [Realization: feasibility, preference, and materialization](./realization-boundary.md)
- [Verification scopes and claim boundaries](./verification-limits.md)
