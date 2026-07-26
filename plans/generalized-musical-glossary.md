# Generalized musical architecture: semantic glossary

Status: **normative** for the generalized musical architecture
Decision: ARC-005
Date: 2026-07-25

This glossary fixes the meanings of the shared terms used by:

- [`generalized-musical-architecture.md`](generalized-musical-architecture.md),
- [`generalized-musical-language-adr.md`](generalized-musical-language-adr.md), and
- [`generalized-musical-crate-boundaries.md`](generalized-musical-crate-boundaries.md).

Crate APIs, Rust documentation, diagnostics, the Neu language, package manifests,
Panproto schemas, and user documentation must use these meanings consistently.
When a package needs a narrower meaning, it must qualify the term or introduce a
package-specific term rather than silently redefining the shared one.

## Reading conventions

The words **must**, **must not**, **should**, and **may** describe architectural
requirements. A mathematical property is not implied by a suggestive name: an
operation called a "mapping", for example, is not a morphism until its category
and laws have been stated.

Three distinctions recur throughout this glossary:

1. A **theory** says what kinds of things and operations exist; a **model**
   interprets them; a **context** records the choices needed to use that
   interpretation in a particular musical situation.
2. A **diagram** contains identity-bearing **entities** and typed
   **relations**; a **region** selects support within it; an **analysis** makes
   a typed claim about that support.
3. A **transformation** derives musical data; a **realization** chooses a
   concrete expression of abstract structure; a **view** presents canonical
   data without becoming the canonical data.

## Theory, model, and context

### Theory

A **theory** is a versioned presentation of musical semantics: a collection of
sorts, typed operations between those sorts, and explicit laws those operations
are intended to satisfy.

Examples include a theory of cyclic pitch classes with transposition, a theory
of rhythmic subdivision and concatenation, or a theory whose sorts describe
melodic degrees and characteristic motions. A theory may be represented by a
`panproto-gat` signature, but the representation type is not itself the
definition of "theory".

A theory:

- defines vocabulary and valid operation shapes;
- may state equations, identities, ordering rules, or other laws;
- does not choose concrete carriers, tuning values, instrument ranges, default
  tempo, realization heuristics, or notation;
- does not claim to be a complete description of a culture or tradition.

Theory identity includes its version. Changing a sort, operation, or law is a
theory-version change even when a migration can preserve existing data.

### Model

A **model** is an interpretation of one theory. It supplies a carrier for each
sort and an implementation or interpretation for each operation, within an
explicitly advertised domain, such that the theory's stated laws hold to the
declared standard of evidence.

One theory may have many models. For example, the same interval theory can be
interpreted by twelve equal pitch classes, a just-intonation ratio space, or a
bounded symbolic approximation. Approximation bounds, partial domains, and
numeric tolerances must be explicit; they must not be smuggled into the word
"model".

A model is not:

- a corpus-derived statistical model unless that object explicitly interprets
  a theory;
- a package, though packages may provide models;
- a performance context, though a context selects a model;
- an individual musical value, though values inhabit its carriers.

Model validation checks the advertised interpretation against the theory's
laws. It is not realization and it is not solver search.

### Context

A **context** is an immutable, explicit interpretation environment for a
musical operation. It records the choices that would otherwise be ambient or
guessed.

Depending on the operation, a context may select:

- a theory and model;
- tuning, reference pitch, temperament, or intonation policy;
- temporal units, meter, cycle, tempo map, or synchronization frame;
- ensemble, instrument, register, range, and capability constraints;
- analytical frame, package provenance, and package version;
- random seed path, optimization policy, and deterministic tie-break rules.

A context may inherit from a parent and apply explicit overrides. The resolved
context must remain inspectable and serializable. It must not be inferred from
MIDI devices, global process state, the event bus, or whichever package happened
to load first.

A context is not the musical diagram itself. Two operations may act on the same
diagram under different contexts, and one context may be used with many
diagrams.

## Diagram, entity, relation, region, and analysis

### Diagram

A **diagram** is a finite, typed, identity-bearing arrangement of musical
entities and relations, interpreted under a theory, model, and context. It is
the canonical general-purpose structure on which analysis, transformation,
correspondence, and realization operate.

