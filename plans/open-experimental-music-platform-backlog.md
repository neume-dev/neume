# Backlog: Strengthening Neume as an open experimental music platform

Status: active.
Last revised: 2026-11-29.
Architecture:
[`open-experimental-music-platform-architecture.md`](./open-experimental-music-platform-architecture.md).

## How to read this backlog

This is a delta backlog over the repository as implemented. It is not a
greenfield feature list.

Every open item names the existing code or test it extends. An implementation
may change the proposed crate boundary after a dependency audit, but it may not
silently introduce a second scheduler, live-swap mechanism, mapping language,
project format, bridge registry, inspector model, or release pipeline.

After implementation, abstraction-conformance, and independent redundancy
audits, this backlog was organized into 41 deltas. Seven speculative, forced,
or duplicative items from the first draft were folded into their owning work
or deferred; the architecture's redundancy audit records the exact disposition.

Priorities:

- **P0** corrects the record or removes an architectural inversion;
- **P1** completes a primary live, extension, control, or portability workflow;
- **P2** broadens integrations or release evidence after the local path works.

An item is complete only when its acceptance evidence is checked in. Passing a
unit test is not a substitute for the real-tool or real-device evidence
explicitly required by an item.

## First publication scope

The first public prerelease covers Neume's native platform and its published
companion artifacts. REL-007 covers the installed clean-host matrix and the
review of known limitations. The supervised stage soak (OPS-001), maintainer
exercises (GOV-001), and accessibility review of shipped surfaces (ACC-001)
also remain required. REL-008 publishes the exact reviewed candidate after
independent approval.

Live 13 and the licensed Extensions SDK remain open under ABL-001, ABL-003,
and ABL-004. That work has its own acceptance path. The stage-soak topology
still exercises the separately licensed Link Audio provider where required by
OPS-001. [Release procedure](../RELEASING.md) · [Stage soak](../ops/stage-soak/README.md)

## Retained completed foundations

These are not backlog work. They are recorded to prevent contributors from
rebuilding capabilities that are already present.

### FND-001: Generalized semantic and package pipeline

- [x] Retain `neume-structure`, `neume-transform`, `neume-realize`, and
  `neume-package`.
- Evidence: public downstream-package fixture and the 70/70 cross-theory
  acceptance matrix.
- Consequence: no new tonal-first or genre-specific compiler path.

### FND-002: Package-aware application composition

- [x] Retain `neume_app::ApplicationCompositionRoot`, `assemble`, `schedule`,
  and `schedule_traced`, with the repository selection in `neume-standard`.
- Evidence: CLI/TUI use and package-aware composition tests.
- Consequence: APP-001 extracts ownership; it does not design another
  composition root.

### FND-003: Safe sparse live replacement

- [x] Retain `neume_live::swap::{ScheduleDelta, VoiceDelta, SwapPolicy}`,
  `LiveRuntime::apply_delta`, control-thread swap preparation, fixed pending
  capacity, and last-known-good behavior in `neume_tui::App::reparse`.
- Evidence: swap/overflow/crossfade tests and TUI reparse behavior.
- Consequence: live work calls this path rather than creating another
  transaction or hot-reload engine.

### FND-004: Real-time performance and telemetry

- [x] Retain the zero-allocation callback invariants, physical callback-period
  gate, scheduling/lookup/realization/edit p95 tests, offline throughput gate,
  runtime metrics, performance logs, replay command, and TUI CPU/dropout
  status.
- Evidence: `crates/neume-cli/tests/performance_regression.rs`,
  `performance_invariants.rs`, `neume-live::perf_log`, and the performance
  workflow.
- Consequence: new measurements extend these suites.

### FND-005: Typed routing, devices, MIDI, clocks, and OSC output

- [x] Retain `neume_bus::{TypedBus, PortKind}`, wiring schemas,
  `neume_devices::DeviceProfile`, DSL `surface`/`mapping`/`input`/`route`,
  MIDI I/O, MIDI clock and PLL, `PulseClock`, and bounded `OscSink`.
- Evidence: operad checks, device-profile tests, MIDI/clock tests, and runtime
  routing tests.
- Consequence: CTRL items project and adapt these models; they do not create a
  second control language.

### FND-006: Sound engine and plugin host

- [x] Retain subtractive, six-operator FM, mipmapped wavetable, sample
  playback, presets and drum models; groups, sends, effects, meters,
  recording, and clips; and CLAP/VST3 discovery, automation, MIDI, GUI,
  latency, VST3 preset support, readable/writable VST3 state streams, and
  processor-to-controller state synchronization.
- Evidence: golden WAVs, synth allocation tests, plugin integration tests, and
  cross-feature suites.
- Consequence: HOST items connect open engines rather than replacing the
  built-in instrument.

### FND-007: Three extension tiers

- [x] Retain `.neu` modules/macros/recipes/transforms/handlers,
  compile-time native `neume-package` crates, and the bounded, fuel-metered,
  no-ambient-authority `neume-ext` Wasm host.
- Evidence: external package fixture and `crates/neume-ext/tests/extension.rs`.
- Consequence: discovery may look unified, but the three trust and capability
  levels remain explicit.

### FND-008: Inspectors and bridge evidence

- [x] Retain CLI analysis/candidate/path/cost/provenance/audition inspection,
  TUI `StructureViewState` and realization editor, foreign editable views,
  LSP stdio JSON-RPC, deterministic replay/headless command application,
  history/olog tools, and the separate grammar/source/view/lens evidence in
  `neume_foreign::EvidenceManifest`.
- Evidence: CLI inspect tests, foreign optic evidence, and TUI view tests.
- Consequence: projection and execution-evidence work extracts or extends
  these models.

### FND-009: Multi-part interchange, offline rendering, and project persistence

- [x] Retain multi-voice MIDI, MPE, MusicXML, and Reaper export; the shared
  `render_offline_inner`/`MixDown` master-render path, progress and per-track
  statistics; persisted takes; and `neume_live::Project` mixer/send/effect/
  plugin-parameter/group/click/synth/meter state.
- Evidence: multi-voice export tests, offline/golden render tests, and project
  edge-case tests.
- Consequence: XCH items close specific portability gaps. They do not replace
  the project or export pipelines.

### FND-010: Release construction and onboarding

- [x] Retain native archive, wheel, VSIX, crate, documentation, checksum, and
  publication jobs; installed-artifact checks; the release policy; and the
  first-sound, microhouse, theory, tradition, and example documentation.
- Evidence: release workflows, `RELEASING.md`, and executable examples.
- Consequence: REL items exercise this pipeline on clean hosts and publish it.

### FND-011: Basic physical audio I/O

- [x] Retain CPAL input/output, default and name-matched output selection,
  output-device listing, state-preserving output swaps, f32/i16/u16
  adaptation, bounded input recording, whole-frame overflow accounting, and
  callback telemetry.
- Evidence: `neume-rt::audio_out`, `neume-rt::audio_in`,
  `LiveRuntime::switch_audio_device`, audio-input tests, and runtime telemetry
  tests.
- Consequence: AUDIO items add explicit configuration, multichannel routing,
  clock/latency evidence, and recovery. They do not replace CPAL or the proven
  callback.

## Redundancy guardrails for open work

| Items | Must extend | Must not introduce |
| --- | --- | --- |
| APP-001/002 | existing `ApplicationCompositionRoot` and traced scheduling | a second compiler, bundled-package list, or composition root |
| LIVE-001..004 | `App::reparse`, `ScheduleDelta`, `SwapPolicy`, `perf_log`, and replay | another hot-reload transaction or replay engine |
| EXT-001..003/XCH-003 | DSL imports, component manifests, external native-package fixture, WIT examples, `neume-ext` host, and existing `Project` snapshot | another Wasm sandbox, dynamic native ABI, extension registry, or overlapping project format |
| AUDIO-001..005 | CPAL streams, output listing/switching, input ring, and telemetry | another audio backend abstraction or callback engine |
| CTRL/PROJ | typed buses/mappings, existing UI read data, application handlers, and LSP JSON-RPC framing | another mapping language, protocol-only identities, a wire copy of `runtime::Command`, or separate command/query services |
| ABL-001..005 | application projections/use cases, `PulseClock`, typed buses, and the audited SDK | guessed endpoint names, a universal DAW model, or a transport chosen before the SDK audit |
| HOST-002/003 | existing OSC workers, mappings, endpoint projection, scheduled events, and lifecycle operations | a universal adapter/host trait or duplicated transport stack |
| XCH-001..003 | existing exporters, `render_offline_inner`/`MixDown`, and `Project` plus the EXT-001 specification/lock | a universal evidence registry, second renderer, repeated per-stem session renders, or another project-state schema |
| XCH-004 | existing VST3 state streams and preset restore | a second preset/state representation inside the plugin host |
| OPS/REL | current performance logs, replay artifacts, telemetry, and release workflow | a new telemetry service, release pipeline, or support-bundle product |

## Work sequence

The dependency order is:

1. TRUTH-001 and APP-001 establish an accurate generic composition kernel and
   standard application assembly.
2. APP-002, LIVE-001, EXT-001, and PROJ-001 build on that boundary.
3. AUDIO-001 can proceed beside application extraction; later audio work uses
   the endpoint namespace and existing runtime callback.
4. Automatic live changes, Wasm activation, local control, Ableton
   structural exchange, and packaging then proceed independently.
5. Open-engine and Link Audio integrations compose the endpoint projection,
   existing transport/runtime ports, and the factored local application
   boundary.
6. The clean-host matrix, supervised stage soak, governance exercises, and
   shipped-surface accessibility evidence gate the native prerelease. The
   Live 13 and Extensions SDK acceptance work continues under its own items.

## Record and application ownership

### TRUTH-001: Correct capability documentation

- [x] **Priority:** P0
- **Extends:** `crates/neume-cli/src/export.rs`, `crates/neume-output`, CLI
  reference, crate READMEs, architecture documents.
- **Covers:** D07, D10.
- **Work:** replace the stale one-voice export claim with target-specific
  behavior; audit other public “implemented/not implemented” tables against
  code and tests.
