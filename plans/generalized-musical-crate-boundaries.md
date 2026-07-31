# ADR: Generalized musical crate boundaries

Status: implemented with the preservation decisions recorded below.
Date: 2026-07-25.
Scope: prerelease target architecture for the Cargo workspace.
Related:
[`generalized-musical-architecture.md`](./generalized-musical-architecture.md),
[`generalized-musical-architecture-backlog.md`](./generalized-musical-architecture-backlog.md),
and [`generalized-musical-glossary.md`](./generalized-musical-glossary.md).

The implementation preserved reusable prerelease crates such as
`neume-effect`, `neume-constraint`, `neume-recipe`,
`neume-pattern-transform`, `neume-hierarchy`, `neume-ornament`, and
`neume-foreign`, then wired them into the generalized owners instead of
deleting working abstractions. The current 45-crate inventory and dependency
roles are maintained in the book’s
[`crate-map.md`](../book/src/reference/crate-map.md). The target boundaries
below remain the dependency rule; an entry that proposed deleting one of
those retained implementation crates is superseded by this preservation
decision.

## Decision

The generalized architecture will use these semantic crate boundaries:

- `neume-core` for representation-independent execution primitives;
- `neume-structure` for theory-indexed musical structure;
- `neume-cat` for Panproto-independent categorical machinery;
- `neume-transform` for typed transformations;
- `neume-analysis` for analysis algorithms;
- `neume-realize` for constraints, search, materialization, and derivations;
- `neume-package` for the package contract and registry;
- `neume-packages` for bundled theory, model, and tradition packages;
- `neume-dsl` for the source language and semantic compilation;
- `neume-panproto` for every semantic bridge into the Panproto stack;
- `neume-view` for bidirectional structural and language views;
- `neume-output` for one-way concrete exports;
- the existing `neume-live`, `neume-rt`, `neume-synth`, `neume-dsp`,
  `neume-bus`, and `neume-devices` family for execution of already compiled
  performance plans.

`neume-harmony`, `neume-genres`, `neume-recipe`, `neume-pattern-transform`,
`neume-effect`, `neume-constraint`, `neume-solve`, `neume-features`,
`neume-hierarchy`, `neume-ornament`, and `neume-foreign` are not target
public boundaries. Their reusable implementations move to the owners named
below and the old crates are deleted.

This is a clean break. There will be no facade crates, deprecated re-exports,
Cargo feature aliases, parallel AST variants, legacy package registries, or
runtime loaders for prerelease schemas.

## Why a boundary decision is necessary

The current Cargo graph is technically acyclic, but its dependency directions
do not express the intended semantic pipeline. A snapshot from
`cargo metadata --no-deps --format-version 1` on 2026-07-25 contains 32
workspace packages and 125 normal workspace dependency edges. In particular:

| Current source | Current semantic/runtime dependencies |
| --- | --- |
| `neume-dsl` | analysis, bus, category, effects, genres, grammar, harmony, hierarchy, pattern transforms, recipes, solver, stochastic engine, synth |
| `neume-pattern-transform` | category, core, harmony, ornament, solver, stochastic engine, synth |
| `neume-genres` | category, constraints, core, features, harmony, pattern transforms, solver |
| `neume-recipe` | category, core, genres, stochastic engine, synth |
| `neume-foreign` | core, DSL, DSP, effects, grammar, synth |
| `neume-live` | bus, core, devices, DSL, DSP, output, runtime, solver, synth |
| `neume-output` | core, runtime, synth |
| `neume-devices` | genres |

Panproto ownership is similarly distributed. `neume-core`, `neume-cat`,
`neume-dsl`, `neume-effect`, `neume-hierarchy`, `neume-history`,
`neume-foreign`, `neume-recipe`, `neume-solve`, `neume-stoch`, and other
crates currently name one or more Panproto crates directly.

The result has four architectural defects:

1. `neume-dsl` is both language frontend and application composition root.
2. musical packages depend on materialized transforms, solvers, and synth
   details instead of registering semantics against stable contracts;
3. views and live execution reach backward into source compilation;
4. schema and categorical protocol identity have no single owner.

The new graph makes the compilation pipeline explicit and places all
application assembly at the CLI, TUI, Python, corpus, or other top-level host.

## Ownership by crate

### `neume-core`: execution primitives

`neume-core` owns only concepts which remain valid without selecting a
musical theory:

- ticks, meter-neutral time spans, event identity, events, patterns, voices,
  sections, and materialized schedules;
- stable identity and provenance primitives used by every later layer;
- source-location and derivation-link primitives which do not interpret
  musical content;
- immutable, real-time-safe values passed to runtime crates.

It does not own theories, analyses, transformations, constraints, package
selection, schemas, Panproto migrations, synth patches, or exporters.

Target normal workspace dependencies: none.

### `neume-structure`: structural music

`neume-structure` directly replaces the universal portion of
`neume-harmony`. It owns:

- `TheoryId`, `ModelId`, `ContextId`, `DiagramId`, `EntityId`, `RegionId`,
  `AnalysisId`, and semantic derivation identities;
- `MusicalContext`, explicit theory/model references, temporal support,
  tuning references, ensemble capabilities, and analysis frames;
- finite typed `MusicalDiagram` entities and relations;
- `MusicalRegion`;
- `Analysis<A>` as a carrier, including confidence, authority,
  prescriptive/descriptive/generated status, and provenance;
- theory-neutral correspondences and structural validation;
- hierarchy carriers, restriction, union, substitution, and traversal.

It does not own chord types, scales, PLR operations, kotekan, maqam, tuning
tables, solver policies, transformation evaluation, category-law claims,
Panproto schemas, source syntax, or sound.

Target normal workspace dependencies: `neume-core`.

The name is deliberately `neume-structure`, not `neume-harmony`.
Chordal harmony becomes one package over general structure.

### `neume-cat`: categorical machinery

`neume-cat` retains its name and owns:

- category, functor, profunctor, optic, operad, action, and related Rust
  traits;
- free categorical terms and checked finite-law utilities;
- generic cyclic, temporal, and ensemble wiring machinery only when their
  laws are genuinely domain independent;
- declarations from which a Panproto GAT theory adapter can be built.

It must be Panproto-independent. `panproto-gat::Theory`, `ModelValue`, schema
encoding, and protocol-specific model adapters move to `neume-panproto`.
Tradition-specific models move to `neume-packages`.

Target normal workspace dependencies: `neume-core`.

### `neume-transform`: typed transformations

`neume-transform` owns the typed structural calculus and lawful optics.
`neume-pattern-transform` retains executable one-way transformations over
materialized patterns, while `neume-effect` retains handler composition. The
boundaries are wired rather than collapsed. `neume-transform` owns:

- `TransformTerm<A, B>` and its identity, composition, tensor, focus,
  substitution, explicit-choice, and lawful-iteration constructors;
- evaluation-class metadata: deterministic, partial, relational,
  optimizing, stochastic, interactive, and continuous;
- pure evaluators and effect requests for non-pure transforms;
- lawful structural optics;
- generic transforms over materialized patterns, including timing, dynamics,
  pitch-coordinate operations, role partitioning, punctuation realization,
  and ornament primitives when they are not package-specific;
- transform traces and transformation provenance.

The word “lens” is used only for a mathematically lawful bidirectional optic.
A one-way pattern operation is a transform, not a lens by convention.

It does not own candidate search, tradition data, source AST nodes, schemas,
rendering, synth types, or runtime hosts.

Target normal workspace dependencies:
`neume-core`, `neume-structure`, `neume-cat`, and `neume-stoch`.

### `neume-analysis`: analysis algorithms

`neume-analysis` remains, but absorbs algorithms currently spread across
`neume-features` and `neume-hierarchy`. It owns:

- feature extraction;
- hierarchy construction and reduction;
- analytical algorithms which produce `Analysis<A>` values;
- comparison, confidence, and analysis-provenance utilities.

Analysis carrier types remain in `neume-structure`. Package-specific
analyses are implemented in `neume-packages` against registration traits.

It does not own realization, scheduling, package selection, schemas, or
sound.

Target normal workspace dependencies:
`neume-core`, `neume-structure`, and `neume-cat`.

### `neume-realize`: realization and solving

`neume-realize` replaces the musical public surfaces of `neume-constraint`
and `neume-solve`. It owns:

- `RealizationRequest`, `RealizationPolicy`, `RealizationResult`, and
  `Derivation`;
- typed hard constraints and soft cost terms;
- candidate and correspondence enumeration;
- bounded and global path search;
- stable tie-breaking and deterministic seed handling;
- explanation of accepted and rejected candidates;
- conversion of a realized concrete diagram into core events and patterns;
- links from every concrete entity to its abstract source.