A diagram may describe abstract organization, concrete performance material, or
a mixture whose layers are explicitly distinguished. It may carry regions,
analyses, and provenance. It is not merely:

- an ordered event list;
- a graph whose edges are untyped callbacks;
- a rendered score;
- a package-specific chord or scale;
- a scheduler queue.

The word "diagram" asserts typed structure and stable identity, not a particular
visual layout.

### Entity

An **entity** is the smallest stable identity-bearing node in a diagram. It has
a type admitted by the active theory and may have a value, attributes, support,
and provenance appropriate to that type.

Entity identity is distinct from value equality. Two entities may carry equal
values and still be different entities; one entity may retain its identity
while its value or realization changes. Source locations and array positions
must not be used as entity identity.

A note, syllable, stroke, phrase role, spectral component, cue, or formal
section may be an entity when the active theory defines such a sort. None of
those is universally required.

### Relation

A **relation** is a typed predicate or set of admissible tuples over entities or
values. Binary source-target relations are common, but relations may have any
declared arity and may be one-to-one, one-to-many, many-to-one, or many-to-many.

A relation may express adjacency, dependency, compatibility, overlap,
hierarchy, constraint incidence, or another theory-defined connection. It does
not imply:

- a single output for each input;
- totality or invertibility;
- an evaluation order;
- compositional laws;
- a transformation that creates new data.

When a relation is known to be single-valued and total, an API may expose a
function derived from it, but that stronger property must be represented and
tested rather than inferred from the relation's name.

### Region

A **region** is an identity-bearing selector of support within a diagram or its
temporal, cyclic, or hierarchical domain. Regions let operations refer to "this
part" without assuming that all musical structure is a linear half-open time
interval.

A region may denote:

- an instant or interval;
- a cycle or phase range;
- a node or subtree in a formal hierarchy;
- a discontinuous selection;
- a bounded prefix or open live horizon.

A region does not imply simultaneity, note onset, a staff measure, or a
particular clock. It is not automatically a musical entity; a theory may,
however, define an entity whose value refers to a region.

### Analysis

An **analysis** is a provenance-bearing, typed assertion that relates a diagram
or region to an analytical value under a specified theory, model, and context.

An analysis records:

- the subject diagram and region;
- the analytical type and value;
- the method, package, version, and relevant parameters;
- authority or status, such as authored, inferred, hypothesized, or generated;
- confidence or alternatives when the method supports them.

Multiple analyses may coexist, overlap, or disagree. An analysis describes or
interprets musical material; it does not mutate that material. Turning an
analysis into new material requires an explicit transformation or realization.
A chord label, mode label, or formal function is an analysis only in a package
that defines that analytical type.

## Transformation and algebraic terms

### Transformation

A **transformation** is an authored, typed operation that derives musical data
from musical data. It declares its source and target types, semantic class, and
requirements on theory, model, and context.

The unqualified API type `Transform<A, B>` should mean a total deterministic
map from `A` to `B`. Other semantic classes must remain visibly distinct:

- a partial transformation can reject inputs outside its domain;
- a stochastic transformation consumes an explicit seed path;
- a relational transformation may produce several admissible results;
- an optimizing operation delegates candidate choice to an explicit solver.

"Transformation" may be used as the prose umbrella for these authored
operations, but the distinct classes must not collapse into one callback type.
Composition is available only where source and target types match and the
semantic classes define a sound composition rule.

A transformation is not automatically a morphism, action, lens, migration, or
solver. Each of those terms makes additional claims.

### Morphism

A **morphism** is an arrow in a named category. Its source and target are
objects of that category, it composes with compatible arrows, and its
composition obeys identity and associativity laws.

"Morphism" must not be used as a decorative synonym for transformation,
conversion, edge, or migration. Code and documentation that call something a
morphism must identify:

- the category and its objects;
- the identity arrows;
- the composition operation;
- the evidence or tests for the category laws.

A deterministic transformation may be registered as a morphism when those
requirements are met. A package may, for example, expose a groupoid of
invertible harmonic transformations; that does not make every package
operation a morphism.

