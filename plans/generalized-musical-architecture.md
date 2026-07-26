# RFC: Generalized musical structure and tradition ergonomics

Status: implemented; retained as the architectural decision record.
Audience: maintainers and contributors.
Last revised: 2026-07-25.
Companion backlog:
[`generalized-musical-architecture-backlog.md`](./generalized-musical-architecture-backlog.md).
Normative terminology:
[`generalized-musical-glossary.md`](./generalized-musical-glossary.md).

## Executive decision

Neume replaced its chord-centered harmonic layer with a generalized,
theory-indexed architecture for musical structure, analysis, transformation,
realization, and representation.

The universal layer will not claim that every tradition organizes music as
chords, scales, fixed voices, or twelve-tone pitch classes. It will provide a
small typed kernel for musical diagrams and composable operations. Registered
models will supply the objects, laws, vocabulary, and realizers appropriate to
a particular theory or practice.

Tradition and genre packages will sit above that kernel. They will be
deliberately opinionated and highly ergonomic: a user working in jazz piano,
chorale writing, spectral music, maqam, twelve-tone composition, gamelan, or
microhouse should be able to state high-level structure directly without
manually spelling MIDI pitches, solver constraints, routing boilerplate, or
categorical machinery.

### Prerelease and compatibility policy

**Neume is fully prerelease. There is no backward-compatibility requirement.**

This is an architectural constraint, not a temporary exception:

1. Prefer the clean generalization even when it changes source syntax, public
   Rust APIs, crate names, schemas, serialized values, examples, tests, or
   command output.
2. Delete superseded implementations. Do not retain deprecated aliases,
   compatibility parsers, dual AST variants, legacy schedulers, feature flags,
   or conversion shims merely to accept old code.
3. A replacement is not complete while both the old and new abstractions
   remain live.
4. Update every repository-owned composition, fixture, snapshot, tutorial, and
   integration in the same change that breaks the surface.
5. `panproto-mig` may be used for a one-time internal workspace rewrite or to
   test schema evolution. It must not become a permanent promise to load
   historical prerelease formats.
6. Renames and crate-boundary changes are welcome when they make ownership
   clearer. Avoid preserving a misleading name because it already exists.
7. Do not spend implementation time on warnings, deprecation periods, legacy
   feature gates, or automatic source modernization. Nothing has been released.

Every backlog item in the companion document inherits this policy.

## Problem statement

The workspace already contains serious mathematical and generative machinery:

- groups, actions, generalized interval systems, groupoids, operads, functors,
  monads, comonads, coalgebras, lattices, and law-checking bridges in
  `neume-cat`;
- schema denotation, migrations, lenses, version control, and olog projection
  through panproto;
- modal frames, tuning tables, progression grammars, PLR operations,
  constraint rule sets, and seeded walks;
- pattern composition, hierarchical forms, stochastic operations, and
  real-time realization.

At the start of this work, the user-facing harmonic surface did not expose
that strength. Explicit harmony was stored as chord-symbol strings behind a
twelve-tone root and closed quality enum. Important compositions constructed
sonorities by stacking MIDI numbers. The `chord` transform quantized existing
events to nearby chord tones without constructing structural sonorities,
preserving voice identity, or globally optimizing a progression. PLR walks
materialized fixed root-position triads instead of passing through a general
realization layer.

Those historical implementation facts motivated the clean replacement. The
current package, transform, realization, and materialization pipeline is
documented in the book; this section remains the problem record that led to
the decision.

## Goals

### G1. A theory-agnostic semantic kernel

Represent musical material without requiring a Western chord ontology.
Sonorities, contrapuntal structures, pitch-class sets, ratios, spectra,
rhythmic cycles, gestures, and tradition-specific structures must be able to
inhabit the same overall architecture without being flattened into one enum.

### G2. First-class, typed transformations

