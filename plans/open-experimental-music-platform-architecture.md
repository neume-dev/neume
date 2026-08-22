# RFC: Strengthening Neume as an open experimental music platform

Status: proposed delta plan over the implemented system.
Audience: maintainers, contributors, package authors, and integration authors.
Last revised: 2026-07-31.
Companion backlog:
[`open-experimental-music-platform-backlog.md`](./open-experimental-music-platform-backlog.md).
Semantic foundation:
[`generalized-musical-architecture.md`](./generalized-musical-architecture.md).

## Executive decision

Neume already has a substantial composition and performance architecture. This
plan does not propose replacing it.

The generalized structural pipeline, theory packages, realization evidence,
live session runtime, built-in synthesis, plugin hosting, alternate-language
views, structural inspectors, multi-part exporters, persistence, performance
tests, and release construction are implemented. The next architecture phase
is integration and productization:

1. make the existing safe live-reparse path automatic and state-preserving;
2. make the existing source-module, native-package, and Wasm extension levels
   usable from an ordinary project;
3. extend the existing typed bus, device, mapping, MIDI-clock, OSC-output, and
   Link abstractions into bidirectional external control;
4. turn the existing CPAL input/output support into explicit, persistent
   audio-interface configuration with multichannel routing, latency evidence,
   and fault recovery;
5. connect Neume to Ableton Live through the new Extensions SDK for discrete
   Set transformations and through Link/Link Audio for synchronized real-time
   performance;
6. connect Neume to Pure Data, SuperCollider, and Csound as open sound engines
   instead of expanding Neume into a replacement for them;
7. extract only duplicated CLI/TUI inspection data and extend the existing
   JSON-RPC/headless command pieces into a reusable local boundary;
8. close the remaining whole-project portability and executable-bridge gaps;
   and
9. exercise the already-built distribution workflow in a public alpha with
   governance and stage evidence.

Neume's intended audience is the overlap around Pure Data, SuperCollider,
TidalCycles, Csound, Ableton Live, and computer-assisted composition:
experimental composers and electronic musicians who expect their tools to be
inspectable, scriptable, locally extensible, and interoperable.

The operating principle is “Neume with those systems,” not “Neume instead of
those systems.”

## Abstraction conformance standard

For this system, maximal abstraction means the strongest lawful abstraction
supported by the instances, not the largest shared interface. A beautiful
hierarchy has one owner per meaning, narrow inward-facing ports, explicit
composition, and adapters that remain at the edge. Reusing a word such as
“capability,” “state,” or “adapter” is not enough reason to unify two models.

The plan conforms to this dependency direction:

```mermaid
flowchart TB
    I["Interface shells: CLI, TUI, LSP, Python, Ableton Extension"]
    C["Composition kernel: package assembly, compile, trace"]
    A["Live application host: plan, query, commit"]
    P["Project assembly: specification -> deterministic lock"]
    S["Semantic algebras and immutable plans"]
    L["Performance model: Session, Project snapshot, live update plans"]
    R["Real-time ports: commands, pulse, typed buses, audio blocks"]
    E["Edge adapters: CPAL, MIDI, OSC, Link, plugins, SC, Pd"]

    I --> C
    I --> A
    I --> P
    A --> C
    A --> P
    C --> S
    A --> L
    L --> R
    E --> R
    E --> A
```

Evidence, provenance, diagnostics, capability declarations, and loss reports
cross these layers only by referencing the identity owned by the relevant
layer. They do not become a second domain model.

Normative abstraction rules:

1. **Values and laws stay with their semantic owner.** The application layer
   orchestrates them; it does not copy structure, realization, routing,
   project, or runtime records into an application-wide model.
2. **Ports are owned by their consumer.** CPAL, Link Audio, OSC,
   SuperCollider, and Pd implement the smallest inward-facing capability they
   need. There is no universal `Adapter` super-trait.
3. **Composition is preferred to umbrella interfaces.** Clock sampling,
   event transport, control discovery, audio streaming, lifecycle, and
   executable validation remain orthogonal facets because their laws and
   real-time constraints differ.
4. **A projection is pure and non-authoritative.** Endpoint, inspection, JSON,
   OSCQuery, and UI views derive from owner values and stable identities. They
   never store mutable control state or introduce protocol-only identities.
5. **External mutation is plan then commit.** Live reload, project restore,
   audio-device replacement, and Ableton Set editing prepare a typed plan,
   validate a revision/precondition, and commit atomically through the owning
   application/runtime API.
6. **Protocols terminate at the edge.** JSON-RPC, OSC, Ableton SDK handles,
   CPAL types, and downstream process details do not enter semantic or project
   records. They translate to application use cases or runtime ports.
7. **Every new shared abstraction needs witnesses.** Before adding a shared
   trait or DTO, name at least two real implementations/consumers, state the
   common laws, and add conformance tests. Otherwise keep the type local.
8. **Extraction must delete duplication.** A migration is incomplete while a
   CLI/TUI copy, second command handler, compatibility facade, or parallel
   registry remains.

The application layer is deliberately tiered, not one umbrella crate:

| Tier | Dependencies | Consumers |
| --- | --- | --- |
| generic composition kernel | `neume-package`, `neume-dsl`, and injected semantic/extension contracts; no concrete bundled package, Wasm engine, `neume-live`, `neume-rt`, CPAL, UI, or protocol dependency | custom/standard application assemblies |
| standard application assembly | generic composition kernel plus the selected bundled package crates and package-to-realization adapters | CLI offline commands, TUI, LSP, Python, live application host |
| live application host | composition kernel, project resolver, `neume-live`, owner-backed projections | TUI/live CLI, headless clients, OSC/application protocol adapters, Ableton handoff when permitted |

There is one generic `ApplicationCompositionRoot`; an assembly supplies its
package set. There are not generic and standard roots, and there is no
dependency-heavy application monolith. LSP and Python must not pull the live
audio/plugin stack merely to compile or inspect a composition.

This deliberately reconciles two older architectural statements with the
implemented repository. The crate-boundary ADR once said each top-level host
constructed the bundled registry. `neume-app` now owns the single generic
root type, while `neume-standard` owns the repository package selection and
process-wide assembly. The same ADR's phrase that `neume-devices` owns
device discovery is narrowed by the crate's implemented boundary and README:
`neume-devices` owns pure external-hardware profiles/capabilities, while
runtime I/O owns discovery. APP-001 and AUDIO-001 must update that ADR when
they land so both hierarchies tell the same story.

The persistent artifact hierarchy is also fixed:

| Artifact | Owns | References; does not duplicate |
| --- | --- | --- |
| project specification | declarative source roots, assets, profile selections, extensions, and adapter configuration | component manifests, device/audio profiles, native package identities |
| project lock | exact resolved identities, versions, digests, permissions, and licenses | project specification entries |
| existing `neume_live::Project` | captured mutable performance state | source identity/digest and resolved external requirements |
| project bundle | checked archive envelope and asset manifest | specification, lock, existing project snapshot, source, distributable assets, optional stems |

