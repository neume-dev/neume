# Open experimental music platform orchestrator ledger

Status: active implementation ledger.
Architecture: [`open-experimental-music-platform-architecture.md`](./open-experimental-music-platform-architecture.md).
Backlog: [`open-experimental-music-platform-backlog.md`](./open-experimental-music-platform-backlog.md).
Historical baseline: `6741d47` and the 2026-08-22 preflight.
Native prerelease scope reviewed: 2026-11-29.

This file records implementation status and evidence. It does not own
architecture, semantic values, project state, or runtime state.

## Repository state at the 2026-08-22 baseline

- Active branch: `backlog-drive` at `6741d47` before the August preflight.
- Worktrees: one, at the repository root.
- Other local branch: `main` at `783b462`.
- Uncommitted governing work: Ableton Extensions prerequisite preflight and
  reconciliation.
- Most recent completed slice: native Link Audio on the audited local provider
  fork with real two-peer localhost evidence.
- Panproto at that baseline: v0.71.0, upstream commit `efa04235`.
- Implementation agents made no commits or branch changes. The root
  orchestrator inspected, staged, and committed every integrated slice.

## First native prerelease scope

The native prerelease is the first publication target. Its candidate uses
Panproto v0.78.0 at upstream commit `af3d4f1f`. Publication requires the reviewed
four-host rehearsal and known limitations (REL-007), the supervised stage
soak (OPS-001), monitored contacts and exercises (GOV-001), and accessibility
acceptance for shipped surfaces (ACC-001). A maintainer independent of the
workflow initiator approves the exact candidate before REL-008.

Live 13 and Extensions SDK acceptance continue under ABL-001, ABL-003, and
ABL-004. The native candidate can proceed through its own gates while those
items remain open. Link Audio evidence remains part of the checked OPS-001
topology. The review records still say `not_ready`.
[Release procedure](../RELEASING.md) · [Readiness gate](../release/readiness/README.md)

## Current implementation matrix

`Partial, blocked` means useful foundations exist, but the item cannot satisfy
its remaining acceptance conditions until the named dependency lands.

| Item | Status | Current evidence or blocker |
| --- | --- | --- |
| TRUTH-001 | Complete | Target-specific docs and the checked capability inventory agree with exporter code and tests. |
| APP-001 | Complete | `neume-app` owns the one generic root, `neume-standard` owns the concrete selection, and the CLI facade was deleted. |
| APP-002 | Complete | Python uses the single frozen standard traced path and returns matching event and provenance identities for a bundled serial fixture. |
| LIVE-001 | Complete | One fixed-size evidence handle follows the existing reparse, sparse/full admission, and actual callback commit paths with deterministic p50/p95 summaries. |
| LIVE-002 | Complete | One TUI-owned generation and pending trigger coalesce opt-in buffer and watched-file changes through the existing reparse and swap paths. |
| LIVE-003 | Complete | One prepared candidate, atomic callback commit, correlated receipt, generation cut, identity transfer report, and receipt-gated TUI publication cover full reloads without partial state. |
| LIVE-004 | Complete | One bounded performance log records and replays accepted, rejected, queued, sparse, full, transfer, and adapter revision evidence; a 3,600-cycle runtime soak remains sounding and playing. |
| EXT-001 | Complete | One local specification and deterministic lock owner now composes the extracted metadata-only component contract without absorbing profiles or live state. |
| EXT-002 | Complete | Verified locked components activate through the bounded Wasm host into staged transform and generator registries before one atomic application publication. |
| EXT-003 | Complete | Maintained source, native-package, and WIT guest scaffolds use public APIs; the LSP derives unopened import and locked extension metadata without another resolver, registry, or activation host. |
| AUDIO-001 | Complete | `neume-rt` owns one serializable deterministic input/output catalog and the CLI renders it as text or JSON. |
| AUDIO-002 | Complete | Explicit or lock-verified profiles resolve once with per-field provenance, prepare duplex streams transactionally, and reopen the retained exact plan without silent fallback. |
| AUDIO-003 | Complete | Profile schema v2 binds existing typed buses to resolved session owners, mapped callbacks, named input capture, and virtual eight-channel acceptance without changing the stereo default. |
| AUDIO-004 | Complete | Schema v3, exact shared or bounded independent clocks, callback latency, drift correction, output-domain recording, calibration evidence, and atomic reopen are integrated without reusing the fixed-asset resampler. |
| AUDIO-005 | Complete | One runtime-owned coordinator classifies faults, stops and silences affected paths, preserves live state, and reopens only the exact plan unless an incident-bound operator approval authorizes a changed device. Independent audit corrections give commands and MIDI one producer-receipt cutoff law and narrow report evidence to what is proved before publication. |
| CTRL-001 | Complete | One immutable endpoint algebra and pure live projection cover all required owner families; writes use existing typed runtime methods. |
| CTRL-002 | Complete | Existing OSC workers, endpoint projection, `PulseClock`, and typed runtime admission now form one bounded authorized input path with fuzz, overload, and assembled callback evidence. |
| CTRL-003 | Complete | OSC admission and standards-compatible OSCQuery discovery share one atomic owner-derived endpoint publication and revision. |
| CTRL-004 | Complete | One in-process application port owns revisioned high-level commands, owner-backed queries, bounded subscriptions, local authentication, and shared finite JSON framing without a daemon. |
| CTRL-005 | Complete | A separately locked GPL-2.0-or-later provider implements the existing port; build, install, boundary, clean-host, and real two-process tempo/phase smoke paths are automated while the root MIT graph remains free of `rusty_link`. |
| ABL-001 | Repository preflight complete, externally blocked | The November 29 preflight records Live 12 Suite 12.4.2 build `2026-06-04_a687113d71`, a stable or unknown channel, Node 24.10.0, and no SDK path. The licensed SDK, compatible beta, call-level capability matrix, and licensing review remain open. |
| ABL-002 | Complete | `neume-ableton-set` owns one bounded SDK-neutral Set DTO and atomic revision-checked patch boundary with explicit unknown SDK support, requirements, and losses. |
| ABL-003 | Dependency-blocked | ABL-002 is complete; implementation waits for ABL-001 and its audited SDK handoff. |
| ABL-004 | Dependency-blocked | Waits for ABL-003 and actual Live fixtures. |
| ABL-005 | Native localhost complete, external acceptance open | The separate provider now owns an audited local binding fork, direct persistent identity, native bounded publishing and subscription, mapping, telemetry, simulation, and real two-peer localhost evidence while reusing AUDIO-004 timing configuration. Two-host, format adaptation, interruption, independent-application, and structural-edit evidence remains. |
| HOST-002 | Local graph test passed, performance acceptance open | Official SuperCollider 3.14.1 binaries installed all three mapped synths in start and attach modes on Apple Silicon. Audible performance, controls, and restart acceptance remain open. |
| HOST-003 | Complete | A checked Pure Data vanilla 0.56-5 patch and edge compose the existing OSC, endpoint, discovery, and live-runtime abstractions with explicit semantic limits. |
| PROJ-001 | Complete | Structure and realization owners expose pure identity-preserving projections shared by CLI and TUI with stable ordering and JSON evidence. |
| PROJ-002 | Complete | CLI and TUI retain owner projections directly, including one complete `neume_live::RuntimeSnapshot` for TUI runtime health. |
| XCH-001 | Complete | One deterministic report envelope covers all five targets while writer diagnostics and bridge loss vocabularies remain target-owned. |
| XCH-002 | Complete | Optional taps copy existing mixer buffers during one frozen offline traversal and emit one aligned canonical manifest. |
| XCH-003 | Complete | One deterministic bounded streaming envelope preserves exact owner documents and distributable bytes, reports omitted host requirements, and renders sample-identically after a moved-host unpack. |
| XCH-004 | Complete | Project persistence now captures and restores bounded opaque CLAP and VST3 state through one existing-host API with exact plugin identity, checksums, visible incompatibility diagnostics, and cooperative round-trip tests. |
| BRIDGE-001 | Complete | Evidence revision 7 separates validated downstream parse and execute claims while retaining all prior optic evidence. |
| BRIDGE-002 | Local execution verified, hosted evidence open | Pinned Tidal, SuperCollider, and LilyPond evaluated or engraved the generated fixtures and rejected the invalid ones on macOS. Csound 6.18.1 verified render pitch, timing, RMS, and rejection on macOS. The exact Ubuntu Csound package and hosted job matrix still need a run. |
| BRIDGE-003 | Complete | Seven capability-indexed semantic route families reuse their existing owners, the old program hub is deleted without a facade, and CLI/TUI selection exposes only valid routes. |
| OPS-001 | Repository prepared, dependency-blocked and external | One manual bounded eight-hour harness, topology, evidence collector, integrity checks, and local redactor are checked. Real Link Audio, SuperCollider, stage hardware, plugins, peers, and the supervised run remain absent. |
| REL-007 | Repository complete, native rehearsal review open | The workflow rehearses installed artifacts on four hosts. Completion requires a reviewed native matrix, documented limitations, and evidence tied to the exact version, full commit, and checksum manifest. The Ableton SDK items retain their own acceptance. |
| REL-008 | Dependency-blocked and external | Waits for REL-007, OPS-001, GOV-001, ACC-001, and publication authority. |
| GOV-001 | Repository policy complete, externally blocked | Four linked policies exist; monitored-contact verification and both dated tabletop exercises require maintainer participation. |
| GOV-002 | Complete | Every bundled package has a deterministic scoped review record, and standard assembly rejects incomplete records without inventing consultation claims. |
| ACC-001 | Repository fixes complete, externally blocked | Nonvisual CLI/TUI status, typed bounded runtime and window facts, authoritative JSON diagnostics, LSP help, static VS Code status, reduced-motion rendering, documentation, and automated tests are present. Screen-reader, physical-terminal, clean-host, and human perception evidence for shipped surfaces remains required. |

