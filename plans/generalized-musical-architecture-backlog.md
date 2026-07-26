# Backlog: Generalized musical structure and tradition ergonomics

Status: active.
Last revised: 2026-07-25.
Architecture plan:
[`generalized-musical-architecture.md`](./generalized-musical-architecture.md).
Accepted decisions and baselines:

- [target language](./generalized-musical-language-adr.md);
- [current-state deletion map](./generalized-musical-architecture-deletion-map.md);
- [crate boundaries](./generalized-musical-crate-boundaries.md);
- [normative glossary](./generalized-musical-glossary.md);
- [behavior and performance baselines](./generalized-musical-behavior-baselines.md).

## Governing rule

**This workspace is fully prerelease. Backward compatibility is out of scope.**

Every item below may make clean breaking changes to `.neu` syntax, the Rust
API, crate boundaries, panproto schemas, stored histories, CLI output,
fixtures, examples, snapshots, and documentation.

The following are backlog defects, not conveniences:

- retaining old and new AST variants;
- accepting legacy syntax through aliases or fallback parsers;
- adding deprecated Rust wrappers;
- keeping old scheduler branches behind feature flags;
- preserving opaque string representations beside structural replacements;
- writing a permanent “modernize old source” command;
- treating repository-owned examples as compatibility fixtures.

When an item replaces an abstraction, its definition of done includes:

1. migrate all repository-owned callers;
2. update docs, examples, tests, and snapshots;
3. delete the obsolete implementation;
4. verify that obsolete syntax or APIs fail rather than silently selecting a
   legacy path.

`panproto-mig` may perform a one-time internal rewrite during development. It
does not create a promise to load old prerelease data after the replacement
lands.

## Priority and status conventions

| Label | Meaning |
| --- | --- |
| P0 | Architectural or critical-path work; blocks most later items |
| P1 | Required for the first complete vertical slice |
| P2 | Required before the architecture can be considered general |
| P3 | Important tooling or breadth after the core is proven |
| `[ ]` | Not started |
| `[-]` | In progress |
| `[x]` | Complete and deletion criteria satisfied |

## Global definition of done

An implementation item is complete only when:

- its public concepts have Rust documentation;
- relevant values have structural panproto schemas;
- every categorical claim has a theory, model bridge, and scoped checker;
- parser, elaboration, expansion, unparse, and schedule tests cover any
  language surface;
- deterministic behavior and stable identity are tested;
- repository-owned examples compile and run;
- the mdBook builds and its executable snippets pass;
- `cargo fmt --all -- --check`, targeted Clippy, and `git diff --check` pass;
- no work occurs in the audio callback that belongs in parsing, schema
  construction, theory resolution, search, or provenance generation;
- superseded code has been deleted rather than deprecated.

## Dependency outline

```text
ARC decisions
  ├─ STR structural carriers and schemas
  │    ├─ CAT theories and law checkers
  │    ├─ TRN typed transformation calculus
  │    └─ RZN realization and solver
  │           └─ DSL language replacement
  │                  ├─ PKG tradition/model packages
  │                  ├─ VIEW alternate views/history/olog
  │                  └─ UX CLI/TUI
  └─ TEST validation harnesses span every phase

Final deletion and consolidation depend on all vertical slices.
```

The first Western tonal slice may begin once the structural and transform
interfaces stabilize. The universal kernel must not be frozen until set/serial,
non-12-TET, modal/melodic, and cyclic/interlocking slices have challenged it.

## Parallel work and collision boundaries

The backlog is suitable for parallel agents only after dependencies are
respected.

| Lane | Primary ownership | High-collision files |
| --- | --- | --- |
| A: algebra | `neume-cat`, law bridges, theory tests | `neume-cat/src/{traits,laws}.rs`, theory module list |
| B: structure | generalized structure crate, core IDs/provenance, schemas | new carrier modules, `neume-core/src/schema.rs` |
| C: language | grammar, AST, walker, desugar, unparse, expansion | `grammar.js`, generated parser files, `ast.rs`, `walk.rs`, `unparse.rs` |
| D: realization | constraints, candidate generation, solver, derivation | `neume-solve`, schedule realization boundary |
| E: packages | built-in theory/tradition packages and examples | package registry and shared fixture indexes |
| F: views/tooling | foreign lenses, history, olog, CLI/TUI | view registries, snapshots, CLI command enums |
| G: documentation | RFC/book/reference/tutorials | `book/src/SUMMARY.md`, bibliography, example index tests |

Do not split one grammar change among multiple agents: grammar definition,
generated parser artifacts, walker, AST, unparser, formatter, and round-trip
tests form one collision cluster. Likewise, one owner should land protocol
kind changes together with denotation changes.

## Epic ARC — Architectural decisions and prerequisites

### [x] ARC-001 — Ratify the prerelease clean-break policy

Priority: P0.

Work:

- Add a short prerelease policy to the repository-level contributor
  documentation.
- Reference this plan and backlog.
- State that compatibility code requires an explicit architecture exception.

Acceptance:

- Review templates or contributor guidance ask which obsolete path the change
  deletes.
- No document describes unreleased syntax as a compatibility contract.

### [x] ARC-002 — Reconcile the semantic plan with the homogeneous DSL RFC

Priority: P0.
Depends on: ARC-001.

Work:

- Review the workspace design note `notes/neume-homogenization-rfc.md`
  against the requirements in the architecture plan.
- Produce one authoritative decision for type syntax, ordinary values,
  packages/imports, pattern literals, and effectful transform terms.
- Supersede contradictory sections instead of maintaining two proposed
  languages.

Acceptance:

- One RFC owns the target language grammar.
- Syntax sketches in other documents are clearly illustrative or updated.
- The result supports package-provided high-level vocabulary without new
  grammar keywords per tradition.

### [x] ARC-003 — Inventory current implementations and write the deletion map

Priority: P0.
Depends on: ARC-001.

Work:

- Inventory current harmony AST, parsing, denotation, scheduling, chord transform,
  PLR walks, progression recipes, voice-leading metrics, constraint rules,
  exports, foreign views, examples, and documentation.
- For every narrow path, name the replacement backlog item and deletion item.
- Identify code that is already sufficiently abstract and should be wired
  rather than replaced.

Acceptance:

- No existing harmony or transformation path lacks an owner and disposition.
- The map distinguishes reuse, generalization, and deletion.

### [x] ARC-004 — Settle crate boundaries and names

Priority: P0.
Depends on: ARC-003.

Work:

- Decide whether `neume-harmony` is renamed/replaced by a generalized
  structure crate.
- Decide whether package data remain in `neume-genres`, move to a new
  theory/model crate, or split by responsibility.
- Preserve acyclic dependencies between core carriers, algebra, registries,
  solvers, DSL, and runtime.

Acceptance:

- A target crate-dependency diagram exists.
- Names do not imply that chordal harmony is universal.
- The chosen rename/split is applied directly when implementation begins; no
  compatibility facade is planned.

### [x] ARC-005 — Define the semantic glossary

Priority: P0.
Depends on: ARC-002, ARC-004.

Work:

- Define `theory`, `model`, `context`, `diagram`, `entity`, `region`,
  `analysis`, `transformation`, `correspondence`, `realization`, `derivation`,
  `package`, and `view`.
- Reserve “lens,” “migration,” “morphism,” “action,” and “solver” for their
  precise meanings.

Acceptance:

- Rust types, DSL docs, panproto theories, and book prose use the same terms.
- “Chord” and “scale” are domain terms, not aliases for universal carriers.

### [x] ARC-006 — Capture behavior and performance baselines

