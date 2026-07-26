# Generalized musical architecture: current-state inventory and deletion map

Status: accepted for ARC-003
Repository audit date: 2026-07-25
Normative inputs:

- `plans/generalized-musical-architecture.md`
- `plans/generalized-musical-architecture-backlog.md`
- `plans/generalized-musical-crate-boundaries.md`
- the current workspace manifests and Rust/Neume sources

This document inventories the current implementation that the generalized
musical architecture will replace or reuse. It is a deletion map, not a
compatibility plan. The workspace has not shipped, so replacement is direct:
callers, examples, tests, and documentation move to the new architecture in
one repository conversion, and the old public shapes are removed rather than
deprecated.

ARC-004 names `neume-structure` as the generalized replacement for
`neume-harmony`, `neume-package` as the injected registration contract, and
`neume-packages` as the bundled domain implementations. “Structure crate” and
“package crates” below refer to those accepted owners.

## Disposition vocabulary

| Disposition | Meaning |
| --- | --- |
| **Keep** | The abstraction is already general enough. Wire it into the new architecture and preserve its laws and tests. |
| **Adapt** | Preserve the implementation idea and most code, but change its inputs, outputs, ownership, or identity/provenance contract. |
| **Replace** | Build the backlog-owned replacement, convert every caller, then remove the old type or path. |
| **Delete** | Remove the code or surface after its replacement gate. Do not retain a facade, alias, fallback, or migration-on-load path. |

“Move” below means preserving useful code under a more accurate owner, not
copying it and leaving two representations behind.

## Current dependency pressure

The workspace currently has 34 crates. The direct manifest edges most relevant
to this conversion are:

| Current crate | Relevant local dependencies | Architectural pressure |
| --- | --- | --- |
| `neume-harmony` | `neume-cat`, `neume-core` | A supposedly universal layer owns fixed 12-EDO chord data and progression behavior. |
| `neume-genres` | `neume-cat`, `neume-constraint`, `neume-core`, `neume-features`, `neume-harmony`, `neume-pattern-transform`, `neume-solve`, `neume-stoch` | Domain data, executable mechanisms, policies, and registries are combined. |
| `neume-recipe` | `neume-cat`, `neume-core`, `neume-genres`, `neume-stoch`, `neume-synth` | The intended registry layer depends on the current domain bundle, which constrains an acyclic package API. |
| `neume-dsl` | analysis, bus, cat, core, effect, genres, grammar, harmony, hierarchy, pattern-transform, recipe, solve, stoch, synth | Parsing, semantic data, registry lookup, realization, and materialization converge in the scheduler. |
| `neume-pattern-transform` | cat, core, ornament, solve, stoch, synth, harmony | A materialized-pattern transform layer receives harmony as a privileged context. |
| `neume-solve` | cat, constraint, core, hierarchy, harmony | The otherwise reusable CSP engine seeds pitch domains directly from `HarmonicContext`. |
| `neume-analysis` | cat, core, features, genres, hierarchy, solve | General analyzers are coupled to the current genre bundle; one voice-leading analyzer is semantically misnamed. |
| `neume-foreign` | core, dsl, dsp, effect, grammar, synth, output | Foreign views target source ASTs or materialized event schemas; structural values are absent. |
| `neume-history` | core, dsl, olog | History records source schemas and scheduler traces but not stable structural derivations. |

Only `neume-dsl`, `neume-genres`, `neume-pattern-transform`, and `neume-solve` directly
depend on `neume-harmony` in normal manifests. `neume-pattern-transform` and `neume-solve`
also use it in tests. Removing the crate therefore has four production
conversion fronts plus test and documentation cleanup.

ARC-004 must break the current registry/package ownership inversion. A package
cannot both define the registry contract and be a dependency of the registry
that loads it. The reusable registry interfaces belong below package
implementations; built-in aggregation must not create a dependency cycle.

## Top-level ownership map

| Current owner | Disposition | Replacement owner and backlog |
| --- | --- | --- |
| `neume-core`: time, events, patterns, cycles, source spans | **Keep / adapt** | Keep materialized carriers. Add stable structural and derivation identities and provenance under STR-001. |
| `neume-core::HarmonicContext` | **Replace / delete** | Explicit theory, model, and musical context carriers (STR-002), candidate generation and realization APIs (RZN-001/002), temporal regions (STR-004). |
| `neume-harmony` | **Replace / delete crate** | Structure crate for theory-independent carriers (STR-001 through STR-008); tonal package for chord data and transforms (PKG-003/004); solver for realization. DEL-001/003/005 remove the old contents. |
| `neume-cat` algebra traits, theories, law bridges | **Keep / extend** | Add ordinary category, projection, weighted path, correspondence, realization, and registration laws under CAT-001 through CAT-008. |
| `neume-recipe` dynamic adapters, registry/fibration, bridges | **Keep / adapt** | Theory/model/package registry and cross-model bridges under CAT-007, PKG-001/002, and STR-002. |
| `neume-stoch` exact masses and generic GIS/groupoid walks | **Keep** | Reuse for weighted paths and package transforms; integrate CAT-003 and TRN-003 without introducing harmony assumptions. |
| `neume-hierarchy` free and timed hierarchies | **Keep / adapt** | Integrate with `MusicalRegion` and multiple analyses under STR-004/005. |
| `neume-effect` free terms and handler composition | **Keep / adapt** | Use as the evaluation architecture for typed transform terms under TRN-002/003. |
| `neume-pattern-transform` materialized pattern transforms | **Keep / narrow** | Keep genuinely generic transforms; add lawful structural optics under TRN-004/006. Remove harmony-special `chord` semantics under DEL-002. |
| `neume-constraint` sweep/checker machinery | **Keep / adapt** | Typed hard-constraint adapters under RZN-003; package-owned musical rule data under PKG-006 and other packages. |
| `neume-solve` domains, propagators, search, optimization, anytime | **Keep / adapt** | General realization candidate and global optimization engine under RZN-001 through RZN-008. Remove direct `HarmonicContext` inputs. |
| `neume-analysis` analyzer/feature infrastructure | **Kept / adapted** | Structural/correspondence-aware analysis now replaces the deleted flattened voice-leading analyzer. DEL-004 complete. |
| `neume-genres` | **Split / adapt** | Package contract and domain package(s) under PKG-001 through PKG-011; final crate ownership is ARC-004. |
| `neume-dsl` | **Adapt / replace narrow AST and scheduler paths** | Typed structural surface and scheduling boundary under DSL-001 through DSL-010. |
| foreign/history/olog/output/TUI/CLI/Python | **Keep / adapt** | Structural views and trace/query surfaces under VIEW-001 through VIEW-006 and UX-001 through UX-005. |