Open items remain dependency-ready, dependency-blocked, or externally blocked
as recorded above. Completed rows retain their evidence in the normative
backlog.

## Ready and partial item ownership

### TRUTH-001

- Owner: `neume-cli` export dispatch, target writers in `neume-output`, and
  Lilypond views in `neume-foreign`.
- Existing code: multi-voice MIDI, MPE, MusicXML, and Reaper paths plus an
  explicit multi-voice Lilypond CLI rejection.
- Remaining delta: correct public claims without changing exporter behavior;
  add a checked capability inventory tied to commands, APIs, and tests.
- Collision boundary: XCH-001 owns future report APIs and exporter behavior.

### AUDIO-001

- Owner: `neume-rt` physical audio I/O. `neume-devices` continues to own pure
  external-hardware profiles, not runtime discovery.
- Existing code: CPAL streams, default configuration queries, output name
  listing, name matching, and telemetry.
- Remaining delta: factual serializable input/output descriptors, supported
  configuration ranges, duplicate-safe identity, deterministic ordering, and
  one CLI text/JSON projection.
- Collision boundary: later AUDIO items consume the descriptors. CTRL-001 may
  only project them.

### PROJ-001

- Owners: `neume-structure`, `neume-realize`, `neume-live`,
  `neume-history`, and `neume-olog` retain their values.
- Existing code: `RealizationInspection`, `RuntimeSnapshot`, CLI renderers,
  and TUI structure/editor states.
- Remaining delta after APP-001: extract only demonstrated UI-shaped
  duplication and add frozen-revision identity tests.
- Collision boundary: CTRL-004 consumes projections but does not own them.

### XCH-001

- Owner: the smallest common score/export envelope belongs with
  `neume-output`; target details remain in their target owners.
- Existing code: multi-part exporters, `StructuralLossEvidence`, MusicXML
  audit types, and Lilypond view evidence.
- Remaining delta after TRUTH-001: target/support envelope, stable ordering,
  explicit voice limitations, and no silent drops.

### BRIDGE-001

- Owner: `neume-foreign::evidence`.
- Existing code: one evidence registry, revision 6, distinct grammar/source/
  view/lens claims, and executable native output shapes.
- Remaining delta after TRUTH-001: separate downstream-parse and
  downstream-execute claims with exact runner and version metadata.
- Boundary: export loss and live-adapter health remain separate owners.

### GOV-001

- Owner: repository governance and security policy.
- Remaining delta: conduct, private vulnerability reporting, roles,
  decisions, appeals, release authority, and succession.
- External acceptance: maintainers must supply monitored contacts and perform
  the tabletop exercises.

### ABL-001

- Owner: Ableton adapter capability evidence, not language evidence.
- August 22, 2026 local observation: `/Applications/Ableton Live 12 Suite.app` was version 12.4.0,
  build `2026-04-24_d85a94ab5e`, on a stable or unknown channel.
- August 22, 2026 public prerequisite: Ableton's Extensions SDK page
  specified the Live 12.4.5 public beta.
- Repository evidence: a fail-closed Python preflight records Live and Node,
  checks only the restricted SDK directory entry, writes immutable JSON, and
  cannot mark ABL-001 complete. Seven tests and public unknown-preserving audit
  worksheets pass without SDK access.
- November 29, 2026 local observation: the installed Live build was 12.4.2,
  Node was 24.10.0, and no SDK directory was supplied. The updated probe
  found no audit-ready beta. [Content-blind report](../integrations/ableton-extensions/evidence/local-preflight-2026-11-29.json)
- Blocker: install the compatible Suite beta, Node baseline, and licensed SDK
  before auditing exact calls, permissions, transports, transactions, and
  distributable material.