- **Acceptance:** docs state that MIDI, MPE, MusicXML, and Reaper support
  multiple voices and accurately scope LilyPond; a documentation check links
  every major capability claim to a command, public API, or test.
- **Evidence:** the CLI reference, file-format reference, render guide,
  microhouse performance tutorial, and `neume-output` README now state the
  target-specific behavior. `documentation_inventory` checks every major
  claim against its command, public writer, implementation path, and focused
  executable evidence.

### APP-001: Extract the generic kernel and standard application assembly

- [x] **Priority:** P0
- **Depends on:** TRUTH-001.
- **Extends:** `crates/neume-cli/src/composition.rs`,
  `ApplicationCompositionRoot`, CLI/TUI/LSP crate dependencies.
- **Covers:** D02, D06.
- **Work:** audit the dependency graph, move the existing root and application
  orchestration into the smallest reusable owner. Separate the already-generic
  `assemble`/`BundledPackage` mechanism from a standard application assembly
  that selects concrete packages and supplies package-to-realization adapters;
  both standard and custom assemblies construct the same root. Migrate
  repository callers and delete command-line ownership. Retain structure,
  realization, schedule, `Session`, `Project`, runtime commands, and
  projections in their current semantic/runtime owners. Do not add a
  compatibility facade for the unreleased path. Amend the older crate-boundary
  ADR's per-host composition wording to record this one-root hierarchy rather
  than leaving two normative architectures.
- **Acceptance:** CLI, TUI, LSP integration, and application-level tests use
  one owner; `neume-cli` contains only interface/command concerns; the 70/70
  matrix and traced scheduling tests remain green; the extracted crate has no
  dependency on concrete package crates, `neume-live`, `neume-rt`, CPAL,
  CLI/TUI/LSP, or protocol code and defines no duplicate domain records. The
  standard assembly alone selects concrete packages. `cargo tree` proves LSP
  and Python can consume the standard assembly without the live audio/plugin
  stack; the external fixture proves a custom assembly uses the same root.
- **Evidence:** `neume-app` owns the only `ApplicationCompositionRoot` and
  declares only `neume-dsl`, `neume-package`, and `thiserror`; the concrete
  six-package selection and realization adapters live in `neume-standard`.
  The old CLI module was deleted without a facade. Five generic root-law tests,
  six standard-package tests, the external custom-assembly fixture, 122 CLI
  library tests, the 70/70 matrix, 229 TUI tests, LSP tests, book tests,
  documentation inventory, strict Clippy, formatting, and dependency searches
  pass. The standard and LSP trees contain no live, runtime, CPAL, Wasmtime,
  CLI, or UI stack. `neume-dsl` still has its pre-existing transitive tonal and
  genre dependencies; APP-001 did not misrepresent that separate language
  boundary as application package selection.

### APP-002: Make Python package-aware

- [x] **Priority:** P1
- **Depends on:** APP-001.
- **Extends:** `crates/neume-py/src/schedule.rs`,
  `crates/neume-py/tests/test_pipeline.py`, the extracted composition kernel
  and standard application assembly.
- **Covers:** D02.
- **Work:** replace the direct parse/schedule bypass with the same frozen
  package snapshot and traced schedule path used by other clients.
- **Acceptance:** Python schedules one bundled non-tonal package fixture and
  returns the same event and provenance identities as the CLI; no second
  package assembly list exists in `neume-py`.
- **Evidence:** Python scheduling and `Program` rendering now use the single
  `neume-standard` traced composition path. The retained schedule exposes the
  frozen registry identity, revision, package identities, trace, event
  identities, and complete structural provenance. A serial-package fixture
  compares the entire traced schedule and identity projections with the same
  public path used by the CLI. Five Rust binding tests, seven Python pipeline
  tests with one optional dependency skip, the current CLI comparison suite,
  51 output tests, strict Clippy, formatting, and dependency searches pass.
  Python has no live, runtime, CPAL, Wasmtime, CLI, TUI, or LSP dependency.
  `neume-output` retains its existing MPE implementation behind a default-on
  feature so format-only consumers do not acquire the audio stack.

## Live workflow

### LIVE-001: Measure the complete edit-to-swap path

- [x] **Priority:** P0
- **Depends on:** APP-001.
- **Extends:** `neume_tui::App::reparse`,
  `neume_live::swap`, `performance_regression.rs`,
  `performance_invariants.rs`.
- **Covers:** D01, D09.
- **Work:** timestamp file/edit acceptance, parse, schedule, delta preparation,
  queue admission, and boundary commit; distinguish rejected-last-known-good,
  sparse, and full-reload paths.
- **Acceptance:** deterministic fixtures report p50/p95 and phase breakdowns;
  CI guards sparse edit latency without weakening existing callback and
  topology-stable Tidal gates.
- **Evidence:** one fixed-size `neume-live::LiveRevisionTiming` handle records
  real parse/import, schedule, preparation, bounded admission, rejection, and
  audio-boundary commit phases through the existing sparse and full-reload
  carriers. Deterministic summaries cover rejected-last-known-good, sparse,
  and full reloads. Release gates measured a 24-voice sparse edit at 275.042
  microseconds p95 and retained the existing 109.875 microsecond callback p95
  against its 5.333 millisecond deadline. Callback evidence recording
  allocates zero bytes. Focused runtime tests prove sparse and full commit at
  the actual callback boundary, while parse, schedule, capacity, and delivery
  rejection cannot record a commit.

### LIVE-002: Add opt-in automatic and watched-file reparsing

- [x] **Priority:** P1
- **Depends on:** LIVE-001.
- **Extends:** `neume-tui/src/app.rs`, `event.rs`, existing `App::reparse`,
  `ScheduleDelta`, and `SwapPolicy`.
- **Covers:** D01.
- **Work:** add debounced source edits and external file-watch events; coalesce
  superseded revisions before compilation; expose cut/boundary/crossfade
  policy in the normal workflow.
- **Acceptance:** rapid edits never queue stale revisions, invalid source
  keeps sounding with visible diagnostics, and accepted changes enter the
  existing sparse/full paths. Save, Alt-r, and `:parse` still work.
- **Evidence:** the TUI owns one monotonic source generation and one
  replace-on-newer pending trigger on its existing bounded tick. Opt-in buffer
  reparsing and content-based file watching enter the same `App::reparse`,
  `ScheduleDelta`, and `SwapPolicy` paths as manual work. A final due-time file
  read prevents a superseded disk generation from compiling. Modified-buffer
  conflicts and invalid sources retain last-known-good sound with visible
  diagnostics. Commands expose cut, explicit musical boundaries, crossfade,
  and the session default. All 242 TUI library tests, 52 focused command,
  save/open, and end-to-end tests, strict all-feature Clippy, formatting, and
  redundancy checks pass with no new service, thread, channel, crate, or
  dependency.

### LIVE-003: Define full-reload state transfer

- [x] **Priority:** P1
- **Depends on:** APP-001, LIVE-001.
- **Extends:** `neume_live::Project` apply/matching logic,
  `LiveRuntime::load_session_with_plugins`, TUI reparse orchestration.
- **Covers:** D01, D07.
- **Work:** prepare replacements off-thread; transfer safe mixer, send,
  effect, plugin-parameter, synth, scene, mapping, and transport state using
  existing stable identities; emit a structured preserved/reset/dropped
  report.
- **Acceptance:** a topology-changing fixture proves the documented state
  matrix, removal never leaks notes/resources, failure is atomic, and callback
  allocation/bounded-work invariants remain green.
- **Evidence:** full reloads use one prepared candidate and one correlated
  callback transaction. Stable identities transfer mixer, send, effect,
  plugin-parameter, synth, scene, mapping, transport, and UI state while the
  transfer report names every preserved, reset, and dropped field. Generation
  cuts prevent removed schedules from resurfacing. Activation, teardown, and
  restart failures roll back without publishing a partial world. The TUI
  keeps candidate program, schedule, session, track state, recordings, and UI
  projections private until the matching receipt commits. Runtime, scheduler,
  topology, rollback, TUI, strict Clippy, formatting, and prose checks pass.

### LIVE-004: Extend replay with live-revision evidence

- [x] **Priority:** P1
- **Depends on:** LIVE-002, LIVE-003.
- **Extends:** `neume-live/src/perf_log.rs`, `crates/neume-cli/src/replay.rs`,
  runtime telemetry.
- **Covers:** D01, D09.
- **Work:** extend the existing performance-log schema and `neume replay`
  command with revision IDs, update classification, queue/coalesce/drop,
  boundary commit, transfer report, and adapter lifecycle events. Retain the
  current command vocabulary and deterministic application path.
- **Acceptance:** a checked replay fixture reproduces accepted/rejected
  revisions and final sounding state; a one-hour automated edit soak has
  bounded memory and no unexplained silence or transport stop; no second log
  or replay engine exists.
- **Evidence:** the existing performance log now records stable revision
  identity, source digest, classification, bounded queue action, sparse or
  full commit state, state transfer, and adapter lifecycle. Callback paths
  publish fixed-size receipts while control-side harvesting owns retained
  semantic values. A 3,600-cycle deterministic soak drives the real sparse
  admission and callback boundary functions, proves bounded retained bytes,
  replays every revision, and finishes with sounding events and transport
  still playing. TUI reparses use one generation identity, actual SHA-256,
  parent correlation, and the same identity on every terminal path.

## Project extension environment

### EXT-001: Specify a local-first project specification and lock

- [x] **Priority:** P1
- **Depends on:** APP-001.
- **Extends:** DSL import resolver, `neume-ext/src/manifest.rs`,
  `neume_devices` profile loading, `neume_live::Project`.
- **Covers:** D03, D07.
- **Work:** describe module roots, references to existing Wasm component
  manifests, device/audio-profile roots, assets, adapter configuration, and
  the compile-time native package set. Lock resolved identities, content
  digests, ABI/capability versions, licenses, and declared permissions. Local
  paths must work offline. If metadata-only consumers currently require the
  Wasm engine to read `neume_ext::Manifest`, extract that existing manifest/ABI
  contract into a lightweight owner and make the host depend inward on it; do
  not copy its schema. Do not add mutable mixer/transport state already owned
  by `neume_live::Project` or widen the component manifest into a project
  descriptor. This is the single implementation of the generalized language
  ADR's promised “project manifest and lock data”; update that wording to the
  unambiguous project-specification/component-manifest terminology instead of
  adding a parallel document.
