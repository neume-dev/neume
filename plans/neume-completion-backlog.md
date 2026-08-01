# Neume Completion Backlog

Status: active.

Neume is fully prerelease. Every item in this backlog may change the source
language, Rust APIs, schemas, persistence formats, crate boundaries, examples,
and tools cleanly. Backward compatibility is not a goal. Repository-owned
callers must move in the same change, and superseded paths must be deleted.

## Non-negotiable implementation rules

1. Wire existing abstractions before inventing replacements. SATB plans,
   serial carriers, spectral realization plans, directional frameworks,
   cyclic ensemble plans, realization boundaries, Panproto codecs, and
   registered optics exist for a reason.
2. Do not remove an abstraction merely because it is not connected to the
   application pipeline. Generalize it only when the current carrier truly
   cannot express the required relationship.
3. Keep universal crates theory-neutral. Package names and tradition-specific
   policy must remain in packages or application composition roots.
4. Make clean breaking changes. Do not add compatibility parsers, aliases,
   deprecated wrappers, source modernizers, dual representations, or fallback
   scheduling paths.
5. Preserve stable identity, context, derivation, correspondence, provenance,
   capability evidence, and package version through materialization.
6. Treat cultural scope and modeling limits as part of each package contract.
   Better synthesis does not substitute for a missing musical abstraction.
7. Every completed item must update code, tests, examples, reference material,
   and relevant tutorials together.
8. Commit each independently verified slice before beginning a colliding
   slice.

## Completion snapshot

The checked-in cross-theory acceptance matrix currently has 70 supported cells
and 0 unsupported cells across 70 model and surface combinations.

| Fixture | Supported | Missing surfaces |
| --- | ---: | --- |
| tonal keyboard | 10/10 | none |
| SATB counterpoint | 10/10 | none |
| pitch-class serial | 10/10 | none |
| ratio spectral | 10/10 | none |
| directional modal | 10/10 | none |
| cyclic interlocking | 10/10 | none |
| external echo | 10/10 | none |

The external fixture proves that the public extension architecture can cross
all ten surfaces without a central package switch. Every bundled fixture now
uses the same path.

## Collision map

Changes in the following groups must have one owner at a time:

| Cluster | Shared files or contracts | Safe parallel work |
| --- | --- | --- |
| language activation | `neume-grammar`, generated parser, DSL AST, walker, elaborator, unparser, formatter | package-local carriers, realizers, examples |
| application composition | CLI package registry, structural realization boundary, scheduler adapters | Panproto codecs, LSP, release metadata |
| Panproto structure | schema inventories, identity codecs, program denotation | package-local musical logic, runtime telemetry |
| foreign optics | foreign registry, capability-indexed route contracts, evidence manifest | bundled package activation, release engineering |
| runtime snapshot | engine metrics, TUI snapshot, transport widgets | DSL package work, Panproto persistence |
| distribution | workspace manifests, CI, license, release workflows | package-local implementation and tutorials |
| book navigation | `SUMMARY.md`, architecture chapters, reference indexes | code-only slices with no book edits |

Agents must not edit another active cluster's shared files. Package-specific
work should remain inside its crate, tests, and dedicated examples until the
single application-composition owner wires it into the CLI and DSL.

## Epic ACT: End-to-end package activation

### [x] ACT-001: Generalize bundled package installation

Priority: P0.

Work:

- Extract the application-owned tonal installation pattern into a reusable
  bundled-package assembly API.
- Allow each bundled package to register notation, constructors, typed
  transforms, realizers, diagnostics, inspectors, and a
  `StructuralRealizationBoundary`.
- Keep the DSL and scheduler free of package-name matches.
- Preserve the complete external-package path.

Acceptance:

- A test-only bundled package can be activated without editing the scheduler.
- Registry ordering is deterministic.
- Duplicate or incomplete component implementations fail before scheduling.
- No package-name dispatch appears in universal crates.

Completion:

- `ApplicationCompositionRoot::assemble` now certifies arbitrary
  `BundledPackage` installations in deterministic dependency order.
- Package definitions continue to own their complete public component
  vocabulary, while application adapters compose through the existing
  `StructuralRealizationBoundary`.
- Duplicate packages, incomplete component implementations, and realizer
  packages without an application boundary fail during assembly.
- A test-only package exercises the generic scheduler without a scheduler
  change, and the external package APIs remain unchanged.

### [x] ACT-002: Expose tonal realization inspection

Priority: P0.
Depends on: ACT-001.

Work:

- Retain the selected tonal `RealizationResult` at the application boundary.
- Make CLI and TUI provenance inspection consume that result directly.
- Remove any reconstruction of reasoning from emitted MIDI.