## Detailed inventory

### 1. Core carriers and context

| Current item | Evidence and limitation | Disposition | Replacement and retirement |
| --- | --- | --- | --- |
| `ticks`, `TickRange`, `TimelineSegment`, `CycleForm`, `Meter`, `Pattern<E>`, `Event`, `MidiEvent`, `DegreeEvent` | These are general temporal/materialized carriers and already support multiple event types and meters. | **Keep** | Wire them into STR-004 regions and RZN-008 materialization. No deletion item. |
| `AnnotatedMidiEvent` | Preserves decoration, sample reference, bends, and an optional `SourceSpan`, but has no stable event, entity, structure, realization, or derivation identity. | **Adapt** | STR-001 adds stable identities and provenance; RZN-008 records the structural realization relationship. Keep it materialized rather than turning it into the abstract diagram. |
| `SourceSpan` and DSL `Span` | Useful source provenance exists, but DSL spans are intentionally non-semantic and event provenance is optional. | **Keep / adapt** | STR-001 and TRN-005 connect source spans to stable structure/transform/derivation IDs. Do not use byte offsets as identity. |
| `HarmonicContext` | Claims to model scales, Forte sets, and spectra, but requires `Vec<u8>` pitch classes in `0..=11`, a root, MIDI realization by `octave * 12 + pc`, and `is_chord_tone`. This is a 12-EDO rooted pitch-membership/realization service, not a universal context. | **Replace / delete** | STR-002 explicit context plus RZN-001/002 candidate providers and package-specific model queries. Remove export from `neume-core::lib` after all callers convert. DEL-001/002/006. |
| `RhythmicContext` | Object-safe metric queries are useful, but the interface is separate from theory/model identity and only exposes flattened strong/weak/grid positions. | **Adapt** | Preserve bounded metric-query behavior behind registered temporal/cyclic models (STR-002/004, CAT-006). Solver callers should accept realization context/capabilities rather than paired privileged harmonic/rhythmic traits. |
| Handwritten core schemas | The schema discipline is reusable. Some referenced record shapes are declared as primitive fields plus placeholder record vertices, and no stable structural derivation graph exists. | **Adapt** | STR-006/007/008 add canonical structural schemas and round trips. VIEW-001 performs the one-time rewrite. Consolidate duplicate target-schema shapes under DEL-006. |

### 2. `neume-harmony`

Every public path in the crate has a disposition:

| Current item | Limitation | Disposition | Replacement and deletion gate |
| --- | --- | --- | --- |
| `QualityId` | Closed Western quality enum with hard-coded semitone interval arrays. | **Move / adapt** | Tonal sonority model PKG-003. It must be a model/package payload, not a universal enum. Delete original with DEL-001. |
| `ChordObject { root: PitchClassN<12>, quality, extensions: Vec<i8> }` | Fixed 12-EDO rooted chord representation presented as the universal object. Extensions are untyped semitone offsets. | **Replace / delete** | `MusicalDiagram` plus tonal sonority entities/analyses (STR-003/005, PKG-003). DEL-001. |
| `From<Triad> for ChordObject` | Collapses a PLR triad into the universal chord object and loses the transformation derivation. | **Delete after adapting** | Package-owned projection/correspondence with derivation (CAT-002/004, STR-006, PKG-004). DEL-001/003. |
| `HarmonyError` | Mixes timeline validation, chord parsing, production validation, and transform applicability. | **Replace** | Structure validation errors in STR; package parsing/transform diagnostics in PKG-003/004 and DSL-008; solver errors in RZN. Delete with crate. |
| `parse_chord_symbol` | Small fixed parser for A-G, one accidental, and nine closed suffix families. It erases spelling and analysis into `ChordObject`. | **Move / replace** | Chord-symbol notation lens/parser in PKG-003 and VIEW-002, producing typed structural values or analyses. DSL-002 removes raw harmony strings. DEL-001/006. |
| `HarmonicTimeline` | Piecewise `ChordObject`; repeats the useful invariant of positive ordered non-overlapping spans, but endpoint extension and “one chord per span” are domain policy. | **Adapt, then delete type** | Preserve validation logic in generic `MusicalRegion`/analysis timelines (STR-004/005). Replace scheduler storage under DSL-009. DEL-001/005. |
| `StateId` | Local positional `usize`, not stable across edits or registry versions. | **Replace** | Stable structural IDs (STR-001) and generic weighted-path nodes (CAT-003). DEL-005. |
| `ChordClass` | State membership is only optional `QualityId`. | **Replace** | Typed sorts/predicates and package-defined relations (TRN-001, PKG-003/004). DEL-005. |
| `PlrGenerator` | Valid tonal package vocabulary, but duplicated next to `neume-cat` PLR types. | **Move / consolidate** | One PLR package transform family built on the existing groupoid (PKG-004, TRN-006). DEL-003/006. |
| `FunctionalMove` | Fixed T/S/D interpretation with hard-coded root and quality changes. | **Move / replace** | Tonal functional-analysis and transform vocabulary (STR-005, PKG-003/004, VIEW-002). DEL-005. |
| `MorLabel` and `apply` | Calls unrelated operations “morphisms”; application hard-codes semitone offsets, quality changes, tritone substitution, and PLR-to-chord conversion without typed source/target signatures or derivation. | **Replace / delete** | Typed transform signatures/terms/evaluation/derivations (TRN-001 through TRN-005), package transforms (PKG-004), categorical audit (CAT-008). DEL-003/005. |
| `Production` | Useful weighted-edge shape, but tied to positional states, `MorLabel`, and `f64` weights. | **Adapt, then delete original** | Exact/generic weighted-path algebra (CAT-003), reusing `neume-stoch::Mass` where suitable. Package path data in PKG-004. DEL-005. |
| `ProgressionGrammar` | Couples graph validation, local seeded selection, transform application, and `HarmonicTimeline` materialization. It cannot express global realization, correspondence, provenance, or changing identity/cardinality. | **Replace / delete** | Registered typed transforms and weighted paths (CAT-003, TRN, PKG-004), followed by global realization (RZN-001 through RZN-005). DEL-005. |
| `ProgressionGrammar::walk[_with_span]` | Performs a one-step local stochastic choice and immediately emits one chord per fixed-width span. | **Delete** | Abstract path generation plus separate realization request. CAT-003, TRN-003/005, RZN-001/004/008. DEL-003/005. |

Crate-level retirement: after M4 repository conversion and M5 cleanup, remove
`crates/neume-harmony`, its workspace member entry, and its four production
dependency edges. The structure crate is a replacement, not a compatibility
facade with re-exported chord names.

### 3. Algebra, registries, and stochastic paths

| Current item | Disposition | Wiring target |
| --- | --- | --- |
| `neume-cat` `Group`, `GroupAction`, `Groupoid`, `AbelianGroup`, `CyclicTower`, `Operad`, `Functor`, `Applicative`, `Coalgebra`, `Monad`, `Comonad`, `Gis` | **Keep / extend** | CAT-001 through CAT-008. `Groupoid` does not substitute for the missing ordinary `Category`; add the latter rather than weakening existing groupoid laws. |
| `neume-cat` law bridges and `ModelValue` round trips | **Adapt / move** | Keep the pure finite-law algorithms in `neume-cat`; move Panproto theory/model adapters and `ModelValue` round trips to `neume-panproto` under CAT-007 and TEST-001. |
| `n_edo`, `series`, `onset_set`, `modal_frame`, `ensemble_operad`, cyclic towers, temporal-media, free-abelian instances | **Keep / adapt ownership** | Register them as model/package implementations for PKG-007 through PKG-010 and CAT-006. Domain-specific instances may move to packages, but their tested algebra should not be rewritten. |
| `plr_groupoid::{Triad, PlrMor, PlrGroupoid}` | **Keep code / move to tonal package if ARC-004 requires** | PKG-004 and TRN-006. Preserve the groupoid implementation and law tests; remove only direct root-position scheduling and duplicate PLR vocabularies. |
| `neume-stoch::Mass`, `StochKernel`, `GroupoidWalk`, `GisWalk`, `DynGisWalk`, `SeedPath` | **Keep** | CAT-003 weighted paths, TRN-003 evaluation, and reproducible package discovery. These are already theory-neutral. |
| `neume-recipe` dynamic GIS/groupoid/operad/tuning/abelian adapters | **Keep / adapt** | CAT-007 and PKG-001 registry contract. Add explicit theory/model/context identity rather than inventing parallel adapters. |
| `neume-recipe` fibration theories and law checks | **Keep / audit** | Reconcile with the package contract in CAT-007/008 and PKG-001; preserve only categorical claims that the audit can certify. |
| `RecipeBridge`/`BridgeRegistry` and EDO bridges | **Keep / adapt** | Cross-model bridge registration under STR-002, CAT-002/004, and PKG-001. Attach loss/provenance rather than returning an unexplained `ModelValue`. |
| `RecipeWalkGis` and `resolve_gis_walk` | **Keep / adapt** | General typed transform evaluation under TRN-003/006. |
| `plr_groupoid_walk` | **Move / adapt** | Tonal package PKG-004. It should return/participate in an abstract transform path, not be scheduler-special. DEL-003 removes the old dispatch. |
| `series_operation`/`DynSeries` | **Keep / adapt** | PKG-007 and TRN-006; use as evidence that the transform registry must not privilege chords. |