Priority: P1.
Depends on: ARC-003.

Work:

- Record parse/schedule/render behavior for representative current examples.
- Record scheduler and real-time performance budgets.
- Preserve musical intent where still desired, without preserving old source
  or API shapes.

Acceptance:

- Baselines can distinguish intentional architectural breaks from accidental
  playback regressions.
- No baseline test requires legacy syntax to remain accepted.

## Epic STR — Generalized structural carriers and schemas

### [x] STR-001 — Introduce stable structural and derivation identities

Priority: P0.
Depends on: ARC-004, ARC-005.

Work:

- Define IDs for theory, model, context, diagram, entity, region, analysis,
  transform step, realization, correspondence, and derivation nodes.
- Define deterministic derivation rules from source and parent identity.
- Separate stable semantic identity from collection position.

Acceptance:

- Formatting and unrelated insertion do not rename unaffected semantic nodes.
- Repeated realization with equal inputs produces equal derived IDs.
- IDs survive schema denotation and schedule materialization.

### [x] STR-002 — Define theory, model, and context carriers

Priority: P0.
Depends on: STR-001.

Work:

- Add theory/model references and explicit musical context.
- Include tuning, temporal context, ensemble capabilities, analysis frame,
  selected package, and seed path without requiring every model to use every
  field.
- Avoid inference from bus names, MIDI channels, or preset names.

Acceptance:

- Context is serializable to a structural schema.
- A model can reject missing or incompatible context with a typed diagnostic.
- Test contexts cover 12-TET, non-12-TET, non-pitched, and live-horizon cases.

### [x] STR-003 — Implement the theory-indexed musical diagram

Priority: P0.
Depends on: STR-001, STR-002.

Work:

- Define finite typed entities and relations with references to theory/model
  and context.
- Provide validated construction, traversal, restriction, union, and
  substitution operations.
- Keep runtime access typed or registry-mediated; do not spread unvalidated
  JSON values through the engine.

Acceptance:

- A diagram can represent a tonal sonority, pitch-class set, ratio aggregate,
  rhythmic cycle, and unpitched structural role without changing its core
  type.
- Invalid references and cross-theory relationships fail during construction.
- Schema and Rust value round trips are tested.

### [x] STR-004 — Generalize temporal support into musical regions

Priority: P0.
Depends on: STR-003.

Work:

- Represent points, intervals, cycles, hierarchy nodes, and open live
  horizons.
- Allow analyses and transformations to cover regions rather than assuming
  one simultaneous onset.
- Integrate existing tick, cycle, and hierarchy abstractions.

Acceptance:

- A strummed chord, arpeggio, sustained drone, and gradual spectral change can
  share one analytical region.
- Region restriction and composition preserve valid support.

### [x] STR-005 — Implement multiple contextual analyses

Priority: P0.
Depends on: STR-003, STR-004.

Work:

- Attach zero or more typed analyses to a region.
- Store context, provenance, confidence/authority, and
  descriptive/prescriptive/generated status.
- Keep analytical edits separate from material rewrites.

Acceptance:

- One region can carry incompatible tonal and set-class analyses.
- Removing an analysis does not remove sounding entities.
- Explicit realization from an analysis records a new derivation edge.

### [x] STR-006 — Implement transformation, realization, and derivation schemas

Priority: P0.
Depends on: STR-003, STR-005.

Work:

- Add structural schemas for typed transform terms, constraints, policies,
  correspondences, realization requests/results, costs, and provenance.
- Ensure known transform structure is not stored as opaque source code.

Acceptance:

- A structural diff can identify a changed transform, policy weight, hard
  constraint, or voice assignment.
- Every concrete entity in a realization can refer to its abstract source and
  derivation step.

### [x] STR-007 — Replace opaque harmony denotation

Priority: P0.
Depends on: STR-002 through STR-006.

Work:

- Add all emitted structural kinds to the Neume panproto protocol, including
  the currently omitted `harmony` kind during the transition.
- Replace chord-string constraints with structural sonority/progression
  vertices and edges.
- Denote transform and realization terms structurally.

Acceptance:

- The schema contains addressable root/member/role or theory-specific object
  nodes rather than only `"Cmaj7"` text.
- Olog and history tests can traverse the new relationships.
- The old opaque harmony denotation is deleted.

Completion:

- Harmony values denote as recursively addressable constructor, list, record,
  field, reference, symbol, string, and integer nodes with semantic identities.
- Generic value expressions denote as typed expression/object/array/field and
  scalar graphs; transform and realizer calls are no longer whole-source
  `code` constraints.
- Formatting and unrelated list insertion preserve existing semantic node
  identities, and a committed history revision remains traversable from the
  harmony root to typed leaves through its olog.

### [x] STR-008 — Add canonical schema/Rust round-trip harnesses

Priority: P1.
Depends on: STR-002 through STR-007.

Work:

- Build reusable round-trip and identity-preservation tests for every new
  carrier.
- Add malformed-schema negative fixtures.

Acceptance:

- Every public structural carrier participates in the harness.
- Unknown theory-specific extensions are preserved or rejected according to
  declared protocol behavior, never silently dropped.

Completion:

- One machine-readable inventory covers every public identity, context,
  diagram, region, analysis, package, transform, and realization carrier with
  no pending bridge entries.
- The canonical harness validates every family schema and round-trips composed
  subjects without erasing typed identities.
- A cross-family malformed matrix rejects schema tampering, kind confusion,
  noncanonical collections, stale identities, and unknown open-value variants;
  recursively typed extension payloads round-trip exactly.

## Epic CAT — Algebraic theories and law checking

### [x] CAT-001 — Add an ordinary category theory and Rust trait

Priority: P0.
Depends on: ARC-005.

Work:

- Add object/morphism sorts, source, target, identity, and partial typed
  composition.
- Reuse groupoid machinery where possible without requiring inverses.
- Add complete finite-carrier checking with composability predicates.

Acceptance:

- Positive and deliberately broken finite models prove the checker.
- PLR can embed as an invertible submodel.

### [x] CAT-002 — Add projection-functor theory

Priority: P0.
Depends on: CAT-001, STR-003.

Work:

- Model abstract and concrete categories plus object/morphism projections.
- Check preservation of source, target, identity, and composition.

Acceptance:

- A wrong concrete realization that projects to the wrong abstract
  transformation fails a named equation.
- Carrier scope is printed in failures and documentation.

### [x] CAT-003 — Add weighted-path algebra

Priority: P0.
Depends on: CAT-001.

Work:

- Define zero, path combination, and alternative selection.
- Support vector costs and policy-specific ordering without conflating hard
  constraints with large weights.
- Document when the structure is a monoid, semiring, preorder, or enriched
  category.

Acceptance:

- Associativity, identity, deterministic ordering, and tie behavior are tested.
- Infinity/unreachable has explicit semantics.

### [x] CAT-004 — Add generalized correspondence composition

Priority: P0.
Depends on: CAT-001, STR-003.

Work:

- Represent continuation, split, merge, entry, and exit over finite typed
  entity sets.
- Define composition and identity using the selected span/cospan model.
- Attach typed decorations and costs.

Acceptance:

- Fixed SATB, divisi strings, chord-cardinality change, and disappearing
  voices all use the same correspondence interface.
- Finite exhaustive law checks cover a bounded carrier.

### [x] CAT-005 — Specify admissible realization lifts

Priority: P0.
Depends on: CAT-002, CAT-004.

Work:

- Define the relationship between an abstract morphism, source concrete
  object, and admissible concrete correspondences.
- Decide precisely which fibration/opfibration claims are made.
- Add explicit witnesses and finite procedural checkers for claims that are
  not equational.