Acceptance:

- The tonal matrix row reaches 10/10.
- A concrete keyboard note can be traced to package version, source sonority,
  transform, candidate, policy, and correspondence.

Completion:

- Every `MaterializationPlan` retains an immutable handle to its selected
  `RealizationResult`, not only the result identity.
- `neume inspect source-provenance` elaborates and schedules source through
  the bundled application root, then inspects the retained result directly.
- The TUI uses the same package-aware composition root and projects the
  retained result into its structural inspector without reading MIDI.
- Tonal request provenance records the source sonority and exact policy keys;
  selected candidate, transform, and correspondence evidence remain linked
  through the existing derivation and trace carriers.
- The tonal cross-theory acceptance row now reports 10 supported surfaces.

### [x] ACT-003: Activate SATB counterpoint in the language

Priority: P0.
Depends on: ACT-001.

Work:

- Give the existing `CounterpointPlan` a package contract and public component
  implementations.
- Add concise package-owned notation for harmonic frames, authored voice
  anchors, ranges, and rule families.
- Register counterpoint transformations and realization behavior.
- Install a scheduler boundary that materializes all four voices with stable
  provenance.

Acceptance:

- SATB supports parse, elaborate, denote, transform, realize, schedule,
  unparse, reparse, render, and inspect.
- The book study is authored through the DSL package surface rather than a
  Rust-only harness.
- Existing global search, constraints, anchors, and materializer are reused.

Completion:

- The counterpoint package exposes frames, inferable frames, ranges, anchors,
  rule families, typed transforms, realization, diagnostics, notation, and
  cultural scope through the generic package contract.
- The generic scheduler preserves deliberate multichannel structural output
  while retaining normal single-channel bus restamping.
- The acceptance row is 10/10, and the Evening Canticle tutorial executes a
  16-frame DSL program through realization, MIDI export, and choir WAV render.

### [x] ACT-004: Activate serial realization and inspection

Priority: P0.
Depends on: ACT-001.

Work:

- Add an explicit opt-in realization policy from ordered series to registered
  pitch and rhythm targets.
- Preserve the distinction between ordered series and unordered sets.
- Materialize, schedule, render, and inspect the selected serial realization.

Acceptance:

- The serial matrix row reaches 10/10.
- Abstract serial values remain playable only after an explicit target and
  policy are selected.
- Inspection retains row form, transform derivation, partition, and concrete
  event identity.

Completion:

- An explicit ordered realization plan combines a verified row form,
  partition, register path, event rhythm, and ordered MIDI policy without
  collapsing the series into an unordered pitch-class set.
- The generic application boundary schedules and retains one concrete trace
  and correspondence branch per ordered position, with row form, transform,
  partition, package version, and event identity available to inspection.
- The serial acceptance row is 10/10. A complete crossing-lines DSL study and
  executable tutorial exercise parse through MIDI render and provenance
  inspection.

### [x] ACT-005: Activate spectral notation and scheduling

Priority: P0.
Depends on: ACT-001.

Work:

- Give `SpectralRealizationPlan` a package definition and concise DSL notation
  for spectra, exact ratios, retuning trajectories, and target capabilities.
- Install its existing candidate generator and materializer through the
  generic scheduling boundary.
- Preserve exact ratios even when the selected output is an approximation.

Acceptance:

- The spectral matrix row reaches 10/10.
- Source round trips retain exact rational values and target policy.
- MIDI approximation and continuous-capability targets remain distinguishable
  in evidence.

Completion:

- `org.neume.ratio_spectral` owns concise exact-spectrum and trajectory syntax
  that round-trips through the package value carrier.
- The generic application boundary selects exact continuous or fixed MIDI
  materialization while retaining exact ratios, amplitudes, criterion, error,
  and target capability in provenance.
- The spectral matrix row is 10/10, and an executable DSL tutorial covers
  package resolution through rendering and inspection.

### [x] ACT-006: Activate directional modal realization

Priority: P0.
Depends on: ACT-001.

Work:

- Give `DirectionalFramework`, `MelodicRoute`, gestures, cadences, and
  register-aware positions a package definition and DSL notation.
- Add target-specific pitch, tuning, ornament, and gesture realization using
  the existing modal and ornament abstractions.
- Install materialization, scheduling, and provenance inspection.

Acceptance:

- The modal matrix row reaches 10/10.
- Direction, approach, register, cadence, and framework identity survive into
  the realized result.
- Unsupported target gestures fail or use an explicitly selected
  approximation policy.

Completion:

- The directional modal package owns concise framework, route, target, policy,
  and materializer syntax backed by the existing modal and ornament carriers.