### 4. Hierarchy and effects

| Current item | Disposition | Wiring target |
| --- | --- | --- |
| `FreeHierarchy<E>` and generic reductions | **Keep** | STR-004 regions and STR-005 analyses. Add stable node/analysis IDs rather than replacing the recursive carrier. |
| `TimeTree<E>`, weighted span allocation, graft, quantize, skeleton | **Keep / adapt** | Integrate tick ranges, cycles, hierarchy, and regions in STR-004. Preserve generic allocation and grafting. |
| GTTM, Schenker, Narmour, and nested-cyclic builders | **Keep as analysis implementations / package data** | STR-005 plus appropriate domain packages. They are not universal semantics and should not be baked into the structure carrier. |
| `neume-effect::Term<R>`, `Effect`, `Handler`, `Chain`, recording/replay/family handlers | **Keep / adapt** | TRN-002/003 typed free transformation evaluation and TRN-005 explanation. Preserve unhandled-versus-failed semantics. |
| Current transform/scheduling/kernel/bridge effect families and handlers | **Adapt** | Register typed transform and realization handlers. Remove any effect kind that exists solely to invoke the old harmony scheduler during DEL-006. |

### 5. DSL and scheduler

The syntax implementation spans `neume-grammar`, AST/walk/unparse, denotation,
evaluation, scheduler dispatch, exhaustive AST consumers in `neume-steer`, and
TUI inspection. Every layer must change together; changing only parsing would
leave the old semantics alive.

| Current path | Evidence | Disposition | Replacement and deletion gate |
| --- | --- | --- | --- |
| `HarmonyBody::Explicit { chords: Vec<String> }` | Stores chord symbols as opaque strings. | **Replace / delete** | Typed structural values in DSL-002/005; structural denotation STR-007. DEL-001/006. |
| `HarmonyBody::Progression { recipe, start, seed }` | Stores unqualified registry and chord strings. | **Replace / delete** | Package selection/qualification and typed transforms DSL-003/004; PKG-001/003/004. DEL-005. |
| `Stmt::HarmonyDecl` | Universal top-level harmony declaration whose name is documented as the target of `chord(:name)`. | **Replace / delete** | General diagram/analysis/context declarations chosen by DSL-001/002. DEL-005/006. |
| `Expr::PlrWalk` | PLR has a dedicated AST node instead of a registered typed transform. | **Replace / delete** | DSL-003 typed transform/realization expressions plus PKG-004. DEL-003. |
| Tree-sitter grammar and `walk.rs` harmony/PLR walkers | Produce the narrow AST above. Generated `parser.c`, `grammar.json`, and `node-types.json` mirror it. | **Replace** | DSL-002 through DSL-004, then regenerate grammar artifacts. DSL-010 and DEL-006 remove old nodes. |
| `unparse.rs` harmony/PLR branches and round-trip fixtures | Reproduce legacy spelling. | **Replace** | DSL-007 canonical unparse/round trips. TEST-007 rejects old source after DSL-010. |
| `denote.rs` harmony path | Emits a `harmony` vertex with repeated `"chord"` string constraints, or recipe/start/seed constraints. No diagram entities, regions, analyses, transforms, or provenance edges exist. | **Replace** | STR-007 canonical structural denotation and STR-008 round trips. VIEW-001 rewrite; DEL-006 old schema deletion. |
| `to_panproto.rs` PLR/GIS/solve lowering | Converts the whole expression back to source text and wraps it as a `"solve"` primitive call. | **Replace** | Typed schema values and transform terms in DSL-003/005 and STR-007. DEL-006. |
| `schedule.rs` `BTreeMap<String, HarmonicTimeline>` in schedule result/environment | The scheduler owns abstract harmony as already-materialized chord timelines. | **Replace / delete** | DSL-009 consumes checked diagrams and realization requests; RZN-008 is the only abstract-to-pattern materialization boundary. DEL-005/006. |
| Harmony declaration scheduling | Parses symbols, looks up `neume_genres::harmony_recipe`, walks locally, and inserts a timeline. | **Replace / delete** | Typed elaboration/expansion and package transforms before realization (DSL-004/005/009, PKG-003/004, RZN). DEL-005. |
| `eval_plr_walk_expr` | Parses a major/minor spelling, executes the PLR walk, then emits fixed root-position MIDI triads at velocity 88. | **Delete** | Abstract PLR path + registered voicing/instrument realization (PKG-004/005, RZN-001/004/006/008). DEL-003. |
| `fallback_harmonic_timeline` and built-in `Cmaj7` fallbacks | Infers a major/minor 12-EDO chord from key/root or silently installs Cmaj7/empty context. | **Delete** | Explicit package/context defaults with domain-aware diagnostics (DSL-004/008, PKG-001). No compatibility fallback. DEL-006. |
| Special call/transform dispatch for `chord`, `solve`, and `figure` | Scheduler rewrites or injects harmonic context rather than dispatching typed operations uniformly. | **Replace** | TRN-003 handlers, RZN APIs, and DSL-009 boundary. DEL-002/005/006. |
| `eval.rs`, `kernel.rs`, `transform_checks.rs`, `neume-steer::genome` exhaustive `Expr::PlrWalk` handling | Compile-time consumers of the special node. | **Adapt** | Consume generic typed transform/realization expressions. Remove old branches in DSL-010/DEL-006. |
| TUI AST inspector `HarmonyDecl` rendering | Labels harmony as a transform-role node. | **Replace** | UX-003 structure/analysis panes and updated AST labels. DEL-006. |