The Wasm `neume_ext_contract::Manifest` remains a component manifest consumed
by the `neume-ext` host. An audio profile remains audio configuration.
`neume_live::Project` remains a performance-state snapshot. None is widened
into another general project format.

The project specification and lock fulfill the generalized language ADR's
earlier promise of “project manifest and lock data”; they are not an
additional artifact beside that promise. “Project specification” is used here
to avoid confusing it with the already-implemented Wasm component
`Manifest`. EXT-001 updates the older wording and introduces exactly one
project-level specification.

Configuration follows a single-authority lattice:

| Layer | Authority |
| --- | --- |
| `.neu` source | musical topology and intent: buses, routes, mappings, inputs, clocks, scenes |
| project specification/profile references | stable environmental bindings and resource selections needed to realize that intent |
| invocation options | explicit ephemeral overrides only; never silently persisted as another default |
| negotiated runtime facts | actual device/configuration/capability state exposed as a read projection; never rewritten as requested configuration |

Resolution produces one effective configuration plus provenance for every
field. Precedence is deterministic, and a value cannot be independently
authored in two layers.

Conformance verdict: with the ownership and witness rules above, the target
hierarchy is conformant. The implementation is not allowed to claim
conformance merely because it creates more crates or traits; each backlog item
contains deletion, dependency-direction, or single-authority acceptance
evidence.

The following review applies that standard to every planned concept that
could otherwise become a broad shared abstraction:

| Planned concept | Abstraction decision | Owner, witnesses, and laws | Boundary that keeps it beautiful |
| --- | --- | --- | --- |
| generic composition kernel | extract the existing `ApplicationCompositionRoot`; do not invent another root | application composition; standard and external/custom assemblies; one immutable package snapshot and deterministic traced scheduling | owns orchestration only, imports semantic values, and has no live/audio/UI/protocol or concrete-package dependency |
| standard application assembly | concrete composition, not a new abstraction tier or root type | repository applications that select the bundled packages | selects packages and boundary adapters, then constructs the generic root |
| project specification, resolver, and lock | one shared persistent configuration authority | CLI/project loader, LSP metadata, live host, and bundle packer; deterministic resolution, exact identity, per-field provenance | references component manifests/profiles and never captures mutable performance state |
| component manifest/ABI contract | conditionally extract the existing contract only if metadata consumers otherwise depend on Wasmtime | current Wasm host and metadata-only project/LSP consumers; identical ABI identity and validation | the execution host depends inward; no copied manifest schema and no general extension catalog |
| owner-backed inspection projections | share only demonstrated UI-shaped duplication | CLI and TUI, later application queries; stable owner identity and frozen-revision consistency | semantic records remain authoritative and endpoint discovery is separate |
| endpoint namespace | pure projection, not a service-owned model | OSC/OSCQuery, UI/headless control, and adapter integrations; paths derive from owner identity and writes lower to owner operations | contains no mutable values, runtime command copies, or protocol-only identities |
| live application command/query port | one consumer-owned application boundary | TUI/live CLI, independent headless clients, and the Ableton handoff if permitted; revision preconditions, plan/commit, bounded subscriptions | protocol framing stays outside and the audio-thread `Command` remains internal |
| audio catalog/profile | extend the audio owner rather than create a backend-neutral replacement | CPAL open/switch, project configuration, and endpoint projection; requested versus negotiated facts and explicit fallback | CPAL remains the implemented backend and control merely projects descriptors |
| block/rate/drift adaptation | one small real-time primitive set with two concrete uses | split-clock CPAL input/output and Link Audio; bounded buffering, declared latency, measured drift | lives with audio timing, not Link or Ableton, and does not absorb transport/session semantics |
| score-export requirement/loss envelope | adapt the existing structural-loss/audit and exporter diagnostics behind only the target-independent envelope | MIDI/MPE, MusicXML, Reaper, and LilyPond; explicit target, stable ordering, and no silent loss | existing target-owned details remain authoritative; no copied loss list, and the envelope is not reused as bridge, adapter-health, or project-requirement evidence merely because all are called “loss” |
| Live Set DTO | keep local to the Ableton structural boundary | Ableton reader and patch applier; stable Set revision and explicit loss before commit | no universal DAW model, SDK handles, transport fields, or `Project` variant |
| SC and Pd support artifacts | compose existing ports; add no common host abstraction | each integration uses the OSC workers, endpoint identities, scheduled events, and project adapter configuration it actually needs | lifecycle and target details remain integration-local; Csound stays executable evidence |
| project bundle | checked envelope, not another state model | packer and unpacker; digest/path safety and byte-equivalent embedded documents | references specification, lock, snapshot, source, assets, and stems without translating them |
| executable bridge claims | extend the existing `EvidenceManifest` | bridge declaration and pinned runner; a missing runner is never execution evidence | live-adapter health and lifecycle do not enter the language-evidence registry |
| Link Audio | optional capability on the existing Link provider artifact, not an Ableton SDK abstraction | publishing and subscribing audio peers; shared provider identity/session/lifecycle | reuses audio timing primitives and never polls or imports the Extensions SDK |

Any implementation choice that contradicts the rightmost column requires an
architecture amendment, not an incidental backlog interpretation.

## Implementation audit

The following audit is normative for this plan. Backlog work must begin from
these implementations and may not create parallel replacements.

### Semantic and application pipeline

| Implemented foundation | Evidence | Remaining delta |
| --- | --- | --- |
| Theory-neutral structure, typed transforms, realization, correspondence, provenance, and materialization plans | `neume-structure`, `neume-transform`, `neume-realize`, and the implemented generalized architecture ADR | no kernel redesign |
| Certified package contracts and immutable registry snapshots | `neume-package`; downstream fixture in `crates/neume-package/tests/fixtures/external-tradition` | project-level activation and tooling |
| Bundled tonal, counterpoint, serial, spectral, modal, and cyclic packages through one generic root | `neume_app::ApplicationCompositionRoot`, `neume-standard`; 70/70 cross-theory acceptance matrix | expose the same root to Python and headless clients |
| Package-aware scheduling with retained structural results | `ApplicationCompositionRoot::schedule_traced`; CLI/TUI/LSP use `neume-standard` | expose the same root to Python and headless clients |

The application root is public from `neume-app`. CLI, TUI, and LSP consume the
standard selection without interface-crate dependency cycles. Python migration
remains separately tracked.

### Live editing and real-time runtime