## Collision clusters

| Cluster | Serialized owner | Files or contracts protected from parallel edits |
| --- | --- | --- |
| Application extraction | APP-001 | workspace manifests, composition root, CLI/TUI/LSP dependencies |
| Live revisions | LIVE-001 through LIVE-003 | TUI app reparse, schedule swap, runtime replacement |
| Runtime telemetry and replay | LIVE-004 | performance log, replay, adapter lifecycle evidence |
| Audio I/O | AUDIO-001 then AUDIO-002 through AUDIO-005 | audio input/output, runtime options, stream lifecycle |
| Control namespace | CTRL-001 through CTRL-003 | endpoint identities, OSC worker, OSCQuery |
| Project environment | EXT-001 then EXT-002 | specification, lock, component contract, activation |
| Offline portability | XCH-002 then XCH-003/004 | renderer traversal, project envelope, plugin state |
| Foreign evidence | BRIDGE-001 then BRIDGE-002 | evidence schema, runner corpora, CI |
| Ableton | ABL-001 before all implementation | licensed capability matrix and transport choice |

## External blockers and pending evidence

- Ableton Extensions: compatible Live beta and licensed SDK absent.
- Downstream bridge runners: the November 29 local checks cover the pinned
  Tidal, SuperCollider, and LilyPond profiles and macOS Csound. The hosted
  runner matrix and the exact Ubuntu Csound package still need execution.
- Link Audio: the separately licensed provider now includes an audited local
  binding fork and passing native localhost exchange. Two physical hosts,
  rate and block adaptation, interruption recovery, an independent
  application, and the structural-edit scenario remain absent.
- Stage evidence: multichannel interface, controllers, plugins, network peers,
  and an eight-hour supervised run are not available as repository-only work.
- Native release publication: requires a reviewed four-host matrix,
  approved external records, and independent approval of the exact
  candidate through the protected environment.
- Governance completion: requires real monitored contacts and exercises.

## First dependency-ready wave

Active implementation owners:

| Owner | Backlog item | Files and collision boundary |
| --- | --- | --- |
| `audit_app_projection` | TRUTH-001 | Export documentation and documentation-inventory tests only; no exporter or foreign-view code |
| `audit_live_audio_control` | AUDIO-001 | `neume-rt` audio catalog and existing CLI device-list projection; no project profile, endpoint, or book work |
| `audit_ext_xch_bridge` | BRIDGE-001 | Foreign evidence schema, built-in claims, and focused evidence tests only; no export-report or adapter-health work |
| root orchestrator | integration | Ledger, diff review, dependency and redundancy checks, focused and cross-feature validation |

1. TRUTH-001, documentation and checked capability inventory only.
2. AUDIO-001, runtime-owned catalog and interface projection, with no project
   profile or endpoint namespace work.
3. ABL-001 local preflight evidence only. Keep the item externally blocked
   until the licensed SDK is installed.

GOV-001 is independent but deferred from this wave so contributor-policy
contacts are not invented and documentation collision remains small.

After TRUTH-001 lands, APP-001, XCH-001, and BRIDGE-001 become dependency
ready in separate collision clusters. APP-001 then unlocks LIVE-001,
EXT-001, PROJ-001, and XCH-002.

### Completed Wave 1 evidence

TRUTH-001 completed with 15 documentation-inventory tests, focused CLI and
writer export tests, `mdbook test`, `mdbook build`, formatting, link and prose
checks, and a clean diff check. It changed documentation and documentation
contracts only. Exporter behavior and the later XCH-001 report surface remain
unchanged.

AUDIO-001 completed with 370 `neume-rt` library tests, 131 `neume-cli`
library tests, focused catalog and binary JSON tests, strict Clippy for both
owners, formatting, and a clean diff check. The current host returned a valid
partial catalog with a CoreAudio identity issue and no devices, so this is
graceful-enumeration evidence rather than real-hardware acceptance.

BRIDGE-001 completed with distinct unsupported, not-run, rejected, and
verified downstream states; revision fixtures covering all ten bridges; 271
`neume-foreign` tests; focused metadata-invariant tests; strict library
Clippy; and a clean diff check. No built-in parse or execute claim was upgraded
without a real downstream runner.

GOV-001 repository policy is prepared in the linked conduct, security,
governance, and support documents. Diff, prose, and local-link checks pass.
The item remains open until maintainers verify both private routes and execute
the pending security and governance tabletop checklists.

XCH-001 completed with eight common-envelope law tests, 51 `neume-output`
tests, 27 focused CLI export tests, four binary report and artifact tests, and
strict Clippy for both owners. Reports reject silent or partial voice loss,
use deterministic JSON, and keep structural foreign-bridge evidence separate
from score-writer diagnostics.

## APP-001 extraction decision

The dependency audit fixes the extraction before implementation spreads it:

- `neume-app` owns the existing generic `ApplicationCompositionRoot`,
  `BundledPackage`, deterministic `assemble`, and schedule methods. Its normal
  dependencies are limited to `neume-dsl` and `neume-package`.
- `neume-standard` owns the current concrete package list, six package
  realization adapters, process-wide standard assembly, and convenience
  scheduling through that assembly. It constructs `neume-app`'s root and
  defines no second root type.
- CLI, TUI, LSP, Python, book tests, and repository integration tests consume
  `neume-standard` when they want the repository package selection. An
  external fixture consumes `neume-app` directly to prove custom assembly.
- The shared laws are one immutable registry snapshot, deterministic package
  ordering independent of input order, assembly-time rejection of duplicate
  packages and missing realization boundaries, identical scheduling through
  the root, and stable traced scheduling.
- The old `neume-cli::composition` module is deleted. There is no facade,
  re-export, alias, or second package registry. The crate-boundary ADR is
  amended in the same slice.

### Completed APP-001 evidence

`neume-app` now owns the only `ApplicationCompositionRoot`, complete caller
selected package installations, deterministic assembly, and ordinary and
traced scheduling. `neume-standard` owns the repository's six-package
selection and the existing realization adapters. CLI, TUI, LSP, book tests,
and application tests consume the standard assembly, while the downstream
fixture constructs the same generic root directly. The old 2,903-line CLI
composition module was deleted with no facade.

Focused evidence includes five generic root-law tests, six standard assembly
tests, two standalone downstream fixture tests, 122 CLI library tests, the
70/70 cross-theory matrix, 229 TUI library tests, full LSP tests, book tests,
15 documentation-inventory tests, formatting, and strict Clippy across all
affected application crates. Dependency searches find no live, runtime, CPAL,
Wasmtime, CLI, TUI, or LSP stack under `neume-standard` or the LSP. The
generic root's declared dependencies are only `neume-dsl`, `neume-package`,
and `thiserror`. `neume-dsl` retains older transitive tonal and genre
dependencies, which are recorded honestly as an existing language-layer
boundary rather than a second application package selection.