Generic search implementation may remain an internal module. It does not
remain as a second public musical solver API.

`neume-realize` knows registered traits and structural values, not package
names. It does not inspect bus names, MIDI channels, preset strings, source
syntax, Panproto values, or runtime devices.

Target normal workspace dependencies:
`neume-core`, `neume-structure`, `neume-cat`, `neume-transform`,
`neume-analysis`, and `neume-stoch`.

### `neume-package` and `neume-packages`: tradition packages

`neume-package` owns the stable package contract:

- package identifiers and versions;
- theory/model, constructor, transform, analysis, constraint, policy,
  realizer, notation, formatter, lint, and diagnostic registration traits;
- context-resolution and package-composition rules;
- a registry assembled explicitly by an application;
- scholarly/practitioner provenance and a required modeling-boundary
  statement.

`neume-packages` owns bundled implementations:

- Western tonal and contrapuntal packages;
- set and serial packages;
- non-12-TET tuning and ratio packages;
- modal and melodic packages;
- cyclic and interlocking packages;
- named genre/tradition packages and their sourced data;
- electronic production packages where the data are genuinely package-level.

The initial bundled implementations are modules in one
`neume-packages` crate. A package becomes its own
`neume-package-<name>` crate only when independent compilation, licensing, or
distribution requires it. Per-package crates must implement the same contract
and may not introduce reverse dependencies.

This split directly replaces both `neume-genres` and `neume-recipe`.
“Recipe” remains a domain term where useful, not a universal registry layer.

Neither crate depends on `neume-dsl`, `neume-panproto`, `neume-view`,
`neume-output`, `neume-live`, `neume-synth`, or `neume-dsp`. Instrument
profiles describe semantic capabilities, not synth preset names.

Target normal workspace dependencies:

- `neume-package` may depend on `neume-core`, `neume-structure`,
  `neume-cat`, `neume-transform`, `neume-analysis`, and `neume-realize`;
- `neume-packages` may depend on `neume-package` and those same semantic
  crates.

### `neume-dsl`: source language and semantic compilation

`neume-dsl` owns:

- the typed source AST;
- parsing through `neume-grammar`;
- name resolution and type checking;
- package-vocabulary resolution against an injected `neume-package`
  registry;
- elaboration, hygienic expansion, canonical unparse, formatting, and lint;
- construction of structural values, transform terms, analyses, and
  realization requests;
- compilation through realization into a materialized performance plan.

It does not own bundled packages, schemas, Panproto denotation, history,
views, exporters, buses, synths, DSP, devices, or live playback.

`neume-dsl` accepts a registry from its caller. It never imports
`neume-packages` to create a hidden global default.

Target normal workspace dependencies:
`neume-grammar`, `neume-core`, `neume-structure`, `neume-transform`,
`neume-realize`, and `neume-package`.

### `neume-panproto`: the Panproto bridge

`neume-panproto` is the only crate with direct normal Cargo dependencies on
the Panproto stack. It owns:

- stable schema identifiers and schema construction for core, structure,
  transform, analysis, realization, package metadata, and DSL values;
- encoding and decoding between optimized Rust values and Panproto values;
- newtype adapters required by Rust orphan rules;
- conversion of `neume-cat` declarations and package models into
  `panproto-gat` theories, models, and scoped law checks;
- schema denotation of compiled DSL programs;
- protocol-level migration code used for one-time repository rewrites;
- exact re-exports of Panproto protocol types needed by view, history, and
  olog consumers.

Semantic crates do not expose `ModelValue` or `Schema` in their public APIs.
They expose ordinary Rust values which this bridge projects.

`neume-panproto` may depend on all semantic compilation crates through
`neume-dsl`; none of those crates may depend back on it.

Target normal workspace dependencies:
`neume-core`, `neume-structure`, `neume-cat`, `neume-transform`,
`neume-analysis`, `neume-realize`, `neume-package`, and `neume-dsl`.

`panproto-mig` is permitted here only during an explicit one-time workspace
rewrite. No migration registry is shipped as a promise to load obsolete
prerelease values.

### `neume-view` and `neume-output`: views and rendering

`neume-view` directly replaces `neume-foreign`. It owns:

- bidirectional structural views through the `neume-panproto` protocol;
- alternate source/notation languages;
- view-specific parsing, pretty-printing, spans, and event/source identity
  correspondence;