| Implemented foundation | Evidence | Remaining delta |
| --- | --- | --- |
| Last-known-good source recovery | `neume-tui::App::reparse` stores diagnostics and leaves the active runtime unchanged on parse/schedule failure | visible revision status and automatic triggering |
| Sparse per-voice schedule diff | `neume_live::swap::{diff, ScheduleDelta, VoiceDelta}` | no replacement |
| Cut, quantized-boundary, and crossfade policies | `SwapPolicy` and schedule-swap tests | expose policy in normal live workflow |
| Control-thread preparation and bounded callback application | `LiveRuntime::apply_delta`, `prepare_schedule_swaps`, fixed pending-swap capacity, off-thread teardown | end-to-end edit latency measurement |
| Full session/plugin replacement | `load_session_with_plugins` | preserve safe mutable state across structural reloads |
| Performance logs and deterministic replay | `neume-live::perf_log`, `neume replay` | include external-control/adapter lifecycle events |
| Callback telemetry and regression gates | runtime metrics, TUI CPU/dropout status, `performance_invariants.rs`, `performance_regression.rs`, performance workflow | real-device/plugin soak evidence |

Reparse currently occurs on save, explicit `:parse`/Alt-r, and source-mutating
pickers. It is not a general debounced keystroke or watched-file loop.

The current performance suite already gates:

- 24-voice scheduling at 50 ms p95;
- 128 exact package lookups at 2 ms p95;
- a five-cycle realization at 50 ms p95;
- a topology-stable Tidal edit at 2 ms p95;
- callback work against the physical block period;
- offline render throughput; and
- zero-allocation sustained scheduler/synth workloads.

New live objectives must extend those baselines with complete
edit-to-accepted-swap timing. They must not invent weaker replacement
benchmarks.

### Routing, control, devices, and clocks

| Implemented foundation | Evidence | Remaining delta |
| --- | --- | --- |
| Typed wiring diagrams | `neume-bus::TypedBus`, `PortKind`, colored-operad composition and schemas | project endpoint namespace and discovery projection |
| Device identity, port roles, channel layouts, CC/NRPN capabilities, LED grids, and CV pairings | `neume-devices::DeviceProfile` and resolver | adapt profiles into one inspectable endpoint tree |
| DSL surfaces and mappings | `surface`, `mapping`, `input`, `route`, parameter mapping, TUI mapping commands | unify inspection and persistence; do not invent a second mapping language |
| MIDI input/output and clock master/slave | `neume-rt`, `neume-live`, `PulseClock`, MIDI-clock PLL | namespace projection and ensemble workflow |
| Unified internal/MIDI/Link beat authority | `PulseClock`, `PulseSource`, `ClockAuthority` | ship or document a usable separately licensed Link provider |
| Bounded OSC output worker | `neume_rt::osc_out::OscSink`; OSC bus routing | OSC input, bundles/timetags, discovery, and mapping |

The control architecture will extend these carriers. A new generic control
hierarchy is justified only for metadata not representable by `PortKind`,
`TypedBus`, `DeviceProfile`, existing mapping ASTs, or runtime commands.

### Physical audio interfaces

| Implemented foundation | Evidence | Remaining delta |
| --- | --- | --- |
| CPAL output with default or name-matched device selection | `neume_rt::audio_out::AudioSink`; CLI listing; TUI `:audio-device` | stable device/config selection rather than names plus backend defaults |
| State-preserving output-device replacement | `LiveRuntime::switch_audio_device` retains `AudioWorld` and telemetry and retains the old sink object if opening the replacement fails, after stopping transport | resume/failure policy, hot-plug recovery, and a visible transition report |
| CPAL input and bounded recording path | `neume_rt::audio_in::AudioInput`, whole-frame ring writes, overflow count, `LoopRecorder` | named input selection, channel maps, and input/output clock relationship |
| Device-format adaptation | f32/i16/u16 callbacks; mono mixdown; stereo front-pair output with other hardware channels silenced | explicit sample-rate/buffer negotiation and multichannel bus routing |
| Callback health publication | monotonic underrun count, CPU load, stream-failed latch | measured round-trip/device latency and backend fault classification |

Neume already communicates with ordinary audio interfaces. The weakness is
that the communication surface is consumer-stereo oriented. A stage-capable
audio endpoint must identify the backend and device independently of its
display name; enumerate supported channel/configuration ranges; persist an
explicit input/output profile; map typed buses to named hardware channels; and
report negotiated sample rate, buffer size, measured latency, drift, xruns,
disconnects, and recovery.

Input and output may be separate devices and therefore separate hardware
clocks. The application must either use one duplex clock, perform a tested
bounded asynchronous sample-rate conversion/drift correction, or reject the
configuration. It must never assume two nominally equal sample rates share a
clock.

### Ableton Live

Ableton now exposes two new but different integration opportunities:

| Surface | Official capability | Neume role |
| --- | --- | --- |
| Extensions SDK public beta | JavaScript/TypeScript tools invoked for a discrete task can read and edit Set structure including tracks, clips, MIDI, devices, parameters, and tempo | a thin open-source Live Extension passes a selected, revisioned Set fragment through whatever local handoff the audited SDK permits, previews a semantic transformation, and applies an explicit patch |
| Link | shared tempo, beat, phase, and optional start/stop intent | the existing `PulseClock`/`LinkSync` provider boundary |
| Link Audio | discovered audio channels can be sent and received between Link peers with beat-time and latency metadata | optional real-time Neume track/bus/master send and Live return/input paths |

The Extensions SDK is not a real-time performance API. Ableton documents
Extensions as one-shot tasks and explicitly excludes real-time audio
processing, real-time MIDI processing, background processing during playback,
sample/event-accurate work, and reacting continuously to the playhead. Neume
therefore uses Extensions for structural exchange and user-approved Set edits;
Link, Link Audio, MIDI/MPE, plugins, and audio interfaces remain the live
carriers.

The SDK is currently beta and its detailed package is distributed through
Ableton's beta program. The first implementation step is a licensed capability
audit against an installed SDK, not guessed endpoint names. Neume will keep an
SDK-versioned capability matrix and fixture schemas in the repository without
redistributing restricted Ableton material.

Ableton's public material describes these as Extensions SDK APIs and says the
web stack is approachable with AI coding assistants; it does not publicly
document a separate model-inference service. If the installed beta SDK names
additional AI/agent-specific endpoints, the capability audit records them
explicitly. Neume's architecture does not require a model: an AI agent may
request the same typed, previewable, revision-checked operations as any other
client.