- **Acceptance:** schema/versioning is documented; lock generation is
  deterministic; changed/missing content fails with a precise diagnostic;
  native packages are honestly marked as application-build dependencies; a
  field-ownership test proves the specification, lock, component manifest,
  profiles, and project snapshot have non-overlapping authority; metadata-only
  LSP/project inspection does not instantiate or depend on the Wasm engine.
- **Evidence:** `neume-project` owns one strict local project specification and
  deterministic lock with canonical TOML hashing, content digests, precise
  field provenance, same-directory atomic replacement, and exact verification
  diagnostics. `neume-ext-contract` now owns the existing manifest schema and
  WIT ABI identity; `neume-ext` depends inward and the superseded manifest
  module is deleted with no facade. CLI and out-of-process LSP consumers share
  metadata-only inspection. Owner, lock, resolver, extension, CLI, LSP, fuzz,
  documentation inventory, and mdBook tests pass. Dependency searches prove
  the project and LSP metadata paths contain no Wasmtime, live, runtime, CPAL,
  or UI dependency. An executable five-owner boundary test prevents project
  specification, lock, component manifest, profile, and performance snapshot
  authority from overlapping.

### EXT-002: Activate existing Wasm extensions in the application

- [x] **Priority:** P1
- **Depends on:** EXT-001.
- **Extends:** `neume-ext::{host, manifest, abi}`, transform/generator
  registries, the generic composition root.
- **Covers:** D03.
- **Work:** load locked components, adapt their existing transforms and
  stateful generators into project registries, and surface fuel/resource/
  validation failures without weakening the sandbox. Inject the resulting
  registries into the generic composition root; do not make that root or
  metadata-only clients own the Wasm host.
- **Acceptance:** an out-of-workspace sample project activates a transform and
  generator; output is deterministic; malformed, over-fuel, over-memory, and
  undeclared components fail using existing host limits.
- **Evidence:** `neume-ext` verifies the exact project specification and lock,
  rejects unsafe and symbolic-link paths, rehashes component and manifest
  bytes, stages every host instance and exported name, and publishes frozen
  transform and generator registries only after complete validation. The
  generic `ApplicationCompositionRoot` accepts one caller-selected transform
  registry, while `neume-standard` alone selects the built-in default. An
  out-of-workspace fixture proves deterministic transform scheduling and
  stateful generation plus malformed, ambient-import, fuel, memory, missing,
  changed, undeclared, metadata-mismatch, and duplicate-name failures. The
  extension, application, standard, downstream-fixture, mdBook, strict
  Clippy, formatting, and dependency-direction checks pass.

### EXT-003: Turn existing extension examples into scaffolds and index them

- [x] **Priority:** P2
- **Depends on:** EXT-001, EXT-002.
- **Extends:** `.neu` module examples, external `neume-package` fixture,
  `neume-ext` WIT/README, LSP import indexing.
- **Covers:** D03.
- **Work:** package the existing `.neu` examples, downstream native-package
  fixture, and WIT guest examples as maintained scaffolds rather than writing
  parallel templates; index project module roots and locked extension
  metadata even when files are unopened.
- **Acceptance:** each scaffold builds/tests using public APIs only; editor
  definition/completion works across unopened project imports; docs contain a
  trust/capability decision table; activation/projection metadata identifies
  kind, origin, version, license, permissions, and trust without a parallel
  extension registry.
- **Evidence:** the maintained `.neu`, downstream native-package, and WIT
  guest examples are executable scaffolds tested through public APIs. A
  replaceable LSP-owned projection indexes exact locked directory and file
  module roots, applies the existing DSL resolver and export laws at every
  import boundary, and supplies completion and definition for unopened files.
  It projects locked Wasm and native requirements without claiming activation,
  clears on successful lockless inspection, and retains the last good index on
  candidate failure. Successful Wasm activation separately exposes immutable
  kind, origin, version, license, permissions, capabilities, and sandbox trust
  evidence while existing transform and generator registries retain executable
  lookup. DSL, LSP process, extension, package, scaffold, mdBook, strict
  Clippy, formatting, dependency, and prose checks pass.

## Physical audio interfaces

### AUDIO-001: Catalog devices and supported configurations

- [x] **Priority:** P0
- **Extends:** `neume-rt::audio_out::AudioSink`,
  `neume-rt::audio_in::AudioInput`, CLI/TUI device listing.
- **Covers:** D13.
- **Work:** enumerate input/output devices and supported configurations off the
  callback by generalizing the current output-name listing; report backend,
  stable identity when available, direction, channels, sample formats,
  sample-rate ranges, buffer ranges, default status, and availability.
  Preserve display-name matching only as an interactive convenience. Keep
  `neume-devices` as the pure owner of external-hardware profiles and
  capabilities; reconcile the older crate-boundary ADR's broader “device
  discovery/profiles” phrase with runtime-owned I/O discovery.
- **Acceptance:** CLI and shared JSON list the same deterministic catalog;
  duplicate display names remain distinguishable; unavailable or
  backend-unstable identity is marked rather than invented; audio code owns
  the descriptors and later endpoint discovery only references/projects them.
- **Evidence:** `neume-rt::audio_catalog` owns the serializable catalog and
  control-side CPAL enumeration. `neume play --list-devices` renders the same
  value as text or JSON. Synthetic tests cover deterministic ordering,
  duplicate names, identity qualification, directions, configuration ranges,
  and JSON round trips; current-host enumeration remains factual without
  claiming real-device acceptance.

### AUDIO-002: Persist and negotiate an explicit audio profile

- [x] **Priority:** P1
- **Depends on:** AUDIO-001, EXT-001.
- **Extends:** `RuntimeOptions`, project specification/lock,
  `AudioSink::open_on_device`, `AudioInput::open`.
- **Covers:** D13.
- **Work:** select backend/device identities, input/output configuration,
  desired sample rate, buffer size, sample format, channel roles, and fallback
  policy; separate requested and actually negotiated values.
- **Acceptance:** reopening a saved profile selects the same configuration or
  fails before transport with a field-specific diagnostic; no default
  device/rate/buffer/channel fallback occurs unless the profile explicitly
  allows and reports it; source intent, project/profile binding, invocation
  override, and negotiated fact resolve in one documented precedence pass
  with per-field provenance rather than becoming four mutable defaults.
- **Phase 1 evidence:** `neume-rt` owns one strict versioned profile, pure
  precedence and catalog negotiation, field-specific fallback evidence, fresh
  revalidation, paused CPAL preparation, and transactional duplex start.
  `neume-project` schema version 2 binds and locks one selected profile file
  without parsing audio semantics. Runtime, CLI, and TUI application wiring
  remained for the completion phase.
- **Completion evidence:** CLI and TUI application edges load explicit or
  lock-verified profile bytes, parse them through the runtime-owned schema,
  and pass semantic values into `neume-live`. Live startup enumerates once,
  resolves source constraints, invocation overrides, profile intent, and
  negotiated facts with per-field provenance, then prepares duplex streams
  paused before transactional start. Exact reopen revalidates the retained
  request and plan, rejects profile or hardware drift before transport, and
  never substitutes a display-name match. Source channel minima survive
  authorized fallback. Focused RT, project, live, CLI, TUI, documentation,
  strict Clippy, and dependency-direction checks pass. Physical hardware
  acceptance remains host-dependent and is not claimed by the synthetic
  catalog and stream tests.

### AUDIO-003: Map typed buses to multichannel hardware I/O

- [x] **Priority:** P1
- **Depends on:** AUDIO-002, CTRL-001.
- **Extends:** `neume_bus::{TypedBus, PortKind}`, `neume-live` routing,
  `audio_out::write_block`, audio-input recording paths.
- **Covers:** D04, D13.
- **Work:** route named tracks/groups/sends/master and named input roles to
  declared physical channels; replace the hard-coded “stereo to front pair,
  silence the rest” policy only when an explicit map is active.
- **Acceptance:** a virtual eight-in/eight-out fixture proves channel
  isolation, mono/stereo rules, silence for unmapped outputs, input polarity
  and ordering, and unchanged stereo-default behavior.
- **Evidence:** audio profile schema v2 binds physical roles to the existing
  `TypedBus` and `PortKind` identities. One control-side resolver joins those
  bindings to session-owned tracks, groups, sends, master, and named input
  capture routes. Startup, exact reopen, and atomic full reload retain the
  resolved maps; the callback performs bounded scalar copies only. Virtual
  eight-channel fixtures cover isolation, ordering, polarity, mono and stereo
  layouts, unmapped silence, named recording ranges, and the unbound stereo
  default.

### AUDIO-004: Model duplex clocks, latency, and drift

- [x] **Priority:** P1
- **Depends on:** AUDIO-002, AUDIO-003.
- **Extends:** CPAL stream setup, `Transport`, input frame clock, runtime
  metrics and performance logs.
- **Covers:** D09, D13.
- **Work:** distinguish one duplex device/clock from independent input and
  output clocks; add round-trip calibration, actual callback/buffer latency,
  drift measurement, and either bounded asynchronous resampling or explicit
  rejection of unsafe split-device configurations. The existing
  `ClipPlayer` Hermite resampler is fixed-asset playback, not a clock-domain
  converter; do not widen or copy it merely because both operations resample.
- **Acceptance:** loopback tests measure round-trip frames; a synthetic
  mismatched-clock test cannot overrun or underrun an unbounded buffer; UI/logs
  show clock mode, drift correction/rejection, and calibrated latency.