## Second dependency-ready wave

The next collision-free implementation wave is:

1. APP-002 in `neume-py`, consuming `neume-standard` without creating a
   Python-owned package list.
2. LIVE-001 in the existing TUI reparse and `neume-live` swap/performance
   path, without introducing another revision or reload system.
3. XCH-002 in the existing offline render and `MixDown` traversal, isolated
   from live-edit instrumentation.

EXT-001 and PROJ-001 are also ready. They remain queued so the orchestrator
can first fix their shared owner, witness, law, and file boundaries and avoid
collisions with the active wave.

### Completed LIVE-001 evidence

`neume-live` owns one non-authoritative `LiveRevisionTiming` value with
monotonic phase, classification, rejection, and boundary laws. The TUI and CLI
performance gates are its two consumers. The handle owns no program, schedule,
delta, session, project, or runtime state and travels through the existing
`PreparedScheduleSwap` and full session-load command. The callback performs
one idempotent atomic timestamp write and no allocation.

Focused validation includes 338 `neume-live` tests with one hardware test
ignored, 232 TUI tests, strict Clippy, formatting, allocation invariants,
deterministic percentile fixtures, sparse and full callback-carrier tests, and
parse, schedule, capacity, and delivery rejection tests. Release measurements
recorded a 275.042 microsecond p95 for a sparse 24-voice edit, 51.083
microseconds for the retained topology-stable Tidal gate, and a 109.875
microsecond callback p95 against a 5.333 millisecond deadline.

### Completed APP-002 evidence

`neume-py` schedules and renders programs through the same immutable
`neume-standard` composition root used by the CLI. Its `Schedule` retains the
traced schedule and projects the frozen registry identity, package identities,
trace, structural event identities, and full provenance without defining a
Python-owned package list. The non-tonal serial fixture compares the complete
traced result and identities with the public standard scheduling path.

Five Rust binding tests, seven Python pipeline tests with one optional skip,
the current CLI comparison suite, 51 output tests, strict Clippy, formatting,
and dependency searches pass. The Python dependency tree contains no
`neume-live`, `neume-rt`, CPAL, Wasmtime, CLI, TUI, or LSP edge. Existing MPE
output remains available through the default-on `neume-output` feature while
format-only consumers can omit the audio dependencies.

### Completed EXT-001 evidence

`neume-project` is the single owner of versioned `.neume-spec.toml`
specifications and deterministic `.neume-lock.json` files. It records exact
local content digests, ABI and capability versions, licenses, permissions,
native application-build requirements, and per-field provenance. Canonical
specification hashing uses the documented normalized TOML bytes, directory
digests use fixed-width portable lengths, and lock writes use same-directory
atomic replacement.

The existing component manifest and WIT identity moved to the metadata-only
`neume-ext-contract` owner. `neume-ext` depends inward for activation and the
old manifest module was deleted without a compatibility facade. CLI and LSP
metadata consumers share `neume-project`; the LSP path does not instantiate or
depend on Wasmtime. Focused project, extension, resolver, CLI, LSP,
out-of-process protocol, fuzz, documentation inventory, and mdBook tests pass.
Strict dependency searches and a five-owner executable boundary test prove
that project specification, lock, component manifest, profiles, and
`neume_live::Project` retain non-overlapping authority.

### Completed PROJ-001 evidence

`neume-structure` owns the analysis inspection projection, while
`neume-realize` owns derivation, finalized-result, and frozen-revision
projections. CLI inspection and TUI structure and realization surfaces consume
those values directly. The TUI realization editor also consumes the existing
ranked-candidate, manual-anchor, and rejection evidence instead of translating
it into local semantic records.

The migration deleted `AnalysisView`, `DerivationView`,
`ConcreteRealizationView`, `RankedCandidate`, `ManualAnchor`, and the
fabrication-only candidate setter. Region highlighting and the audition outbox
remain interface-local because their laws are UI-specific. Tests prove
canonical analysis identity ordering, preserved derivation order, sorted
frozen plan bindings, field-for-field stable JSON, exact CLI occurrence order,
and exact TUI equality for the same frozen revision. Focused structure, CLI,
TUI, realization-editor, and cross-interface tests plus strict Clippy pass.

### Completed PROJ-002 evidence

TUI `Snapshot` retains one complete owner-defined
`neume_live::RuntimeSnapshot`. `App::refresh_runtime_snapshot` installs that
value whole after deriving only TUI-owned track launch state and bounded meter
history. CPU load, dropouts, voices, peaks, LUFS, spectrum, active ramps, and
per-track meters have no TUI-local semantic copies.

The remaining `TransportGrid` owns only display meter and PPQ. Optimistic play,
seek, and tempo requests live in a separate TUI-only pending intent and never
modify owner telemetry. A later owner snapshot clears each confirmed intent.
Widgets derive ramp bars from owner ticks at render time. Tests prove whole
owner installation, intent isolation and reconciliation, runtime-health
rendering, transport commands, snapshot stability, structure and realization
safety, and the complete TUI library suite. Strict Clippy and repository
redundancy checks pass.

### Completed LIVE-002 evidence

The TUI extends its existing `App::reparse` orchestration with one monotonic
source generation, one replace-on-newer pending trigger, and deadlines pumped
by the existing 33 millisecond tick. `:autoreparse` and `:watch` are opt-in.
File watching performs a final read when a pending revision becomes due, so a
newer disk write cannot enter parse or scheduling under an older generation.
No watcher thread, service, channel variant, reload transaction, scheduler,
crate, or dependency was added.

Every accepted automatic revision enters the existing parse, traced schedule,
`ScheduleDelta`, sparse admission, or full session-replacement path. Modified
editor buffers cause explicit disk conflicts and suppress automatic work until
save, reload, or watch disablement resolves the conflict. Invalid buffer or
disk source retains last-known-good sound and produces the normal diagnostic
and rejected revision timing. The normal command surface exposes session,
cut, boundary, and crossfade policies while Save, Alt-r, `Alt-o`, and `:parse`
retain their manual behavior.

Validation includes all 242 TUI library tests, seven command parser tests,
14 save/open tests, 31 end-to-end scenarios, strict all-target all-feature
Clippy, global formatting, and redundancy searches. Deterministic fixtures
cover rapid edits, paste, due-time disk supersession, modified-buffer
conflicts, invalid source, manual regression paths, and exact swap-policy
propagation.

### Completed XCH-002 evidence

`neume-live` now owns a typed, canonical offline stem selection and manifest.
Optional taps observe the existing track, group, send, and master buffers at
explicit effect, fader, limiter, and final-output stages. They remain inside
the one `render_offline_inner`, `audio_tick`, and `MixDown` path. No stem
scheduler, renderer, transport, plugin activation path, project state, or
export report was added.