- staff, keyboard, guitar, Tonnetz, graph, and similar inspectable views.

It depends on `neume-panproto` and the package contract, not on
`neume-dsl`, `neume-synth`, `neume-dsp`, or live runtime crates. If a view
needs a Panproto trait, it names the exact re-export from
`neume-panproto` rather than adding another Panproto Cargo dependency.

`neume-output` remains the one-way export crate. It owns MIDI, MusicXML,
Reaper, and other concrete file writers over core patterns and structural
score values. It does not load source, host plugins, synthesize audio, or
depend on `neume-rt` or `neume-synth`.

Offline audio rendering is execution of a compiled performance plan and
therefore remains in the live/runtime stack. It is not a structural view and
not part of `neume-output`.

Target normal workspace dependencies:

- `neume-view`: `neume-panproto`, `neume-package`;
- `neume-output`: `neume-core`, `neume-structure`.

### Runtime and application composition

The runtime family consumes materialized performance plans:

- `neume-bus` owns routing values and depends only on `neume-core`;
- `neume-devices` owns pure external-hardware profiles and capabilities and
  does not depend on packages;
- `neume-dsp` remains independent signal processing;
- `neume-synth` depends on `neume-dsp`, not semantic crates;
- `neume-rt` owns real-time transport, event delivery, physical audio I/O,
  and control-side audio-device discovery;
- `neume-live` assembles bus, device, transport, synth, and DSP execution.

`neume-live` does not parse source and does not depend on `neume-dsl`,
`neume-package`, `neume-realize`, `neume-panproto`, `neume-view`, or
`neume-output`.

The application hierarchy has one composition root type:

- `neume-app` owns `ApplicationCompositionRoot`, complete package
  installations, deterministic assembly, and package-aware scheduling;
- `neume-standard` constructs that root type with the repository's six
  package selections and realization adapters;
- `neume-cli`, `neume-tui`, and `neume-lsp` consume the process-wide standard
  assembly instead of defining host-specific roots;
- custom applications assemble the same `neume-app` root directly;
- `neume-py` remains on its existing package-free scheduling behavior until
  the separately tracked Python package-awareness work is implemented;
- `neume-history` and `neume-olog` consume `neume-panproto`, not
  `neume-dsl`;
- `neume-corpus` consumes analysis, views, history, and output as an
  application service;
- `neume-steer` consumes compiled semantic services and does not become a
  dependency of them.

## Allowed dependency graph

An arrow means “may have a normal Cargo dependency on.”

```text
applications
  -> dsl
  -> packages
  -> panproto -> {dsl, package, realize, analysis, transform, cat, structure, core}
  -> view     -> {panproto, package}
  -> output   -> {structure, core}
  -> live     -> {bus, devices, rt, synth, dsp, core}
  -> history/olog -> panproto

dsl
  -> {grammar, package, realize, transform, structure, core}

packages
  -> package
  -> {realize, analysis, transform, cat, structure, core}

package
  -> {realize, analysis, transform, cat, structure, core}

realize
  -> {analysis, transform, cat, structure, stoch, core}

analysis
  -> {cat, structure, core}

transform
  -> {cat, structure, stoch, core}

cat       -> core
structure -> core
stoch     -> {cat, core}

live -> {bus, devices, rt, synth, dsp, core}
rt   -> {core, synth, dsp}
synth -> dsp
bus -> core
devices -> core
```

The diagram is a permission ceiling, not a requirement to add every listed
edge. A crate should use the smallest subset it needs.

## Forbidden directions

The following are architecture violations even if Cargo can compile them:

1. `neume-core` depending on any semantic, package, protocol, view, or
   runtime crate.
2. `neume-structure` depending on category implementations, transforms,
   analysis algorithms, realization, packages, DSL, Panproto, views,
   exporters, or runtime.
3. `neume-cat` depending on `neume-structure`, packages, DSL, runtime, or a
   Panproto crate.
4. `neume-transform` depending on realization, package data, DSL, Panproto,
   rendering, synth, DSP, or live runtime.
5. `neume-analysis` depending on realization, package data, DSL, Panproto,
   or runtime.
6. `neume-realize` depending on package implementations, DSL, Panproto,
   views, exporters, devices, synth, DSP, buses, or live runtime.