Represent deterministic maps, partial operations, invertible actions,
relations, optimizations, stochastic processes, bidirectional views,
hierarchical substitutions, and continuous deformations according to their
actual semantics. Do not hide all of them behind an untyped function name.

### G3. Abstract structure separated from realization

A progression, row, modal route, colotomic form, or spectral process is not a
MIDI event list. Preserve the abstract object until a named realizer chooses
register, instrumentation, timing, tuning, articulation, and output events.

### G4. Multiple coexisting analyses

A sounding region may admit several analyses. Root, quality, function, set
class, modal role, or spectral interpretation must be annotations with
context and provenance, not mandatory identity fields on the sounding object.

### G5. Global, explainable realization

Realizers may use constraints and global optimization. Every generated event
must retain enough provenance to explain which abstract entity, role,
transformation, assignment, policy, and solver decision produced it.

### G6. Rich tradition ergonomics

Once a user selects a tradition or compositional model, common concepts in that
domain should be concise, discoverable, and checked. Ergonomics should remove
incidental work while retaining the underlying registered abstractions.

### G7. Honest categorical claims

Every claimed algebraic law must be represented by an appropriate
`panproto-gat` theory and checked over complete finite carriers or clearly
documented representative samples. Optimization and universal-property claims
need dedicated witnesses and checkers where equational `check_model` is
insufficient.

### G8. Structural interoperability

The same musical object should support structural history, merge, olog
queries, alternate language views, notation export, inspection, and live
realization without being flattened to opaque source text between stages.

### G9. Preserve real-time boundaries

Parsing, theory resolution, candidate generation, optimization, schema work,
and provenance construction happen off the audio callback. Only bounded,
materialized schedules and control updates cross into the real-time engine.

## Non-goals

1. Neume will not claim to encode an entire culture or performance practice.
   Registered models are bounded computational models with documented limits.
2. The core will not provide one universal definition of chord, scale, voice,
   function, or consonance.
3. Category theory will not be exposed as required surface syntax.
4. `check_model` will not be described as proving solver optimality,
   authenticity, style, or laws outside the checked carrier.
5. The first implementation need not ship every imaginable theory. It must
   make adding a genuinely new theory possible without editing the scheduler's
   central dispatch.
6. Compatibility with current `.neu` harmony syntax and Rust APIs is
   explicitly not a goal.

## Design principles

### P1. Universal kernel, local vocabulary

The kernel owns only concepts with genuinely shared laws. A tradition package
owns its names, constructors, transformations, constraints, defaults,
diagnostics, realizers, examples, sources, and stated limitations.

### P2. Open models, closed claims

The set of registered theories is open. Each registered theory's mathematical
claims are closed and testable: its operations and equations are declared
explicitly, and its model must satisfy them on the advertised carrier.

### P3. Ordinary values before grammar keywords

High-level constructs should normally be typed values and functions, in line
with the workspace design note `notes/neume-homogenization-rfc.md`. Do not add
a new top-level grammar production for every musical noun. Tradition packages
should export constructors and combinators that elaborate into the same typed
core.

### P4. Surface sugar lowers; it does not copy output

An ergonomic construct must lower to the registered abstraction, not to a
captured MIDI rendering. `neume expand` must expose the core term and retain
the selected model, policy, and provenance.

### P5. Analyses do not own sound

Sounding structure and analytical interpretation are related but separate.
Editing an analysis changes the material only through an explicit realization
or rewrite operation.

### P6. Use the correct morphism

Invertible actions, noninvertible maps, relations, lenses, stochastic kernels,
and optimizers have different laws. Do not force them into one convenient
trait or call all of them lenses.

### P7. Deterministic by default, stochastic by declaration

Pure transforms and realizers are deterministic. Stochastic operations derive
stable child seeds from the program seed unless the user supplies a local
seed. Search uses deterministic tie-breaking.

### P8. Provenance survives lowering

Parser spans, schema identities, abstract object identities, analysis
references, transformation paths, and realization decisions survive until
event materialization. Exporters may discard unsupported information only
through documented lossy projections.