There is no legacy parser mode to preserve. After DSL-010, the removed harmony
declaration and PLR node should fail with intentional, tested diagnostics
(TEST-007), not be translated on load.

### 6. Transforms and figuration

| Current path | Disposition | Replacement and deletion gate |
| --- | --- | --- |
| `PatternTransform`, `PatternTransformRegistry`, `PatternTransformArg`, deterministic seed paths, and generic materialized `Pattern<MidiEvent>` transforms | **Keep / adapt** | Continue as the materialized transform layer. Use `neume-transform` signatures and `FocusRegistry` where structural optics are intended (TRN-001/004/006). |
| `PatternTransformContext::harmonic_context` | **Replace / delete field** | Explicit realization/transform context chosen through STR-002 and RZN-001. Do not add another privileged music-domain field. DEL-002/006. |
| `chord::Chord` | Maps every existing event to the nearest member returned by `HarmonicContext::realize`, and presents this as chord construction. | **Delete or narrowly rename** | Typed quantization/realization under TRN-006 and RZN. Retain only a genuinely generic, correctly named nearest-member transform with a model-provided metric. DEL-002. |
| `figuration::{FigurationCell, FigurationStep, Flags, VelocityTier, VelMap}` | Grid, velocity, articulation, and cyclic-cell mechanics are reusable. | **Keep / adapt** | Separate structural selectors from materialization. Register cells as package data via PKG-001 and realization policies via RZN. |
| `Selector::{Root, ChordTone, ScaleStep, Approach, Fixed}` | “Style-neutral” claim is too broad: root/chord-tone/scale-step are a tonal/modal role vocabulary and assume ordered pitch membership. | **Move / generalize** | Package-defined typed roles and candidate queries (PKG-003/005/009, TRN-001, RZN-002). |
| `realize_cell`, `selected_pitch_class`, `nearest_pitch_class`, `Figure` | Directly queries `HarmonicContext`, folds pitch selection and greedy previous-pitch voicing into one loop, and emits MIDI immediately. | **Adapt substantially** | Candidate generation + correspondence-aware global realization (RZN-002/004/005/008). Preserve scheduling, articulation, and register-policy code where it remains generic. |
| `neume-genres::figuration` registry | Useful domain cells currently packed into untyped positional `PatternTransformArg`s by the scheduler. | **Move / adapt** | Package contract PKG-001 and typed realization policies. Delete packed scheduler rewrite under DEL-006. |

### 7. Genre and package data

| Current path | Disposition | Replacement |
| --- | --- | --- |
| `harmony_recipes::{HARMONY_RECIPES, harmony_recipe}` | **Replace registry; preserve useful data** | Generic weighted paths and typed tonal transform data in PKG-003/004. Remove old direct scheduler lookup under DEL-005. |
| Named `functional_tsd`, `ii_v_i`, `twelve_bar_blues`, `montuno`, `plr_cycle` grammars | **Adapt as tonal package fixtures**, with cultural/domain scope made explicit | PKG-003/004 and TEST-003. Do not preserve their current `ChordObject`/`MorLabel` encoding. |
| `Genre`, `GenreRegistry`, `RecipeBundle`, composition/pushout machinery | **Keep / adapt** | Package composition under PKG-001 and CAT-007; CAT-008 verifies categorical claims. Final ownership is ARC-004. |
| `ModalFrame`, `DegreeRole`, directional ascent/descent, units, characteristic paths | **Keep / adapt** | This is already closer to the desired non-universal model. Move/wire it into PKG-009 and STR-004/005. Remove only its lossy `HarmonicContext` adapter. |
| Pitch, rhythm, form, space, interaction, timbre, motif, groove, punctuation, position, and role recipe data | **Keep / adapt as package data** | PKG-001 and the appropriate built-in packages. Existing abstractions should be wired, not replaced by chord-shaped carriers. |
| `rule_sets` (`fux_species`, `chorale_voice_leading`, `interlock`) | **Move / adapt** | Typed package constraints under PKG-006 and cyclic/interlocking package work. Preserve checker fixtures while splitting hard constraints from soft cost policies (RZN-003). |
| `solver_plans` | **Keep / adapt** | Registered realization policy/search plans under RZN-003/004 and package capabilities. Remove mock `HarmonicContext` dependencies. |

### 8. Constraint, solver, and analysis