The canonical contribution selection omits tracks already owned by a submix,
rejects VCA groups as non-audio controls, and records ordered additive roles
at the master pre-effects boundary. The manifest states that master effects
and the limiter must run once after summation, that diagnostic taps can
overlap, and that the final master can contain the click overlay. CLI WAV
artifacts use the existing writer and share one frame origin and length.

Validation includes 409 passing `neume-live` unit and integration tests, 127
focused CLI library, binary, and stem tests, strict Clippy for both packages,
package formatting, scoped dependency checks, and diff checks. Tests cover
legacy master byte identity with taps disabled, selection non-interference,
all capture stages, ordered recombination, traversal counters, canonical
request order, invalid requests, and emitted CLI artifacts.

### Completed CTRL-001 evidence

`neume-bus` owns the canonical immutable endpoint path, descriptor, range,
unit, access, value, and namespace laws. `neume-live` adds one pure adapter
over explicitly borrowed owner facts. The projection contains metadata only
and does not retain current values, runtime handles, closures, commands, or a
second identity registry.

The comprehensive fixture covers transport, clock, track, typed bus, synth,
plugin, resolved device, DSL mapping, route, and factual audio-catalog
endpoints. Plugin paths use the existing numeric plugin parameter identity,
device-port paths use the complete existing role identity, and transient
writes resolve the current owner before calling typed `LiveRuntime` methods.
Eight focused tests, the complete live suite, strict Clippy, formatting, and
redundancy searches pass.

### Completed CTRL-002 evidence

`neume-rt` extends the existing OSC worker module with a bounded UDP receive
edge. Loopback is the default. A non-loopback or wildcard bind requires an
explicit exact-IP allow list. Per-source datagram admission occurs before
decode, while packet count, bundle depth, datagram size, decoded-message rate,
source-table size, and decoded queue capacity all have hard ceilings and
observable rejection counters.

`neume-live` consumes that queue on a control worker, validates each message
against the exact immutable `EndpointNamespace` supplied by the application,
and lowers through typed nonblocking `LiveRuntime` methods. Future bundle
timetags use the existing `PulseClock` tempo and beat authority and one fixed
pending store. Session count-in plus play is one callback command, and absolute
mute, solo, and arm writes remain idempotent under delayed delivery. No socket,
decoder, protocol value, clock copy, or new command type enters the callback.

Validation includes the complete 352-test live unit suite and all live
integration targets, 20 focused runtime OSC tests, five control-admission
tests, eight endpoint projection tests, an arbitrary-datagram fuzz target,
strict Clippy, and executable book checks. The assembled loopback test sends
an immediate BPM write and a future OSC bundle through UDP, endpoint
validation, the existing bounded runtime queue, and an advancing physical
audio callback.

### Completed XCH-003 evidence

`neume-bundle` owns only deterministic transport framing, safe publication
paths, finite resource limits, checksums, and external-requirement reporting.
The project specification/lock and `neume_live::Project` retain their distinct
schemas and authority. Native package requirements come from the verified
lock; plugin and device requirements are explicit and their binaries are never
bundled.

Packing owner-preflights specification, lock, and snapshot sizes before their
parsers run. It verifies the lock, checks the snapshot's relative source
binding, walks ordinary files and directories without accepting symbolic
links, verifies again, then reopens and rehashes every file while streaming to
a temporary archive. Inspect and unpack enforce hard ceilings before payload
work, stream-hash all payloads, parse only bounded owner documents, report all
missing host requirements before staging, rehash extraction, verify the staged
lock, and publish the staging directory with one rename.

The 11 bundle tests prove canonical path rejection, deterministic byte-identical
packs, hard-limit failures, digest drift detection, existing-destination
refusal, missing requirements before publication, exact owner bytes, empty
directories, optional stems, and exact nonzero sample equality through the
existing parser, session builder, and offline renderer after moved-host unpack.
Seven focused CLI tests, strict Clippy, formatting, mdBook tests/build, and
dependency/prose audits also pass.

### AUDIO-002 Phase 1 evidence

`neume-rt` owns a strict audio-profile schema, persistent device identity,
source constraints, invocation overrides, per-field provenance, explicit
fallback policies, pure deterministic catalog negotiation, immutable open
plans, and requested-versus-negotiated reports. Input and output streams are
prepared while paused, revalidated against fresh facts, and started as one
transaction with rollback. A failed output start does not publish a transport
sample-rate change.

`neume-project` now uses a clean version 2 specification and lock schema. Its
optional binding selects and hashes one safe profile file below exactly one
declared audio root while leaving profile parsing and negotiation in
`neume-rt`. Malicious authored and locked traversal is rejected before any
filesystem read. Runtime, project, LSP, mdBook, strict Clippy, dependency, and
policy checks pass. Physical device tests remain explicitly hardware-bound.

### Completed AUDIO-004 evidence

Audio profile schema v3 requires an explicit clock policy whenever input is
enabled. One exact device identity and rate establishes a shared clock.
Distinct devices require an independently bounded bridge with authored queue,
prefill, and correction limits. Output-only profiles reject clock overrides,
and unsafe split-device configurations fail before stream publication.

CPAL input and output callback timestamps feed fixed-storage latency meters.
Independent input callbacks map hardware channels into one bounded producer;
the output callback consumes, interpolates, and records them in the
authoritative output clock domain. The existing fixed-asset clip resampler is
unchanged. Runtime snapshots, CLI status, and performance logs expose clock
mode, correction, fill, drift, callback and backend latency, and optional
round-trip calibration without inventing a physical measurement.

Exact reopen prepares replacement streams and bridge ownership before pausing
the retained streams. It releases the world lock before replacement callbacks
start, and a failed start restores the old bridge, recorder, active take,
channel maps, and every armed track before resuming the old streams. Full
reload retains the immutable clock plan, accepts same-width input-map changes,
and rejects width changes as restart-required. Synthetic loopback tests
measure exact frames, while a ten-minute `+500 ppm` mismatch remains bounded.
The 434 runtime and 407 live tests, strict Clippy, formatting, mdBook build and
test, profile fixtures, and prose checks pass. Ten physical tests remain
honestly ignored. The implementation is commit `5d4e738`.

### Completed CTRL-003 evidence

`neume-live::EndpointPublication` is the single protocol-neutral authority for
one immutable endpoint namespace and its strictly increasing revision. OSC
admission and OSCQuery discovery both load that same atomic value. The
discovery adapter does not own current parameter values, runtime handles,
endpoint identities, or a second control model.

The HTTP edge has fixed request, header, body, connection, worker, response,
and timeout limits. Loopback is the safe default. Non-loopback access requires
an exact client-IP allow list and bearer token. The server reports only the
OSCQuery capabilities it implements, serves metadata with revision ETags, and
updates lazily from immutable publications. Optional DNS-SD advertises the
standard `_oscjson._tcp` service through the safe Rust `mdns-sd` crate and
performs explicit unregister and shutdown.