- **Evidence:** strict profile schema v3 requires every full-duplex profile to
  declare either one exact shared device clock or an independently bounded
  bridge. CPAL callback timestamps feed lock-free input and output latency
  meters. Independent inputs cross one fixed-capacity drift-correcting bridge
  into the authoritative output domain before named recording. Runtime
  snapshots, CLI status, and bounded performance evidence expose clock mode,
  correction, fill, drift, callback latency, backend latency, and an optional
  physical calibration result. Exact reopen prepares and starts replacement
  state transactionally, restores the prior bridge, recorder, active take,
  channel maps, and armed tracks on failure, and never blocks the replacement
  callback on the world lock. Full reload admits only same-width input maps.
  Synthetic loopback tests measure frames, and a ten-minute `+500 ppm`
  mismatch remains bounded without overrun or underrun. The runtime and live
  suites pass 434 and 407 tests respectively, with ten hardware tests ignored;
  strict Clippy, formatting, mdBook build/test, profile examples, diff checks,
  and prose checks pass. Physical calibration remains explicitly absent until
  a user routes and publishes a real hardware probe.

### AUDIO-005: Recover from device faults without silent rerouting

- [x] **Priority:** P1
- **Depends on:** AUDIO-002, LIVE-003.
- **Extends:** `LiveRuntime::switch_audio_device`, stream-failed latch,
  telemetry, full-reload/state-transfer reporting.
- **Covers:** D01, D09, D13.
- **Work:** detect disappearance/reappearance, classify recoverable faults,
  prepare reopen on the control side, define stop/resume and note-silencing
  policy, and require operator-approved fallback.
- **Acceptance:** simulated disconnect/reconnect preserves project/runtime
  state, never sends stale notes, reports any gap/config change, and does not
  redirect audio to a different device automatically.
- **Evidence:** one `AudioRecoveryCoordinator` owns incident state, the active
  plan, exact revalidation, approvals, and structured reports. The live runtime
  stops transport, silences synth, plugin, and external MIDI notes, discards
  stale commands and queued input, and reopens only the retained exact plan.
  Changed devices require an approval bound to the current incident and an
  identical processing shape. Every command and MIDI producer reserves one
  runtime-owned receipt sequence before fault inspection or queue contention.
  The replacement callback owns both cutoffs as its first action, so even a
  pre-cutoff producer that inserts after the first drain remains rejected.
  The command envelope is private to the existing bounded runtime queue and is
  not a public application protocol. The callback acknowledges its first
  filtered drain without blocking; control waits for a bounded 500 ms and
  rolls back on timeout. Failed attempts retain their observed discard counts
  for the eventual report. Reports prove transport tick and session revision
  continuity and explicitly bound both stale-work counts to observations made
  before report publication. A separate assembled test proves session and
  state epochs, transport, active recorder samples, armed tracks, pending
  launcher state, mixer state, and plugin parameter/cache identity across the
  recovery sequence. Deterministic delayed-insertion, acknowledgement,
  rollback, coordinator, assembled-state, strict Clippy, formatting, CLI/TUI
  projection, and book tests pass. No fallback selector or duplicate
  plan/report authority remains.

## Bidirectional control

### CTRL-001: Project an endpoint namespace from existing control models

- [x] **Priority:** P1
- **Depends on:** APP-001, PROJ-001, AUDIO-001.
- **Extends:** `neume_bus::{TypedBus, PortKind}`,
  `neume_devices::DeviceProfile`, DSL mappings/routes, plugin/synth
  parameters, runtime commands, `PulseClock`.
- **Covers:** D04, D06.
- **Work:** define stable endpoint paths and metadata as a pure adapter/read
  model over current identities, types, ranges, units, access modes, audio
  descriptors, and clock authority. Derive paths from owner identities; store
  no mutable parameter, transport, mapping, or device state in the namespace.
- **Acceptance:** one fixture projects transport, track, bus, synth, plugin,
  device, mapping, and adapter endpoints; writes lower to existing typed
  application/runtime operations; duplicate control state and endpoint-only
  identities are absent.
- **Evidence:** `neume-bus` owns the immutable endpoint path and descriptor
  algebra. `neume-live` projects borrowed transport, track, typed bus, synth,
  plugin, device, mapping, route, audio-catalog, and clock facts into that
  algebra and lowers validated transient writes through existing typed runtime
  methods. Plugin paths use existing parameter IDs, device role paths retain
  the complete existing role identity, and enumeration-scoped audio identities
  remain qualified. Eight focused tests, the full live suite, strict Clippy,
  formatting, and redundancy checks pass with no mutable endpoint state,
  mirrored command type, runtime handle, registry, closure, or endpoint-only
  identity.

### CTRL-002: Add bounded OSC input

- [x] **Priority:** P1
- **Depends on:** CTRL-001.
- **Extends:** `crates/neume-rt/src/osc_out.rs`, runtime command queues,
  endpoint namespace.
- **Covers:** D04.
- **Work:** receive messages/bundles on a worker, validate address/type/range,
  translate timetags through the existing clock/tempo authority, rate-limit
  sources, and enqueue fixed/bounded commands.
- **Acceptance:** loopback is default; unauthorized non-loopback binding is
  explicit; fuzz/overload tests show malformed or flooding input cannot block,
  allocate in, or grow work on the audio callback.
- **Evidence:** `neume-rt` extends the existing OSC worker module with exact-IP
  authorization, pre-decode source limits, bounded structural decode, a fixed
  source table, a fixed decoded queue, and monotonic overload counters.
  `neume-live` validates the current immutable endpoint projection, translates
  timetags through the existing `PulseClock`, retains future writes in a fixed
  store, and lowers them through typed nonblocking runtime methods. Fuzz and
  overload tests cover malformed, oversized, deep, wide, rate-limited, and
  queue-saturating input. An assembled loopback test proves immediate and
  future-bundle writes reach the existing physical audio callback.

### CTRL-003: Serve OSCQuery-compatible discovery

- [x] **Priority:** P1
- **Depends on:** CTRL-001, CTRL-002.
- **Extends:** endpoint namespace and runtime health projections.
- **Covers:** D04, D06.
- **Work:** expose current endpoint metadata and revision changes without
  inventing an OSC-only identity system.
- **Acceptance:** a stock OSCQuery client can discover and change a mapped
  parameter, transport command, and plugin control; removed endpoints become
  invalid predictably after a revision.
- **Evidence:** `neume-live` owns one protocol-neutral atomic
  `EndpointPublication` shared by OSC admission and OSCQuery discovery. The
  bounded HTTP edge serves canonical metadata and ETag revisions, advertises
  no unsupported value or subscription capability, defaults to loopback, and
  requires an exact client-IP allow list plus bearer authentication for
  non-loopback access. Optional DNS-SD uses `_oscjson._tcp` and shuts down
  explicitly. An assembled standards-compatible HTTP and UDP client discovers
  transport, mapped synth, and plugin endpoints, drives all three through the
  existing audio runtime, then proves a removed endpoint returns 404 and is
  rejected by OSC admission under the same replacement revision.

### CTRL-004: Expose one live-application command/query port

- [x] **Priority:** P1
- **Depends on:** PROJ-002, CTRL-001.
- **Extends:** existing CLI/TUI use-case handlers, `neume-lsp` JSON-RPC
  framing, extracted composition kernel, `LiveRuntime` operations,
  endpoint projection, and owner-backed inspection projections.
- **Covers:** D04, D06.
- **Work:** above the composition kernel and `neume-live`, extract one
  in-process port whose high-level commands load,
  compile/edit, play, map, and stop through existing application/runtime
  methods, and whose queries expose versioned snapshots, revision deltas,
  diagnostics, capabilities, and subscriptions. Protocol adapters add version
  negotiation, revision preconditions, backpressure, and local authentication.
  Reuse/factor LSP framing only where appropriate. Never serialize the
  control-thread-to-audio-thread `runtime::Command` enum as this public port.
- **Acceptance:** an independent client loads, plays, inspects, edits, maps,
  and stops a project; stale writes are rejected; a slow subscriber is
  bounded and reported; two revisions produce the same structure/candidate/
  provenance/health identities as CLI and TUI; the repository has one
  application command handler, one query/subscription boundary, one JSON-RPC
  framing implementation where used, and no unnecessary always-running daemon.
- **Evidence:** `neume-control` exposes one revision-checked in-process port
  over the existing composition root, live runtime, endpoint publication, and
  owner inspection projections. Its local authenticated JSON-RPC adapter adds
  negotiation and explicit subscription release without exposing callback
  commands or starting a daemon. `neume-jsonrpc` supplies one bounded
  Content-Length framing implementation shared with the LSP. Independent
  client tests cover load, play, inspect, edit, mapped writes, stop, stale
  rejection, identity parity, finite slow-subscriber drops, and capacity
  recovery after unsubscribe.

### CTRL-005: Make the Link provider path usable

- [x] **Priority:** P2
- **Depends on:** EXT-001.
- **Extends:** `crates/neume-rt/src/link.rs`, `PulseClock`, project adapter
  configuration, dependency/license policy.
- **Covers:** D04, D11.
- **Work:** document and automate a separately licensed provider build or
  installation path while keeping the default MIT distribution free of an
  incompatible dependency.
- **Acceptance:** a clean host can follow the workflow and pass a two-peer
  tempo/phase smoke test; the default artifact and SBOM remain license-clean.
- **Evidence:** `providers/ableton-link` is an independent
  GPL-2.0-or-later Cargo workspace that pins `rusty_link` 0.4.9 and implements
  the existing `LinkProvider` port with a provider-owned worker, a bounded
  nonblocking control queue, and a coherent lock-free snapshot. Its checked
  scripts and dedicated clean-host workflow build, test, lint, install, verify
  the license boundary, and launch two operating-system peers. Local
  acceptance observed one remote peer from each process, 137 BPM, a four-beat
  quantum, shared playing intent, and 0.000003 beats of phase error at a common
  Link host time. Root and provider metadata checks prove `rusty_link` is
  absent from the MIT graph and lockfile but present with its GPL license in
  the separate graph. The user guide cites Ableton's license, build contract,
  `abl_link` thread annotations, and official test plan, and states that Link
  Audio remains a separate capability.

## Ableton Live integration

### ABL-001: Audit and pin the Extensions SDK capability surface

- [ ] **Priority:** P0
- **Extends:** bridge evidence conventions, dependency/license policy,
  external-adapter capability reports.