| Current item | Disposition | Wiring target |
| --- | --- | --- |
| `neume-constraint::RuleSet`, typed `Violation`, simultaneity sweep, and checker dispatch | **Keep / adapt** | RZN-003 hard constraints and package-specific adapters. Add structure/entity IDs to diagnostics. |
| `Rule::{ForbidParallel, ForbidHidden, MaxLeap, VoiceRange, MaxSpacing, MaxDisplacement, ForbidCrossing, ForbidSimultaneousOnsets, DissonancePreparation}` | **Move to appropriate package contracts** | PKG-006 and cyclic/interlocking packages. MIDI/semitone/12-EDO assumptions must be explicit model adapters, not universal rules. |
| `metric_displacement` | **Adapt** | It already aligns representatives by `VoiceId`, so preserve the useful correspondence idea. Replace pitch-only/MIDI identity with explicit structural correspondences and model metrics under CAT-004 and RZN-004. |
| `Dom`, `DomStore`, trail, propagators, `ScoreCsp`, search engine, search plans, branch-and-bound/optimizer, anytime solver | **Keep / adapt** | RZN-001 through RZN-007. These are reusable finite-domain/search mechanisms. |
| `ScoreCsp::from_template(..., &dyn HarmonicContext, &dyn RhythmicContext)` | **Replace** | `RealizationRequest`, explicit model/context, candidate providers, hard constraints, capabilities, and cost policy (RZN-001/002/003/006). |
| `InDomainAtTick::new(..., HarmonicContext)` | **Replace** | Bounded candidate relations supplied by the registered model/realizer (RZN-002). Retain unary-domain intersection machinery. |
| `PatternTemplate`, fixed MIDI-shaped `FieldKind`, `Slot`, `VoiceTemplate` | **Adapt** | Candidate/realization carrier capable of changing cardinality and stable entity identity (RZN-001/005). Materialized MIDI templates may remain an RZN-008 backend. |
| Refinement chain and `FreeHierarchy` integration | **Keep / adapt** | Structural elaboration and hierarchical realization under STR-004, RZN-005, and RZN-008. |
| `Analyzer`, `FeatureSpace`, symmetry/equivariance laws, structural tree analyzers | **Keep / extend** | STR-005 analyses, model-aware metrics, and TEST-001/003. |
| `VoiceLeadingSmoothness` | **Deleted** | Replaced by exact `CorrespondenceMotion`, which measures only explicit finite-correspondence branches and reports entry/exit/split/merge separately. DEL-004 complete. |
| Objective registry entry `"voice_leading_smoothness"` and genre feature references | **Deleted** | Packages may interpret a declared coordinate as pitch and name a policy accordingly; no universal flattened-event feature ID remains. DEL-004 complete. |

Mock `Chromatic`, `Triad`, and `PitchSet` implementations of
`HarmonicContext` occur across solver, analysis, DSL, live, and pattern-transform tests.
They are conversion fixtures, not evidence that the trait is general. Replace
them with small registered test theories/models and candidate providers under
TEST-001/002/004.

### 9. Schemas, foreign views, history, olog, and export

| Current path | Disposition | Replacement |
| --- | --- | --- |
| `neume-foreign` bridge/lens registry and existing ABC, LilyPond, Tidal, SuperCollider, Csound, SMF, SCL, and MusicXML adapters | **Keep / adapt** | VIEW-001 through VIEW-004. Add structural source/target schemas rather than bypassing the existing lens architecture. |
| `neume-foreign::target_schemas` | **Adapt / consolidate** | Currently repeats materialized event/pattern/voice/section schemas. Add generalized structure schemas and share canonical constructors with the owning crate. DEL-006 removes duplicate representations. |
| MusicXML importer `<chord/>` handling | **Keep** | It means simultaneous-notes notation, not the universal harmony object. Preserve event import and add optional MusicXML harmony/analysis mapping under VIEW-004. |
| MusicXML exporter `<chord/>` handling | **Keep / extend** | Continue materialized simultaneity export after RZN-008; add structural chord/analysis notation only through VIEW-004. |
| MIDI, MPE, audio/runtime, RPP, and synth output | **Keep** | These consume materialized results only. RZN-008 becomes the boundary; exporters must not recover abstract structure heuristically. |
| `neume-history::Derivation` and content-addressed schema history | **Keep / adapt** | Preserve VCS/schema machinery. Replace trace-only transform/genre records with stable structure, transform, realization, policy, and artifact relations under STR-001/006 and VIEW-005. |
| `TransformApplication` trace | **Adapt** | Generic transform application record with typed signature and stable source/result IDs (TRN-005, VIEW-005). |
| `Genre` pushout trace | **Adapt** | Package composition and model/context provenance (PKG-001, STR-006, VIEW-005). |
| `neume-olog::Olog` schema wrapper, union, projection, and traversal | **Keep / extend** | VIEW-006. Structural schemas should make entity/analysis/realization/derivation queries direct. |
| Current CLI/TUI/Python schedule and inspection surfaces | **Adapt** | UX-001 through UX-005 and DSL-010. Python should expose the new checked structures/results or materialized schedules, not legacy harmony timelines. |

### 10. Examples, tests, and documentation

The exact repository-owned `.neu` files that currently exercise the narrow
source forms are:

| File | Legacy path | Conversion owner |
| --- | --- | --- |
| `examples/solve.neu` | `harmony 'changes' = Cmaj7` | DSL-010, PKG-003, DOC-005 |
| `examples/refinement_chain.neu` | `harmony 'changes' = Cmaj7` | DSL-010, RZN, DOC-005 |
| `examples/walking_bass.neu` | explicit harmony strings plus `figure(:walking_4, ...)` | DSL-010, PKG-003/005, RZN, DOC-005 |
| `examples/gis_walk.neu` | dedicated `over :plr` walk, immediately materialized | DSL-010, PKG-004/005, RZN, DOC-005 |

The old implementation is also pinned by unit/integration tests in
`neume-harmony`, `neume-dsl`, `neume-pattern-transform`, and `neume-solve`, plus mock
`HarmonicContext` implementations in `neume-analysis`, `neume-live`, and
genre/solver tests. Convert useful behavioral assertions to structural,
candidate, realization, law, and provenance assertions. Do not merely delete
coverage:

- chord parsing fixtures become PKG-003 notation/view round trips;
- PLR involution/composition tests remain with the PLR groupoid;
- progression reproducibility becomes generic weighted-path reproducibility;
- timeline validation becomes generic region validation;
- chord-transform nearest-member behavior either becomes a correctly named generic
  transform test or is removed;
- solver membership tests become model/candidate-provider tests;
- scheduler tests assert typed expansion, realization requests, and
  materialization boundaries;
- old syntax gets negative tests under TEST-007.

Documentation containing the words “chord” or “harmony” is not automatically
obsolete: these remain valid package/domain terms. The pages most directly
affected by architecture and source conversion include:

- `book/src/reference/declarations.md`
- `book/src/reference/generative-surfaces.md`
- `book/src/reference/recipes.md`
- `book/src/reference/genres.md`
- `book/src/explanation/foreign-bridges.md`
- `book/src/tutorials/03-microhouse/04-harmony.md` and its surrounding
  composition tutorial
- `examples/README.md` and any example index that advertises the four legacy
  files above

DOC-001 through DOC-005 must teach the distinction between diagram, analysis,
transform, realization, and materialized pattern. Manual MIDI stacks in
repository compositions are a broader DSL-010/DOC-005 migration concern even
when they do not call the legacy harmony APIs. After M4, old forms may appear
only in an explicitly historical document; after M5, no runnable source or
reference page may imply that raw MIDI stacks or nearest-tone quantization are
the structural harmony model.

## Narrow-path replacement matrix

This matrix is the completion checklist for ARC-003’s “no unowned path”
requirement.

| Narrow path | Replacement work | Deletion work |
| --- | --- | --- |
| Fixed chord object/quality/extensions | STR-003/005, PKG-003, DSL-002 | DEL-001 |
| Compact chord parser as semantic parser | PKG-003, VIEW-002, DSL-002/008 | DEL-001, DEL-006 |
| Piecewise chord timeline | STR-004/005, DSL-009 | DEL-001, DEL-005 |
| Core `HarmonicContext` | STR-002/004, RZN-001/002 | DEL-001, DEL-002, DEL-006 |
| Local state/chord-class progression grammar | CAT-003, TRN-001 through TRN-005, PKG-004 | DEL-005 |
| Hard-coded functional/PLR `MorLabel` application | CAT-001/004/008, TRN, PKG-003/004 | DEL-003, DEL-005 |
| Dedicated PLR AST and scheduler | DSL-003/005/009, PKG-004/005, RZN-008 | DEL-003 |
| Opaque harmony schema constraints | STR-006/007/008, VIEW-001 | DEL-006 |
| Nearest-tone `chord` transform | TRN-006, RZN-001/002/004 | DEL-002 |
| Chord-relative figuration and greedy voicing | PKG-003/005/009, RZN-002/004/005/008 | DEL-002, DEL-006 |
| Genre harmony registry/direct scheduler lookup | CAT-007, PKG-001/003/004, DSL-004 | DEL-005 |
| Solver pitch-domain seeding from harmony | RZN-001/002/003/006 | DEL-006 |
| MIDI/semitone rule data presented as universal | PKG-006 and typed adapters | DEL-006 |
| Flattened voice-leading analyzer | CAT-004, RZN-004 | DEL-004 |
| Silent Cmaj7/key-derived fallback | PKG-001 defaults plus DSL-008 diagnostics | DEL-006 |
| Materialized-only foreign schemas | STR-007, VIEW-001 through VIEW-004 | DEL-006 duplicate schemas |
| Trace-only transform/genre history | STR-001/006, TRN-005, VIEW-005 | DEL-006 stale trace shapes |
| Generic olog without musical structural queries | STR-007, VIEW-006 | No deletion; extend |
| TUI harmony-as-transform inspector | UX-001/003 | DEL-006 old pane/AST branch |
| Legacy examples, tests, and docs | DSL-010, TEST-003/005/007, DOC-001 through DOC-005 | DEL-006 |

## Deletion milestones and gates

### M0: architecture ratified

- Approve this inventory and the ARC-004 crate/dependency decision.
- Record baseline behavior under ARC-006 before intentional semantic changes.
- Do not create compatibility aliases while the new architecture is built.

### M1: structural kernel proven

- Add structure, category, transform, registry, and law-test APIs alongside
  current runtime code only as a temporary implementation sequence.
- Wire existing category, recipe, stochastic, hierarchy, and effect
  abstractions.
- No production source should be converted to a second ad hoc representation.

### M2: first end-to-end tonal slice

- Tonal notation produces typed diagrams/analyses.
- PLR and progression paths produce abstract transformations and derivations.
- Realization uses candidates, hard constraints, policies, capabilities, and
  global optimization before materialization.
- The new scheduler boundary is operational. Old paths may remain only until
  M4 conversion, never as a supported alternate API.

### M3: generality demonstrated

- SATB, serial/set, ratio/spectral, directional modal, and
  cyclic/interlocking packages exercise the same carriers.
- Any generalized API that still requires a root, 12 pitch classes, a chord
  quality, fixed cardinality, or MIDI is rejected before repository conversion.

### M4: repository conversion and tooling

- Convert every AST consumer, example, composition, test, book page, foreign
  view, history trace, olog projection, CLI/TUI/Python surface, and exporter.