7. `neume-package` or `neume-packages` depending on DSL grammar, Panproto,
   views, exporters, runtime, synth, or DSP.
8. `neume-dsl` depending on `neume-packages`, Panproto, history, views,
   exporters, buses, devices, runtime, synth, or DSP.
9. any crate other than `neume-panproto` declaring a direct normal Cargo
   dependency on `panproto-*`.
10. `neume-view` depending on `neume-dsl` or runtime implementation crates.
11. `neume-output` depending on `neume-rt`, `neume-live`, `neume-synth`, or
    `neume-dsp`.
12. `neume-live` depending on source compilation, realization, package,
    protocol, history, view, or export crates.
13. package selection inferred from bus names, channel 10, preset strings,
    plugin identities, filenames, or view names.
14. package constructors implemented as new grammar productions when an
    ordinary registered value or function can express them.

Development-only test dependencies may cross upward to integration harnesses,
but production code must not be enabled by a dev dependency and shared test
utilities must not become hidden runtime boundaries.

## Disposition of current crates

| Current crate | Target disposition |
| --- | --- |
| `neume-core` | retain; remove Panproto, migration, and VCS ownership |
| `neume-harmony` | delete; carriers to `neume-structure`, tonal content to `neume-packages`, operations to transform/realize |
| `neume-cat` | retain; remove direct Panproto ownership |
| `neume-pattern-transform` | retain as the typed one-way materialized-pattern layer; use `neume-transform` registrations for structural focus |
| `neume-effect` | retain reusable handler composition; use the `Transform` family for effectful transform dispatch |
| `neume-ornament` | generic primitives to transform, idiomatic vocabularies to packages; delete |
| `neume-features` | merge into `neume-analysis`; delete |
| `neume-hierarchy` | carriers to structure, algorithms to analysis; delete |
| `neume-constraint` | merge typed musical constraints into `neume-realize`; delete |
| `neume-solve` | merge musical search into `neume-realize`; delete public duplicate |
| `neume-analysis` | retain with narrowed algorithmic ownership |
| `neume-genres` | replace with bundled modules in `neume-packages`; delete |
| `neume-recipe` | contract/composition to `neume-package`, data to `neume-packages`; delete |
| `neume-dsl` | retain and remove application/runtime/protocol dependencies |
| new `neume-panproto` | collect semantic schema/GAT/migration adapters |
| `neume-foreign` | rename directly to `neume-view`; delete old crate name |
| `neume-output` | retain and remove runtime/synth dependencies |
| `neume-bus` | retain and replace category dependency with core routing values |
| `neume-devices` | retain and remove genre dependency |
| `neume-live` | retain as compiled-plan executor; remove DSL/solver/output dependencies |
| `neume-history` | retain as a `neume-panproto` consumer; remove DSL dependency |
| `neume-olog` | retain as a `neume-panproto` consumer |
| `neume-ext`, `neume-steer`, `neume-corpus`, `neume-py` | top-level consumers; migrate after semantic boundaries stabilize |
| new `neume-app` | own the single generic application composition root |
| new `neume-standard` | construct the repository package selection through `neume-app` |
| `neume-cli`, `neume-tui`, `neume-lsp` | consume `neume-standard`; define no root type |

## Migration sequence

Every step is a direct workspace migration. Temporary work may coexist on an
implementation branch, but the completed step does not leave the replaced
public crate or API behind.

### 1. Introduce structural ownership

Create `neume-structure` with stable semantic IDs, context, diagrams, regions,
analysis carriers, correspondences, and hierarchy carriers. Move general
values out of `neume-harmony`, `neume-hierarchy`, and `neume-analysis`.
Update all repository callers in the same change.

Move tonal/chord-specific values into a temporary target module under
`neume-packages`, not into `neume-structure`. Delete `neume-harmony` from the
workspace before this step is complete.

### 2. Purify categorical machinery

Remove direct Panproto types from `neume-cat`. Retain pure Rust declarations,
traits, free terms, and law-checking inputs. Move domain-specific categorical
models to the appropriate bundled package.

No `neume-cat-legacy` or `ModelValue` re-export is introduced.

### 3. Replace transformation ownership

Create `neume-transform`, move typed structural transformation terms into it,
and update every caller. Wire the existing `neume-pattern-transform`,
`neume-effect`, and `neume-ornament` abstractions to that boundary rather than
deleting them. Do not retain the old word “lens” for one-way transforms.