### P9. Ergonomics are domain-specific; machinery is not

The kernel must remain free of `ii-V-I`, `drop2`, `pakad`, `gongan`, or
`kotekan` special cases. A package may make any of those exceptionally concise.

### P10. Clean break or no break

When a general abstraction replaces a narrow one, all callers move together
and the narrow implementation is deleted. Temporary migration branches are
acceptable; permanent parallel architectures are not.

## Conceptual model

### Musical theory

A `MusicalTheory` identifies:

- sorts of objects;
- operations and their typing;
- equations or other declared laws;
- one or more registered models;
- supported analyses and realizers;
- optional surface vocabulary.

Examples include twelve-tone tonal harmony, pitch-class set theory, a
five-limit ratio lattice, a PLR triad system, a modal-frame theory, or a
tradition-specific cyclic form.

### Model

A `TheoryModel` supplies concrete carriers and operations for a theory. Models
bridge optimized Rust values to `panproto_gat::ModelValue` for checking and
introspection. A theory may have several models, such as bounded and unbounded
pitch realizations or different tuning interpretations.

### Context

A `MusicalContext` contains the choices needed to interpret an object:

- active theory and model;
- tuning and reference pitch;
- temporal and metric context;
- instrument or ensemble capabilities;
- analytical frame;
- tradition or genre package;
- deterministic seed path.

Context is explicit data. It must not be inferred from arbitrary bus names,
MIDI channel conventions, or preset strings.

### Musical diagram

`MusicalDiagram` is the general structural carrier. It is a finite typed
diagram containing:

- stable entity identities;
- typed relationships;
- temporal support regions;
- references to theory and context;
- zero or more analyses;
- provenance and source spans.

The schema representation is open-world. The runtime representation is
compiled and typed; it must not turn the audio engine into a generic graph
interpreter.

### Region

A `MusicalRegion` identifies temporal support without assuming simultaneity.
It can describe an instant, interval, cycle, hierarchy node, or open live
horizon. A sonority analysis may cover a strum, arpeggio, suspension, or
gradual spectral emergence rather than a single onset.

### Analysis

An `Analysis<A>` relates a region to a theory-indexed analytical value and
records:

- the interpreting context;
- confidence or authorial status;
- provenance;
- whether it is descriptive, prescriptive, or generated.

Several analyses may annotate the same region.

### Transformation term

`TransformTerm<A, B>` is a typed program generated by registered primitive
operations. Its core combinators include:

- identity;
- sequential composition;
- parallel/tensor composition;
- focus through a lawful optic;
- hierarchical substitution;
- explicit choice;
- iteration where the source and target sorts permit it.

The term also records its evaluation class:

- deterministic;
- partial;
- relational/constraint-based;
- optimizing;
- stochastic;
- interactive;
- continuous.

The existing free-monad handler architecture is the preferred execution
mechanism for effectful classes. Pure transformations should remain pure.

### Realization

A `RealizationRequest` combines:

- abstract material;
- target model or output sort;
- ensemble capabilities;
- constraints;
- a cost policy;
- optional initial or fixed concrete material.

A `RealizationResult` contains both the concrete diagram and a derivation:

- candidate set or search summary;
- selected correspondences;
- individual and aggregate costs;
- rejected hard constraints;
- stable tie-break information;
- links from concrete entities back to abstract entities.

### Tradition package

A `TraditionPackage` is a discoverable bundle of:

- theory/model registrations;
- domain vocabulary and notation;
- constructors and transformations;
- analysis methods;
- constraints and cost policies;
- realizers and instrument profiles;
- formatter, lint, expansion, and diagnostic support;
- executable examples and tutorials;
- scholarly or practitioner provenance;
- an explicit statement of what is not modeled.

A package is a computational aid, not a claim to represent a whole culture.

## Categorical architecture

No single category is expected to carry every musical operation. The
architecture uses a family of related structures.

### Theory and model indexing