- Run the VIEW-001 one-time schema rewrite.
- Make removed source forms explicit parse/type errors.
- Stop producing `HarmonicTimeline`, `ChordObject`, legacy harmony schema
  vertices, dedicated PLR expressions, or scheduler-injected harmonic
  contexts.

### M5: clean consolidation

Delete in this order so compiler errors expose remaining owners:

1. Remove legacy DSL AST variants, grammar nodes, unparser/denotation branches,
   fallbacks, and scheduler fields (DEL-003/005/006).
2. Remove `Chord`, `PatternTransformContext::harmonic_context`, and packed figuration rewrites
   (DEL-002/006).
3. Remove `HarmonicContext` and all mock implementations (DEL-001/006).
4. ~~Remove `VoiceLeadingSmoothness` and its old registry/objective IDs
   (DEL-004).~~ Completed by the correspondence-aware motion metric.
5. Remove `neume-genres::harmony_recipes` and direct harmony registry exports
   (DEL-005).
6. Remove all `neume-harmony` dependencies, then delete the crate and workspace
   member (DEL-001/003/005).
7. Remove duplicate schema carriers, legacy aliases, migration-on-load code,
   feature flags, stale examples/docs, and dead tests (DEL-006).

The M5 gate is complete only when repository searches find no semantic uses of:

```text
ChordObject
QualityId
HarmonicTimeline
HarmonicContext
HarmonyBody
HarmonyDecl
Expr::PlrWalk
parse_chord_symbol
harmony_recipe
voice_leading_smoothness
```

The bare words `chord`, `harmony`, and `PLR` may remain only in correctly scoped
package/domain names, notation views, MusicXML simultaneity handling, and
historical prose; they are not universal core concepts.

## Migration risks and controls

| Risk | Why it is real in the current code | Control / owner |
| --- | --- | --- |
| Replacing useful abstractions while deleting narrow APIs | Generic walks, law bridges, free hierarchies, effect handlers, CSP propagation, and modal frames already exist. | Treat the **Keep / adapt** tables as preservation requirements; TEST-001/004 and ARC-004 dependency review. |
| Creating a new structure-shaped dependency cycle | `neume-recipe` currently depends on `neume-genres`, while genres depend on solver/pattern-transform/harmony. | ARC-004 puts contracts below implementations and chooses one built-in aggregation point. |
| Rebranding `ChordObject` instead of generalizing | Root, quality, 12-EDO, and MIDI assumptions are spread through context, solver, DSL, figuration, and tests. | M3 cross-theory gate and TEST-003; reject these fields from universal carriers. |
| Preserving two semantic sources of truth | Current denotation stores opaque strings while scheduling reparses and materializes them separately. | STR-007/008 canonical round trips; DSL-009 consumes checked denotation; DEL-006 removes duplicates. |
| Losing musical intent during direct break | Existing progression weights, modal roles, figuration cells, and rule sets contain useful data despite narrow encoding. | Move data into typed packages; ARC-006 baselines and package golden/oracle tests. |
| Confusing structural transforms with materialized pattern transforms | `chord` and `figure` currently mix selection, voicing, and MIDI mutation. | TRN-004 precise structural focus, RZN boundary, glossary ARC-005, DEL-002. |
| Greedy/local realization surviving behind a new API | Progression walks and figuration choose locally; changing voices/cardinality needs global correspondence. | RZN-004/005 oracle fixtures (TEST-002); no scheduler realization shortcuts. |
| Identity/provenance loss | Positional `StateId`, optional source spans, and trace records cannot answer structural derivation queries. | STR-001/006, TRN-005, TEST-005, VIEW-005/006. |
| Treating package defaults as universal fallback | Scheduler silently installs Cmaj7 or key-derived major/minor harmony. | DSL-008 diagnostics and explicit PKG-001 defaults; DEL-006 negative tests. |
| Flattened event metrics corrupting optimization | Adjacent events can be simultaneous chord members, not the same entity over time. | CAT-004 correspondences and RZN-004 costs; DEL-004 before enabling new global policies. |
| Foreign/export regression | Existing views and MusicXML operate on materialized events, and `<chord/>` means simultaneity. | Preserve materialized adapters, add structural views separately, and test both under VIEW-004/TEST-003. |
| Schema/history rewrite ambiguity | History stores content-addressed schemas and old trace shapes. | One explicit VIEW-001 rewrite, stable schema versions, provenance property tests; no perpetual read compatibility. |
| Performance regression in live use | Global realization and richer provenance add work absent from greedy paths. | ARC-006 baselines, RZN-007 horizon strategy, TEST-006; runtime receives materialized results only. |
| Dirty-worktree collisions during conversion | Architecture touches most workspace layers and repository-owned docs/examples. | Cluster implementation by ownership, sequence shared AST/schema changes, and use the replacement matrix as the merge boundary. |

## ARC-003 completion criteria

This map is ready for architecture review when:

- ARC-004 assigns the final structure and package crate names without changing
  the dispositions above;
- every production dependency on `neume-harmony` is represented in a
  conversion assignment;
- all current harmony AST, parsing, denotation, scheduling, chord transform, PLR,
  progression, voice-leading, constraint, export, foreign view, example, test,
  and documentation paths have an explicit owner;
- the M5 search list is extended if implementation discovers another legacy
  alias or duplicate representation;
- reusable algebra, registry, walk, hierarchy, effect, constraint, solver,
  modal, schema-history, and olog abstractions are wired and tested rather than
  discarded.