Acceptance:

- Documentation does not call object construction alone a cartesian lift.
- At least one finite model verifies existence and the declared universal or
  chosen-lift property.
- Optimization remains a separate layer.

### [x] CAT-006 — Define monoidal/operadic realization laws

Priority: P1.
Depends on: CAT-001, STR-004.

Work:

- Connect sequential, parallel, hierarchical, and signal realization to
  existing temporal-media, ensemble, and signal theories.
- Define preservation laws for the supported structures.

Acceptance:

- Rendering independent parallel material equals parallel rendering.
- Rendering a temporal composition preserves its declared order and support.
- Unsupported structures fail explicitly rather than using an accidental
  event-list interpretation.

### [x] CAT-007 — Add theory/model registration contract

Priority: P0.
Depends on: CAT-001 through CAT-006.

Work:

- Require model-value encoders/decoders, carriers, operations, checker scope,
  and capability declarations.
- Cache validated registrations off the audio thread.

Acceptance:

- Broken models cannot register.
- Infinite/sample-based models advertise incomplete verification clearly.
- A test-only external model registers without central scheduler changes.

### [x] CAT-008 — Audit categorical claims workspace-wide

Priority: P2.
Depends on: CAT-007.

Work:

- Review current uses of category, functor, fibration, colimit, operad, lens,
  and monad.
- Correct overclaims or strengthen their implementations/checkers.

Acceptance:

- Every claim has an implementation link and declared verification boundary.
- The new architecture does not inherit inaccurate terminology.

## Epic TRN — Typed transformation calculus

### [x] TRN-001 — Define sort references and transform signatures

Priority: P0.
Depends on: STR-002, CAT-007.

Work:

- Define source/target sort references, context requirements, purity/effect
  class, and capability metadata for registered operations.

Acceptance:

- Inapplicable transforms are rejected before evaluation.
- Sort diagnostics use package vocabulary and expanded core names.

### [x] TRN-002 — Implement the free typed transformation term

Priority: P0.
Depends on: TRN-001, CAT-001.

Work:

- Implement identity, sequential composition, parallel composition, focus,
  substitution, choice, and legal iteration.
- Preserve primitive identity and source provenance.

Acceptance:

- Composition is type checked.
- Canonicalization respects category laws without erasing user-significant
  provenance.
- Schema denotation is structural.

### [x] TRN-003 — Implement evaluation classes and handlers

Priority: P0.
Depends on: TRN-002.

Work:

- Separate pure, partial, relational, optimizing, stochastic, interactive,
  and continuous operations.
- Wire effectful terms through the existing free-monad handler architecture.

Acceptance:

- Pure evaluation is deterministic and side-effect free.
- Stochastic terms require/derive a seed.
- Optimizing terms require an objective/policy.
- Interactive terms cannot enter offline-pure paths without an explicit
  handler.

### [x] TRN-004 — Implement lawful structural focus

Priority: P1.
Depends on: TRN-002, STR-003.

Work:

- Define optics for regions, layers, analyses, roles, entities, and
  theory-specific selections.
- Specify how complements preserve unselected material.

Acceptance:

- Focused edits preserve unrelated structure and stable identities.
- Get/put-style laws are tested where the optic is bidirectional.

Completion:

- `FocusRegistry` certifies bounded GetPut, PutGet, and PutPut evidence before
  publishing an executable `StructuralOptic`.
- Generic graph, tonal notation/function/Tonnetz, serial set/series, spectral
  ratio/lattice, and structural MusicXML focuses retain exact complements and
  stable source identities. Lossy summaries are explicitly read-only.

### [x] TRN-005 — Implement transform derivation and explanation

Priority: P1.
Depends on: TRN-002, STR-006.

Work:

- Record every primitive, composed path, context, seed, and result reference.
- Provide concise and expanded explanations.

Acceptance:

- `inspect` can explain an output entity back to source and transform steps.
- Equivalent renderings with different derivations remain distinguishable.

### [x] TRN-006 — Register generic transformation families

Priority: P1.
Depends on: TRN-003, TRN-004.

Work:

- Move genuinely generic transpose, invert, restrict, repeat, map, overlay,
  temporal shift, and hierarchical substitution operations onto the typed
  term registry.
- Leave domain-specific transformations in packages.

Acceptance:

- Existing abstractions are wired rather than copied.
- The scheduler no longer maintains a parallel textual dispatch for migrated
  transforms.

Completion:

- Eight tradition-neutral family keys cover transpose, invert, restrict,
  repeat, map, overlay, temporal shift, and hierarchical substitution without
  assigning a universal effect class.
- Package/carrier evaluators opt into the typed registry with exact sorts,
  effects, contexts, and output bounds; materialized pattern transforms adapt
  through that registry rather than a scheduler-owned name switch.

## Epic RZN — Correspondence, realization, and optimization

### [x] RZN-001 — Define realization request and result APIs

Priority: P0.
Depends on: STR-006, CAT-005, TRN-003.

Work:

- Combine abstract material, target model, capabilities, hard constraints,
  soft policy, seed, and anchors.
- Return concrete material, correspondences, costs, diagnostics, and
  derivation.

Acceptance:

- API does not mention chord, MIDI, or SATB in universal types.
- Results retain rejected-constraint and tie-break explanations.

### [x] RZN-002 — Implement bounded candidate generation

Priority: P0.
Depends on: RZN-001.

Work:

- Enumerate concrete candidates through registered realizers.
- Support ranges, capabilities, fixed entities, cardinality policies, and
  package-specific pruning.

Acceptance:

- Candidate sets are deterministic and bounded.
- The same engine accepts tonal voicings, ratio realizations, and non-pitched
  role assignments through registered realizers.

### [x] RZN-003 — Separate hard constraints from cost policies

Priority: P0.
Depends on: RZN-002, CAT-003.

Work:

- Reuse `neume-constraint` rules through typed adapters.
- Define hard feasibility and soft cost evaluation as separate passes.
- Add named policy composition.

Acceptance:

- No forbidden result can win through a lower soft cost.
- Diagnostics identify the exact failed rule and structural entities.

### [x] RZN-004 — Implement global path optimization

Priority: P0.
Depends on: RZN-002, RZN-003, CAT-004.

Work:

- Optimize complete finite progressions with dynamic programming or an
  equivalent exact method.
- Cache local correspondence costs.
- Support deterministic tie-breaking and user anchors.

Acceptance:

- Small fixtures match brute-force global optima.
- A regression demonstrates why greedy local voicing is insufficient.
- Results are reproducible across runs.

### [x] RZN-005 — Support changing cardinality and entity identity

Priority: P1.
Depends on: RZN-004.

Work:

- Add entry, exit, split, merge, omission, and doubling policies.
- Preserve explicit voice identity when requested.

Acceptance:

- Triad→seventh, solo→divisi, and merge/exit fixtures produce valid
  correspondences and explain their costs.

### [x] RZN-006 — Add ensemble and instrument capability models

Priority: P1.
Depends on: RZN-002, STR-002.

Work:

- Represent range, polyphony, tuning, bend, fingering/position, divisi, and
  output capabilities.
- Keep model-specific ergonomic fields in packages.

Acceptance:

- Keyboard, guitar, SATB, strings, and a microtonal instrument can reject
  impossible realizations before rendering.
- No universal type assumes a keyboard layout.

### [x] RZN-007 — Add anytime/live-horizon realization

Priority: P3.
Depends on: RZN-004, RZN-006.

Work:

- Reuse live solve infrastructure to freeze the committed prefix and improve
  a future horizon.