At the broadest level, models are indexed by their theories:

\[
p : \mathbf{MusicalModels} \longrightarrow \mathbf{MusicalTheories}.
\]

Theory bridges induce explicit reindexing or translation operations. Lossless
bridges, lossy projections, and heuristic analyses remain distinguishable.

### Structure categories

Where a theory has composable transformations, it supplies a category:

- objects are theory-specific structures;
- morphisms are typed transformations;
- identity and associative composition are checked.

Invertible transformations form a groupoid or group-action submodel. PLR and
transposition live here. Addition, omission, quantization, reduction, and many
functional substitutions remain noninvertible arrows in the larger category.

### Concrete realization and projection

For theories with abstract and concrete layers, a projection functor

\[
p : \mathbf{Concrete} \longrightarrow \mathbf{Abstract}
\]

forgets register, orchestration, or performance details. It must preserve
source, target, identity, and composition.

The existence and selection of concrete lifts are separate:

- the model enumerates admissible lifts;
- a solver selects a path according to hard constraints and a cost algebra;
- a dedicated checker verifies lift witnesses on finite fixtures.

Neu must not claim that greedy minimum motion is a functor.

### Voice correspondence

Concrete voice leading is represented as a typed correspondence rather than a
fixed permutation. It supports:

- one-to-one continuation;
- one-to-many splitting and doubling;
- many-to-one merging;
- entry and exit;
- retained voice identity where a theory requires it.

Decorated spans or cospans of finite typed entity sets are the intended
mathematical model. Fixed-cardinality assignment is an optimized special case.

### Weighted paths

Realization paths are enriched with a cost algebra. Identity has zero cost and
path composition combines costs associatively. Policy-specific ordering or
scalarization selects among complete paths. Hard prohibitions are constraints,
not very large magic weights.

### Temporal and parallel realization

Rendering into scheduled patterns must preserve the applicable temporal and
parallel structure:

- succession maps to sequential pattern composition;
- independent simultaneity maps to parallel composition;
- hierarchical substitution maps through the existing temporal/ensemble
  operads;
- continuous controls become time-indexed signals rather than dense fake
  notes.

The resulting realization law should reuse existing `neume-cat` operad and
signal theories where possible.

## Panproto integration

The workspace currently pins the panproto stack at one version, v0.65.0. The
new architecture uses its components for distinct responsibilities.

### `panproto-schema`

Add structural schemas for theories, contexts, diagrams, regions, analyses,
transform terms, correspondences, realization policies, results, and
derivations. Chord symbols and transformation bodies must no longer be stored
as opaque constraints when their structure is understood.

Stable schema identities make structural edits, provenance, and cross-view
projection possible.

### `panproto-gat`

Declare theories for:

- ordinary categories;
- projection functors;
- theory/model reindexing where implemented;
- weighted path composition;
- correspondence composition;
- monoidal or operadic realization;
- any domain-specific model that makes additional algebraic claims.

`neume-panproto` supplies a `ModelValue` bridge for each Rust implementation
and a law-checking test. Complete finite carriers are enumerated exhaustively.
Infinite models use documented finite submodels plus property tests.

Equational checking does not prove existential universal properties or solver
optimality. Those receive dedicated procedural witnesses and brute-force
comparison tests.

### `panproto-lens`

Use lenses for editable representations:

- native Neu;
- chord symbols;
- Roman numerals or Nashville numbers;
- set-class notation;
- ratio and spectral notation;
- MusicXML harmony and notation;
- staff, keyboard, guitar, Tonnetz, and graph views.

Unsupported information belongs in a complement. Lossy projections must be
identified as such and must not silently overwrite canonical material.

### `panproto-mig`

Use migrations to perform the repository's clean rewrite from opaque harmony
strings and fixed chord values to structural diagrams. Once repository-owned
sources are converted, delete the old schema and parser paths.

This internal migration is not a backward-compatibility commitment.

### `panproto-vcs` and ologs