- **Covers:** D08, D11, D14.
- **Work:** against a licensed installed Ableton Extensions SDK, record the
  exact Live/Suite/beta and SDK versions; invocation contexts; readable and
  writable track, scene, clip, note/MPE, tempo/meter/tuning, automation,
  device/parameter, audio-asset, selection, revision, undo, UI, filesystem,
  and network capabilities; and documented limits. Do not guess endpoint
  names or check restricted SDK material into the repository.
- **Acceptance:** a maintainer-reviewed matrix maps supported Neume operations
  to verified SDK calls and marks absent/unstable capabilities; licensing
  review identifies what Extension source, generated types, fixtures, and
  documentation may be distributed under Neume's open-source policy.
- **Historical blocker evidence, checked 2026-08-22.** The content-blind
  repository preflight recorded the only local Ableton application as Live 12
  Suite `12.4.0`, build `2026-04-24_d85a94ab5e`, on the stable or unknown
  channel. No compatible beta or Extensions SDK path was installed. Ableton's
  public landing page then required the Live `12.4.5` public beta. The
  recorded SDK toolchain baseline required Suite and Node `24.16.0` or
  later. The local Node was `24.10.0`. Public material established the
  one-shot context-menu workflow. A maintainer must obtain a matching
  access-gated SDK and compatible beta to audit exact calls, permissions,
  transactions, undo, limits, and redistribution terms. Restricted SDK
  material must remain outside the repository.
- **Latest local prerequisite record, 2026-11-29.** The detected installation
  was Live 12 Suite `12.4.2` on a stable or unknown channel, with Node
  `24.10.0` and no SDK directory supplied. The report remains blocked and
  records no call-level, licensing, or actual-Live round-trip acceptance.
  Live 13 acceptance under the SDK workflow remains open.
  [Content-blind report](../integrations/ableton-extensions/evidence/local-preflight-2026-11-29.json)
- **Repository preflight:**
  `scripts/ableton-extensions-preflight.py` emits bounded machine-readable
  prerequisite evidence, refuses to overwrite records, reads only Live bundle
  metadata, and checks only the SDK directory entry without enumerating or
  reading restricted contents. Its only success state is
  `ready_for_restricted_audit`; it always records `abl_001_complete: false`.
  Seven contract tests cover version comparisons, absence, beta enforcement,
  SDK symlink rejection, output immutability, and the narrow ready state.
  Public capability and licensing worksheets preserve unknown values without
  guessing call names. The current checked evidence remains blocked, so
  ABL-001 is still open.

### ABL-002: Define a Live-specific, transport-neutral Set boundary

- [x] **Priority:** P1
- **Depends on:** PROJ-001. ABL-001 gates any SDK adapter that constructs or
  applies this value, but does not gate the SDK-neutral boundary itself.
- **Extends:** canonical structure/schedule/provenance records and
  target-scoped requirement/loss conventions.
- **Covers:** D06, D07, D08, D14.
- **Work:** represent a bounded Live selection, including tracks, session/arrangement
  placement, clips, MIDI/MPE notes, tempo/meter/tuning, automation,
  devices/parameters, and asset references, as a capability-gated,
  SDK-decoupled Live DTO with stable source identities, a Set revision digest,
  and an explicit patch. It is not a universal DAW interchange format and is
  not a `neume_live::Project` variant.
- **Acceptance:** schema round trips preserve every supported fixture field;
  unsupported data produces a loss/requirement entry; stale-revision patches
  are rejected; the schema contains no Ableton SDK object handles, Neume UI
  formatting, JSON-RPC assumptions, generic DAW abstractions, or other
  handoff-specific fields.
- **Evidence:** `neume-ableton-set` owns a bounded Live-specific DTO with
  stable source identities, exact rational and fixed-point values, canonical
  ordering, a Set revision digest, a selected-scope digest, and explicit
  requirements and losses. `SetPatch` checks both revision preconditions and
  validates a complete cloned candidate before returning it, so stale or
  blocked proposals cannot partially mutate the source value. Strict parsing
  rejects unknown fields and enforces document, string, collection, and
  aggregate limits. Sixteen integration tests and two doctests cover complete
  fixture round trips, all twelve capability gates, deterministic digests,
  unsupported accounting, stale revisions, blocker previews, conflicts, and
  atomic validation. The DTO has no runtime, project, provider, SDK, UI,
  JSON-RPC, or transport dependency. Its fixtures explicitly use
  `UnknownUnverified` SDK support, so completing this transport-neutral
  boundary does not complete ABL-001 or assert that a current SDK can
  construct or apply it.

### ABL-003: Ship a thin open-source Ableton Extension

- [ ] **Priority:** P1
- **Depends on:** ABL-001, ABL-002.
- **Extends:** the live application port and Ableton Extensions SDK packaging;
  adds a separate TypeScript integration artifact.
- **Covers:** D10, D12, D14.
- **Work:** from Live's context menu, read only the selected supported scope,
  call local Neume operations through the handoff verified by ABL-001 (using
  CTRL-004 only if the SDK permits that transport), show analysis or a
  proposed transformation, preview losses/requirements, and apply a
  revision-checked patch as one user-approved undo step where the SDK permits.
- **Acceptance:** on the exact Live/Suite/beta/Extensions SDK build pinned by
  ABL-001, the Extension can analyze and transform a MIDI clip and arrange a
  multi-track selection; cancelling makes no change; a stale Set makes no
  partial change; it works
  without an AI model, account, or remote Neume service; after the discrete
  task completes it performs no background SDK polling or live processing.

### ABL-004: Prove Ableton semantic round trips

- [ ] **Priority:** P1
- **Depends on:** ABL-003.
- **Extends:** Ableton-integration corpora, provenance identity tests, and
  adapter-specific execution evidence; not the language `EvidenceManifest`.
- **Covers:** D07, D08, D14.
- **Work:** add actual-Live fixtures for scenes and arrangement, loop
  boundaries, overlapping notes, MPE dimensions, note probability, automation,
  tempo/meter changes, tuning, devices, parameters, and unsupported content.
- **Acceptance:** read-plan-apply-read tests preserve declared identities and
  supported values, quantify intended edits, and list every loss; no test
  treats a MIDI-file export as equivalent to an Extensions SDK round trip.

### ABL-005: Extend the optional Link provider with Link Audio

- [ ] **Priority:** P1
- **Depends on:** CTRL-001, CTRL-005, AUDIO-003, AUDIO-004.
- **Extends:** `neume-rt::link`, `PulseClock`, typed buses, adapter lifecycle
  and telemetry.
- **Covers:** D05, D09, D13, D14.
- **Work:** extend the same separately licensed provider artifact used for
  Link synchronization with an orthogonal `LinkAudio` capability. Discover
  persistent peer/channel IDs, publish selected Neume tracks/buses/master,
  subscribe to selected remote channels, and map buffers by captured Link
  beat time. Reuse the block/rate adaptation and drift primitives established
  by AUDIO-004 instead of implementing another resampler.
- **Acceptance:** localhost and two-host tests send and receive named channels
  with measured latency, jitter, dropout, resampling, and reconnect evidence;
  buffers and callbacks remain bounded; the MIT default build contains no
  incompatible provider code; Link and Link Audio share one provider
  identity, lifecycle, license manifest, and captured session state; an
  end-to-end example applies a structural edit
  while stopped, then performs through Link/Link Audio without polling the
  Extensions SDK, and capability output rejects sample-accurate Extension
  requests.
- **Repository preparation:** the existing separately licensed
  `providers/ableton-link` workspace now defines one orthogonal Link Audio
  provider contract with persistent peer, channel, and session identities,
  bounded incoming and outgoing audio queues, captured Link beat mappings,
  reconnect and dropout telemetry, explicit capability rejection, and a
  deterministic simulator. It reuses AUDIO-004's asynchronous bridge
  configuration rather than defining another rate-adaptation policy, and it
  keeps Link and Link Audio under one provider identity and license boundary.
  An audited provider-local fork of `rusty_link` 0.4.9 now safely exposes the
  official Link Audio surface on the same shared `AblLink` object plus direct
  persistent sink identity. Native publishing uses one preallocated buffer
  and exact captured session state. Native subscription uses exact IDs, a
  fixed packet pool, a bounded queue, and the existing telemetry. A real
  two-peer localhost smoke exchanged sixteen stereo buffers with measured
  latency and jitter and no dropouts or queue overflow. ABL-005 remains open
  for two physical hosts, sample-rate and block adaptation, network
  interruption and reconnect, independent-application interoperability, and
  the structural-edit example.

## Open live-engine integrations

### HOST-002: Ship a SuperCollider integration

- [ ] **Priority:** P1
- **Depends on:** EXT-001, CTRL-001, CTRL-002.
- **Extends:** OSC scheduling/output, SuperCollider foreign view, project
  adapter configuration.
- **Covers:** D05, D08.
- **Work:** ship readable support code and an adapter profile for lifecycle,
  node/synth mapping, controls, tuning/gestures, latency, and reconnect by
  composing the existing OSC workers, scheduled events, mappings, endpoint
  projection, and project configuration. Add no universal host trait.
- **Acceptance:** a documented example starts or attaches to a named supported
  SC version, plays a multi-voice composition, maps a live control, reports
  losses/latency, and recovers or fails visibly after server restart.
- **Repository evidence:** the checked SuperCollider `3.14.1` edge composes
  the existing live runtime, OSC event worker, OSC input, endpoint
  publication, OSCQuery server, and project lock. Readable support code owns
  explicit start and attach modes, three SynthDefs, fixed group and node
  identities, canonical controls, latency policy, restart behavior, and an
  explicit loss matrix. Seven focused tests verify the exact release pin,
  locked artifacts, score lowering, tuning, routes, owner-derived endpoints,
  discovery metadata, lifecycle policy, and real loopback OSC packets. The
  official macOS build also installed all three muted synths in start and
  attach mode. Audible performance, control changes, and restart acceptance
  remain open.

### HOST-003: Ship a vanilla Pure Data patch