- Publish results through non-real-time channels.

Acceptance:

- The audio callback never searches.
- Prefix identity remains stable as future results improve.

### [x] RZN-008 — Materialize realized diagrams into patterns

Priority: P1.
Depends on: RZN-001 through RZN-006, CAT-006.

Work:

- Convert realized entities and continuous controls to annotated scheduled
  events/signals.
- Preserve structural and derivation IDs in schedule side tables or event
  annotations.

Acceptance:

- Playback, offline render, MIDI/export, and highlighting receive stable
  event provenance.
- Materialization is the only boundary where abstract structures become
  backend events.

## Epic DSL — Clean language replacement

### [x] DSL-001 — Write the final language ADR

Priority: P0.
Depends on: ARC-002, TRN-001, RZN-001.

Work:

- Freeze how theories, packages, contexts, diagrams, transforms,
  constraints, policies, and realization appear as ordinary values.
- Decide type inference and explicit annotation behavior.
- Define the expansion boundary.

Acceptance:

- The ADR contains examples for tonal, serial, non-12-TET, modal, and cyclic
  material.
- No domain concept requires a bespoke top-level declaration kind.

### [x] DSL-002 — Replace harmony strings with typed structural values

Priority: P0.
Depends on: DSL-001, STR-007.

Work:

- Remove `HarmonyBody::Explicit { chords: Vec<String> }`.
- Parse structured domain values through selected package notation or
  constructors.
- Preserve source spans for substructure.

Acceptance:

- Chord members, alterations, transforms, and durations are addressable AST
  nodes.
- The old harmony-string AST is deleted.

Completion:

- `HarmonyDecl` carries the theory-neutral recursive `StructuralExpr` union
  with spans on every value and field; qualified constructors own domain
  interpretation.
- Legacy chord-token/progression productions and the string-based
  `HarmonyBody` carrier are gone, with rejection tests for the removed forms.

### [x] DSL-003 — Add typed transform and realization expressions

Priority: P0.
Depends on: DSL-001, TRN-002, RZN-001.

Work:

- Parse and elaborate transformation composition, focus, constraints,
  policies, and realization.
- Keep named arguments and package defaults discoverable.

Acceptance:

- Source/target mismatches are compile errors.
- Effect class requirements are visible in diagnostics and expansion.

Completion:

- Transform composition, focus, constraints, policies, and realization
  elaborate to first-class typed core forms with retained named arguments.
- Expansion reports pure, partial, relational, optimizing, stochastic,
  interactive, continuous, and package capability effects; mismatched
  transform/realization sorts fail during compilation.

### [x] DSL-004 — Implement theory/package selection and qualification

Priority: P0.
Depends on: CAT-007, DSL-001.

Work:

- Import a package's ergonomic vocabulary without losing fully qualified
  identity.
- Handle collisions explicitly.
- Allow local context overrides.

Acceptance:

- Two packages with a constructor named `invert` can coexist through
  qualification.
- Expansion prints resolved package, theory, model, and operation names.

Completion:

- Explicit `use`, aliases, and `exposing` bind against immutable registry
  snapshots; collisions require qualification instead of implicit precedence.
- Core component identities retain exact package version, theory/model
  dependencies, operation key, and source-to-core mapping.

### [x] DSL-005 — Implement structural type inference and checking

Priority: P0.
Depends on: DSL-002 through DSL-004.

Work:

- Infer diagram and transform sorts, context requirements, and realization
  targets.
- Integrate with the homogeneous DSL type direction.

Acceptance:

- Ill-typed composition fails before scheduling.
- Generic functions can be polymorphic over theory/model capabilities where
  declared.
- Error recovery preserves useful source locations.

Completion:

- The compiler infers literals, collections, records, package domain sorts,
  transforms, constraints, policies, realizers, requests, and generic
  functions before scheduling.
- Diagnostics retain exact spans, applicability, expanded core terms, and
  remediation; polymorphic functions unify without acquiring package-specific
  assumptions.

### [x] DSL-006 — Implement `expand` for the new surface

Priority: P1.
Depends on: DSL-005.

Work:

- Show qualified models, inferred contexts, primitive transform terms,
  resolved policies, constraints, and seeds.
- Retain source-to-core identity maps.

Acceptance:

- Every package ergonomic example has a stable expansion snapshot.
- Expansion uses only the new core; it never emits legacy harmony syntax.

Completion:

- Expansion reports qualified package/model identities, inferred context,
  primitive transform terms, policies, constraints, seeds, and stable
  source-to-core identity maps.
- Exact tonal, modal, and cyclic snapshots pin the generalized core output;
  removed harmony and dedicated PLR forms cannot appear in expansion.

### [x] DSL-007 — Update formatter, unparser, lint, and round-trip laws

Priority: P1.
Depends on: DSL-002 through DSL-006.

Work:

- Canonically format the new values and transform terms.
- Add lints for accidental low-level spelling when a known abstraction is
  already selected.
- Keep fixes conservative and semantic.

Acceptance:

- Format is idempotent.
- Parse→unparse→parse preserves structure and identity-relevant data.
- Lints recommend registered abstractions, never guessed rendered copies.

Completion:

- Canonical formatting is idempotent and preserves expansion text plus every
  source-to-core semantic identity across parse/unparse/reparse.
- Low-level-construction lints are derived from the selected package's
  registered notation components and offer conservative replacements only.

### [x] DSL-008 — Add domain-aware diagnostics

Priority: P1.
Depends on: DSL-004, DSL-005, PKG-001.

Work:

- Allow packages to attach vocabulary, applicability explanations, and
  remediation text to constructors, constraints, and realizers.
- Provide expanded core diagnostics as a secondary view.

Acceptance:

- Tonal, modal, and cyclic fixtures produce domain-appropriate errors without
  scheduler name checks.

Completion:

- Component contracts require package-authored summaries, applicability, and
  remediation, and expose that guidance through registry, completion, CLI,
  and Panproto projections.
- Generic elaboration attaches the selected component's guidance to typed
  diagnostics; tonal, modal, and cyclic fixtures verify domain-specific
  errors without scheduler package-name branches.

### [x] DSL-009 — Replace the scheduling boundary

Priority: P1.
Depends on: DSL-005, RZN-008.

Work:

- Evaluate abstract structure and realization before ordinary pattern
  scheduling.
- Remove fixed chord/PLR materialization from central schedule dispatch.

Acceptance:

- Scheduling consumes realized diagrams and generic pattern terms.
- Package names do not appear in the central scheduler.

Completion:

- Package elaboration and the structural realization boundary run before the
  ordinary pattern scheduler.
- Only validated materialization plans enter generic scheduler bindings;
  immutable plans and provenance remain inspectable on the schedule.
- The tonal package exercises this boundary with registered PLR transforms and
  keyboard voicing policies without package-name checks in the scheduler.

### [x] DSL-010 — Convert all repository sources and reject old syntax

Priority: P1.
Depends on: DSL-002 through DSL-009, first package slices.

Work:

- Rewrite examples, tests, docs, snapshots, and integrations.
- Delete old grammar productions, AST variants, walkers, unparser branches,
  desugaring, and tests.
- Add negative tests showing old forms are no longer accepted where they were
  replaced.

Acceptance:

- No compatibility parser or source-modernization path remains.
- `rg` finds no obsolete AST/syntax names except historical design notes that
  are explicitly marked superseded.

Completion:

- Repository compositions, tutorials, fixtures, snapshots, TUI consumers, and
  integrations use package values and the structural realization boundary.
- The harmony declaration grammar/AST and dedicated PLR expression are
  deleted. Clean-break tests reject their source forms and prevent their API,
  crate, feature, or documentation surfaces from returning.