History should distinguish:

- changing an abstract structure;
- changing an analysis;
- changing a realization policy;
- manually overriding a concrete voice;
- changing a transform path.

Olog queries should traverse these relationships directly, for example:

- which notes realize this sonority member;
- which transformation introduced this pitch;
- which regions have competing analyses;
- which policy caused this doubling;
- which tradition package supplied this constructor.

## Target crate responsibilities

The accepted
[crate-boundary ADR](./generalized-musical-crate-boundaries.md) assigns:

| Area | Responsibility |
| --- | --- |
| `neume-core` | Time, events, patterns, stable identities, source and derivation provenance |
| `neume-structure` | Theory-independent diagrams, regions, analyses, correspondences, and structural carriers |
| `neume-cat` | Panproto-independent Rust algebra traits, declarations, free terms, and finite-law algorithms |
| `neume-transform` | Typed transformations, effect requests, lawful structural optics, and transform traces |
| `neume-realize` | Candidate generation, hard constraints, cost policies, global path optimization, explanation, and materialization |
| `neume-package` | Injected theory/model/package contracts, context resolution, and registry composition |
| `neume-packages` | Built-in tonal, set, tuning, spectral, modal, cyclic, interlocking, genre, and tradition packages |
| `neume-dsl` | Typed source AST, elaboration, expansion, semantic checking, and the scheduling boundary |
| `neume-panproto` | All Panproto schemas, GAT adapters, protocol registration, migrations, and model-value bridges |
| `neume-view` | Alternate notation and language views as Panproto lenses |
| `neume-live` / `neume-rt` | Materialized session and real-time playback only |

The old `neume-harmony`, `neume-genres`, `neume-recipe`, `neume-pattern-transform`,
`neume-effect`, `neume-constraint`, `neume-solve`, and `neume-foreign`
boundaries are deleted after their reusable implementations move. No facade
crates or deprecated re-exports remain.

## Language architecture

### Explicit core

The core language needs ordinary typed values for:

- theory and model references;
- contexts;
- diagrams and regions;
- analyses;
- transformations;
- constraints and policies;
- realization requests and results;
- patterns and voices.

The accepted
[language ADR](./generalized-musical-language-adr.md) reconciles the earlier
homogenization note and owns the one target language. This plan does not
authorize a second parallel language design.

### Ergonomic layer

A selected package imports domain constructors, defaults, notation, and
diagnostics. Illustrative syntax:

```neume
use tradition :jazz_piano

changes =
  progression {
    ii7 for 2 bars
    V7alt for 2 bars
    Imaj9 for 4 bars
  }

keys =
  changes
    |> voiceLead :drop2
         { range = C3..C6
         , commonTones = Hold
         , topLine = PreferStepwise
         }
```

The same kernel must support a non-chordal package:

```neume
use tradition :yaman

alap =
  sayr {
    establish Sa
    approach Ga through Re
    dwell on MaSharp
    return through Ni Re Sa
  }
  |> realize :sitar { register = Madhya }
```

And a set/serial package:

```neume
use theory :twelve_tone

row =
  series [0, 1, 4, 2, 7, 6, 9, 8, 3, 5, 11, 10]
    |> invert around 5
    |> retrograde
```

These sketches are requirements on expressiveness and ergonomics, not frozen
grammar.

### Expansion

`neume expand` must show:

- the fully qualified theory/model names;
- inferred context;
- selected primitive transformations;
- derived seed paths;
- resolved constraints and policy values;
- realization boundaries.

Expansion must not discard the high-level source identity needed for
diagnostics and history.

### Diagnostics

Diagnostics should speak the selected domain vocabulary:

- “drop-2 requires at least four realized voices”;
- “this PLR operation applies only to the registered major/minor triad
  carrier”;
- “the requested oud position cannot realize this ratio within the allowed
  bend range”;
- “the colotomic cycle is missing its required terminal gong”.

Core errors remain available as an expanded explanation.

## Tradition-package contract