Nine focused OSCQuery tests, five OSC admission tests, the endpoint publication
law test, strict all-target checks and Clippy, and a real assembled HTTP, UDP,
and physical-audio acceptance test pass. The assembled client discovers a
transport command, mapped synth parameter, and numeric plugin parameter,
writes all three through the existing bounded runtime edge, replaces the
publication, then observes both HTTP 404 and OSC rejection for the removed
endpoint. The focused implementation is commit `8ff754d`.

### Completed LIVE-003 evidence

One prepared full-session candidate now carries the replacement world,
identity-based transfer report, schedule generation, mapping evaluator state,
restart decision, and rollback resources into one callback-boundary commit.
The audio callback publishes the new world, generation, transport, mappings,
status, and receipt as one transaction. Removed generations cannot reappear,
activation and teardown failures roll back, and failure never publishes a
partial topology.

The TUI admits that same prepared candidate and polls its correlated receipt
without blocking. Candidate program, schedule, session, track state,
recordings, eval context, structure view, and history remain private until the
receipt reports a complete commit. Stable track and scene names preserve UI
state across reordering. Rejection, cancellation, restart failure, stale
receipts, and terminal failures retain the last known good model. Runtime,
scheduler, transfer, topology, rollback, TUI, strict Clippy, formatting, and
prose checks pass. The atomic runtime commit is `c20ff02`; receipt-gated TUI
publication is `fa3278c`.

### BRIDGE-003 Phase 1 evidence

`neume-foreign::routes` introduces capability-specific score lenses and target
constructors over the existing `neume-core` annotated composition owner. The
route layer owns only codecs, complements, target boundaries, and fidelity
plans. Panproto remains the sole LilyPond and ABC parser and pretty-printer.
There is no universal foreign AST and no claim that repeated ABC `X:` tunes
are voices.

LilyPond uses a native simultaneous music container with named Voice contexts.
ABC is intentionally limited to one native `V:` voice until its current
Panproto grammar can parse later body voice sections reliably. Both codecs
handle exact shared-grid durations, multiple bars, chords, rests, silent
extent, tempo, meter, accents, and ties. ABC titles are native. Enharmonic
spelling is normalized explicitly because the performed-pitch focus retains
height rather than notation spelling. Per-language source layouts coexist in
one typed complement and are reused only after projection proves that they
still represent the requested focus.

All 219 `neume-foreign` library tests, every package integration target, 19 new
route tests, strict Clippy, package formatting, diff checks, and prose checks
pass. The new tests cover lens laws, constructor laws, cross-target
commutation, temporal exactness, native edits, stale complement removal,
deterministic emission, normalization, explicit lossy authorization, and hard
rejection boundaries. The phase is commit `c6195fe`.

### BRIDGE-003 Phase 2 and 3 evidence

Structural MusicXML and binary SMF codecs preserve their distinct carrier
types while sharing the existing annotated composition owner. Their native
tempo, meter, channel, velocity, chord, rest, duration, and identity fields
round trip under target-specific limits. Explicit fidelity policy reports
every normalization or loss before construction. That phase is commit
`61084fc`.

Bounded native Neume, canonical Csound, and finite SuperCollider codecs now
join the same score family. One registry selects only actual score
capabilities. Engine codecs validate their exact oscillator, root, method,
call, tempo, identifier, and finite-stream topology, so unrelated source is
never misreported as translatable. The Neume codec accepts only a
constructible literal score subset, retains complements separately, and
preserves raw percussion channel 9. Eighteen focused tests cover profiles,
native edits, constructor laws, GetPut, PutGet, PutPut, temporal identity,
cross-engine commutation, all-rest scores, and false-acceptance boundaries.
All 219 library tests, every integration target, strict Clippy, formatting,
and diff checks pass. This phase is commit `012500c`.

### BRIDGE-002 repository evidence

One optional workflow runs only on a monthly schedule or explicit manual
dispatch. Independent jobs pin Tidal `1.10.1` with GHC `9.8.2`,
SuperCollider `3.14.1`, Ubuntu Csound `1:6.18.1+dfsg-1ubuntu4`, and LilyPond
`2.24.4`. Exact install scripts and version probes keep these programs out of
normal Rust and audio builds.

Representative fixtures are regenerated from the semantic pattern and score
routes before execution. Each runner accepts the representative source,
rejects a known-invalid fixture, and publishes its invocation logs, current
revision 7 manifest, and supplemental evidence without upgrading built-in
claims. The Csound runner also renders and inspects a golden WAV against its
declared tempo, extent, pitches, equal-temperament frequencies, velocities,
controls, loss profile, and known failure contract.

The static contract validator, four Python tests, five Rust tests, focused
strict Clippy, exact Rust formatting, all installer syntax checks, workflow
YAML parsing, fixture digests, clean-break scans, and generated-artifact
cleanup pass. The implementation is commit `5068c2e`. On November 29, 2026,
the pinned Tidal, SuperCollider, and LilyPond profiles ran locally and exposed
failures in the runner or generated source that the current tree fixes. The
upstream macOS Csound 6.18.1 build also verified the oscillator golden,
including full-scale-relative amplitude. The historical built-in claims keep
their `not_run` status. BRIDGE-002 still needs the hosted matrix and the exact
Ubuntu Csound package run.

### Completed BRIDGE-003 evidence

One authoritative registry now indexes seven semantic routes: score, pattern,
transform, tuning, harmony, routing, and automation. Each route reuses its
existing semantic owner. `neume-foreign` retains only native codecs,
route-specific complements, selection, fidelity, and loss evidence. The old
`ProgramView`, `VoiceView`, `parse_view`, `emit_view`, and shared `translate`
hub are deleted without a compatibility layer.

The CLI accepts explicit capabilities and binary SMF carriers. The TUI lists
only valid text routes and retains typed complements while editing. Evidence
revision 8 requires every registered language to classify all seven routes
exactly once while preserving separate grammar, exact-source, downstream
parse, and downstream execution claims. Harmony uses ordered
`neume_tonal::TonalChord` values and translates structural MusicXML into
Neume without inferring chords from notes. Routing and automation use
`TypedBus` and `ParamAutomation`; missing cross-language carrier or identity
mappings reject instead of guessing.

Full foreign, CLI, and TUI suites pass, including route laws, constructive
cross-language witnesses, ambiguity, exact SMF, Harmony, picker, and book
fixtures. Strict Clippy for all affected crates, formatting, mdBook
build/test, downstream static validation, diff checks, prohibited-dash scans,
and stale-hub searches pass. The implementation is commit `ce30f50`.

### Completed HOST-003 evidence