## Epic PKG — Model and tradition packages

### [x] PKG-001 — Define the package contract and registry

Priority: P0.
Depends on: CAT-007, TRN-001, RZN-001, DSL-004.

Work:

- Register theory/model dependencies, vocabulary, notation, transforms,
  analyses, constraints, policies, realizers, diagnostics, provenance, and
  documentation.
- Define composition and conflict behavior.

Acceptance:

- Registry identity is structural and visible through schema/olog.
- Package registration performs law and capability validation off the audio
  thread.

### [x] PKG-002 — Prove external extensibility

Priority: P1.
Depends on: PKG-001.

Work:

- Add a test-only package outside central registries.
- Give it a novel object sort, transform, realizer, notation, and diagnostic.

Acceptance:

- It parses, expands, realizes, schedules, and denotes without modifying the
  scheduler or core match statements.

Completion:

- The standalone `org.example.echo` fixture declares a novel call/response
  sort plus constructor, notation, typed transform, realizer, and diagnostic
  using public package APIs only.
- Cross-theory acceptance parses, elaborates, denotes, transforms, realizes,
  schedules, renders, and inspects the package through an application-owned
  structural realization boundary; source audits reject fixture-specific core
  dispatch.

### [x] PKG-003 — Build the Western tonal sonority model

Priority: P1.
Depends on: PKG-001, STR-005, CAT-001.

Work:

- Support spelling-aware roots/degrees, qualities, extensions, alterations,
  omissions, added tones, suspensions, slash bass, polychords, and multiple
  analyses.
- Keep this model outside universal carriers.

Acceptance:

- Construction is structural rather than stringly typed.
- Enharmonic spelling and pitch-class realization are separate.
- Round-trip notation tests cover complex chord forms.

### [x] PKG-004 — Build Scaler-class tonal transformation and discovery

Priority: P1.
Depends on: PKG-003, TRN-006.

Work:

- Add inversions, substitutions, secondary functions, modal interchange,
  mediants, negative/axis operations where theoretically specified,
  modulation paths, PLR, and compatible/adventurous discovery relations.
- Distinguish deterministic transforms from suggestions/relations.

Acceptance:

- Transform paths retain morphism identity and explanation.
- PLR uses the existing law-checked groupoid through the generic registry.
- Discovery results identify context and ranking policy.

### [x] PKG-005 — Build keyboard/chord voicing ergonomics

Priority: P1.
Depends on: PKG-003, RZN-004 through RZN-006.

Work:

- Add close/open, inversions, drop-2/drop-3, shells, spread, doubling,
  range-based shaping, common-tone holds, top-line constraints, and
  chord-derived bass/arpeggio/phrase motions.

Acceptance:

- One concise high-level example covers a full progression without manual
  MIDI stacks.
- Global voice leading and instrument range are audible and inspectable.

### [x] PKG-006 — Build SATB/counterpoint realization

Priority: P2.
Depends on: RZN-004 through RZN-006, existing constraint rules.

Work:

- Adapt chorale and Fux rule sets to structural voices and correspondences.
- Preserve independent voice identities and manual anchors.

Acceptance:

- Four-part fixtures verify crossing, spacing, parallels, hidden intervals,
  leaps, preparation, and global displacement.
- Harmony may be inferred from or prescribed to the voices.

### [x] PKG-007 — Build pitch-class set and serial models

Priority: P2.
Depends on: PKG-001, TRN-006.

Work:

- Support unordered sets, ordered series, normal/prime forms, interval-class
  analysis, transposition, inversion, multiplication where valid,
  retrograde, and combinatorial relations.
- Wire existing serial group-action abstractions.

Acceptance:

- No root or chord quality is required.
- Ordered and unordered objects remain distinct sorts.
- All operations declare invertibility and applicability correctly.

### [x] PKG-008 — Build non-12-TET ratio and spectral models

Priority: P2.
Depends on: PKG-001, STR-002, RZN-006.

Work:

- Add free-abelian ratio/lattice sonorities, tuning realization, partial-based
  spectra, approximation bridges, and continuous retuning where supported.
- Wire existing tuning and free-abelian abstractions.

Acceptance:

- Universal carriers contain no hidden modulo-12 assumption.
- Approximation reports its error and criterion.
- A microtonal-capable instrument and a limited MIDI target produce different
  explicit realization results.

### [x] PKG-009 — Build a directional modal/melodic package

Priority: P2.
Depends on: PKG-001, STR-004, STR-005.

Work:

- Model poles, directional carriers, phrase routes, characteristic gestures,
  register, and cadence without requiring chord succession.
- Start from one well-researched existing modal tutorial package.

Acceptance:

- High-level material is not lowered to a scale walk alone.
- Package documentation states approximation and authenticity limits.
- Directional constraints affect realization and diagnostics.

### [x] PKG-010 — Build a cyclic/interlocking ensemble package

Priority: P2.
Depends on: PKG-001, CAT-006, RZN-005.

Work:

- Model cycle hierarchy, punctuation/boundary roles, complementary parts,
  density levels, and role-aware ensemble realization.
- Wire existing cycle, punctuation, role, and hierarchy abstractions.

Acceptance:

- No chord or Western voice-leading concept is required.
- Shared core handles role split/merge and temporal hierarchy.
- A complete executable example demonstrates high-level structural
  ergonomics.

Completion:

- Pointed cycle hierarchies, exact density levels, nested ensemble-operad
  roles, complementary parts, and punctuation reuse the existing hierarchy,
  role, fixed-cycle, and realization abstractions.
- Global selection records split/continuation cardinality and complete
  correspondence evidence without chord, scale, or Western voice-leading
  assumptions.
- The executable `cycle_flower` example realizes a five-cycle ensemble arc;
  law, integration, capability, and negative tests cover the package contract.

### [x] PKG-011 — Rebuild microhouse through the new tonal package

Priority: P2.
Depends on: PKG-004, PKG-005, DSL-010.

Work:

- Replace manual chord stacks in the microhouse composition with structural
  sonorities, voicing policy, and realization.
- Keep genre-specific synth, mix, groove, and arrangement choices in the
  microhouse package/example.

Acceptance:

- The score is shorter and carries more harmonic meaning.
- The rendered musical balance and timing remain intentionally reviewed.
- The book explains the abstraction rather than MIDI-number voicings.

Completion:

- Four package-owned keyboard plans replace the composition's repeated manual
  chord stacks while preserving section entry, breakdown, fade, outro, and
  128-bar arrangement behavior.
- The production composition root realizes 56 provenance-bearing segments;
  focused tests retain every plan, voice duration, and reviewed dynamic floor.
- The microhouse tutorial now teaches sonority, voicing policy, and structural
  reuse while leaving synth, groove, mix, and arrangement decisions in the
  composition.

## Epic VIEW — Panproto views, history, and inspection

### [x] VIEW-001 — Write and execute the one-time schema rewrite

Priority: P1.
Depends on: STR-007, DSL-002.

Work:

- Convert repository-owned opaque harmony nodes to structural objects where
  possible.
- Reject ambiguous forms for manual rewrite rather than guessing.
- Remove the migration from normal load paths after conversion.

Acceptance:

- Current sources and fixtures use only the new schema.
- There is no runtime compatibility branch for old schema data.

Completion:

- Repository sources and stored test schemas were rewritten directly to
  package-qualified structural constructors, typed transform terms, and
  realization plans.
- Ambiguous `harmony` declarations and the PLR island now fail intentionally;
  the transient rewrite path is absent from normal parsing and loading.