Normative external references for this plan are the
[Extensions announcement](https://www.ableton.com/en/blog/introducing-extensions-sdk/),
[Extensions FAQ](https://help.ableton.com/hc/en-us/articles/27303428331420-Ableton-Extensions-FAQ),
[public beta landing page](https://ableton.github.io/extensions-sdk/),
[Link Audio API documentation](https://ableton.github.io/link/), and
[Link Audio operational FAQ](https://help.ableton.com/hc/en-us/articles/25425913328924-Link-Audio-FAQ).
The checked capability matrix pins the versions actually tested because these
surfaces are still changing.

### Sound and external engines

| Implemented foundation | Evidence | Remaining delta |
| --- | --- | --- |
| Zero-setup built-in synthesis | subtractive, six-operator FM, mipmapped wavetable, sample voices, tuned gestures, electronic/acoustic/world drum models, extensive presets | quality review may continue, but no foundational synth rewrite |
| Built-in effects, routing, groups, sends, meters, recording, and audio clips | `neume-dsp`, `neume-live`; golden WAV and cross-feature suites | portable asset packaging and stems |
| CLAP/VST3 discovery, hosting, parameters, automation, MIDI, native windows, presets, and latency | `neume-rt`, `neume-live`, plugin integration tests | opaque plugin-state persistence where supported; CLAP preset gap |
| MIDI, MPE, OSC, CV, and device targets | DSL bus targets and runtime adapters | first-class open-engine workflows |

Neume does not need a universal synthesis graph to compete with SuperCollider
or Pure Data. It needs well-specified adapters that preserve event, tuning,
gesture, control, timing, and loss evidence.

### Extensions

Neume already has three extension levels:

| Level | Existing mechanism | Intended use | Remaining delta |
| --- | --- | --- | --- |
| source-local | `.neu` imports, exports, modules, macros, recipes, transforms, handlers | Pd-abstraction-like local reuse | project specification, discovery, scaffolding, and project-wide editor indexing |
| native semantic | downstream Rust crates implementing `neume-package` | new structural models, notation, analyses, constraints, policies, and realizers | supported custom-application build path; no runtime dynamic-loading claim |
| sandboxed portable | `neume-ext` fuel/memory/output-bounded Wasm transforms and stateful generators | distributable pattern operations | application activation, project locking, guest SDK, and optional additional pure component kinds |

The Wasm host already:

- rejects ambient imports;
- uses fresh fuel-metered stores;
- limits component, memory, table, instance, payload, event, argument, nesting,
  and state sizes;
- canonicalizes NaNs;
- validates all returned events and progress; and
- adapts transforms and generators into existing registries and
  `TimePattern`.

The gap is not “build a Wasm sandbox.” The gap is making it reachable from a
composition and release artifact.

The component manifest/ABI identity is a lightweight contract used by project
resolution, editor indexing, and the Wasm host. If the dependency audit shows
that reading this contract pulls the Wasm engine into metadata-only clients,
extract the existing contract into a smaller owner and make `neume-ext` depend
on it. Do not copy the manifest schema into the application or LSP.

Native packages and Wasm components deliberately have different trust and
semantic power. The UI may catalog both, but the architecture must not pretend
they are interchangeable binaries.

### Inspection and semantic routes

| Implemented foundation | Evidence | Remaining delta |
| --- | --- | --- |
| CLI structure, analysis, candidate, selected-path, cost, provenance, audition, and source-provenance views | `neume-cli::inspect` and integration tests | shared typed projections and stable JSON for external clients |
| TUI regions, analyses, derivation, realization candidates, rejections, manual anchors, playback, scope, spectrum, LUFS, MIDI monitor, plugin pane | `StructureViewState`, `RealizationEditorState`, TUI widgets | extract rather than duplicate their read models |
| Foreign editable capability routes with incremental tree-sitter state and playback highlighting | `neume-foreign`, `neume-tui` | broaden route-specific downstream corpora without conflating local and external evidence |
| Structural history, diff, merge, blame, bisect, and olog queries | `neume-history`, `neume-olog`, CLI | expose through shared application inspection where useful |

There is already a stdio JSON-RPC implementation in `neume-lsp` and a
deterministic headless command/replay path in `neume-live` and `neume-cli`.
Neither currently owns live application commands or shared runtime
projections. The remaining work is to factor or extend those pieces, not to
introduce another protocol stack or a new visual client.

### Bridges and interchange

| Implemented foundation | Evidence | Remaining delta |
| --- | --- | --- |
| Revision 8 separates grammar, exact source, capability-indexed route laws, complement and loss, downstream parse, and downstream execution evidence | `neume_foreign::EvidenceManifest`, route-law tests, and optional downstream runners | extend named corpora without borrowing claims across layers |
| Explicit typed complements and route-scoped loss reports | score, pattern, transform, tuning, routing, automation, and harmony route tests | extend target-specific loss coverage where useful |
| Sparse semantic routes across Neume, LilyPond, ABC, SuperCollider, Csound, Tidal, Tidal Mini, MusicXML, SMF, and SCL | capability-specific codecs, document-route discovery, and ambiguity tests | broaden only where a lawful shared focus exists |
| Multi-voice MIDI, MPE, MusicXML, and Reaper export | `neume-cli::export` and multi-voice tests | documentation correction, multi-voice LilyPond, shared report envelope with target-owned loss details |
| Project snapshots with mixer, sends, effects, plugin parameter overrides, takes, groups, click, synth programs, meter, and source digest | `neume-live::Project` and edge-case tests | portable bundle, local dependency lock, opaque plugin state where available |
| Offline master rendering and persisted audio takes | `neume play --output`, `render_offline`, audio-clip tests | one-command stems and asset manifest |

The current CLI reference incorrectly says every export invocation selects
exactly one voice. The implementation already emits multiple voices for MIDI,
MPE, MusicXML, and Reaper. Correcting that documentation is the first
interchange task.

### Distribution, documentation, and governance

| Implemented foundation | Evidence | Remaining delta |
| --- | --- | --- |
| Cross-platform native archives, Python wheels, target-specific VSIX, Rust packages, documentation archive, checksums, and publication jobs | `.github/workflows/release.yml` and related workflows | exercise and publish the first tag |
| Installed-artifact tests and coherent version checks | release workflows and `RELEASING.md` | clean-host alpha rehearsal |
| Five-minute first-sound tutorial, full microhouse tutorial, theory/tradition tutorials, examples, reference, how-tos | book and executable example suites | installed-artifact wording and open-engine tutorials |
| Contribution, clean-break, dependency/license, and release policies | `CONTRIBUTING.md`, `DEPENDENCY_POLICY.md`, `RELEASING.md` | code of conduct, security policy, governance, package/community review |

The audited checkout has no release tag, Code of Conduct, security policy, or
governance document. Accessibility has not been audited as a release claim.

## Redundancy audits

This audit was performed after the first delta plan was written. It records
where that backlog still implied greenfield work over an existing foundation.

| Proposed area | Existing implementation found | Disposition |
| --- | --- | --- |
| composition/application layer | public `neume_app::ApplicationCompositionRoot`, with the repository selection in `neume-standard` | migrate Python; do not create a second compiler or root |
| prior project-manifest and composition-root plans | the language ADR already promises one project manifest/lock; the crate ADR's per-host-root and device-discovery wording predates the implemented centralized root and current `neume-devices` boundary | fulfill and reconcile those promises in APP-001/EXT-001/AUDIO-001; do not create a second project descriptor, restore per-host assembly, or move runtime discovery into profile data |
| live replacement | last-known-good TUI reparse, sparse `ScheduleDelta`, swap policies, full session replacement | add automatic triggers, measurement, and state transfer to the same path |
| replay | `neume-live::perf_log`, `neume replay`, and deterministic headless command application | extend the logged event vocabulary and fixtures; do not build another replay engine |
| extensions | working source modules, downstream native-package fixture, WIT examples, and bounded `neume-ext` host | add project activation, lock, indexing, and reusable scaffolding around those assets; do not rebuild the sandbox or add a parallel extension catalog |
| control protocol | typed buses/mappings plus LSP stdio JSON-RPC | project existing identities and reuse/factor JSON-RPC framing; do not assume a second daemon |
| audio I/O | CPAL input/output, output listing/switching, format callbacks, recording, and telemetry | generalize configuration and routing; do not replace CPAL or callback mechanics |
| rate conversion | `ClipPlayer` has fixed-source Hermite resampling for asset playback; no asynchronous clock-domain converter or drift controller exists | AUDIO-004 adds only bounded clock-domain adaptation and ABL-005 consumes the same primitives; do not widen or duplicate clip playback |
| offline rendering | shared `render_offline_inner`, one block-by-block `AudioWorld`/`MixDown` path, per-track work buffers/meters, group/send buses, and master output | expose explicit stem taps from the existing mixer traversal; do not add a stem scheduler, renderer, or per-stem re-render path |
| inspection | rich CLI/TUI/LSP/Graphviz views | extract only duplicated read data; a new visual inspector is not committed work |
| plugin state | VST3 readable/writable host streams, processor-to-controller state sync, and preset restore | expose VST3 capture to project persistence; add CLAP state only through its supported extension |
| diagnostics | source/runtime/project diagnostics, performance logs, and replay artifacts | make required soak/release artifacts redaction-safe; defer a separate support-bundle product until user evidence requires it |
| Ableton transport | no SDK integration; SDK transport permissions are not yet locally audited | keep the Set schema transport-neutral and choose the handoff only after ABL-001 |

The first redundancy pass removed four standalone items:
extension-catalog aggregation is folded into activation and projections;
Ableton live/discrete separation is an acceptance rule on the two adapters;
the optional visual inspector is deferred; and a diagnostic-bundle product is
deferred.

The abstraction-conformance pass removed three more:

- PROJ-003 duplicated snapshots, deltas, subscriptions, negotiation, and
  backpressure already required by CTRL-004, so the query and command sides
  now form one application port and one protocol adapter;
- HOST-001 proposed an umbrella adapter contract over in-process plugins,
  real-time network engines, patches, and offline executables whose laws and
  lifecycles do not match, so integrations now compose existing
  capability-specific ports; and
- HOST-004 duplicated the Csound executable validation already owned by
  BRIDGE-002, so Csound remains a foreign executable profile unless a future
  live integration presents distinct requirements.

The companion backlog therefore contains 41 open deltas, not 48.

The completed generalized-architecture and completion backlogs were treated
as implemented foundations, not sources of new work. The independent pass
also found that this backlog's first release IDs collided with completed
`REL-001`/`REL-002` tasks; the new work now continues the existing release
sequence as `REL-007`/`REL-008`.

The final independent redundancy pass checked the remaining adjacent work:

| Adjacent items | Non-overlapping authority |
| --- | --- |
| APP-001 and PROJ-001/002 | application assembly/use cases versus pure owner-backed read views |
| EXT-001 and XCH-003 | declarative specification/resolution lock versus archive envelope |
| AUDIO-001 and CTRL-001 | authoritative audio descriptors versus a read-only endpoint projection |
| AUDIO-004 and ABL-005 | one reusable block/rate/drift adaptation implementation versus its Link Audio consumer |
| CTRL-003 and CTRL-004 | OSCQuery protocol adapter versus transport-independent application command/query port |
| ABL-002 and `neume_live::Project`/foreign views | Live-specific boundary DTO versus performance snapshot and language views |
| HOST-002 and BRIDGE-002 | live OSC/server integration versus execution of emitted SuperCollider source in evidence CI |
| XCH-001 and BRIDGE-002 | target emission/loss reporting versus invoking the actual LilyPond executable |
| XCH-002 and existing offline rendering | optional track/group/send/master taps in the existing `MixDown` block traversal versus a forbidden second renderer or repeated per-stem session render |
| LIVE-004 and OPS-001 | deterministic virtual edit replay/soak versus real hardware/plugin/network stage evidence |
| REL-007 and REL-008 | exact-artifact rehearsal versus the irreversible publication action |

No other remaining pair plans a second owner, transport, state store, project
format, renderer, runtime, or evidence registry.

## Remaining weakness register

Only these deltas are in scope for the companion backlog.

| ID | Remaining weakness | Existing implementation to strengthen |
| --- | --- | --- |
| D01 | Live source changes are safe but normally manual; full reloads do not have a documented state-transfer contract | TUI `reparse`, `ScheduleDelta`, `SwapPolicy`, `Project` apply logic |
| D02 | Python bypasses the package-aware root now owned by `neume-app` and assembled by `neume-standard` | `ApplicationCompositionRoot`, `neume-standard`, `neume-py` |
| D03 | Local reuse, native packages, and Wasm extensions exist but do not form a project-level activation workflow | DSL import resolver, `neume-package`, `neume-ext`, device profile directories |
| D04 | External control has strong typed routing, mapping, MIDI, and clock pieces but OSC is output-only and no discoverable namespace exists | `neume-bus`, `neume-devices`, DSL mappings, `OscSink`, `PulseClock` |
| D05 | Dedicated synthesis and plugins are strong, but Pure Data/SuperCollider are not live partners and Csound lacks actual executable evidence | existing bus targets, foreign views, OSC output, plugin adapter conventions |
| D06 | Inspection is rich but UI-local; LSP JSON-RPC and interface handlers do not yet expose one reusable live application command/query port | CLI inspectors, TUI `Snapshot`/`StructureViewState`, `neume-lsp`, `LiveRuntime`, composition root |
| D07 | Multi-part interchange is mostly implemented, but docs are stale and LilyPond, stems, bundle portability, asset locking, and plugin state remain uneven | multi-voice exporters, offline render, `.neume-project`, take persistence |
| D08 | Bridge law evidence is strong but does not prove emitted programs run in the actual downstream tools | `EvidenceManifest`, grammar/view corpora |
| D09 | Performance and callback evidence is strong, but long real-device/plugin/network sessions are not release evidence | performance workflow, runtime telemetry, golden audio |
| D10 | Release construction and onboarding are implemented but have not survived a public tag and clean-user feedback | release workflow, install guide, first-sound tutorial |
| D11 | Open-source governance, package review, security reporting, and cultural-model review are incomplete | contributor/dependency/release policies and package modeling-limit metadata |
| D12 | Keyboard-rich TUI, machine-readable CLI, LSP/VS Code, and Graphviz views exist, but accessibility across shipped interfaces is unverified | TUI, CLI, LSP/VS Code, Graphviz/olog output, future Ableton Extension |
| D13 | CPAL input/output works, but selection is name/default based and lacks persistent configuration, multichannel hardware routing, duplex-clock/latency evidence, and hot-plug recovery | `AudioSink`, `AudioInput`, `LiveRuntime::switch_audio_device`, `TypedBus`, runtime telemetry |
| D14 | Native Link Audio now has localhost evidence, but Neume has no audited Ableton Extensions SDK integration and lacks the remaining Link Audio acceptance evidence | `ApplicationCompositionRoot`, headless projections/commands, `PulseClock`, `LinkSync`, typed buses, bounded audio adaptation |

## Goals

### G1. Automatic use of the existing live-swap architecture

Add opt-in debounced TUI reparsing and watched-file updates. Preserve
last-known-good behavior. Measure the complete edit-to-prepared-swap and
edit-to-boundary-commit path using the existing performance harness.

For schedule-only changes, retain the existing sparse delta path. For
structural changes, prepare a full replacement off-thread and transfer safe
mutable state by stable name/identity using the same concepts already proven
by project application.

### G2. One composition kernel beneath one optional live host

Move application composition out of the command-line ownership layer if the
dependency audit confirms that doing so removes the current inversion.

The generic composition kernel owns only:

- caller-supplied package assembly;
- file/import loading orchestration through the existing DSL resolver;
- invocation of the existing parse, elaboration, traced-scheduling, and
  schedule owners; and
- assembly from injected package and extension registries.

A separate standard application assembly selects bundled packages and supplies
their application-level realization adapters to that same root; custom
assemblies use the same `assemble` path. LSP, Python, offline CLI commands,
TUI, and the live host share the resulting assembly. The optional live
application host sits above it and `neume-live`; it owns live-update
orchestration and the high-level command/query port. This is an extraction of
existing application logic, not
another compiler, registry, root, project model, runtime-command enum,
read-model universe, or reason for editor/offline clients to depend on the
audio stack.

### G3. Project-level extension environment

Add one small project specification and deterministic lock over existing
mechanisms:

- `.neu` module roots and imports;
- Wasm component plus manifest files;
- device-profile directories;
- external-engine adapter configuration;
- referenced assets; and
- native package set supplied by the selected application build.

The specification references, rather than embeds, each Wasm component
manifest and audio/device profile. The lock records resolved identities,
content digests, capability/ABI versions, licenses, and permissions. Local
paths work offline and require no registry. The existing
`neume_live::Project` remains the mutable performance snapshot.

Native Rust packages remain compile-time components of an application build
until a safe and supportable native dynamic ABI is separately proven. The
project environment must report that boundary honestly.

### G4. Bidirectional control by generalizing existing carriers

Build a discoverable, read-only control projection from:

- `TypedBus` and `PortKind`;
- device profiles and firmware capabilities;
- DSL surfaces, mappings, inputs, routes, scenes, and commands;
- plugin and built-in synth parameters;
- transport and `PulseClock`; and
- adapter-owned controls.

Endpoint paths are derived from existing identities; the projection never
becomes a second control-state store. OSC input is decoded and validated on a
worker, then lowered into existing runtime commands. OSCQuery-compatible
metadata exposes the same projection.
Loopback is the default. No network decode or allocation moves onto the audio
callback.

### G5. Open sound-engine integrations

Implement reference integrations in this order:

1. SuperCollider, using its established OSC/server culture;
2. a small editable vanilla Pure Data patch over OSC; and
3. Csound executable/offline validation.

SuperCollider and Pd compose the existing OSC transport, endpoint projection,
scheduled events, mappings, and runtime lifecycle operations. They do not
implement a new universal host interface. Csound remains an executable/offline
foreign profile validated by bridge evidence; it becomes a live adapter only
if a separate live use case is later demonstrated.

The foreign language view, downstream executable profile, and live adapter
remain different capabilities.

### G6. Shared inspection and headless control

Extract only stable data duplicated by existing CLI render inputs and TUI read
models, leaving semantic records in their current owning crates. Define one
in-process application command/query port from existing use-case handlers;
protocol adapters lower its validated application commands to
`LiveRuntime` methods and the existing internal runtime `Command`. The
real-time command enum is not a public wire protocol. Expose the port by
factoring the existing stdio JSON-RPC framing only where that framing fits,
with versioned snapshots/deltas, revision preconditions, subscriptions, and
backpressure. Do not create a second service protocol.

### G7. Finish whole-work portability

Keep the existing multi-voice export path. Add:

- truthful documentation and regression tests around current behavior;
- multi-voice LilyPond or an explicit scoped reason not to provide it;
- per-track/group/send/master stem taps from the existing
  `render_offline_inner` and `MixDown` block traversal, using one frozen
  schedule/session and timing origin;
- a portable archive envelope containing the project specification, existing
  project snapshot, project lock, source, distributable local modules/Wasm,
  assets, and checksums;
- plugin/device/adapter requirements without proprietary binaries; and
- project-visible VST3 capture by exposing the host's existing state streams,
  and CLAP state only where its supported extension can be hosted safely.

Every score/export target returns an explicit report with a small shared
target/support envelope. Existing target-owned structural-loss values, audit
enums, and exporter diagnostics are adapted into it without copied authority;
new target details stay target-owned. The envelope is not widened to cover
bridge execution claims, adapter health, or project dependency resolution.

### G8. Extend bridge evidence rather than replacing it

Add separate downstream-parse and downstream-execute evidence to the current
`EvidenceManifest`. It records whether emitted output:

- is an editable view only;
- parses in the downstream tool; or
- executes in a named downstream environment.

The existing grammar, syntax, semantic-view, structural-lens, complement, and
loss evidence remains authoritative for its current claims. Live-adapter
health and lifecycle evidence stays with the adapter integration; a foreign
language manifest does not become the universal evidence registry.

### G9. Treat the audio interface as a typed stage endpoint

Extend CPAL support with an audio-owned device/configuration catalog and a
persisted audio profile. The catalog is authoritative; the control namespace
only projects it. A profile selects backend, stable device identity when the
backend offers it, input/output devices, sample rate, buffer size, sample format,
channel roles, bus-channel mappings, and recovery policy.

The live runtime opens a prepared configuration atomically. It reports the
actual negotiated configuration and never silently falls back to a different
device, channel map, rate, or buffer. Multichannel output routes existing
tracks/groups/sends/masters to declared hardware channels; it does not make the
built-in synth itself responsible for hardware layout.

Full-duplex configurations declare their clock relationship. Round-trip
latency calibration and long-run drift/xrun measurements become stage
evidence.

### G10. Make Ableton a first-class structural and live peer

Ship an open-source TypeScript Ableton Extension, subject to the SDK license,
as a thin client of Neume's live application port. ABL-001 first determines
whether the permitted handoff is loopback JSON-RPC, a child process, file
exchange, or another documented local mechanism; the architecture does not
guess. The Extension supports selected-scope import,
analysis/generation/transformation, preview, and revision-checked application
as one undoable user action where the SDK permits.

The exchanged value is a Live-specific, SDK-decoupled boundary DTO, not a
universal DAW or Neume project model. It covers tracks, scenes/arrangement
spans, clips, MIDI and MPE notes, tempo/meter/tuning, automation,
device/parameter requirements, and audio-asset references only to the extent
the installed SDK exposes them.
Every unsupported or lossy field is reported before application.

For live use, add an optional Link Audio provider beside the existing Link
provider. It publishes named Neume tracks/buses/master and receives selected
Live channels through bounded, sample-rate-aware buffers. Beat mapping uses
the same captured Link session state as local rendering. The Extension SDK is
never placed in this path.

### G11. Public-alpha and stage evidence

Use the existing release workflow. Before the first tag:

- install artifacts on clean supported hosts;
- run first-sound, TUI, render, Python, editor, package, audio-interface,
  Ableton, and external-engine smoke workflows;
- run a scoped long-duration session with real devices/plugins/network
  control; and
- publish known limits, security reporting, governance, and accessibility
  findings.

No hosted account, cloud registry, or network telemetry is introduced.

## Non-goals

1. Replacing the generalized musical architecture or its 70/70 package
   activation path.
2. Replacing the current live runtime, scheduler, synth, plugin hosts,
   inspectors, bridge registry, exporters, project format, or release
   workflow with parallel systems.
3. Building a DAW timeline, piano roll, general staff editor, or full visual
   patching language.
4. Reimplementing the synthesis languages of Pure Data, SuperCollider, or
   Csound.
5. Claiming arbitrary foreign programs share one universal semantic route.
6. Runtime dynamic loading of native Rust packages without an explicit ABI,
   safety, and distribution decision.
7. Network, filesystem, clock, or ambient randomness authority for Wasm by
   default.
8. Parsing, realization, extension execution, network decode, plugin
   discovery, serialization, allocation growth, or blocking I/O on the audio
   callback.
9. A required central package registry, cloud account, or remote telemetry.
10. Simultaneous distributed source editing in the first phase.
11. Driving Ableton's Extensions SDK as if it were a continuous or
    sample-accurate control surface.
12. Hiding CPAL negotiation, audio-device fallback, clock mismatch, channel
    remapping, or Link Audio latency from the operator.
13. Requiring an AI model or cloud service for Ableton integration. Neume is
    the deterministic semantic engine; an AI client is optional.

## Design rules

### R1. Delta over replacement

Every backlog item names the existing type, module, command, test, or workflow
it extends. “Create a new subsystem” without a deletion or extraction map is
not an acceptable implementation description.

### R2. One canonical semantic path

All clients use the same package snapshot, compiler, realization boundary,
schedule, session construction, and retained provenance.

### R3. Preserve the real-time boundary already proved

Control workers prepare immutable or fixed-capacity updates. Callback changes
must retain zero-allocation and bounded-overload tests and must not weaken the
physical callback-period gate.

### R4. Existing identities drive state retention

Source, structural, realization, schedule, track, bus, plugin, and project
identities are reused. Endpoint paths are derived from those owners. Do not
add endpoint-, UI-, or protocol-only identity systems.

### R5. Existing mapping and bus models are the control kernel

External namespaces adapt to `PortKind`, `TypedBus`, device capabilities,
surface/mapping ASTs, and application use cases that lower to runtime
commands. Transport-specific metadata may extend the projection, but cannot
bypass it or expose the internal real-time command enum as a wire format.

### R6. Three extension levels stay explicit

Source modules, native semantic packages, and sandboxed Wasm have different
trust and power. Discovery can unify their presentation, not their execution
semantics.

### R7. Bridge evidence remains claim-specific

Grammar laws, exact source preservation, semantic route laws,
structural lenses, and executable acceptance are separate evidence fields.
Live-adapter lifecycle/health evidence remains with its integration.

### R8. Local first

Projects, modules, locks, Wasm components, profiles, docs, and diagnostic tools
work from local files. A future index is optional metadata, not an authority
required to make music.

### R9. No silent loss or fallback

Unsupported target capabilities, full-reload resets, dropped/coalesced
controls, missing assets, changed plugins, and last-known-good fallback are
visible and machine-readable.

### R10. Prerelease clean breaks remain clean

When extracting application ownership or revising project/extension formats,
migrate all repository callers and delete the superseded path. Do not build a
compatibility facade for unreleased shapes.

### R11. Audio configuration is negotiated data

Audio backend, device identity, input/output configuration, channel map,
latency, and clock relationship are explicit application data. Display-name
substring matching remains a convenience selector, not persisted identity.

### R12. DAW edits are revisioned transactions

An Ableton Extension reads a bounded selection and its revision, requests a
pure Neume plan, previews requirements/losses, and applies only if the Set
precondition still holds. Live owns the Set and its undo history. Neume never
performs an invisible series of partially applied endpoint calls.

## Target ownership changes

| Responsibility | Existing owner | Planned delta |
| --- | --- | --- |
| package-aware application assembly | `neume-app`, `neume-standard` | migrate Python and headless consumers to the existing one-root hierarchy without adding live dependencies |
| sparse live update | `neume-live`, orchestrated in `neume-tui::App` | keep runtime mechanics; share planning as an application use case |
| full-reload state transfer | project apply logic plus TUI reload | reuse name/identity matching; add explicit transfer report |
| local modules | `neume-dsl::resolver` | add project roots/lock integration and LSP project indexing |
| Wasm transforms/generators | `neume-ext` | add project loading and application registry activation |
| endpoint namespace | `neume-bus`, `neume-devices`, DSL mappings, runtime commands | add a pure identity-preserving projection and OSC/OSCQuery adapters; no state store |
| physical audio endpoints | `neume-rt::audio_out`, `audio_in`; runtime device swap | keep authoritative catalog/profile/config values in the audio owner; project them outward |
| application command/query port | CLI/TUI handlers, LSP framing, runtime methods | extract high-level use cases and one query/subscription boundary; protocol adapters lower inward without exposing `runtime::Command` |
| Ableton structural integration | none; only generic interchange and Link concepts exist | ship a separate TypeScript Extension and Live-specific boundary DTO over an audited local handoff; keep SDK-specific types and transport at the edge |
| Ableton live audio | current provider-neutral `LinkSync` without a provider | extend one separately licensed Link provider artifact with an orthogonal Link Audio capability over typed buses |
| open-engine integrations | OSC/event/control infrastructure and foreign views | compose capability-specific ports for SC/Pd; keep Csound executable validation in bridge evidence; add no universal host trait |
| inspection | CLI renderer inputs, TUI projection types, and owner values | retain owner values; extract only duplicated/UI-shaped DTOs and delete local copies |
| export | `neume-cli::export`, `neume-output`, `neume-foreign` | retain multi-voice path; factor reusable preparation only as needed |
| project portability | `neume-live::Project` plus proposed specification/lock | add a checked archive envelope referencing those artifacts; do not widen or duplicate the snapshot |
| bridge claims | `neume-foreign::EvidenceManifest` | add downstream parse/execute evidence only |
| distribution | existing workflows | first-tag rehearsal, signing/provenance decision, publish |

## Primary vertical workflows

### Live coder

1. Open an existing `.neu` composition or Tidal view in the TUI/editor.
2. Edit while transport continues.
3. A debounced change uses the existing sparse boundary swap when possible.
4. Invalid source leaves the last-known-good plan active and visible.
5. A structural full reload reports exactly which mixer/plugin/scene state was
   preserved or reset.

### Pd/SuperCollider electronic musician

1. Open a shipped, ordinary Pd patch or SuperCollider support file.
2. Start Neume headlessly or in the TUI.
3. Discover typed controls over OSCQuery or load a checked mapping.
4. Drive the external engine from the same schedule and tuning/gesture
   evidence used by internal playback.
5. See target health, latency, loss, and reconnect state.

### Experimental composer

1. Compose with the implemented structural packages and audition evidence.
2. Inspect candidates, costs, correspondences, and provenance.
3. Render a master and stems, or export the existing multi-part
   MIDI/MPE/MusicXML/Reaper artifacts.
4. pack source, project state, modules, Wasm, profiles, and assets into a
   verifiable portable archive.

### Extension author

1. Choose a `.neu` module, native `neume-package` crate, or Wasm component
   based on required semantic power and trust.
2. Generate a template that uses only public APIs.
3. run the existing parse/law/determinism/resource tests plus the
   level-specific fixture.
4. activate it explicitly in one project and inspect its identity,
   permissions, sources, limits, and lock digest.

### Ableton producer

1. Select clips, tracks, or an arrangement scope in Live and invoke the Neume
   Extension from the context menu.
2. The Extension reads only the selected SDK objects and passes a revisioned,
   Live-specific boundary value through the audited local handoff.
3. Neume returns analysis or a proposed structural/MIDI/automation patch with
   requirements and losses.
4. The musician previews and applies it as one checked Set edit.
5. During playback, Link owns tempo/phase and optional Link Audio carries
   named Neume buses; the one-shot Extension is no longer involved.

### Audio-interface performer

1. Select or load a checked audio profile by stable backend/device identity.
2. Confirm negotiated rate, buffer, channel roles, round-trip latency, and
   clock policy before arming inputs or transport.
3. Route typed tracks/groups/sends to named physical outputs and named inputs
   to recording/processing paths.
4. See xruns, drift, disconnect, and recovery state without silent fallback.

## Delivery phases

### Phase A: Correct the record

- fix stale multi-voice export and other documentation;
- check in the implementation audit and retained-foundation tests;
- extract the generic composition kernel and standard application assembly;
- measure end-to-end live reparse over existing baselines;
- catalog actual audio-device configuration support; and
- audit the licensed Ableton Extensions SDK instead of assuming endpoints.

### Phase B: Complete the local instrument

- add automatic/watched live updates;
- preserve state across prepared full reloads;
- activate project-local modules and Wasm;
- expose owner-backed in-process projections;
- add stems and portable project packaging;
- add explicit audio-interface profiles and multichannel routing; and
- validate full-duplex clock and latency behavior.

### Phase C: Connect the open ecosystem

- add OSC input and namespace projection;
- expose the single live-application command/query port;
- ship SuperCollider and Pure Data reference integrations;
- ship the Ableton Extension and revisioned Set-patch workflow;
- add the optional Link Audio provider;
- add executable bridge evidence; and
- make the Link provider path usable without violating the MIT distribution.

### Phase D: Public alpha

- run real-device/plugin/network soaks;
- complete governance, security, cultural-review, and accessibility audits;
- install-test the exact candidate artifacts on clean hosts; and
- publish the first tag using the existing release workflow.

## Architecture acceptance gates

The plan is implemented only when:

1. repository docs agree with current multi-voice export and every other
   audited capability;
2. CLI, TUI, LSP integration, Python, and the live host use one composition
   kernel; live clients additionally use one live application command/query
   port, while LSP/Python do not depend on the live audio/plugin stack;
3. automatic edits reuse `ScheduleDelta`/`SwapPolicy`, rejected edits keep
   sounding, and full reloads produce a tested state-transfer report;
4. a project activates a local `.neu` module and a sandboxed Wasm transform
   without editing the Neume workspace;
5. an independent client discovers and controls the existing runtime surface
   bidirectionally through OSC/OSCQuery without callback protocol work;
6. one composition audibly drives the existing built-in synth, a hosted
   plugin, SuperCollider, and Pure Data with explicit target capability/loss
   evidence;
7. CLI and TUI consume owner-backed structural/runtime projections, and one
   command/query port gives a headless client the same identities, revisions,
   and bounded subscriptions;
8. current multi-part exporters remain passing, and one command produces
   stems plus a verified portable project archive;
9. foreign-view law evidence remains passing while actual Tidal,
   SuperCollider, Csound, and LilyPond tools validate each declared executable
   profile;
10. a scoped eight-hour real-device/plugin/network session has no unexplained
    transport stop, silent fallback, unreported dropped update, or unbounded
    growth; and
11. a public alpha built by the existing workflow passes clean-host
    installation, first-sound, TUI, editor, Python, extension, and
    open-engine smoke tests;
12. a saved audio profile reopens the same supported configuration, maps at
    least eight hardware inputs and outputs through typed buses, reports its
    negotiated buffer/rate/latency/clock policy, and survives a tested
    disconnect without an unreported fallback; and
13. the exact Ableton Live/Suite/beta/Extensions SDK build pinned by ABL-001
    round-trips a selected multi-track Set fragment through a previewed
    revision-checked edit, while Link Audio independently sends and receives
    named channels during playback with measured latency and dropout evidence.

## Deferred decisions

These require prototypes and cannot be assumed:

- exact names of the generic composition-kernel and standard-assembly crates;
  their dependency separation is not deferred;
- whether existing LSP framing should remain stdio-only or gain a local-socket
  adapter for external projections;
- whether user evidence later justifies a separate visual inspector;
- whether alpha support evidence later justifies a dedicated redacted
  diagnostic-bundle command rather than the existing logs/replay artifacts;
- whether CLAP/VST3 process isolation is viable on all supported platforms;
- whether a separately licensed Link provider can be distributed from the
  same project or only documented;
- whether the Link Audio provider can share that distribution and license
  boundary;
- which Ableton Extensions SDK beta capabilities and undo/transaction
  guarantees are stable enough to support, after inspecting the licensed SDK;
- whether Wasm should grow beyond pure transforms, generators, analyzers, and
  mappings;
- whether the lightweight extension manifest/ABI contract is a module with a
  dependency-light feature or its own crate; copying the schema is not an
  option;
- whether native package dynamic loading is ever preferable to custom
  application builds; and
- whether collaborative source editing belongs in Neume.

The companion backlog requires each decision to name its prototype, evidence,
chosen owner, and deleted alternative.
