# Architecture

Neume is a 42-crate prerelease workspace with two connected systems:

1. a control-side compiler that turns `.neu` source into checked structure,
   realization evidence, immutable materialization plans, and generic event
   patterns; and
2. a runtime that consumes those patterns without parsing source, resolving
   packages, searching candidates, or constructing Panproto graphs in the
   audio callback.

The generalized structural architecture is implemented. Its universal
carriers, package registry, typed transforms, realization engine,
materialization plans, and scheduler boundary are real code, not a future
migration. Package activation is not complete, however. The bundled tonal
keyboard path and a test-only external package cross the whole application
pipeline. SATB, serial, spectral, directional modal, and cyclic packages still
have specific missing language or scheduling adapters.

Neume is fully prerelease. The current crate boundaries and source forms are
not compatibility promises.

## The control-side pipeline

```mermaid
flowchart LR
    S[".neu source"] --> P["Tree-sitter parse"]
    P --> A["Typed Program AST"]
    A --> E["Expansion and package elaboration"]
    K["Frozen package registry"] --> E
    E --> T["Typed structural values and transform terms"]
    T --> B["StructuralRealizationBoundary"]
    B --> R["RealizationResult"]
    R --> M["MaterializationPlan of MidiEvent"]
    M --> Q["Generic scheduler"]
    Q --> C["Traced schedule"]
    C --> L["Live session"]
    C --> O["Offline export"]
    A --> D["Panproto denotation"]
    D --> H["History and olog views"]
```

This graph contains two related paths. The executable scheduling path runs
from source through elaboration and optional structural realization into
generic patterns. The denotation path projects the parsed program into a
Panproto schema for structural history and olog inspection. Denotation does
not replace the native runtime carriers.

### Parse and walk

`neume-grammar` owns the tree-sitter grammar and generated parser.
`neume-dsl::walk` converts the concrete syntax tree into the typed `Program`
AST. Syntax and source spans remain available for diagnostics, formatting,
and playback highlighting.

The parser can reuse unchanged tree-sitter subtrees after an edit. Later
semantic passes currently re-evaluate the relevant program rather than
maintaining a fully incremental typed dependency graph.

### Expand and elaborate

`neume-dsl` expands modules and macros, resolves definitions, and elaborates
package-qualified values against an immutable
`neume_package::RegistrySnapshot`. Packages declare their sorts, constructors,
transforms, analyses, constraints, policies, realizers, materializers,
diagnostics, and capabilities through `PackageDefinition`.

Registry validation rejects incomplete definitions, conflicting components,
missing dependencies, stale evidence, and invalid model requirements before
scheduling. Universal crates do not switch on package names.

Package-owned notation can remain concise and tradition-specific. Elaboration
must resolve that notation to qualified identities and checked values before
it reaches the scheduler.

### Transform abstract structure

`neume-structure` supplies theory-indexed diagrams, contexts, regions,
analyses, correspondences, and stable identities. `neume-transform` supplies
typed transform terms, handlers, and derivation traces. These carriers do not
assume that every musical object is a chord, a twelve-tone pitch, a fixed
voice, or a simultaneous stack.

A package may interpret the same universal relationship differently or
introduce a package-specific sort. Transform evaluation remains separate from
realization. An ordered serial inversion, for example, is meaningful without
choosing an octave, instrument, rhythm, or playback target.

### Realize and materialize

`neume-realize` owns immutable requests, bounded candidate generation, hard
constraints, exact rational soft costs, global finite-path optimization,
correspondence evidence, derivations, and materialization plans. Packages
supply the musical candidates and policies. The engine supplies the generic
search and evidence discipline.

`StructuralRealizationBoundary` is the application injection point between an
`ExpandedProgram` and named `MaterializationPlan<MidiEvent>` values. It
receives the whole elaborated program so a package can make global decisions.
The central scheduler sees only binding names, offsets, generic MIDI patterns,
and retained immutable plans.

A materialization plan is more than an event list. Every event has structural
provenance that points back through concrete and abstract entities,
correspondences, transformations, derivations, request identity, result
identity, and materializer decisions. Playback, export, and inspection can
share that plan instead of reconstructing meaning from MIDI.

### Schedule generic events

`neume-dsl::schedule_with_realization` prepares the injected plans and merges
their generic patterns with ordinary pattern expressions. The scheduler
evaluates sequencing, parallel composition, sections, loops, bindings, typed
pattern transforms, routing metadata, and timing. It does not know tonal,
serial, spectral, modal, or cyclic vocabulary.

The traced schedule retains structural materializations beside the event
patterns. This is the intended handoff to playback, export, highlighting, and
inspection.

## Application composition

`neume-cli` currently owns the bundled application composition root. It
constructs the package registry, freezes a deterministic snapshot, and
injects application-selected realization boundaries into `neume-dsl`.
`neume-lsp` consumes that same frozen snapshot for package-aware completion
and help. It does not maintain an editor-only package catalog.

This placement is deliberate. A reusable language crate cannot decide which
traditions, models, targets, or policies an application wants to install.
Downstream applications can construct their own registry and boundary without
editing the scheduler. The cross-theory external-package fixture proves that
path across all ten acceptance surfaces.

The bundled composition root is not complete. Its concrete playback boundary
currently realizes tonal keyboard and tonal figuration plans. Other bundled
packages contain substantial structural and realization code, but their
missing adapters remain observable in the acceptance matrix.

## Current package coverage

The checked-in cross-theory acceptance matrix executes ten surfaces for seven
fixtures. It currently records 43 supported cells and 27 unsupported cells
out of 70.