### Action

An **action** is an algebraic action of a specified monoid or group `G` on a
carrier `X`: an operation `G × X -> X` satisfying identity and compatibility
with the multiplication in `G`.

An API using this term must identify the acting algebra, the carrier, and the
laws. Transposition on a pitch space or a group action on a transformational
network may qualify.

Generic UI operations, scheduler messages, undo records, and commands must be
called commands or operations, not actions. A package operation that happens to
change a value is not an action unless the algebraic laws hold.

## Correspondence, realization, derivation, and solver

### Correspondence

A **correspondence** is an identity-bearing, typed account of how source
entities and target entities are matched across two structures or stages.

It may represent:

- one-to-one continuations;
- splits and merges;
- one-to-many or many-to-one elaboration;
- source exits and target entries;
- weighted or alternative matches;
- package-specific matching evidence and provenance.

A correspondence is not required to be a function, invertible mapping,
analysis, or transformation. It records identity continuity and matching; it
does not by itself construct the target. Correspondences compose only through a
declared span, cospan, or correspondence algebra that preserves their evidence.

Realization and transformation results should return correspondences when
downstream editing, voice continuity, or provenance needs to trace identities
across the boundary.

### Realization

A **realization** is the explicit process of selecting or constructing concrete
musical material from abstract structure under a target's capabilities,
constraints, policy, and context.

A realization request identifies the abstract input, target, hard constraints,
selection policy, context, and seed path where relevant. A realization result
contains:

- the concrete diagram or pattern;
- a derivation;
- correspondence between abstract and concrete entities;
- diagnostics, alternatives, or optimality information as appropriate.

Realization is not analysis, notation projection, event scheduling, audio
rendering, or model validation. It may call a solver, but solver search is an
implementation service within realization rather than the semantic definition
of realization.

### Derivation

A **derivation** is an immutable, machine-readable provenance graph explaining
how an output was obtained from identified inputs.

It records the relevant package and operation versions, transformations,
realization choices, solver decisions, correspondences, defaults, seed paths,
and context fragments. Generated entities must be traceable through the
derivation to their inputs or to an explicitly recorded generative decision.

A derivation is not:

- source code or a source span;
- an analysis of what the music means;
- an unstructured debug log;
- merely a parent pointer when several inputs or decisions contributed.

Derivations support explanation, reproducibility, selective recomputation, and
safe editing across abstract and concrete layers.

### Solver

A **solver** is an algorithm or service that searches a declared candidate
space for results satisfying hard constraints and, when requested, optimizing
an explicit policy.

A solver's interface must separate:

- candidate generation or domain definition;
- hard constraints;
- objective or ranking policy;
- resource bounds and live horizon;
- deterministic tie-breaking and seed handling;
- solution, unsatisfiable, exhausted, or partial-result evidence.

A solver does not define the theory, model, musical constraints, or notion of
quality it receives. It does not prove cultural authenticity. A model-law
checker is not a solver, and a realizer is not synonymous with a solver: a
realizer owns the musical request and result semantics and may delegate search
to one or more solvers.

## Package

A **package** is a versioned, resolvable bundle that contributes one coherent
musical domain to the system through an explicit contract.

A package manifest may expose:

- theories and models;
- domain vocabulary and Neu constructors;
- notation parsers and printers;
- analyses and transformations;
- constraints, policies, and realizers;
- views, diagnostics, examples, and provenance metadata;
- migrations between its own published schema versions.

Built-in and external packages obey the same resolution and validation rules.
A package is not a scheduler plugin, an arbitrary dynamic library, a theory by
itself, or a claim to encompass a whole genre, community, or culture.

Package defaults are only defaults. Selecting a package must not silently select
a model, tuning, analytical frame, or realization policy; resolved choices must
appear in the context and derivation.

## View, lens, and migration

### View

A **view** is a named representation or projection of canonical semantic
structure for inspection, editing, notation, interchange, or another bounded
purpose.

Examples include native Neu syntax, staff notation, a transformational graph,
an event table, or a package-specific chord-symbol editor. A view declares:

- its source semantic schema and target representation schema;
- whether it is read-only or editable;
- what information it omits, approximates, or stores as complement;
- how edits are validated and reflected, if editing is supported.

A view is not the canonical musical value and is not necessarily a lens. A
lossy exporter is a view or projection, not a lens. Rendering pixels or audio
from a view is a subsequent concern.

### Lens

A **lens** is a lawful bidirectional optic between a source `S` and a focused
view `V`, with operations equivalent to:

```text
get : S -> V
put : (S, V) -> Result<S, EditError>
```

and, where needed, an explicit complement that preserves information absent
from `V`.

Within its declared valid domain, a lens must state and test the applicable
round-trip laws:

- **Get-Put:** putting back the value just obtained leaves the source
  observably unchanged;
- **Put-Get:** successfully putting a view makes a subsequent get return that
  view;
- **Put-Put:** only the last of two successful consecutive puts determines the
  final focused value.

If a domain uses a more specialized symmetric or partial lens formulation, it
must name that formulation and its laws. "Lens" must not mean a one-way
exporter, an arbitrary `Pattern -> Pattern` modifier, or any generic pair of
callbacks. A one-way modifier is a transformation; a read-only projection is a
view.

### Migration

A **migration** is a versioned structural change that translates persisted data
or schemas from a named source version to a named target version.

A migration declares:

- source and target schema or package versions;
- preconditions and failure behavior;
- information loss and defaults;
- whether an independently tested reverse migration exists;
- effects on stable identities, derivations, and external references.

A migration is not an ordinary musical transformation, a live compatibility
loader, or a view. Before the first release, a repository-wide source rewrite
should normally be followed by deletion of the old syntax and reader rather
than a permanent runtime migration path. Panproto migration facilities may
implement migrations, but their presence does not require the product to retain
obsolete formats.

## Chord and scale are package-domain terms

### Chord

A **chord** is a package-domain object defined only by a package whose theory
specifies chordal structure. Its semantics may include membership, voicing,
spelling, root or bass, inversion, function, quality, omission, duplication,
and contextual interpretation, but no universal subset of those properties is
assumed.

The shared architecture must not use "chord" as a synonym for:

- any simultaneous entities;
- any vertical slice of a diagram;
- any pitch collection;
- the universal unit of harmonic analysis.

A sounding structure may have no chord analysis or several competing chord
analyses. Generic APIs should use terms such as `structure`, `sonority`, or
`simultaneous region` only when those are the actual semantics.

### Scale

A **scale** is a package-domain pitch resource defined by a package's theory.
Depending on that theory it may be ordered or unordered, ascending and
descending forms may differ, degrees may have hierarchy or characteristic
motion, and octave equivalence or equal step spacing may be absent.

The shared architecture must not use "scale" as a synonym for:

- tuning or temperament;
- a pitch model;
- a mode, maqam, raga, dastgah, pathet, or other domain concept;
- every finite collection of pitches;
- the set of pitches currently used by a diagram.

Generic APIs should say `pitch resource`, `pitch collection`, `pitch model`, or
`melodic framework` only when the corresponding definition is genuinely broad
enough. Packages may define precise relationships among their own scale,
modal-framework, tuning, and analysis types.

## Boundary tests for overloaded terms

Use this table when naming a new abstraction:

| Term | Essential claim | Does not imply |
|---|---|---|
| relation | typed admissible tuples | function, evaluation, invertibility |
| transformation | authored typed derivation of musical data | category laws, bidirectionality, search |
| morphism | arrow in a named category with identity and composition laws | arbitrary conversion |
| action | lawful monoid/group operation on a carrier | generic command |
| correspondence | identity matching across structures or stages | target construction, functionality |
| realization | abstract-to-concrete construction under target constraints | scheduling or rendering |
| solver | bounded search under supplied constraints and policy | musical semantics or authenticity |
| view | bounded representation of canonical semantics | edit round trips |
| lens | lawful bidirectional focus and update | lossy export or one-way modification |
| migration | named schema-version transition | ordinary musical transformation |

If an implementation cannot satisfy the essential claim in the middle column,
it must use a less specific name.