- Fixed MIDI realization retains framework, tuning, approach, movement,
  direction, signed register, cadence, gesture count, correspondence, and
  derivation; unsupported continuous gestures reject without an explicit
  approximation policy.
- The modal matrix row is 10/10, and the executable Yaman DSL study passes
  through rendering and provenance inspection.

### [x] ACT-007: Activate cyclic ensemble scheduling

Priority: P0.
Depends on: ACT-001.

Work:

- Publish implementations behind the existing cyclic package contract.
- Add package-owned notation for pointed cycles, hierarchy, density arcs,
  complementary roles, boundaries, and ensemble capabilities.
- Install the existing global cyclic realizer through the generic boundary.

Acceptance:

- The cyclic matrix row reaches 10/10.
- Phase coverage, role complementarity, boundary punctuation, and source
  identity remain inspectable after rendering.
- The `cycle_flower` example and book composition use the language surface.

Completion:

- The cyclic package publishes constructors and implementations for pointed
  cycles, density hierarchies, complementary role trees, boundary strokes,
  ensemble capabilities, and the existing global realizer.
- The application composition root installs cyclic realization and schedules
  the 168-event `cycle_flower` composition while retaining source, role,
  phase, density, boundary, and capacity evidence.
- The executable language example and book tutorial use the package surface,
  and the cyclic matrix row is 10/10.

### [x] ACT-008: Require complete bundled matrix coverage

Priority: P0.
Depends on: ACT-002 through ACT-007.

Acceptance:

- All 70 matrix cells are supported.
- The matrix test no longer requires at least one unsupported cell.
- Each cell executes its claimed public path instead of relying on prose.

Completion:

- The machine-readable matrix contains seven fixtures across ten surfaces,
  with 70 supported cells and no unsupported status.
- Each fixture uses an execution ledger that records a successful runtime
  probe for every claimed surface. The test rejects missing, duplicate, or
  extra probes.
- The matrix gate executes parse, elaborate, denote, transform, realize,
  schedule, unparse, reparse, render, and inspect for every fixture and checks
  that the resulting evidence exactly matches the checked-in JSON.

## Epic WIRE: Structural persistence and generalized optics

### [x] WIRE-001: Add a canonical elaborated-program carrier

Priority: P1.

Work:

- Define the canonical typed program graph after package resolution and before
  scheduling.
- Add strict Panproto schema, native codec, identity verification, and
  round-trip coverage.
- Delete any persisted opaque AST fragments superseded by this carrier.

Acceptance:

- Complete elaborated programs round-trip without source-text payloads.
- Package selection, inferred sorts, qualified components, contexts, and
  source-to-core identities survive.

### [x] WIRE-002: Add event-bearing materialization-plan persistence

Priority: P1.
Depends on: WIRE-001.

Work:

- Encode immutable materialization plans, event payloads, output fingerprints,
  and provenance through Panproto.
- Rehydrate a plan without rerunning realization.

Acceptance:

- Playback, export, highlighting, and history can share a reloaded plan.
- Payload changes cannot collide merely because timing is equal.

### [x] WIRE-003: Implement lawful state-based recipe lenses

Priority: P1.

Work:

- Generalize `RecipeBridge` around the existing forward, backward, carrier,
  and complement abstractions.
- Add `get` and `put` semantics with explicit complement preservation.
- Register identity and composition with bounded law evidence.

Acceptance:

- GetPut, PutGet, and PutPut are checked on declared finite carriers.
- Existing recipe bridges migrate to the generalized abstraction.
- Lossy bridges retain explicit complements rather than guessing data.

Completion:

- `RecipeBridge` now captures typed source state and complement values for
  state-based `get` and `put` operations.
- Identity and composition preserve complements, while unequal fibers record
  their partial domain instead of manufacturing missing state.
- Finite evidence checks GetPut, PutGet, and PutPut, including composed and
  deliberately invalid bridges.
- Existing axis and section-merge bridges, documentation, and book snippets
  use the generalized contract.

### [x] WIRE-004: Add shared-subgraph analytical diagrams

Priority: P2.

Work:

- Generalize `FreeHierarchy` interoperability to a DAG carrier for analyses
  with shared nodes.
- Preserve the existing tree carrier and catamorphisms as the free-tree case.
- Add folds or traversals that respect shared identity.

Acceptance:

- A shared background entity is stored once and referenced by multiple
  analytical paths.
- Tree-only reductions continue to use the existing abstractions.
- Panproto and olog projections preserve shared identity.

Completion:

- `SharedHierarchyDag` adds validated stable node identities, ordered roots,
  shared child references, memoized folds, mapping, and explicit expansion to
  the existing free-tree carrier.