### [x] VIEW-002 — Add chord-symbol and functional-analysis lenses

Priority: P2.
Depends on: PKG-003, STR-005.

Work:

- Add editable chord-symbol, Roman-numeral, and Nashville-style projections.
- Preserve context, spelling, policy, and derivation in complements.

Acceptance:

- GetPut/PutGet/PutPut tests cover lossless supported edits.
- Explicitly lossy views are labeled and cannot silently overwrite
  complements.

Completion:

- Chord-symbol, Roman-numeral, and Nashville-number focuses are registered
  lawful structural optics over typed tonal documents, never reparsed display
  strings.
- Complements preserve tonal context, enharmonic policy, keyboard realization
  policy, derivation path, slash-bass spelling, and every unselected chord
  field.
- Bounded GetPut, PutGet, and PutPut certification covers each editable
  projection; compact lossy summaries are typed read-only and reject
  write-back explicitly.

### [x] VIEW-003 — Add set, ratio, and graph views

Priority: P3.
Depends on: PKG-007, PKG-008.

Work:

- Add set-class/series, ratio/lattice, PLR/Tonnetz, and generic structural
  graph projections.

Acceptance:

- Views operate on schemas, not re-parsed display strings.
- Equivalent representations preserve stable source identities.

Completion:

- Serial set-class/series, spectral exact-ratio/lattice, spelling-lifted
  PLR/Tonnetz, and generic structural graph projections use typed carriers and
  retain stable schema identities.
- Complete views are certified editable optics; cents, pitch-class, aggregate,
  interval-vector, and undirected-adjacency summaries reject write-back rather
  than guessing discarded structure.

### [x] VIEW-004 — Extend MusicXML and notation bridges

Priority: P2.
Depends on: STR-007, PKG-003, RZN-008.

Work:

- Export/import structural harmony, spelling, voice identity, and notation
  where the target supports them.
- Carry unsupported Neume data in lens complements.

Acceptance:

- Round-trip tests distinguish notation limits from implementation loss.
- MusicXML chord groups no longer have to be reconstructed solely from
  coincident MIDI events.

Completion:

- A lawful structural MusicXML optic retains non-notation context,
  realization policy, and derivation in an explicit complement.
- The concrete codec round-trips spelling-aware roots, typed chord kinds,
  slash basses, alterations, omissions, additions, suspensions, offsets, and
  stable voice/harmony identities through `<harmony>` structure without
  inspecting notes. Missing extension identities are audited as notation
  limits, separately from an empty implementation-loss record.

### [x] VIEW-005 — Add structural history semantics

Priority: P2.
Depends on: STR-006, STR-007.

Work:

- Teach diff, merge, and blame about abstract structures, analyses, policies,
  realizations, and manual overrides.

Acceptance:

- Independent abstract-structure and realization-policy edits merge cleanly.
- Conflicting edits report semantic node identities.

### [x] VIEW-006 — Extend the olog projection and queries

Priority: P2.
Depends on: STR-007.

Work:

- Project theory, model, analysis, transform, realization, correspondence,
  package, and provenance relationships.
- Add CLI/TUI queries.

Acceptance:

- Queries listed in the architecture plan have executable tests.

Progress:

- The canonical identity, context, diagram, region, analysis, transform,
  realization, and package schemas now form one conflict-safe architecture
  projection.
- Named schema paths cover context/model, analysis/provenance,
  transform/package, realization/correspondence, realization/provenance, and
  registry/package relationships.
- Concrete score queries now execute over stable correspondence, analysis,
  derivation, policy, and provenance identities, with tests for every question
  in the architecture plan.
- The CLI exposes both generalized schema paths and every concrete instance
  query over canonical JSON carriers.
- The TUI exposes the same generalized and concrete queries through a
  scrollable `:olog` popup while delegating traversal to `neume-olog`.

## Epic UX — Composer-facing tools

### [x] UX-001 — Add structure and derivation inspection commands

Priority: P1.
Depends on: TRN-005, RZN-001.

Work:

- Extend `neume inspect` with abstract, analysis, candidate, selected-path,
  cost, and provenance views.
- Offer concise and expanded modes.

Acceptance:

- A user can ask why a specific note, doubling, or substitution exists.

### [x] UX-002 — Add package discovery and contextual help

Priority: P1.
Depends on: PKG-001, DSL-008.

Work:

- List package vocabulary, constructors, transforms, policies, realizers,
  examples, sources, and limitations.
- Filter help by the active context.

Acceptance:

- A composer can discover high-level operations without learning registry
  internals.

Completion:

- `neume packages list`, `show`, and `components` query the immutable public
  application registry rather than a duplicated CLI catalogue. Human and JSON
  output expose exact versions, summaries, object sorts, all eight component
  kinds, capability requirements, model evidence, sources, documentation
  entry points, and modeling limits.
- Component queries filter by package or public component kind. Supplying
  `--source FILE` restricts every result to packages actually imported by the
  active composition, so discovery remains relevant to the current context.
- Unit tests cover complete contract output, public-taxonomy filtering, JSON,
  active-source inclusion, and exclusion of packages outside the composition.

### [x] UX-003 — Add TUI structure and analysis panes

Priority: P3.
Depends on: STR-005, UX-001.

Work:

- Display active regions, analyses, transformation paths, and concrete
  realization.
- Preserve live playback highlighting.

Acceptance:

- Switching views does not change canonical structure or interrupt playback.

Completion:

- The TUI projects active regions, analyses, typed transform paths,
  correspondences, and concrete realization through read-only structure
  views while preserving the playback cursor and canonical source state.

### [x] UX-004 — Add realization audition and manual anchoring

Priority: P3.
Depends on: RZN-004, RZN-007.

Work:

- Audition ranked candidates.
- Pin voices/entities or edit a selected concrete result.
- Reoptimize only the unfrozen future/region.

Acceptance:

- Manual anchors are structural constraints with provenance, not anonymous
  MIDI edits.

Completion:

- Ranked realization candidates can be auditioned and selected without
  mutating the request.
- Voice/entity pins become provenance-bearing structural anchors; reoptimization
  freezes the committed prefix and solves only the unfrozen region.

### [x] UX-005 — Add context-aware completion metadata

Priority: P3.
Depends on: PKG-001, DSL-005.

Work:

- Expose package constructors, parameters, valid transforms, policies, and
  theory requirements to the TUI/editor protocol.

Acceptance:

- Completion never suggests an inapplicable transform for the inferred sort
  unless it is explicitly shown as requiring a bridge.

Completion:

- The editor protocol consumes package-owned constructors, typed parameters,
  transforms, policies, realizers, applicability, remediation, and theory
  requirements from the immutable registry.
- The TUI filters against inferred sorts and labels bridge requirements
  explicitly; package metadata is not duplicated in the UI.

## Epic TEST — Validation and executable documentation

### [x] TEST-001 — Build the generalized law-test harness

Priority: P0.
Depends on: CAT-007.

Work:

- Standardize finite carriers, negative models, sampled models, violation
  reporting, and test naming.

Acceptance:

- New package authors can add a model without writing bespoke checker
  plumbing.

### [x] TEST-002 — Build solver oracle fixtures

Priority: P0.
Depends on: RZN-004.

Work:

- Exhaustively enumerate small realization spaces and compare optimizer
  results.
- Include ties, unreachable states, changing cardinality, and anchors.

Acceptance:

- Any non-optimal selected result fails with the complete competing path.

### [x] TEST-003 — Add cross-theory acceptance matrix

Priority: P2.
Depends on: PKG-005 through PKG-010.

Work:

- Run parse, elaborate, denote, transform, realize, schedule, unparse,
  reparse, render, and inspect for every contrasting package.

Acceptance:

- One matrix reports precisely which surfaces each model supports.
- A new hard-coded Western assumption is caught by at least one non-Western
  or non-chordal fixture.

Completion:

- A checked-in machine-readable matrix and executable probes cover tonal
  keyboard, SATB counterpoint, pitch-class serial, exact-ratio spectral,
  directional modal, cyclic/interlocking, and standalone external-package
  fixtures across parse, elaborate, denote, transform, realize, schedule,
  unparse, reparse, render, and inspect.
- Each unsupported cell names the exact missing public seam instead of
  pretending that every model supports a uniform pipeline. Runtime evidence
  must reproduce the checked-in matrix exactly.
- Mixed tonal and root-free serial registration proves that PLR cannot be
  applied to the serial carrier. Modal and cyclic probes likewise assert
  non-chordal carrier structure, while the external fixture crosses the
  realization and scheduling boundary without a central package switch.

### [x] TEST-004 — Add extension-boundary tests

Priority: P1.
Depends on: PKG-002.

Work:

- Treat the external test package as a downstream consumer.
- Compile it without internal/private registry access.

Acceptance:

- Extensibility is a tested public contract rather than an architectural
  claim.

Completion:

- A standalone downstream workspace depends only on the public
  `neume-package` crate and supplies its own sort, constructor, notation,
  transform, realizer, diagnostic, provenance, documentation, and limits.
- CI compiles and tests that workspace independently on Linux, macOS, and
  Windows in addition to exercising it through the registry integration suite.

### [x] TEST-005 — Add provenance and identity property tests

Priority: P1.
Depends on: STR-008, RZN-008.

Work:

- Test identity stability through formatting, view changes, elaboration,
  realization, scheduling, and export.

Acceptance:

- No stage silently invents unrelated identity for preserved material.

Completion:

- A staged failure harness names the first boundary that loses identity.
  Formatting plus ABC, SuperCollider, and Csound semantic view round-trips
  preserve canonical elaborated core and every source-to-core identity.
- Production tonal realization preserves plan, result, request, entity,
  transform-step, correspondence, and derivation identities. Scheduling,
  playback, offline rendering, export, and highlighting all reuse the same
  retained materialization plan.
- Provenance-aware MIDI export is byte-identical across formatting and view
  variants while stable derivation, artifact, bridge, and crate identities
  remain equal. Source-layout history revisions are allowed to differ because
  source layout is itself versioned; the preserved semantic derivation
  identities inside those revisions must not.

### [x] TEST-006 — Add performance and real-time regression gates

Priority: P1.
Depends on: ARC-006, RZN-008.

Work:

- Benchmark theory resolution, candidate generation, global realization,
  incremental edit rebuild, and schedule materialization.
- Audit the audio callback.

Acceptance:

- Search and schema work are absent from the callback.
- Performance budgets and fixture sizes are documented.

Completion:

- Deterministic operation budgets cover exact package lookup across 128
  registered packages; a two-position, two-candidate exact realization
  (4 generated candidates and 4 evaluated transitions); and the live
  realization horizon's initial search, two slides, and one incremental edit
  rebuild (4 worker searches total). Repeated audio observation is asserted
  not to trigger evaluation.
- The sparse schedule path prepares `ScheduleDelta` application, crossfade
  steps, fire ticks, clip-slot clones, note-offs, and ordering on the control
  thread. Its callback queue is pre-reserved for 64 steps and rejects an
  over-capacity crossfade atomically.
- Callback source-boundary tests reject DSL parsing, Panproto/schema,
  package, realization/materialization, and performance-log dependencies, and
  separately reject delta application, crossfade construction, collection,
  allocation constructors, and sorting in the due-swap path.
- The engine feed (16,384), dispatch scratch (32,768), runtime command
  ingress (256), teardown channel (64), and deferred teardown storage (128)
  are fixed and documented in
  `book/src/explanation/scheduling-and-rt-safety.md`. Capacity tests prove
  schedule and teardown buffers do not grow on their callback paths.

### [x] TEST-007 — Add clean-break negative tests

Priority: P1.
Depends on: DSL-010, final deletion tasks.

Work:

- Assert removed source forms and APIs are unavailable.
- Audit feature flags and compatibility modules.

Acceptance:

- CI fails if a legacy parser branch or compatibility facade is reintroduced
  unintentionally.

Completion:

- Executable architecture tests reject removed harmony/PLR source, forbid the
  deleted universal API and crate names in production sources, audit feature
  flags, and scan current book/examples for superseded forms.
- The tests intentionally permit historical design records while preventing
  runnable or reference surfaces from becoming a compatibility facade.

## Epic DOC — Diátaxis documentation

### [x] DOC-001 — Add architecture explanations

Priority: P1.
Depends on: ARC-005, STR-006, CAT-007.

Work:

- Explain theory-indexed diagrams, analysis vs material, transform classes,
  correspondence, realization, Panproto boundaries, and verification limits.

Acceptance:

- Explanations distinguish mathematical structure from implementation and
  cultural claims.

### [x] DOC-002 — Add core how-to guides

Priority: P1.
Depends on: DSL-006, UX-001.

Work:

- How to select a package.
- How to construct abstract material.
- How to transform, realize, constrain, inspect, anchor, and export it.
- How to author an external model/package.

Acceptance:

- Every command and snippet is executable in tests.

Completion:

- Task-focused guides cover package selection, abstract construction, typed
  transforms, constraints/preferences, realization, provenance inspection,
  anchoring, concrete export, and external package authoring.
- The complete tonal score is shared with its end-to-end scheduling tests; the
  external package snippet is compiled and invoked by `neume-book-tests`; the
  standalone downstream workspace and CLI commands have dedicated gates.

### [x] DOC-003 — Add complete reference pages

Priority: P1.
Depends on: DSL-007, PKG-001.

Work:

- Reference sorts, constructors, transform classes, policy fields, package
  contract, schemas, CLI commands, and diagnostics.

Acceptance:

- Reference is generated or checked against registries where practical.

Completion:

- Reference pages inventory structural sorts and carriers, package contracts
  and typed parameters, transform classes, realization policies, Panproto
  schemas, CLI commands, and phase-specific diagnostics.
- Executable book tests compare every public component kind, every registered
  pattern transform, and every Panproto structural schema family with the
  corresponding reference tables.

### [x] DOC-004 — Write contrasting in-depth tutorials

Priority: P2.
Depends on: PKG-005 through PKG-010.

Work:

- Tonal/jazz chord exploration and keyboard realization.
- SATB/counterpoint.
- Set/serial transformation.
- Ratio/spectral realization.
- Directional modal/melodic structure.
- Cyclic/interlocking ensemble structure.

Acceptance:

- Tutorials follow Diátaxis and do not mix reference inventories into the
  guided path.
- Each tradition-specific tutorial is researched, sourced, scoped, and
  reviewed for what the model omits.
- All code is tested and runnable.

Completion:

- Six multi-part tutorials cover tonal/jazz keyboard realization,
  SATB/counterpoint, serial/set transformation, exact-ratio spectral process,
  directional modal melody, and cyclic/interlocking ensemble structure.
- Each tutorial separates sourced musical framing from the software model,
  states its omissions, and builds a complete listening artifact through the
  shared structural kernel.
- Dedicated executable book tests construct, realize, inspect, render, and
  validate every tutorial composition; artifact writers produce playable MIDI
  and audio on explicit request.

### [x] DOC-005 — Rewrite existing affected tutorials and compositions