The Pure Data reference targets vanilla `0.56-5`. Its checked mapping records
the exact upstream source commit, fixed loopback ports, canonical owner paths,
lifecycle behavior, artifact digests, and explicit pitch, timing, tuning, and
live-value limitations. The exact source was built and its `pd` binary loaded
the checked patch headlessly without unknown-object, graph, or parse errors.

The executable edge composes `LiveRuntime`, the existing OSC event output,
`OscControlInput`, `EndpointPublication`, and `OscQueryServer`. It does not add
a host trait, adapter registry, endpoint registry, or transport. The three
HOST-specific tests verify the closed mapping, lowered score destination,
owner endpoint projection, OSCQuery documents, one real outbound UDP message,
the vanilla Pd object and connection graph, and artifact hashes. The existing
CTRL-003 assembled acceptance test covers real inbound UDP writes through the
same runtime path when physical audio is available. Focused tests, strict
Clippy, score checking, 14 book-snippet tests, four clean-break tests, two
mdBook builds, formatting, and prose checks pass. The implementation is commit
`a3aa4cf`.

### HOST-002 repository evidence

The SuperCollider reference targets release `3.14.1`, tag
`Version-3.14.1`, and exact upstream commit
`426edf6d8742e1cc3bd85b51ca0c4e595d37a903`. Its project lock covers a
four-voice score, a closed adapter profile, and readable `sclang` support
code. The edge composes the existing live runtime, OSC event output, OSC
control input, endpoint publication, OSCQuery server, and project owner. It
does not add a host trait, endpoint registry, transport, or session model.

The profile and tests bind explicit SynthDefs, group and node identities,
fixed tuning, start and attach ownership, canonical live controls, scheduling
latency, reconnect behavior, and unsupported pitch, timetag, tuning, MPE, and
live-value dimensions. Seven focused tests verify project locking, exact
release identity, score lowering, owner-derived discovery, lifecycle and loss
policy, and real loopback OSC packets. Example checks, strict Clippy, book
tests, score validation, formatting, and prose checks pass. The implementation
is commit `6246816`. On November 29, 2026, the official macOS build accepted
the updated adapter in both start and attach mode. An OSC group-tree query
confirmed all three muted synths under group 2000. A monitored performance
still needs to verify the live sound, control changes, and restart handling.

### CTRL-005 repository evidence

`providers/ableton-link` is a nested GPL-2.0-or-later workspace rather than a
member or optional feature of the MIT workspace. It pins an audited local fork
of `rusty_link` 0.4.9,
implements `neume_rt::LinkProvider`, and retains `PulseClock` as the single
internal, MIDI-clock, or Link authority. One provider-owned worker performs
all `abl_link` session capture and commit calls. A fixed 64-command queue keeps
control calls bounded, and a sequence-checked atomic publication keeps
snapshots coherent and lock-free.

The repository scripts cover locked checks, tests, strict Clippy, installation
to a separate prefix, and dependency-boundary verification. A dedicated clean
Ubuntu workflow installs the upstream build prerequisites and runs the same
checks. The two-process smoke uses actual Link discovery, not a fake provider.
The local accepted run reported two peers, 137 BPM, a four-beat quantum,
shared playing intent, and 0.000003 beats of phase error after projecting both
samples to a common Link host time. Root metadata and `Cargo.lock` contain no
`rusty_link`; the provider metadata and independent lock disclose its
GPL-2.0-or-later graph. The provider README and book how-to cite Ableton's
official license, build instructions, C wrapper annotations, concepts, and
test plan. Link Audio remains outside CTRL-005 and is tracked by ABL-005.

### XCH-004 repository evidence

The host-neutral `PluginHost` state API is the sole project persistence seam.
CLAP hosts use the advertised state extension. VST3 hosts capture component
and controller streams and restore component state, controller component
state, then controller state in the documented order. Project records bind
opaque bytes to format, native plugin identity, authored fingerprint, and
SHA-256 digest, while Neume never interprets the payload.

Capture and restore locate hosts by stable track name, so authored track
reordering cannot exchange plugin state. Exact device rechecks preserve a
restored instance instead of reactivating it. Missing, changed, unsupported,
or incompatible plugins produce typed diagnostics. The 16 MiB per-plugin and
64 MiB project-file ceilings reject oversized input before host delivery or
unbounded JSON allocation. Six cooperative tests cover CLAP and VST3 opaque
state plus parameters, stable-name reorder, size and trust boundaries, exact
device preservation, and every visible failure class. The full live and TUI
suites, runtime library suite, book tests, mdBook build and test, targeted
strict Clippy, formatting, and application checks pass. The implementation is
commit `9abbf75`.

### REL-007 repository evidence

The existing release construction workflow remains the single artifact owner.
It now creates one exact `SHA256SUMS` candidate and runs a post-construction
rehearsal on Linux, macOS Intel, macOS arm64, and Windows before any publication
job can proceed. Rehearsal jobs do not check out the repository. They consume
downloaded native archives, wheels, VSIX files, crate packages, documentation,
and checksums only through temporary installed paths.

Every host probes the CLI and TUI, parses an installed first-sound source,
renders nonzero stereo audio, installs and imports the exact wheel, inspects
the VSIX and its language server, resolves an installed schema v3 audio
profile through an exact project lock, and activates an installed Wasm
component through `ExtensionHost`. Linux additionally rebuilds every public
crate archive, opens the documentation bundle offline, and runs the installed
semantic score through pinned Ubuntu Csound `1:6.18.1+dfsg-1ubuntu4`.

Native archives carry one provenance-licensed rehearsal bundle. A local
temporary-install smoke proved project locking, audio-profile resolution,
Wasm activation, nonzero 48 kHz stereo rendering, and Csound source emission
without a checkout fallback. Eight CLI tests, five release contracts, strict
Clippy, workflow parsing, mdBook build, formatting, Python syntax, diff checks,
and prose checks pass. The implementation is commit `ec161be`. At that
stage, reports recorded Ableton Extension evidence as
`blocked_by: ABL-003` with `release_signoff` false. The November 29 native
scope requires a reviewed native clean-host matrix and known limitations.
The exact Ubuntu Csound execution is part of the Linux matrix. The four
candidate reports and their human review are still pending.

### AUDIO-005 repository evidence

`neume-rt::AudioRecoveryCoordinator` remains the single fault-state owner.
The live runtime detects disappearance and reappearance, stops and silences
synth, plugin, and external MIDI paths, flushes bounded command and MIDI work,
and prepares a control-side reopen. Automatic recovery can reopen only the
exact device identities and configuration. A changed device needs an explicit
approval bound to the current incident and processing shape, so no UI can
silently choose a fallback.