- Cycle, missing-node, unreachable-node, and duplicate-identity failures are
  rejected at construction.
- The Panproto schema represents roots and child links as identity references,
  while the olog projection emits one vertex per shared node with multiple
  incoming edges where appropriate.

## Epic GEST: Musical gesture and tradition packages

### [x] GEST-001: Add continuous pitch gestures

Priority: P1.

Work:

- Represent glides, bends, portamento, and continuous pitch curves as typed
  gestures rather than stepped notes.
- Realize them to built-in synth control, MIDI pitch bend, MPE, or explicit
  approximation according to target capability.

Acceptance:

- A complete continuous-glide fixture remains continuous on capable targets.
- Channel allocation and bend range are validated.
- Ordinary MIDI fallback is explicit and inspectable.

Completion:

- `PitchGesture` carries validated complete curves, stable identities,
  sampling policy, range policy, target capability requirements, and
  inspectable realization evidence.
- Ornament, built-in synth, ordinary MIDI, and MPE paths consume the same
  gesture intent. MIDI requires explicit shared-channel acknowledgement and
  emits bend-range setup, while MPE validates per-note channel allocation.
- A generic two-bar glide fixture, tutorial, reference page, and executable
  book tests cover the complete workflow without Telluric material.

### [x] GEST-002: Register Maqsum and reusable iqa punctuation

Priority: P2.

Work:

- Add a scoped iqa package vocabulary with role-aware dum, tak, silence, and
  ornamental positions.
- Register Maqsum with sources and explicit modeling limits.
- Rewrite the Maqam Rast tutorial to use the registered abstraction.

Acceptance:

- The tutorial contains no literal proxy presented in place of a registry
  entry.
- Instrument realization remains separate from rhythmic identity.

Completion:

- `iqa_maqsum` registers the sourced eight-slot prototypal measure with dum
  and tak roles over a pointed 4/4 cycle.
- Cultural scope, source references, and modeling limits are visible through
  the punctuation inspection view.
- Stroke identity remains separate from caller-selected kit bindings.
- The complete Maqam Rast study uses the registered constructor and passes
  the executable activation-example suite.

### [x] GEST-003: Add pathet-aware Javanese modal context

Priority: P2.

Work:

- Add ensemble-specific tuning identity, pathet context, registral function,
  and melodic-direction constraints without standardizing real gamelan tuning.
- Build on existing modal, cyclic, tuning, and capability abstractions.

Acceptance:

- A Javanese example selects a documented ensemble/tuning context and pathet.
- The model rejects claims outside its declared corpus and scope.

Completion:

- The scoped Central Javanese teaching context records exact tuning, pathet,
  corpus, and package identities while retaining source caution as metadata
  rather than prohibiting valid scale degrees.
- Relative low, central, and high register functions and a register-aware
  descending cadence route enforce declared direction and context.
- Four source records, five modeling limits, typed out-of-scope rejection,
  package capabilities, one updated Neume example, and executable tutorial
  tests make the boundary inspectable.

### [x] GEST-004: Generalize irama and ensemble leadership

Priority: P2.

Work:

- Coordinate tempo flow, density levels, elaborating roles, punctuation, and
  leadership signals as related structure.
- Model kendhang-led transitions as package behavior rather than an `irama`
  scalar or scheduler branch.

Acceptance:

- One composition changes density, temporal flow, and instrumental behavior
  through a single structural transition.
- The current limited `irama` directive is generalized or removed cleanly.

Completion:

- A theory-neutral coordinated transition carries rational tempo targets,
  density stages, role entry and withdrawal, punctuation policy, leadership
  cues, capability, and required source provenance under one stable identity.
- The cyclic package certifies a scoped Javanese profile while the generic
  scheduler resolves profile and role markers without package-name branches.
- The scalar `irama` API and fixture are deleted; the executable Javanese
  composition and tutorial exercise the complete structural transition.

## Epic FGN: Foreign-language fidelity

### [x] FGN-001: Resolve ABC grammar round-trip counterexample

Priority: P1.

Work:

- Fix or update the authoritative Panproto grammar/pretty path so beam
  multiplicity survives.
- Update the evidence corpus and remove the counterexample only after the
  structural round trip passes.

Completion:

- Schema-driven canonical repair preserves ABC beam boundaries.
- The focused law regression reparses output and compares exact Panproto kind
  and edge multisets.
- ABC now carries positive grammar evidence under evidence revision 2.

### [x] FGN-002: Resolve full Tidal grammar round-trip counterexample

Priority: P1.

Work:

- Preserve Haskell apply vertices through parse and pretty emission.
- Retain exact bounded evidence for the repaired corpus.

Completion:

- Schema-driven canonical repair retains omitted Haskell application
  functions.
- The focused law regression reparses full Tidal output and compares exact
  Panproto kind and edge multisets.
- Full Tidal now carries positive grammar evidence under evidence revision 3.

### [x] FGN-003: Preserve TidalMini complements symmetrically

Priority: P1.
Depends on: WIRE-003.

Work:

- Keep bpm, bus, additional voices, and package metadata in a typed source-side
  complement when editing the mini view.
- Continue warning that standalone TidalMini text cannot contain those values.

Acceptance:

- Editing one voice through TidalMini and returning to Neume preserves all
  untouched program data.

Completion:

- The TidalMini projection carries a typed complement for tempo, selected
  voice identity and quoting, buses, extra voices, package declarations, and
  every other source-side program field.
- Checked `get` and `put` use the existing state-based `RecipeBridge`, with
  exact recovery and focused edit laws covered by executable tests.
- Standalone TidalMini emission reports `UnencodableComplement` whenever its
  text cannot represent retained source state.

### [x] FGN-004: Add structural optics for MusicXML, SMF, and Scala tuning

Priority: P1.

Work:

- Add dedicated parse/emit lens evidence where the format permits it.
- Expose dedicated typed score and tuning views with their own complements.
- Keep notation limits distinct from implementation loss.

Completion:

- MusicXML, SMF, and Scala expose typed structural views and complements
  through revision 5 foreign evidence.
- Evidence distinguishes notation limits from implementation losses.
- Focused optic and score I/O tests cover typed-view equivalence and
  round-trip behavior.

### [x] FGN-005: Add incremental foreign editing

Priority: P2.

Work:

- Retain incremental parse state across small TUI edits.
- Recompute only affected schema and span projections.

Acceptance:

- A benchmark demonstrates bounded improvement on repeated local edits.
- The optimization does not enlarge any optic-law claim.

Completion:

- Foreign edit sessions retain grammar state and reuse only unchanged,
  schema-derived local span projections, with deterministic reuse counters and
  a structural full-rebuild fallback.
- The TUI routes keystrokes through the retained session and preserves the
  existing evidence claim unchanged.
- The benchmark completes 128 local updates with zero full rebuilds and 1,408
  reused event projections; its debug baseline measured 282.0 ms for full
  rebuilds and 18.3 ms for retained incremental updates.

## Epic UX: Composer-facing completion

### [x] UX-101: Build a Neume language server

Priority: P1.

Work:

- Add diagnostics, hover, completion, go-to-definition, references, rename,
  formatting, semantic tokens, and package-aware help over the existing
  grammar and DSL passes.
- Reuse the component completion metadata and stable source identities.

Acceptance:

- Editor features use compiler truth and do not duplicate package registries.
- Integration tests exercise an out-of-process LSP session.

Completion:

- `neume-lsp` speaks framed JSON-RPC over standard input and output and
  advertises diagnostics, hover, completion, definition, references, rename,
  formatting, and semantic tokens.
- Syntax, elaboration, stable core IDs, canonical formatting, and component
  metadata come from the existing grammar, DSL, application composition root,
  and immutable package registry.
- `neume/packageHelp` exposes package documentation, components, provenance,
  and modeling limits without an editor-only catalog.
- The integration test launches the compiled server and exercises every
  advertised feature, package help, shutdown, and exit in one out-of-process
  session.

### [x] UX-102: Connect real-time telemetry

Priority: P1.

Work:

- Publish audio dropout count and audio-thread CPU load from the engine.
- Wire the existing snapshot fields and TUI widgets.
- Keep reads lock-free and audio-callback work bounded.

Acceptance:

- Tests prove monotonic dropout reporting and bounded metric publication.
- Placeholder values and TODO comments are gone.

Completion:

- `AudioSink` publishes backend-reported buffer underruns and smoothed
  callback CPU load through shared atomics. Device changes retain the same
  publisher, so dropout counts remain monotonic for the runtime lifetime.
- Recoverable buffer underruns increment telemetry without falsely marking
  the stream dead. Callback publication is fixed-cost and CPU load is clamped
  to the documented range.
- `RuntimeSnapshot`, the TUI snapshot bridge, the composition status bar, and
  the improv transport bar consume the live values.
- Focused runtime tests cover monotonic underruns, fatal stream errors,
  bounded CPU publication, and both TUI presentations.

### [x] UX-103: Complete cross-package audition and inspection

Priority: P1.
Depends on: ACT-002 through ACT-007.

Work:

- Expose ranked candidates, rejection reasons, manual anchors, frozen prefix,
  and selected provenance uniformly in CLI and TUI.

Acceptance:

- Tonal, SATB, serial, spectral, modal, and cyclic artifacts use the same
  composer-facing commands.

Completion:

- Exact search retains every hard-feasible candidate in deterministic local
  audition order without replacing the globally optimal selected path.
- `RealizationInspection` joins requests, ranked candidates, hard rejections,
  provenance-bearing manual anchors, the monotone frozen prefix, finalized
  selections, and immutable materialization plan identities.
- Any retained rank can be finalized into a complete provenance-bearing result
  and sent through the same registered materializer as the selected result.
- `neume inspect audition` and the TUI realization pane consume the same
  tradition-neutral carrier. The TUI resolves emitted audition identities
  without interrupting transport.
- Acceptance coverage exercises the identical CLI and TUI path for tonal,
  SATB, serial, spectral, modal, and cyclic package identities.

### [x] UX-104: Publish editor support

Priority: P2.
Depends on: UX-101.

Work:

- Connect the language server to the existing VS Code extension.
- Package and test the VSIX.
- Publish installation and upgrade instructions.

Completion:

- The extension bundles one language client with the native `neume-lsp`
  server for its editor platform. Diagnostics, completion, navigation,
  formatting, semantic tokens, and package help remain owned by the compiler
  and immutable application registry.
- Composer-facing commands restart the server, expose its output, and render
  registry-backed package help. Settings cover explicit development binaries,
  arguments, environment, and protocol tracing.
- Node tests cover runtime selection and permission repair. A locally packaged
  Darwin ARM VSIX was extracted and its embedded `neume-lsp 0.1.0` binary ran
  successfully.
- The editor README and book document target selection, packaged and source
  installation, feature verification, configuration, and coordinated
  prerelease upgrades.

## Epic REL: Distribution and release engineering

### [x] REL-001: Establish one license contract

Priority: P0.

Work:

- Use the workspace's declared MIT license unless the project owner explicitly
  chooses a different clean prerelease contract.
- Add the license file and make Rust, Python, VS Code, book, and README metadata
  agree.

Evidence:

- `LICENSE` contains the complete MIT license text.
- Rust workspace metadata, Python project metadata, VS Code metadata, the
  root README, and the book all declare MIT.
- Python and VS Code metadata explicitly identify the prerelease status.

### [x] REL-002: Make publishable crates package successfully

Priority: P1.

Work:

- Decide the public crate set.
- Add version requirements alongside workspace path dependencies.
- Make `cargo package` verification pass in dependency order.
- Keep private implementation crates explicitly `publish = false`.

Acceptance:

- A clean package-verification job passes for every public crate.
- No packaged manifest depends on an unpublished internal crate.

Completion:

- The public set is `neume-core`, `neume-cat`, `neume-hierarchy`,
  `neume-bus`, and `neume-package`; every other implementation crate is
  explicitly private.
- Public path dependencies carry registry versions, and the package verifier
  rebuilds every generated manifest in dependency order.
- Pull requests run the same clean package verification contract.

### [x] REL-003: Ship installable CLI and TUI binaries

Priority: P1.
Depends on: REL-002.

Work:

- Add release profiles and cross-platform binary archives.
- Provide checksums and installation instructions.
- Decide whether crates.io, release archives, or both are canonical.

Completion:

- The release archive workflow builds `neume` and `neume-tui` for Linux
  x86-64, macOS Intel, macOS Apple silicon, and Windows x86-64 using the
  checked-in release profile.
- Each archive contains both binaries, the license, the root README, and an
  adjacent SHA-256 checksum. Native targets run both `--version` smoke tests.
- GitHub Release archives are the canonical application distribution.
  Installation guidance covers target selection, checksum verification,
  extraction, `PATH`, and final smoke checks.

### [x] REL-004: Ship Python wheels

Priority: P2.

Work:

- Build and test abi3 wheels for supported platforms and Python versions.
- Run the Python test suite against installed wheels.
- Publish package metadata and generated API documentation.

Completion:

- The wheel workflow builds Python 3.10 stable-ABI artifacts for manylinux
  x86-64, macOS universal2, and Windows x86-64.
- Installed artifacts run the complete Python suite on both the minimum
  Python 3.10 runtime and Python 3.14, so source-tree imports cannot hide a
  packaging defect.
- Project URLs, test and documentation dependency groups, and generated
  `pdoc` HTML are published with the wheel workflow artifacts.

### [x] REL-005: Ship the VS Code extension

Priority: P2.
Depends on: UX-104.

Work:

- Build, smoke-test, and publish the VSIX through a release workflow.

Completion:

- Pull requests and tags build targeted VSIX files for Linux x86-64, macOS
  Intel, macOS Apple silicon, and Windows x86-64.
- Every matrix job builds the matching `neume-lsp`, verifies its release
  identity, runs the extension tests, packages the client and server, extracts
  the VSIX, and runs the packaged server's version probe.
- Tagged releases publish all four smoke-tested target packages to the VS Code
  Marketplace and attach them to the checksummed GitHub prerelease.

### [x] REL-006: Add release automation

Priority: P2.

Work:

- Add tag-driven changelog, artifact, checksum, wheel, VSIX, and documentation
  publication jobs.
- Test release construction without publishing on pull requests.

Completion:

- A single version-checked workflow constructs native archives, public Rust
  package archives, stable ABI wheels, an inspected VSIX, the Rust book, and
  installed Python API documentation on pull requests and release tags.
- Pull requests and manual runs have no publication jobs; matching tags
  publish a checksummed GitHub prerelease, PyPI wheels, the marketplace VSIX,
  and GitHub Pages documentation through protected environments.
- Generated notes cover commits since the prior tag, and the maintainer guide
  defines immutable prerelease tags, dry-run verification, and failure
  handling.

## Epic HARD: Verification and operational hardening

### [x] HARD-001: Add dependency and license policy checks

Priority: P1.

Work:

- Add `cargo audit` and `cargo deny` or equivalent maintained checks.
- Pin an explicit allowed-license and source policy.

Completion:

- CI runs `cargo audit` and `cargo deny` against an explicit license and
  source policy.
- The GPL-linked Ableton implementation was removed behind the existing Link
  provider boundary rather than whitelisted.
- quick-xml, PyO3, NumPy, Wasmtime, Ratatui, Crossterm, and the textarea
  implementation moved to maintained secure releases.
- Midly retains its standard parser while dropping the unused vulnerable
  parallel dependency graph.
- Both security and license policy checks pass without advisory suppressions.

### [x] HARD-002: Add fuzz targets

Priority: P2.

Work:

- Fuzz native and foreign parsers, mini-notation, strict Panproto decoders,
  project loading, MIDI/MusicXML import, and untrusted extension manifests.

Completion:

- An isolated `cargo-fuzz` workspace defines six focused targets for native
  and mini source, grammar-backed foreign source, MusicXML, SMF, Scala,
  strict structural Panproto values, project JSON, and extension manifests.
- Representative seed corpora exercise valid inputs alongside mutation of
  every untrusted boundary.
- Every fuzz binary compiles together under the workspace's Rust 1.94
  contract with `cargo check --manifest-path fuzz/Cargo.toml --bins`.

### [x] HARD-003: Add sanitizer and Miri coverage

Priority: P2.

Work:

- Run Miri over suitable safe-Rust kernels.
- Run address and undefined-behavior sanitizers over FFI and plugin-host smoke
  tests on supported platforms.

Completion:

- A pinned nightly hardening workflow interprets the core pattern kernel and
  finite serial algebra tests under Miri.
- Address Sanitizer instruments the Wasm extension suite and plugin-host
  boundary tests on Linux, with leak detection and immediate failure enabled.
- Contributor guidance keeps these nightly checks separate from the stable
  Rust 1.94 workspace contract. Miri supplies the undefined-behavior
  interpreter coverage for suitable Rust kernels.

### [x] HARD-004: Add coverage reporting

Priority: P3.

Work:

- Publish line and branch coverage without turning percentage into a substitute
  for behavioral acceptance tests.

Completion:

- A scheduled and pull-request workflow runs the workspace tests through
  pinned `cargo-llvm-cov` branch instrumentation on a pinned nightly.
- The job publishes machine-readable JSON, browsable HTML, and a text summary
  as a retained workflow artifact.
- No percentage threshold is used; contributor guidance explicitly keeps
  coverage subordinate to laws, round trips, examples, and musical acceptance.

### [x] HARD-005: Add performance and audio regression benchmarks

Priority: P1.

Work:

- Add statistically useful schedule latency, package resolution, realization,
  incremental edit, audio callback, and render-throughput benchmarks.
- Record allocation and capacity invariants separately from wall time.

Acceptance:

- CI compares stable benchmark classes or explicit thresholds.
- Real-time tests cover dropout telemetry and sustained mixed workloads.

Completion:

- A release-mode suite samples schedule, package-resolution, realization,
  incremental-edit, audio-callback, and render-throughput classes with five
  warm-ups, 31 measurements, and explicit 95th-percentile limits.