Priority: P1.
Depends on: DSL-010, PKG-011.

Work:

- Replace manual stacks and obsolete harmony syntax.
- Update architectural explanations and crate maps.

Acceptance:

- No current book page teaches superseded source.
- Old forms appear only in explicitly superseded historical notes.

Completion:

- Microhouse, progression, walking-bass, PLR, package, transform,
  realization, Panproto, correspondence, effect, and crate-boundary prose now
  describe the implemented package/structure pipeline.
- An executable clean-break scan rejects superseded source and universal
  harmony API names in current book pages and examples; historical planning
  records are explicitly identified as such.

## Epic DEL — Consolidation and deletion

### [x] DEL-001 — Delete the fixed `ChordObject` universal API

Priority: P1.
Depends on: STR-003, PKG-003, DSL-002.

Work:

- Move Western chord data into the tonal package.
- Delete hard-coded `PitchClassN<12>` assumptions from universal harmony
  carriers.

Acceptance:

- Any remaining twelve-tone type is explicitly owned by a twelve-tone model.

Completion:

- The fixed chord carrier, compact semantic parser, timeline, crate, workspace
  member, and dependency edges are deleted.
- Spelling-aware chord structure and its explicit 12-TET projection are owned
  by `org.neume.tonal.western`; generic structure and realization APIs carry no
  universal chord object.

### [x] DEL-002 — Delete the nearest-tone `chord` transform as the harmony API

Priority: P1.
Depends on: TRN-006, DSL-009.

Work:

- Replace it with typed quantization/realization operations.
- Keep a generic nearest-member transform only if its actual abstraction is
  useful and correctly named.

Acceptance:

- No docs describe nearest-tone quantization as chord construction.

Completion:

- The implicit nearest-tone pattern transform and its registry entry are
  deleted.
- Chord-relative behavior is retained as typed `FigurationCell` data realized
  through an explicit harmonic context at the application composition
  boundary; package-owned structural plans handle chord construction.

### [x] DEL-003 — Delete fixed PLR scheduling

Priority: P1.
Depends on: PKG-004, RZN-008, DSL-009.

Work:

- Remove root-position MIDI materialization from `eval_plr_walk_expr`.
- Route PLR paths through abstract structures and registered realizers.

Acceptance:

- PLR can target multiple voicing/instrument policies without scheduler
  changes.

Completion:

- PLR is a registered package transform and the tonal package owns the
  lossless keyboard-plan constructor and runtime realization wiring.
- The same typed PLR path is tested against full and shell voicing policies
  without scheduler changes; legacy PLR scheduling has no materializer.

### [x] DEL-004 — Replace the flattened voice-leading metric

Priority: P1.
Depends on: CAT-004, RZN-004.

Work:

- Remove or rename the analyzer that computes adjacent intervals in a flattened
  event list.
- Add correspondence-aware metrics.

Acceptance:

- Simultaneous chord members are not mistaken for temporal voice motion.

### [x] DEL-005 — Delete old progression and harmony registry paths

Priority: P1.
Depends on: PKG-003, PKG-004, DSL-010.

Work:

- Move reusable progression structures into the generic registry and tonal
  package.
- Remove old direct recipe/scheduler coupling.

Acceptance:

- All progression generation uses typed transforms/relations and structural
  realization.

Completion:

- Named tonal progressions are typed package recipes whose edges carry exact
  mass and executable tonal morphisms or explicit functional relations.
- The genre harmony registry, fixed progression grammar, harmony timeline,
  dedicated `harmony` declaration grammar/AST, and scheduler special cases are
  deleted.
- Progression and figured-bass examples elaborate through package components
  and enter scheduling only through provenance-complete structural
  realization.

### [x] DEL-006 — Remove compatibility and duplicate representations

Priority: P0 final gate.
Depends on: all replacement and conversion items.

Work:

- Search for legacy aliases, parser fallbacks, deprecated wrappers, duplicate
  AST/schema types, old feature flags, migration-on-load code, and stale docs.
- Remove them.

Acceptance:

- One architecture remains.
- A workspace-wide dependency and dead-code audit is clean.
- `cargo machete`, Clippy, all tests, examples, book builds, export tests, and
  render tests pass.

Completion:

- Removed the final migration-on-load defaults from persisted objectives,
  rule sets, and timeline segments. Persisted data now requires explicit
  structural versions and cycle information, rejects unknown fields, and
  follows the same clean prerelease contract documented for project snapshots
  and audio takes.
- Deleted or migrated the remaining compatibility paths, duplicate harmony
  representations, deprecated wrappers, scheduler special cases, unused
  dependencies, and dead code. The retained protocol negotiation, categorical
  migrations, terminal spelling aliases, and device/plugin rebinding are
  active domain abstractions rather than legacy source compatibility.
- Audited all 141 checked-in `.neu` examples directly: every file parses and
  formats idempotently; production scheduling, diagnostics, and MIDI export
  either succeed or produce their intentional typed errors; exported files
  have valid MIDI headers; and all README paths resolve.
- `cargo machete`, workspace-wide strict Clippy and formatting, the full
  all-feature Rust test suite, the separate PyO3 extension checks, the
  external-package fixture, mdBook build and code tests, and the repository's
  export and render tests pass.

## Milestones

### M0 — Architecture ratified

Includes: ARC-001 through ARC-005.

Exit gate: one glossary, one language direction, one crate plan, and one
deletion map.

### M1 — Structural kernel proven

Includes: STR, CAT-001 through CAT-007, TRN-001 through TRN-003, TEST-001.

Exit gate: an external test theory can construct, transform, structurally
denote, law-check, and round-trip a non-chordal diagram.

### M2 — First end-to-end tonal slice

Includes: RZN-001 through RZN-006 and RZN-008, DSL-001 through DSL-009,
PKG-001 through PKG-005, UX-001.

Exit gate: a rich tonal progression is authored without MIDI stacks, globally
voiced, explained, rendered, and structurally inspected.

### M3 — Generality demonstrated

Includes: PKG-006 through PKG-010, TEST-002 through TEST-005.

Exit gate: SATB, serial/set, non-12-TET, modal/melodic, and
cyclic/interlocking examples use the same kernel without core special cases.

### M4 — Repository conversion and tooling

Includes: DSL-010, VIEW, UX, DOC, PKG-011.

Exit gate: all repository-owned material uses the new architecture, and
history/views/olog/TUI understand it.

### M5 — Clean consolidation

Includes: DEL and TEST-006 through TEST-007.

Exit gate: all superseded code and syntax are deleted, the workspace is clean,
and no compatibility layer remains.

## Release-blocking questions

These questions must be resolved during ARC work, not deferred until the first
package hard-codes an answer:

1. What is the final crate name and ownership boundary for generalized
   structure?
2. Which parts of the homogeneous DSL RFC are retained, revised, or
   superseded?
3. How are theory-specific payloads represented efficiently in Rust while
   remaining open to external packages?
4. Which correspondence construction—span, cospan, or another typed
   relation—best supports identity, split/merge, and composition?
5. Which fibration or opfibration claim can the implementation honestly
   satisfy, and what checker witnesses it?
6. How are multi-objective costs ordered without burying musical policy in
   universal types?
7. What is the minimal stable identity scheme across parse, schema, transform,
   realization, and schedule?
8. What package-import mechanism provides rich ergonomics without global name
   ambiguity?
9. Which notation/view edits are lossless, complemented, or intentionally
   lossy?
10. What performance threshold triggers bounded approximation or anytime
    search?

None of these questions creates a backward-compatibility obligation. Once
answered, implement the clean decision and rewrite the workspace around it.