- [x] **Priority:** P1
- **Depends on:** EXT-001, CTRL-001, CTRL-002, CTRL-003.
- **Extends:** OSC input/output and discovery namespace.
- **Covers:** D05, D08, D12.
- **Work:** provide a small editable vanilla Pd patch, with no proprietary
  externals, that discovers or loads a checked mapping and exposes transport,
  notes/events, and representative continuous controls.
- **Acceptance:** the patch runs on a named Pd version, is understandable as
  an ordinary patch, drives and is driven by Neume, survives restart, and
  exposes unsupported timing/tuning semantics instead of silently flattening
  them; it uses the same OSC/endpoint identities as HOST-002 without a second
  transport or adapter hierarchy.
- **Evidence:** the reference targets Pure Data vanilla `0.56-5` and records
  the exact upstream source commit used to build Pd and load the patch
  headlessly without object, connection, or parse diagnostics. The editable
  patch uses vanilla objects only. One closed mapping records fixed loopback
  ports, canonical endpoint paths, lifecycle behavior, and explicit pitch,
  timing, tuning, and live-value limitations. The executable edge composes
  the existing live runtime, OSC event output, OSC control input, endpoint
  publication, and OSCQuery server. Three deterministic integration tests
  check the mapping, owner projection, OSCQuery metadata, real outbound UDP
  shape, Pd graph, and artifact hashes. The existing assembled OSC input test
  covers the inbound UDP path into the physical live runtime when hardware is
  available. Focused tests, strict Clippy, score validation, book snippets,
  clean-break checks, two mdBook builds, formatting, and prose checks pass.

## Shared inspection

### PROJ-001: Extract owner-backed read projections

- [x] **Priority:** P1
- **Depends on:** APP-001.
- **Extends:** `crates/neume-cli/src/inspect.rs`,
  `neume-tui/src/structure_view.rs`, `realization_editor.rs`, runtime
  snapshots, history/olog query results.
- **Covers:** D06.
- **Work:** identify the existing semantic owners for structure, analyses,
  candidates, selected paths, costs, provenance, routing, and runtime health;
  reuse owner types directly where their serialization is suitable, and
  extract read DTOs only for data demonstrably duplicated or UI-shaped.
  Endpoint discovery remains CTRL-001's projection over these owner values.
- **Acceptance:** identity and ordering tests prove CLI and TUI projections
  describe the same frozen revision; projection code contains no parser,
  scheduler, or realization implementation, and no new catch-all read-model
  crate owns copies of semantic records.
- **Evidence:** `neume-structure` owns analysis inspection projections and
  `neume-realize` owns derivation, result, and frozen-revision projections.
  CLI and TUI witnesses share exact owner identities and ordering. A
  deliberately reversed two-position plan fixture projects positions in
  canonical order, matches CLI occurrence order and TUI retained state, and
  has field-for-field stable JSON. Projection modules contain only pure reads
  over immutable owner values. Focused structure, CLI, TUI, realization
  editor, and cross-interface acceptance tests plus strict Clippy pass.

### PROJ-002: Migrate CLI and TUI to the owner-backed projections

- [x] **Priority:** P1
- **Depends on:** PROJ-001.
- **Extends:** CLI inspect renderers, TUI `Snapshot`/`StructureViewState` and
  widgets.
- **Covers:** D06.
- **Work:** make the existing interfaces consume shared read models, retain
  their interface-specific formatting, and delete superseded UI-local
  semantic copies.
- **Acceptance:** existing inspect/TUI tests pass; stable JSON covers the same
  identities and evidence; a repository check finds only one owner for each
  migrated projection.
- **Evidence:** CLI and TUI consume owner-backed analysis,
  derivation, realization-result, ranked-candidate, manual-anchor, rejection,
  and frozen-revision values. Superseded TUI-local semantic copies and the
  fabrication path are deleted, and stable JSON plus repository redundancy
  checks pass for that migrated surface. TUI `Snapshot` now retains the
  owner-defined `neume_live::RuntimeSnapshot` directly, while its remaining
  transport grid, launch state, messages, and meter history are UI-owned.
  Optimistic transport intent is separate from owner telemetry and clears
  when a complete owner snapshot confirms it. Runtime-health widgets read the
  retained owner value, and ramp bars are derived from owner ticks at display
  time. Focused owner, command, widget, snapshot, structure, and realization
  tests plus the full TUI library suite and strict Clippy pass.

## Interchange and portability

### XCH-001: Finish target-specific score export truth

- [x] **Priority:** P1
- **Depends on:** TRUTH-001.
- **Extends:** `crates/neume-cli/src/export.rs`, `neume-output`,
  LilyPond bridge, existing multi-voice export tests.
- **Covers:** D07.
- **Work:** first inventory and reuse the existing
  `StructuralLossEvidence`, target audit enums, and exporter diagnostics.
  Adapt them behind the smallest shared score/export report envelope: target,
  support status, and stable ordering, without copying their authoritative
  entries. Then either implement multi-voice LilyPond or record a tested,
  scoped reason to keep it single-voice. New target details remain
  target-owned; do not reuse this envelope as bridge-execution,
  adapter-health, or project-resolution evidence.
- **Acceptance:** all exporters retain current multi-part behavior; unsupported
  constructs and voice limitations are machine-readable and visible in CLI
  output; no target silently drops a voice; at least the existing MIDI/MPE,
  MusicXML, Reaper, and LilyPond paths satisfy the common envelope laws while
  retaining target-owned evidence/details rather than copying them into an
  envelope-owned loss enum.
- **Evidence:** `neume-output::report` defines only the common target, status,
  voice-accounting, ordering, and target-diagnostic reference laws. Each
  writer owns its diagnostic codes. CLI JSON reports cover all five targets,
  multi-voice artifact tests prove MIDI, MPE, MusicXML, and Reaper retain all
  requested note content, and LilyPond reports its one-voice limit before a
  clean rejection with no partial file.

### XCH-002: Render stems from one frozen session

- [x] **Priority:** P1
- **Depends on:** APP-001.
- **Extends:** `render_offline_inner`, `render_offline_with_stats`,
  `MixDown`'s existing track work buffers, group/send buses, and master output;
  CLI play/export preparation.
- **Covers:** D07.
- **Work:** add optional offline-only taps at the correct track, group, send,
  and master points in the existing `MixDown` traversal, and collect them
  through `render_offline_inner` using one schedule/session snapshot and one
  timing origin. Reuse the same plugin activation, transport advancement,
  `audio_tick`, routing, effects, and limiter semantics; do not introduce a
  stem scheduler/renderer or re-render the session once per stem.
- **Acceptance:** stems align sample-for-sample at their origin, identify
  pre/post-fader and effect semantics, carry a manifest, and recombine within
  documented nonlinear-effect limits; an instrumented test proves one
  transport advance and one mixer traversal per block regardless of selected
  stem count, while master output remains byte-identical when taps are off.
- **Evidence:** typed track, group, send, and master taps copy buffers already
  produced by the single `MixDown` traversal. The shared offline driver still
  advances one transport and calls one `audio_tick` per block. Canonical
  manifests record timing, exact stages, contribution order, and nonlinear
  boundaries. Runtime tests prove legacy master identity, sample alignment,
  all mixer stages, one traversal per block, contribution recombination, and
  invalid-request rejection. CLI tests prove aligned WAV and manifest output.

### XCH-003: Pack and verify a portable project archive

- [x] **Priority:** P1
- **Depends on:** EXT-001, XCH-002.
- **Extends:** `neume_live::Project`, CLI save/load project, takes/assets,
  project lock.
- **Covers:** D03, D07.
- **Work:** make the archive a packaging envelope over the EXT-001 project
  specification/lock and the existing `neume_live::Project` snapshot; include
  source, distributable modules/Wasm, referenced profiles, adapter files,
  assets, optional stems, checksums, and external plugin/device requirements.
  Never define a fourth project-state schema or bundle proprietary plugins.
- **Acceptance:** pack/unpack rejects traversal and digest mismatch; a moved
  archive renders identically on a clean compatible host; missing external
  requirements are reported before playback; unpacking recovers byte-equivalent
  specification, lock, and project-snapshot documents rather than translated
  copies.
- **Evidence:** `neume-bundle` is a bounded streaming envelope over the exact
  specification, lock, live snapshot, source, locked content, takes, and
  optional stems. It derives native requirements from the verified lock and
  records explicit plugin/device requirements without copying binaries.
  Canonical paths, hard resource ceilings, repeated digest checks, staged owner
  verification, and one final rename protect publication. Tests prove
  byte-identical deterministic packs, traversal and symlink rejection, digest
  failure, missing requirements before staging, exact owner bytes, empty
  directories, and exact nonzero offline-render sample equality after moving
  the archive outside its authoring workspace.

### XCH-004: Expose existing plugin state paths to project persistence

- [x] **Priority:** P2
- **Depends on:** XCH-003.
- **Extends:** the VST3 readable/writable `IBStream` implementation,
  processor-to-controller state sync and preset restore; CLAP host;
  `neume_live::Project` plugin parameter overrides.
- **Covers:** D07.
- **Work:** expose the existing VST3 `IComponent::getState` capture machinery
  through a bounded project save/restore API instead of adding another state
  stream; host CLAP's state extension only when advertised; close or document
  named-preset limitations; version blobs against plugin identity.
- **Acceptance:** cooperative test plugins round-trip parameters and opaque
  state; changed/missing/incompatible plugins fail visibly; untrusted state
  has size limits and is never interpreted by Neume.
- **Evidence:** one `PluginHost` state API now delegates to the advertised CLAP
  state extension or the existing VST3 component and controller streams.
  Project schema version 1 records opaque bytes with exact format, native
  identity, authored fingerprint, and SHA-256 digest. Capture and restore
  resolve hosts by stable track name, retain the required VST3 restore order,
  and refresh parameter snapshots without interpreting payload bytes. A
  16 MiB per-plugin ceiling and 64 MiB project-file ceiling reject untrusted
  input before host delivery or unbounded JSON allocation. Six cooperative
  state tests cover parameters, opaque bytes, reordered tracks, exact device
  rechecks, missing or changed plugins, identity mismatches, and both size
  limits. Full live, runtime, TUI, book, mdBook, check, formatting, and focused
  strict Clippy validation pass.