Every bundled package must provide:

1. A stable package identifier and version.
2. Theory and model dependencies.
3. Imported vocabulary and notation.
4. Defaults with explicit provenance.
5. Constraints and cost policies.
6. One or more realizers.
7. Formatter, expansion, and diagnostics metadata.
8. Executable examples.
9. Unit, law, and integration tests.
10. Documentation of scope, omissions, sources, and approximation boundaries.

Packages must not:

- inject scheduler name checks;
- infer semantics from bus names or MIDI channels;
- overwrite a user's explicit context silently;
- describe a bounded model as a complete culture;
- make undocumented equal-temperament approximations;
- bypass schema denotation or provenance.

## Validation strategy

### Structural tests

- Rust value → Schema → Rust value round trips.
- AST → Schema denotation contains structural children, not opaque code where
  a known object exists.
- Stable identities survive formatting, expansion, and view switching.
- History diff and merge distinguish abstract, analytical, and realized edits.

### Algebraic tests

- Exhaustive `check_model` for finite category, groupoid, action, cost, and
  correspondence carriers.
- Property tests for sampled or unbounded models.
- Dedicated finite witness checks for projection and lift properties.
- Explicit negative models proving each checker catches violations.

### Solver tests

- Compare selected paths with brute-force enumeration on small fixtures.
- Verify hard constraints are never traded for weights.
- Verify deterministic tie-breaking and seed derivation.
- Verify changing a policy changes only the expected realization layer.
- Verify manual anchors remain fixed.

### Language tests

- Parse, infer/elaborate, expand, unparse, and reparse every new construct.
- Compile-error tests for sort mismatches and inapplicable transformations.
- Formatter idempotence.
- No legacy syntax acceptance once a clean break lands.

### Musical acceptance tests

Use contrasting packages to prevent accidental Westernization:

1. Tonal/jazz progression with extensions, substitutions, range-aware
   voicing, and global voice leading.
2. SATB realization with independent voices and contrapuntal constraints.
3. Pitch-class set or serial transformations with no root requirement.
4. Just-intonation or spectral material with non-12-TET pitch objects.
5. Modal/melodic material whose organizing structure is directional and not
   chordal.
6. Cyclic/interlocking ensemble material with role and boundary constraints.

Each must be expressible ergonomically, expand into the shared core, render,
and retain provenance.

### Real-time tests

- No schema graph, candidate generation, allocation-heavy search, or dynamic
  theory dispatch in the audio callback.
- Realization produces the existing bounded schedule/runtime inputs.
- Playback, offline render, export, and TUI highlighting retain event identity.

## Implementation sequence

### Phase 0: decisions and deletion map

Freeze terminology, crate ownership, and the clean-break policy. Inventory
every current harmony, chord, PLR, theory, recipe, solver, schema, view, and
example path. Record exactly which old paths will be deleted by each phase.

### Phase 1: structural substrate

Introduce generalized Rust carriers and their panproto schemas. Replace opaque
harmony denotation with structural nodes. Add stable identities, context,
analysis, and derivation provenance.

### Phase 2: categorical and transformational core

Add category, projection, correspondence, weighted-path, and realization
theories with Rust traits, model bridges, and checkers. Introduce the typed
transformation term and effect classifications.

### Phase 3: realization engine

Implement correspondence enumeration, hard constraints, cost policies, global
path search, and explainable results. Materialize realized diagrams into
patterns through the normal scheduling boundary.

### Phase 4: language replacement

Replace string-based harmony and manual core special cases with first-class
typed structure, transformation, and realization values. Implement expansion,
formatting, linting, and domain-aware diagnostics. Convert every repository
source and delete legacy syntax and AST variants.

### Phase 5: contrasting model packages

Ship a deep Western tonal package first as a stress test, not as the universal
core. Then ship set/serial, non-12-TET, modal/melodic, and
cyclic/interlocking packages before declaring the abstraction stable.