| Fixture | Supported cells | Missing public seams |
| --- | ---: | --- |
| Tonal keyboard | 10 of 10 | none in the tested pipeline |
| SATB counterpoint | 4 of 10 | notation, elaboration, typed transform registration, scheduling, source round trip |
| Pitch-class serial | 6 of 10 | target realization, scheduling, rendering, canonical diagram inspection |
| Ratio spectral | 5 of 10 | notation, elaboration, scheduling, source round trip |
| Directional modal | 3 of 10 | notation, elaboration, concrete realization, scheduling, rendering |
| Cyclic interlocking | 5 of 10 | notation, component implementations, scheduling, source round trip |
| External echo | 10 of 10 | none in the tested pipeline |

An unsupported cell is not an assertion that the package has no useful
implementation. SATB already has global search and a four-part materializer.
Spectral realization already preserves exact ratios while selecting an
explicit approximation target. Cyclic realization already selects
complementary roles globally. The missing work is to wire those existing
abstractions through the public package and application boundaries.

The machine-readable source of truth is
`crates/neume-cli/tests/fixtures/cross_theory_acceptance.json`. Its test runs
the claimed public path for every supported cell and requires a concrete
missing-seam explanation for every unsupported cell.

## Panproto and structural persistence

Panproto is an interchange and protocol boundary, not Neume's native semantic
domain. The workspace pins every Panproto dependency to v0.65.0 from one
upstream Git tag so cross-crate type identity remains coherent.

`neume-panproto` owns strict generalized codecs for structural identity,
contexts, diagrams, regions, analyses, typed transforms, realization requests,
correspondences, derivations, traces, rejections, results, and package
contracts. Purpose-specific integrations also remain in their owning crates:

- `neume-core` owns core event and composition schemas;
- `neume-dsl` owns source-program denotation;
- `neume-history` owns Panproto VCS composition history;
- `neume-foreign` owns grammar-backed foreign views;
- `neume-effect` owns effect-theory protocol values; and
- `neume-olog` owns categorical presentation and query projections.

Two important persistence seams remain. There is no canonical Panproto carrier
for a complete elaborated program after package resolution, and event-bearing
materialization plans cannot yet be reloaded without rerunning realization.
Those gaps prevent complete structural state from serving as the sole shared
artifact for playback, export, history, and editing.

## Runtime and audio boundary

```mermaid
flowchart LR
    Q["Materialized schedule"] --> S["neume-live session"]
    S --> E["neume-rt engine"]
    E --> I["Built-in synth or plugin"]
    I --> X["Per-bus audio"]
    X --> M["Mixer and sends"]
    M --> A["Audio device or WAV"]
```

`neume-live` maps scheduled voices and sections into tracks, clips, scenes,
routing, mixer state, and launch state. `neume-rt` owns transport,
sample-accurate event dispatch, audio and MIDI I/O, plugin hosting, and the
audio callback. `neume-synth` and `neume-dsp` provide the built-in sound
generators, effects, and meters.

Parsing, elaboration, Panproto projection, candidate generation, optimization,
and materialization run on the control side. Sparse schedule edits cross into
the engine as pre-materialized replacements. The callback advances transport,
dispatches due events, renders instruments and plugins, and mixes bounded
audio buffers.

The callback has explicit operational limits. Contention can produce a silent
block, and arbitrary third-party plugin code cannot be proven real-time safe
by Neume. Runtime telemetry is also an evolving surface. See
[Scheduling and real-time safety](./scheduling-and-rt-safety.md) for the
tested queue, capacity, and ownership contracts.

## Export, views, and history

Offline MIDI, MPE, MusicXML, Reaper, and audio rendering consume the same
scheduled material rather than maintaining theory-specific renderers.
Grammar-backed foreign-language views live in `neume-foreign`. They expose
declared structural relationships and explicit loss boundaries rather than
claiming that every source language is a lossless spelling of `.neu`.

The denoted Panproto schema feeds `neume-history` for structural revisions,
diffs, merges, and blame, and `neume-olog` for categorical presentation and
queries. These paths complement the runtime schedule. They do not currently
persist the complete elaborated program or the event-bearing materialization
plan.

## What is complete and what is not

The following architectural claims are implemented and executable:

- theory-neutral structural carriers with stable identity and provenance;
- certified, immutable package registries with external extension;
- qualified typed transforms and package-owned component invocation;
- generic bounded realization with hard and soft separation;
- global correspondence-aware selection and traced materialization;
- an injected, package-neutral structural realization boundary;
- retained materialization plans in traced schedules;
- a complete external package path without central package-name dispatch; and
- control-side separation from real-time audio processing.

The following seams remain intentionally visible:

- bundled SATB, serial, spectral, modal, and cyclic package activation is
  incomplete;
- complete elaborated programs and event-bearing plans lack canonical
  persistence;
- foreign bridges have declared grammar and information-loss gaps;
- composer tooling still lacks project-wide indexing for unopened imports and
  uniform package inspection across every application surface; and
- release packaging, sustained performance evidence, and platform
  distribution are not complete.

These are backlog items, not reasons to delete the existing abstractions or
hide missing behavior behind a fallback scheduler.

## See also

- [Theory-indexed musical structure](./generalized-musical-structure.md)
- [Realization: feasibility, preference, and materialization](./realization-boundary.md)
- [Why Panproto?](./why-panproto.md)
- [Scheduling and real-time safety](./scheduling-and-rt-safety.md)
- [Verification scopes and claim boundaries](./verification-limits.md)
- [Crate map](../reference/crate-map.md)