## Bridge execution evidence

### BRIDGE-001: Extend `EvidenceManifest` with executable claims

- [x] **Priority:** P1
- **Depends on:** TRUTH-001.
- **Extends:** `crates/neume-foreign/src/evidence.rs`,
  `BridgeCapabilities`, `EvidenceManifest`, bridge registry.
- **Covers:** D08.
- **Work:** add separate downstream-parse and downstream-execute evidence with
  target/version/runner metadata. Preserve grammar, exact-source,
  semantic-view, lens, complement, and loss fields. Do not turn this
  language-bridge manifest into a registry for live-adapter lifecycle or
  health.
- **Acceptance:** schema migration tests cover every registered bridge;
  absence of a runner cannot be mistaken for execution support; current optic
  evidence remains unchanged.
- **Evidence:** evidence revision 7 gives every bridge distinct downstream
  parse and execute claims. Unsupported, not-run, rejected, and verified
  states are disjoint; attempted results require validated target, runner,
  version, invocation profile, corpus, artifact, and SHA-256 evidence.
  Revision 6 and 7 fixtures cover every registered language, while all current
  built-ins honestly remain not run.

### BRIDGE-002: Run real downstream tools

- [ ] **Priority:** P2
- **Depends on:** BRIDGE-001, XCH-001.
- **Extends:** foreign corpora and bridge CI.
- **Covers:** D08, D09.
- **Work:** add pinned runners for the declared Tidal, SuperCollider, Csound,
  and LilyPond executable profiles. Keep optional tools out of the audio
  callback and normal library builds.
- **Acceptance:** CI or a documented scheduled workflow records exact tool
  versions, accepts representative output, rejects known-invalid fixtures,
  and publishes evidence without upgrading a view-only bridge claim; the
  Csound runner renders a golden example whose duration, pitch/tuning,
  controls, losses, failures, and exact executable version are checked.
- **Repository evidence:** one optional monthly and manually dispatched
  workflow owns exact profiles for Tidal `1.10.1` with GHC `9.8.2`,
  SuperCollider `3.14.1`, Ubuntu Csound
  `1:6.18.1+dfsg-1ubuntu4`, and LilyPond `2.24.4`. The runners regenerate
  representative sources through the semantic score and pattern routes,
  reject checked invalid fixtures, probe exact executable versions, and
  publish supplemental artifacts without changing the revision 7 built-in
  evidence claims. The Csound contract checks duration, pitch and tuning,
  amplitude controls, loss classes, failure behavior, and the rendered WAV.
  Static validation, four Python tests, five Rust contract tests, strict
  Clippy, installer syntax, YAML parsing, fixture drift, and cleanup checks
  pass. None of the four external tools is installed locally, so the checked
  local result remains honestly `not_run` and this item remains open until a
  scheduled or manual external run publishes successful evidence.

### BRIDGE-003: Replace the narrow program hub with semantic translation routes

- [x] **Priority:** P0
- **Depends on:** TRUTH-001, BRIDGE-001.
- **Extends:** Panproto grammar optics, `neume-core` compositions and annotated
  events, typed buses, tonal values, transformation terms, parameter
  automation, tuning owners, current language views, and structural
  MusicXML/SMF/SCL lenses.
- **Covers:** D07, D08.
- **Work:** replace the tempo plus raw voice-body `ProgramView` hub with a
  family of capability-indexed partial semantic lenses. Each route uses the
  existing semantic owner for its focus: performed/annotated scores in
  `neume-core`, routing in `neume-bus`, tonal spelling and harmony in
  `neume-tonal`, automation in `neume-effect`, transformations in
  `neume-transform`, and tuning in the existing tuning owners. `neume-foreign`
  owns only language codecs, source and target complements, route selection,
  target profiles, fidelity plans, and Panproto composition. A carrier that
  is inert in the target is retained complement, never native semantics.
  Default translation rejects loss; an explicit lossy policy reports every
  discarded field. Add score routes for Lilypond, ABC, MusicXML, SMF, Csound,
  SuperCollider, Neume, and the genuinely finite score subset of Tidal; add
  separate pattern/transform routes for Neume, Tidal, and SuperCollider; keep
  SCL on a tuning route only. Remove the old `ProgramView`, `VoiceView`,
  `parse_view`, `emit_view`, and `translate` hub after route parity. Do not
  preserve a compatibility facade in this prerelease workspace.
- **Acceptance:** cross-language corpora cover arbitrary supported timing,
  multiple bars and voices, chords, rests and silent extent, unequal
  durations, meter and tempo, velocity/channel where native, pitch spelling,
  selected articulations and bends, transformations, controls, routing, and
  tuning according to each route. Every field is classified as native,
  normalized, retained, rejected, or explicitly lossy. GetPut, PutGet,
  PutPut, constructor projection, cross-target commutation, temporal
  exactness, complement separation, no-silent-loss, deterministic emission,
  identity stability, and route-composition laws pass for at least two
  concrete witnesses per shared abstraction. Native edits propagate in both
  directions. CLI and TUI expose only valid routes for the current document,
  binary MusicXML/SMF I/O is supported, Tidal Mini remains pattern-only, and a
  repository search finds no second parser, pretty-printer, target schema,
  program hub, or compatibility adapter. Downstream grammar parse and actual
  execution remain separately evidenced under BRIDGE-001/002.
- **Phase 1 evidence:** the first score route now performs native LilyPond and
  ABC translation through Panproto syntax optics over
  `Composition<AnnotatedMidiEvent>`. It supports LilyPond parallel voices and
  the genuine single-voice ABC subset, exact rational timing on the shared
  grid, structural bars, chords, rests, silent extent, meter, tempo, native
  titles and voice identities where available, selected articulations, and
  explicit complements for routing, channels, metadata, and per-language
  layout. Nineteen route-law tests prove native-edit propagation, deterministic
  construction, complement composition, normalization disclosure, and honest
  rejection of unsupported ABC keys, accidental carry, repeated works,
  polyphony, residual timing, and bar-crossing ties. At this phase boundary,
  the old program hub stayed temporarily until the remaining route families
  reached parity.
- **Phase 2 and 3 evidence:** the score family now also has structural
  MusicXML, Standard MIDI File, bounded native Neume, canonical executable
  Csound, and finite executable SuperCollider codecs over the same annotated
  composition owner. One capability-indexed registry selects only actual
  score routes. MusicXML and SMF preserve their distinct text and binary
  carriers. Engine codecs validate exact executable topology rather than
  accepting arbitrary orchestra, synth graph, or infinite pattern source.
  The Neume codec admits only a constructible literal score subset and keeps
  raw percussion channel 9. Native fields, retained complements,
  normalization, loss, and rejection remain explicit. Route-law and
  cross-target tests cover all new codecs. Tidal Mini, full Tidal, and SCL are
  intentionally absent from the score registry because their semantic owners
  require separate pattern, transform, or tuning routes. At this phase
  boundary, the old program hub and its CLI/TUI consumers still remained.
- **Completion evidence:** commit `ce30f50` replaces the temporary hub with an
  authoritative seven-capability route registry for score, pattern,
  transform, tuning, harmony, routing, and automation. The new families reuse
  `Composition<AnnotatedMidiEvent>`, `Pattern`, `TransformTerm`,
  `TuningTable`, `TonalChord`, `TypedBus`, and `ParamAutomation` as their
  semantic owners. Route-specific complements retain native carriers and
  target structure without duplicating focus values. Explicit ambiguity,
  binary SMF, text MusicXML, loss policy, spelling-aware harmony, typed
  routing, and typed automation are exposed through the CLI and TUI. Raw
  cross-language routing and automation reject absent identity mappings;
  Neume-to-MusicXML harmony rejects absent voice, entity, onset, and division
  slots. Evidence revision 8 validates the exact seven-route set while
  downstream parse and execution remain independent. The old `ProgramView`,
  `VoiceView`, `parse_view`, `emit_view`, and shared `translate` hub are
  deleted with no compatibility facade. Full foreign, CLI, and TUI suites,
  strict Clippy for all three crates, formatting, mdBook build/test,
  downstream static validation, diff checks, prohibited-dash scans, and
  stale-hub searches pass.

## Operational and release evidence

### OPS-001: Run a real hardware/plugin/network stage soak

- [ ] **Priority:** P2
- **Depends on:** LIVE-004, AUDIO-005, CTRL-003, ABL-005, HOST-002,
  HOST-003.
- **Extends:** performance logs, replay, runtime telemetry, plugin/device
  discovery, MIDI clock, OSC/adapter/Link Audio health.
- **Covers:** D09, D10, D13, D14.
- **Work:** define a reproducible matrix including a multichannel audio
  interface, MIDI controller/clock, at least one CLAP and VST3 plugin, OSC
  control, Ableton Link Audio, one open engine, edits, reconnects, and project
  save/reload.
- **Acceptance:** an eight-hour run has bounded memory/queues and no
  unexplained transport stop, silence, fallback, or dropped update; artifacts
  include versions, topology, existing logs/replay data, and disposition of
  every anomaly. Published artifacts are reviewed/redacted and contain no
  source, audio, credentials, or absolute user paths; no telemetry is sent.
- **Repository preparation:** `.github/workflows/stage-soak.yml` and
  `ops/stage-soak/` define one manual, bounded evidence harness over a
  contiguous 28,800-second run. The exact nine-phase matrix names the required
  audio, MIDI, plugin, OSC, Link Audio, open-engine, editing, reconnect, and
  save/reload topology. Collection reuses thirteen existing evidence owners,
  verifies resource and anomaly dispositions, hashes the result, and applies
  a fail-closed local redactor with no network or telemetry path. Twelve
  adversarial Python tests pass. The checked record says the run has not been
  performed. A real supervised hardware run, including native ABL-005 and
  HOST-002 evidence, is still required, so OPS-001 remains open.

### REL-007: Rehearse exact release artifacts on clean hosts