The independent follow-up audit found and corrected callback interleavings
that could admit gap-era MIDI or commands after the last control-side drain.
Every producer now reserves a receipt sequence before fault inspection or
queue contention, and the first replacement callback owns both cutoffs.
Delayed nudge, must-deliver command, and MIDI insertions remain rejected on a
later block. Failed recovery attempts fold observed discards into the incident
instead of erasing them on retry. Immutable reports name both discard horizons
as `before_report` because still-delayed work remains safely filtered later.

The same audit removed a second mutable audio-plan truth, reused one fault
probe, and narrowed report evidence to
`transport_and_session_revision_preserved`. An assembled test separately
proves the wider live state that survives recovery. Core, CLI, and TUI tests,
strict Clippy, formatting, and the book checks pass.

### ABL-002 repository evidence

`neume-ableton-set` owns the one Live-specific, SDK-neutral selection and
patch value. Its stable source identities, exact rational and fixed-point
values, twelve capability gates, canonical ordering, Set revision, scope
digest, requirements, and losses are bounded independently of any transport.
`SetPatch` checks the exact revision and digest, clones and validates a
complete candidate, and cannot partially mutate its input.

Sixteen integration tests and two doctests cover complete fixture round trips,
canonical digests, strict parsing, aggregate limits, unsupported accounting,
stale patches, blocker previews, conflicts, and atomic validation. The crate
has no SDK, runtime, project, provider, UI, JSON-RPC, or transport dependency.
Current fixtures explicitly record SDK support as unverified, so ABL-001,
ABL-003, and actual Live application remain open. The implementation is commit
`f341292`.

### ABL-005 native localhost evidence

The separate GPL provider now defines an orthogonal Link Audio contract with
persistent peer, channel, and session identities, bounded buffer queues,
captured beat mappings, reconnect and dropout telemetry, explicit native
availability, and a deterministic simulator. An audited provider-local fork
of `rusty_link` safely exposes the official API on the same shared `AblLink`
object and returns the sink's persistent ID directly. The implementation does
not guess foreign declarations, match mutable names, or create a second Link
session.

The native publisher retains one preallocated buffer and exact captured
session state. The subscriber copies Link-managed callback data into a fixed
packet pool and bounded queue, then maps begin and end beats locally. Format
adaptation reuses AUDIO-004's asynchronous bridge. Thirteen library tests,
four binary tests, fork tests, boundary checks, and strict Clippy pass. A real
two-peer localhost run exchanged sixteen 125-frame stereo buffers with 1,051
to 2,434 microseconds of latency, 1,383 microseconds of jitter, no dropouts,
and no queue overflow. Two-host, format mismatch, interruption, independent
application, and structural-edit evidence remains open.

### OPS-001 repository preparation

One manual stage-soak workflow and `ops/stage-soak` harness define the exact
nine-phase, contiguous 28,800-second topology. Collection consumes thirteen
existing evidence owners, checks resources and every anomaly disposition,
hashes the result, and applies a fail-closed local redactor without a network
or telemetry path. Twelve adversarial tests pass. The checked record remains
honestly not run. Native Link Audio, audible SuperCollider acceptance, stage
hardware, plugins, peers, and one supervised eight-hour run are still required. The preparation
is commit `c9fbb0d`.

### ACC-001 repository preparation

The CLI, LSP, VS Code extension, TUI, and book now expose nonvisual status,
machine-readable diagnostics, remediation, static status descriptions,
explicit playing and stopped state, reduced-motion rendering, and a documented
nonvisual workflow. A follow-up audit routed representative project, plugin,
source, clap, and command failures through one CLI diagnostic authority and
made missing audio endpoint identities visible in CLI and TUI projections.

A final runtime audit removed the remaining stderr and callback-I/O bypasses.
`neume-live` owns one bounded typed diagnostic authority for startup,
plugin-callback, and plugin attach or detach facts. `neume-rt` separately owns
bounded native window outcomes and actual lifecycle success. The CLI carries
the selected JSON format across its GUI worker, projects every destructive
drain record without treating correlation identity as order, exposes
same-drain overflow and coalescing evidence, and serializes complete recovery
probes and reports. Automated interface, book, formatting, and strict Clippy
tests pass.

Screen-reader, physical-terminal, clean-host, reduced-motion, and non-audio
perception reviews of shipped surfaces still require human evidence. ACC-001
remains open. The initial repository slice is commit `4fb37be`. The earlier
acceptance scope also called for an Ableton Extension review. That artifact
will have its own review under the separate Ableton acceptance work.

### Fail-closed publication evidence

Commit `a445f36` added one tag-only `release-readiness` job consumed by all five
publication jobs. At that stage, four clean-host reports had to match the
exact version, complete commit, checksum-manifest digest, artifact hashes,
required checks, release signoff, and empty blocker set. Versioned REL-007,
OPS-001, GOV-001, and ACC-001 records also had to be accepted, approved, and
byte-bound to reviewed evidence. Fifteen adversarial gate tests and five
existing release contracts passed.

The current workflow builds on that change with two jobs. The first matches
the four unsigned native rehearsal reports and their reviewed record, the
stage-soak evidence, the governance exercises, and shipped-surface accessibility
evidence to the exact candidate. The second reads the protected environment's
approval history, requires a human reviewer independent of the runner's
initiator, and binds authorization to the candidate digest. The checked
records remain `not_ready`, so REL-007 and REL-008 are still open.

## Completed final repository wave

The final collision-partitioned wave assigned runtime diagnostic and recovery
facts to `neume-live`, native window outcomes to `neume-rt`, and pure text or
JSON projection to the CLI. Root retained TUI, book, plan, integration, and
commit ownership. The independent audit then drove three corrections through
those same owners: producer-order command cutoffs, destructive diagnostic
drain projection without sequence suppression, and non-droppable window-worker
completion. No agent staged, committed, changed branches, or introduced a
parallel authority.

The resulting callback diagnostic paths are bounded, nonblocking, and free of
formatting or I/O. Plugin lifecycle facts use attached or detached semantics;
only the native window manager reports actual native success. Runtime sequence
values are correlation identities, while the bounded queue owns admission
order and explicit overflow or coalescing evidence.

The full dependency-direction suite exposed one older SuperCollider example
that selected `neume-project` content from the `neume-live` package through a
development dependency. The executable example and its application acceptance
test now live at the CLI application edge, their user commands name that
owner, and `neume-live` no longer depends on `neume-project` in any manifest
section. The live crate continues to orchestrate already parsed values.

After this wave, no dependency-ready repository-only backlog item remains.
ABL-001/003/004 require the compatible beta and licensed SDK. ABL-005 requires
two physical peers and the remaining external acceptance topologies. HOST-002
requires a monitored performance. BRIDGE-002 needs hosted runner evidence. OPS-001,
REL-007/008, GOV-001, and ACC-001 require hardware, clean hosts, reviewed
human evidence, protected publication authority, or other external action.
The implementation is commit `ad0846d`.