- A separate counting-allocator suite verifies exact package lookup, warmed
  synthesis, and 4,096 mixed scheduler and synth blocks without allocation or
  capacity growth, and proves bounded overload increments drop telemetry.
- Runtime telemetry survives 4,096 mixed callback publications and recoverable
  underruns with monotonic dropout counts, bounded finite CPU load, and no
  false fatal-stream state.
- The dedicated performance workflow runs the timing classes, deterministic
  invariants, retained foreign-edit benchmark, and sustained telemetry test on
  pull requests and a weekly schedule.

## Epic DOC: Documentation truth and release guidance

### [x] DOC-101: Rewrite the architecture chapter to current reality

Priority: P0.

Work:

- Replace the stale 34-crate count.
- Describe the actual structural realization boundary and remaining package
  activation work.
- Remove obsolete migration language when ACT completes.

Evidence:

- The architecture chapter describes the actual 43-crate control and runtime
  pipelines, frozen package registry, structural realization boundary,
  generic scheduler handoff, Panproto ownership, and application composition
  root.
- Its coverage table is tied to the executable 43-supported and
  27-unsupported cross-theory matrix rather than a claim of universal package
  activation.

### [x] DOC-102: Resolve license and status contradictions

Priority: P0.
Depends on: REL-001.

Work:

- Make the book, README, manifests, Python metadata, and extension metadata
  state the same license and release status.

Evidence:

- The executable documentation inventory verifies the MIT claim across all
  five metadata and documentation surfaces.
- The root README, book, crate READMEs, Python classifier, and VS Code preview
  flag agree that Neume is prerelease.

### [x] DOC-103: Add machine-checked documentation inventories

Priority: P1.

Work:

- Check crate counts, package matrix claims, license claims, commands, example
  paths, and current Panproto pin.
- Reject stale numeric architecture claims.

Evidence:

- `documentation_inventory` derives the crate count from workspace manifests,
  matrix totals from the checked-in acceptance artifact, and the Panproto pin
  from workspace dependencies.
- It verifies the MIT and prerelease contract, reader-facing `.neu` example
  paths, Cargo package names in documented commands, local README links, and
  stale numeric architecture claims.

### [x] DOC-104: Update tutorials after activation

Priority: P1.
Depends on: ACT-008, GEST-001 through GEST-004.

Work:

- Rewrite SATB, serial, spectral, modal, cyclic, Maqam, Javanese, and continuous
  gesture tutorials around the completed language surfaces.
- Keep all code executable and all listening artifacts opt-in.

Completion:

- The tutorial map names the public activation path and focused executable
  contract for SATB, serial, spectral, directional modal, cyclic, Maqam,
  Javanese, and continuous-pitch studies.
- The Diataxis sections now include a task guide for verifying activation, an
  exact seven-fixture and ten-surface reference, and an explanation of why
  activation is an end-to-end evidence claim.
- A documentation inventory derives fixture names, surface names, and the
  70-supported-cell claim from the executable matrix.
- `mdbook test`, `mdbook build`, all focused and remaining
  `neume-book-tests`, the cross-theory acceptance gate, and strict
  `neume-book-tests` clippy pass. Listening artifact writers remain ignored
  unless explicitly requested.

### [x] DOC-105: Add installation and release documentation

Priority: P2.
Depends on: REL-003 through REL-006.

Work:

- Document binary installation, Python wheels, VS Code installation, source
  builds, supported platforms, checksums, and prerelease upgrade expectations.

## Milestones

### C0: Truthful baseline

Includes: REL-001, DOC-101, DOC-102, DOC-103.

Exit gate: repository metadata and documentation agree about current scope,
license, crate inventory, Panproto pin, and unsupported surfaces.

### C1: Every bundled model crosses the application boundary

Includes: ACT-001 through ACT-008.

Exit gate: the cross-theory acceptance matrix is 70/70 without package-name
dispatch in universal crates.

### C2: Structural state survives persistence and editing

Includes: WIRE-001 through WIRE-004, FGN-001 through FGN-004.

Exit gate: elaborated programs, materialization plans, shared analytical
identity, and foreign complements survive their declared round trips.

### C3: Musical and interactive depth

Includes: GEST, UX-101 through UX-103, FGN-005, HARD-005.

Exit gate: continuous gestures, named tradition abstractions, language-server
support, live telemetry, and package-neutral inspection are usable in complete
compositions.

### C4: Installable prerelease

Includes: REL-002 through REL-006, UX-104, HARD-001 through HARD-004, DOC-104,
DOC-105.

Exit gate: a tagged prerelease can be built, tested, installed, verified, and
documented on supported platforms without relying on an unpublished workspace
checkout.