- [ ] **Priority:** P1
- **Depends on:** APP-002, EXT-002, AUDIO-003, XCH-003.
- **Extends:** `.github/workflows/release.yml`, `RELEASING.md`, install guide,
  installed-artifact tests.
- **Covers:** D10.
- **Work:** build a release candidate through the existing workflow and test
  native archive, wheel, VSIX, crates, documentation, checksums, first sound,
  TUI, rendering, sandboxed Wasm activation, audio profiles, and the pinned
  Csound path on the matrix's designated hosts.
- **Acceptance:** review the installed rehearsal for Linux x86-64, macOS
  Intel, macOS Apple silicon, and Windows x86-64. Bind each report to the
  candidate version, full commit, and checksum manifest. Record the shipped
  surfaces and their known limitations. Use installed paths in every
  instruction and assign an owner to each unresolved failure.
- **Repository evidence:** the existing construction workflow now creates one
  exact candidate checksum manifest, then gates publication on a four-host
  rehearsal over downloaded artifacts. Each host extracts the native archive
  to a temporary installation prefix, installs the exact wheel in a virtual
  environment, unpacks and probes the VSIX server, parses a first-sound
  source, probes the TUI, renders and validates nonzero audio, resolves an
  installed audio profile through an exact project lock, and activates the
  installed Wasm component through the existing extension host. Linux also
  rebuilds all public crate archives, opens the documentation bundle offline,
  and translates and executes the installed score through exact Ubuntu Csound
  `1:6.18.1+dfsg-1ubuntu4`. Native archives carry a checksummed, licensed
  rehearsal bundle and no test falls back to a checkout. Eight CLI tests,
  five release contracts, strict CLI Clippy, a local installed-bundle smoke,
  YAML parsing, mdBook build, formatting, Python syntax, diff checks, and
  prose checks pass. The local smoke covered locking, audio-profile
  resolution, Wasm activation, nonzero stereo rendering, and Csound source
  generation. The exact Ubuntu Csound runner remains part of the Linux
  rehearsal. The native matrix still needs the four reports and a documented
  review for the exact candidate. Live 13 and SDK acceptance stays open under
  ABL-001, ABL-003, and ABL-004.
- **Publication gate evidence:** the tag workflow prepares an exact candidate
  from its four unsigned clean-host reports, full commit, checksum manifest,
  and reviewed REL-007, OPS-001, GOV-001, and ACC-001 records. The protected
  release-acceptance environment requires an independent human approval.
  All publishers consume the resulting authorization for that candidate.
  Missing, stale, duplicate, malformed, placeholder, unknown, or changed
  evidence fails the gate. The checked external records remain `not_ready`,
  so artifact construction can proceed while REL-007 and REL-008 stay open.

### REL-008: Publish the first public alpha

- [ ] **Priority:** P2
- **Depends on:** REL-007, OPS-001, GOV-001, ACC-001.
- **Extends:** existing tag/publication workflow and release notes.
- **Covers:** D10, D11, D12.
- **Work:** publish the first native prerelease from the exact approved
  candidate. Include the rehearsed artifacts, known limitations, compatibility
  matrix, security and contact paths, and feedback route.
- **Acceptance:** the native matrix and limitations have a reviewed REL-007
  record, and OPS-001, GOV-001, and ACC-001 evidence is accepted. An independent
  maintainer approves the exact candidate for that run. Published tag contents
  match the rehearsed checksums, and installation docs work for an external
  tester. Release notes record the separate Live 13 and SDK acceptance status.

## Open-source project quality

### GOV-001: Add conduct, security, and governance policies

- [ ] **Priority:** P1
- **Extends:** `CONTRIBUTING.md`, `DEPENDENCY_POLICY.md`, `RELEASING.md`.
- **Covers:** D11.
- **Work:** add Code of Conduct and enforcement contacts, private
  vulnerability reporting/support windows, maintainer/reviewer roles,
  decision/appeal process, release authority, and succession rules.
- **Acceptance:** links appear in contributor and release entry points;
  contacts are monitored; a tabletop security report and governance decision
  exercise follow the documented path.
- **Repository evidence:** `CODE_OF_CONDUCT.md`, `SECURITY.md`,
  `GOVERNANCE.md`, and `SUPPORT.md` define the private routes, response
  targets, roles, decisions, appeals, release authority, succession, support
  boundaries, and pending exercise checklists. Contributor, root, and release
  entry points link them. Completion remains blocked until maintainers verify
  monitoring and perform both dated tabletop exercises.

### GOV-002: Define package and cultural-model review

- [x] **Priority:** P2
- **Depends on:** GOV-001.
- **Extends:** `neume-package` source/modeling-limit metadata, downstream
  package fixture, contributor review process.
- **Covers:** D11.
- **Work:** require provenance, scope/modeling limits, terminology,
  attribution/consultation notes when appropriate, license, fixtures, and
  maintainer responsibility for bundled traditions/packages.
- **Acceptance:** every bundled package has a review record; the process
  permits correction or removal without presenting any package as a complete
  authority over a living tradition.
- **Evidence:** `PackageContract` owns one deterministic review projection
  covering provenance, modeling limits, scope, terminology, consultation
  status, license, fixtures, maintainer responsibility, and correction or
  removal paths. Every bundled package selected by the standard application
  has a complete review record, and standard assembly rejects incomplete
  review metadata. Records make no consultation claim where none is
  represented. The contributor policy, package and standard tests, external
  package fixture, strict Clippy, and prose checks pass.

### ACC-001: Audit accessibility across shipped interfaces

- [ ] **Priority:** P1
- **Depends on:** PROJ-002, REL-007.
- **Extends:** TUI keymap/widgets/status, CLI JSON/text, VS Code/LSP,
  and documentation for the shipped native platform.
- **Covers:** D12.
- **Work:** test keyboard-only operation, color independence, focus and
  status/diagnostic announcement, reduced-motion/flashing concerns, terminal
  compatibility, screen-reader access where applicable, and non-audio
  equivalents for critical state.
- **Acceptance:** publish findings and severity-ranked fixes; P0/P1 barriers
  to install, edit, inspect errors, play/stop, and save are fixed or block the
  alpha; no release claim exceeds tested evidence.
- **Repository preparation:** the CLI provides text or JSON Lines diagnostics
  and exact machine-readable checking; the LSP includes remediation help; the
  VS Code extension exposes static textual status and a describe-status
  command; and the TUI exposes explicit playing/stopped state plus a
  reduced-motion mode that lowers rendering frequency without slowing the
  control loop. CLI and TUI audio recovery status is nonvisual and does not
  silently hide a stopped device fault. Runtime startup, callback, plugin GUI,
  and native window outcomes now remain typed and bounded in their semantic
  owners, while the CLI is the sole text or JSON Lines formatter. JSON mode
  crosses the GUI worker thread without reverting to text. Every destructive
  diagnostic drain record is projected, queue overflow and coalescing remain
  explicit, and recovery probes and reports retain structured exact identities
  and before-report evidence horizons. CPAL and plugin callbacks perform no
  diagnostic formatting or I/O. The book contains a reference audit, record
  inventory, and a nonvisual workflow how-to. Automated CLI, LSP, TUI,
  extension, book, formatting, and strict Clippy checks pass. Actual
  screen-reader, clean-host, physical-terminal, reduced-motion, and non-audio
  perception evidence for the shipped surfaces remains external. ACC-001
  stays open. Evaluate the future Extensions SDK artifact as part of its
  own acceptance.

## Milestones

### M0: Repository truth

Complete: TRUTH-001, APP-001, LIVE-001, AUDIO-001.

Externally blocked: ABL-001. Repository preflight records the exact missing
Live beta, SDK, Node baseline, and licensed audit rather than treating absence
as acceptance.

Exit evidence: public documentation matches tests, the generic composition
kernel and standard application assembly no longer belong to the CLI layer,
complete edit-to-swap timing is measured,
audio-device capabilities are factual, and the exact licensed Ableton SDK
surface is recorded rather than guessed.

### M1: Complete local instrument

Complete: APP-002, LIVE-002 through LIVE-004, EXT-001 through EXT-003,
PROJ-001/002, CTRL-001, AUDIO-002 through AUDIO-005, XCH-001 through XCH-003.

Exit evidence: automatic safe edits, stateful full reload, project-local Wasm,
shared inspection, explicit multichannel audio profiles, measured duplex
behavior, fault recovery, stems, and a movable verified archive work without a
network service.

### M2: Open ecosystem

Repository complete: CTRL-002 through CTRL-005, ABL-002, HOST-003,
BRIDGE-001, and BRIDGE-003.

Required before exit: ABL-001 and ABL-003 through ABL-005, HOST-002, and
BRIDGE-002 must receive their named external or execution evidence. The exit
evidence will show that discoverable bidirectional control and executable Pd,
SuperCollider, Csound, Ableton Set-edit, Link Audio, and bridge workflows use
the same application state and make losses visible.

### M3: Public alpha

Repository complete: GOV-002. Repository preparation is complete for OPS-001,
REL-007, GOV-001, and ACC-001.

Required before exit: the external evidence for OPS-001, REL-007, GOV-001,
and ACC-001, plus independent approval and REL-008 publication authority for
the exact candidate. The exit evidence records the installed native matrix,
the supervised stage soak, the governance and accessibility reviews, and
known limitations. The separate Live 13 and Extensions SDK milestones can
remain open while native publication proceeds.

## Backlog maintenance rule

When an item lands, update its checkbox with links to the implementation,
tests, and user-facing documentation. If investigation proves a proposed
abstraction unnecessary, close the item by recording the retained existing
path and deleted prototype. Do not preserve speculative layers merely to
match this plan.

Any pull request that adds a shared trait, registry, DTO family, service, or
crate must also record:

1. the single semantic owner and permitted dependency direction;
2. at least two concrete witnesses/consumers and the laws they share;
3. the existing types/handlers it replaces or why no prior owner exists;
4. conformance tests for identity, composition, and loss boundaries; and
5. the duplicate implementation or dependency edge removed by the change;
   and
6. a backlog ID that is unique across repository plans and continues an
   established epic's sequence when one exists.