### 4. Consolidate analysis and realization

Move feature and hierarchy algorithms into `neume-analysis`. Create
`neume-realize` around the new structural carriers and transform terms. Move
constraints, search, explanation, and materialization from
`neume-constraint` and `neume-solve`.

Update all callers and delete `neume-features`, `neume-hierarchy`,
`neume-constraint`, and `neume-solve`. There is one musical realization API.

### 5. Replace genre/recipe registries with packages

Create `neume-package` and `neume-packages`. Move registry contracts and
composition first, then bundled data and implementations. Require every
bundled package to declare provenance and its modeling boundary.

Update devices, analysis, realization, examples, and tests to use explicit
capabilities and injected registries. Delete `neume-genres` and
`neume-recipe`; do not provide aliases for their registry keys or Rust paths.

### 6. Invert DSL and runtime composition

Change `neume-dsl` to accept a package registry and to emit a compiled
performance plan. Move built-in registry construction to CLI/TUI/Python
composition roots. Remove bus, synth, DSP, live, output, and package-
implementation dependencies from `neume-dsl`.

Change `neume-live` to accept only a compiled plan. Remove its DSL, solver,
and exporter dependencies. Change `neume-bus` and `neume-devices` to depend
downward on core capability values.

All repository source is rewritten to the new language in this step. Old AST
variants and syntax fail; they are not parsed into compatibility nodes.

### 7. Centralize Panproto

Create `neume-panproto` after the semantic Rust values stabilize. Move schema
IDs, encoders, decoders, GAT adapters, DSL denotation, and one-time migration
code into it. Remove every other direct normal `panproto-*` dependency.

Rewrite repository-owned schema/history fixtures once if necessary, then
delete the migration path. Update history and olog to consume the bridge.
There is no runtime fallback for old prerelease schemas.

### 8. Separate views from outputs

Rename `neume-foreign` directly to `neume-view` and rewrite it around
`neume-panproto`. Remove DSL, synth, DSP, and runtime dependencies. Keep
source/event identity correspondences in the view result.

Remove runtime and synth dependencies from `neume-output`. Audio rendering
continues through the compiled-plan runtime path.

### 9. Migrate top-level consumers and delete residue

Update CLI, TUI, Python, corpus, steer, extension, history, and documentation.
Remove old Cargo members, feature flags, imports, examples, snapshots, and
book prose. Run all contrasting package examples through parse, expansion,
realization, views, export, live playback, and offline rendering.

The migration is complete only when searches for the deleted crate names and
old syntax return no production callers.

## Enforcement and acceptance

ARC-004 is implemented when:

1. `cargo metadata` matches the allowed graph and a CI graph check rejects
   every forbidden edge above;
2. only `neume-panproto/Cargo.toml` has normal `panproto-*` dependencies;
3. `neume-structure`, `neume-cat`, `neume-transform`,
   `neume-analysis`, and `neume-realize` compile and test without package,
   DSL, protocol, view, export, or runtime crates;
4. `neume-dsl` can compile against an explicitly supplied test registry
   without `neume-packages`;
5. `neume-live` can execute a constructed plan without linking `neume-dsl`
   or any semantic package;
6. the deleted crates are absent from workspace members and no compatibility
   facade or deprecated re-export remains;
7. Western tonal, set/serial, non-12-TET, modal/melodic, and
   cyclic/interlocking acceptance packages all compile and render through
   the same structure/transform/realization interfaces;
8. Panproto law checks, history, olog, views, exports, live playback, and
   offline rendering preserve stable semantic and event identity.

## Consequences

Positive consequences:

- chordal harmony is no longer the universal structural vocabulary;
- domain packages can be rich without making the scheduler package-aware;
- structural compilation, protocol projection, representation, and sound
  execution become independently testable;
- Panproto version and type identity have one owner;
- alternate views and history operate on structural values rather than
  importing the source compiler;
- runtime crates stop linking analysis and search machinery.

Costs accepted by this decision:

- this is a large breaking workspace rewrite;
- application roots must explicitly construct and pass registries;
- several current crates disappear or are renamed;
- schema adapters require explicit newtypes and conversions;
- some tests must move from unit crates to cross-layer integration harnesses.

These costs are preferable to preserving unreleased boundaries which encode
Western harmony, package data, source compilation, protocol projection, and
audio execution in the same dependency neighborhoods.