### Phase 6: views, history, and live tooling

Add bidirectional structural views, harmonic inspection, derivation display,
structural history operations, and live editing of high-level material.

### Phase 7: consolidation

Delete superseded crates, types, parser productions, scheduler branches,
analyzers, helpers, docs, and tests. Run workspace-wide law, example, export,
render, and real-time checks. Only then describe the architecture as complete.

## Success criteria

The architecture is ready for release consideration when:

1. No universal carrier requires twelve-tone pitch, root, chord quality, fixed
   cardinality, or fixed voice identity.
2. Adding a test-only musical theory and realizer does not require modifying
   the scheduler's central dispatch.
3. At least six contrasting musical acceptance suites pass through the same
   structural and realization kernel.
4. The tonal package matches the practical baseline of a serious chord tool:
   rich construction, alteration, inversion, range-aware voicing, automatic
   global voice leading, substitutions, modulation paths, and
   chord-derived performances.
5. Tradition packages make idiomatic high-level structure concise without
   flattening their domain objects into generic scales or event lists.
6. Every categorical claim has a named theory, model, carrier scope, and
   passing checker.
7. Every generated event can be traced back through realization to abstract
   structure and source.
8. Structural views, history, and olog queries operate on the new objects.
9. The real-time callback remains bounded and allocation-free.
10. The old chord/harmony architecture and old syntax have been deleted, not
    deprecated.

## Risks and controls

### Risk: an over-general graph API becomes unusable

Control: composers use package vocabulary and typed constructors. Generic
diagram construction is an extension surface and inspection form, not the
normal authoring path.

### Risk: categorical language outruns implementation

Control: no categorical noun appears in public architecture documentation
without a concrete theory, operations, laws, carrier scope, and tests.

### Risk: packages become scheduler plugins

Control: package output must elaborate to registered core terms. Central
scheduling matches sorts and effects, never package names.

### Risk: global optimization is too slow

Control: bounded candidate generation, admissible pruning, cached local
correspondences, anytime search for live horizons, and complete offline search
where requested. Performance policy is explicit.

### Risk: provenance becomes too heavy

Control: use stable IDs and compact side tables during scheduling. Preserve
full derivations off the audio thread and attach only event identity to
real-time messages.

### Risk: Western tonal work determines the universal abstractions

Control: require the contrasting acceptance packages before freezing the
kernel. Any type that only makes sense for Western chords belongs in the tonal
package.

### Risk: prerelease compatibility work sneaks back in

Control: every replacement backlog item includes a deletion criterion. Review
rejects compatibility aliases, old/new dual paths, and documentation of
superseded syntax.

## Relationship to existing documents

- The workspace design note `notes/neume-homogenization-rfc.md` governs the
  direction toward ordinary typed values and a small declaration grammar. Its
  surface decisions must be reconciled with this semantic architecture before
  either is implemented further.
- [`book/src/explanation/ergonomic-surface.md`](../book/src/explanation/ergonomic-surface.md)
  supplies the rule that ergonomic forms lower to existing abstractions rather
  than copying their rendered output.
- [`book/src/explanation/representing-traditions.md`](../book/src/explanation/representing-traditions.md)
  supplies the cultural and modeling boundary for packages.
- [`book/src/explanation/why-panproto.md`](../book/src/explanation/why-panproto.md)
  describes the two-presentation discipline this plan extends.
- [`book/src/explanation/recipe-fibration.md`](../book/src/explanation/recipe-fibration.md)
  is a precedent for theory/model bundles, but its simplified object-level
  fibration must not be mistaken for the stronger morphism-level realization
  structure planned here.

## Decision summary

Neume will not grow a large chord helper library on top of the present
`ChordObject`. It will build a theory-indexed structural and transformational
kernel, then implement chords as one exceptionally capable package over that
kernel.

The workspace's prerelease status is an opportunity to make this architecture
coherent now. We will take breaking changes directly, update the repository as
one system, and delete every superseded path.
