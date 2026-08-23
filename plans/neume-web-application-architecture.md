# Neume web application architecture plan

Status: accepted prerelease implementation architecture.

Companion backlog: [`neume-web-application-backlog.md`](./neume-web-application-backlog.md).

This plan defines a browser-native Neume application that starts making music
as soon as a visitor opens the site and activates audio. It covers the full
musical capability of Strudel, the practical capability of the Neume TUI, and
Neume-specific composition, realization, translation, synthesis, and
performance workflows beyond either interface. Neume has not been released.
Backward compatibility is not a goal. Protocols, crate APIs, commands, file
formats, and frontend state may all change cleanly when that produces a more
coherent design. No compatibility facade, deprecated alias, or parallel legacy
path should be added unless a concrete prerelease migration test requires one
temporarily.

## Executive decision

Build one TypeScript browser client with two interchangeable runtime adapters:

1. The default browser runtime compiles Neume's shared semantic kernel and all
   built-in `neume-synth` engines to WebAssembly. It schedules into a dedicated
   Web Audio `AudioWorklet`, stores projects in browser-owned durable storage,
   and needs no installed host, login, account, or configuration.
2. The optional native `neume-web` companion assembles the same application
   owners for native audio devices, CLAP and VST3 plugins, external engines,
   unrestricted project workspaces, native plugin windows, and network
   transports that browsers cannot expose directly.

Both adapters implement one capability-negotiated application protocol and
publish the same owner projections. The browser does not contain a JavaScript
copy of the parser, scheduler, realizer, synth, mixer, project model, or
translation system. Rust owners either run in WebAssembly or in the native
companion.

Do not port `neume-tui::App` into a web server. Extract its reusable
application use cases, source revision workflow, command descriptions, and
owner-backed projections into their proper shared boundaries. Migrate the TUI
to those boundaries as each surface becomes available. This makes the browser
another interface shell over Neume rather than a second implementation of
Neume.

The hosted product is the primary entry point. The first Play action also
satisfies the browser's required user gesture, resumes audio, warms the worklet,
and starts the current example. A service worker makes the application and its
built-in sounds available offline after the first successful visit. The native
companion remains local-first, binds to loopback by default, and may later
serve paired controllers over an explicitly secured LAN mode.

## Product goals

1. Provide a composition workbench with source editing, diagnostics,
   completion, last-known-good playback, playback highlighting, language
   views, source history, file operations, and live swap policies.
2. Provide a performance workbench with transport, timeline, session grid,
   clip and scene launch, mixer, groups, sends, cues, automation, recording,
   MIDI, plugins, and audio configuration.
3. Provide all practical TUI inspection surfaces, including structural
   regions, analyses, derivation, realization candidates, provenance,
   rejections, manual anchors, runtime health, logs, meters, LUFS, spectrum,
   waveform scope, and MIDI activity.
4. Preserve Neume's package-aware composition root, owner identities,
   real-time boundary, project model, typed buses, endpoint namespace, and
   runtime command admission.
5. Make keyboard, pointer, touch, screen-reader, reduced-motion, high-contrast,
   and narrow-screen operation first-class design constraints.
6. Ship a zero-install hosted application and package the exact same client
   assets with the optional companion, with no required account, analytics,
   remote fonts, or third-party runtime dependency.
7. Provide deterministic contract tests and browser acceptance tests that
   compare web behavior with the same owner values used by CLI and TUI tests.
8. Match every user-observable Strudel capability through a Neume
   workflow, including live evaluation, mini-notation, pattern factories,
   tonal and continuous patterns, samples, synthesis, effects, visualization,
   input, output, sharing, embedding, export, and offline use.
9. Expose every built-in Neume synth engine and every meaningful synth
   parameter through a discoverable, fast, accessible, descriptor-driven
   instrument workbench.
10. Preserve sample-accurate or documented block-boundary musical updates in
    the browser without allocations, locks, parsing, or graph construction on
    the audio rendering thread.

## Non-goals

1. Reimplementing the compiler, scheduler, realizer, synth, mixer, project
   model, translation routes, or audio runtime in JavaScript. The authoritative
   Rust implementation is compiled to WebAssembly where the browser needs it.
2. Sending audio rendering, plugin processing, MIDI scheduling, parsing,
   realization, filesystem access, or unbounded serialization onto the audio
   callback.
3. Building a separate web-only command handler, endpoint namespace,
   identity scheme, project format, undo engine, or source watcher.
4. Providing collaborative source editing in the first release. One client
   holds the writer lease; other connected clients are explicit read-only
   observers until they acquire it.
5. Embedding native VST3 or CLAP editor windows into browser DOM. The web app
   can request the existing native plugin GUI on the host display.
6. Giving an untrusted remote browser unrestricted host filesystem access.
7. Replacing the TUI. Both interfaces remain useful and consume the same
   application use cases.
8. Executing arbitrary untrusted JavaScript merely to copy Strudel's source
   language. Neume provides equivalent musical behavior through typed Neume
   constructs and a separately specified foreign translation route.
9. Pretending that native CLAP or VST3 binaries, arbitrary UDP OSC peers, or
   unrestricted host files are browser features. The UI explains when an
   optional companion capability is needed.
10. Depending on cloud synchronization, cloud storage, remote telemetry, or an
   AI service for core composition or playback.

## Existing foundation

The repository already has most semantic and runtime capabilities needed by
the web application:

- `neume-app::ApplicationCompositionRoot` owns package-aware parsing and
  scheduling assembly.
- `neume-control::LiveApplicationPort` owns revisioned application commands,
  queries, owner-backed inspection, bounded subscriptions, and local JSON-RPC
  translation.
- `neume-live` owns sessions, launch state, mixer state, plugins, projects,
  source replacement, recording, audio profiles, device recovery, and runtime
  telemetry.
- `neume-bus` and the live endpoint publication own typed control identities
  and validation.
- `neume-realize`, `neume-structure`, and `neume-history` own realization,
  structural inspection, provenance, candidate evidence, and history.
- `neume-foreign` owns supported language routes, complements, loss reports,
  foreign parse state, and source mappings.
- `neume-synth` owns subtractive, six-operator FM, wavetable, sample, tonal
  drum, and GM-style drum engines, their presets, continuous gestures,
  microtonal tuning, and pitch handling.
- `neume-tui` proves the desired workflows and currently contains several
  interface-local orchestration paths that must be extracted.

The present application port is intentionally narrow. It exposes source load,
whole-source edit, play, stop, and mapped endpoint writes. It does not yet
expose enough typed use cases for TUI parity. The web project must extend that
one port rather than bypass it.

The present mini-notation and synth parameter surfaces are also too narrow for
this product. Mini-notation is currently an eager subset, while Strudel exposes
substantially richer temporal, probabilistic, Euclidean, polymetric, tonal,
signal, and control behavior. `PatchField` exposes only a subset of
`PatchParams`, and the current generic plugin parameter record lacks units,
curves, grouping, applicability, modulation, control type, and display rules.
Because Neume is prerelease, both surfaces should be generalized at their
owners instead of patched with web-only exceptions.

## Capability parity target

Parity means equivalent musical capability and evidence, not identical visual
layout or terminal key sequences.

| TUI capability family | Existing owner or implementation | Web target | Boundary note |
| --- | --- | --- | --- |
| Source editor, selection, history, undo, redo | TUI textarea and source history | CodeMirror editor with owner revision handshake and local editor history | Browser selection and edit history are UI state; committed and sounding revisions remain with the active Rust runtime |
| Parse, automatic reparse, disk watch, reload conflict, swap policy | TUI `App::reparse`, `ScheduleDelta`, `SwapPolicy` | Shared document session commands and visible revision timeline | Extract the workflow, do not add another parser or watcher |
| Diagnostics and completion | DSL diagnostics, package registry, TUI completion | Inline diagnostics, problems panel, completion popup, command palette | Results carry source generation and exact byte ranges |
| Playback highlighting | TUI voice and event spans, foreign route mappings | Editor decorations tied to runtime tick and source generation | Reduced motion disables continuous tint and retains textual state |
| Native and foreign language views | `neume-foreign` routes and complements | Route picker, editable supported views, capability and loss report | Switching delegates to the existing route implementation |
| Save, open, export, project and snapshot persistence | TUI commands, output crates, `neume-live::Project` | Browser project store or companion workspace, explicit save, import, export jobs and project panel | The selected repository adapter remains authoritative |
| Schedule, denotation, theory, metadata and registry inspection | Existing owner values and CLI or TUI render inputs | Structured panels with text and JSON copy actions | Do not scrape formatted TUI text when typed projections exist |
| Regions, analyses, derivation, realization and provenance | Owner-backed structural projections | Linked inspector tabs with identity navigation | Stable owner identities drive selection and highlighting |
| Candidate audition, rejection, manual anchors and future reoptimization | TUI realization editor and `neume-realize` | Candidate table, audition action, rejection details, anchor editor | Commands carry canonical realization and diagram identities |
| Composition and improv modes | TUI mode and focus model | Composition and Performance workspaces | Mode is client layout state, not a second runtime mode |
| Transport, tempo, meter, seek, click, count-in and tap tempo | `neume-live` and TUI commands | Persistent transport bar and typed command controls | Every mutation uses application revision preconditions |
| Timeline, session grid, clip and scene launch, track stop | Session and launcher owners | Arrangement timeline and keyboard or touch session grid | Quantization comes from the session owner |
| Faders, pan, mute, solo, arm, sends and groups | Mixer, routing, groups and endpoint namespace | Mixer strips and routing panels | Values write through owner-derived endpoints or typed use cases |
| Built-in synths, programs and modulation | `neume-synth` subtractive, FM, wavetable, sample and drum engines | Descriptor-driven Synth Workbench for every engine and parameter | The same Rust DSP runs in WebAssembly or natively; one synth-owned schema drives every UI |
| Samples, sample maps, soundfonts and sound banks | Sample engine, assets and foreign output support | Local and remote sample libraries, lazy caching, mapping, slicing and soundfont playback | Browser assets use explicit origins, content hashes and durable cache budgets |
| Effects, buses, global sends and orbits | Built-in effects, mixer and plugin hosts | Searchable chain editor, inserts, sends, groups, global effects and spatial routing | Browser supports built-in effects; native plugins require the companion |
| Plugin parameters, MIDI maps and native GUI | Plugin owners and window manager | Parameter panel, mapping editor, host-window open or close | Native editor opens on the host machine |
| MIDI input, routing, activity and MIDI clock | Device, routing and clock owners | MIDI setup and monitor panels | Browser events never become raw callback commands |
| Audio catalog, profiles, negotiated configuration and recovery | `neume-rt`, `neume-live`, TUI recovery coordinator | Audio settings, factual device catalog and recovery status | No silent fallback or browser-selected fake identity |
| Recording and takes | Live recorder and project persistence | Record controls, take list and safe download | Takes remain in the browser project repository or companion workspace until explicitly exported |
| Meter strips, LUFS, spectrum and scope | Runtime snapshot and TUI monitors | Bounded sampled charts plus accessible text or table equivalents | Telemetry may drop; state mutations may not |
| Log, runtime health and performance facts | TUI messages, runtime telemetry and diagnostics | Status center with filters and copyable facts | Redact secrets and filesystem details at the edge |
| Help, tutorial, keymap, theme and reduced motion | TUI overlays and theme | Searchable help, guided tour, shortcuts, themes and preferences | Help text is generated from the shared action catalog where possible |
| Live coding evaluation | Document session and live replacement | Whole document, declaration, selection and cursor evaluation; named live slots; quantized atomic swap | Invalid edits preserve last-known-good sound and report the exact failed generation |
| Strudel pattern behavior | Neume patterns, mini-notation, tonal and stochastic owners | Complete public capability manifest for notation, factories, transforms, signals, tonal tools and deterministic randomness | Functional parity is tested from independent fixtures, not by embedding Strudel's JavaScript implementation |
| Browser inputs and outputs | MIDI, OSC and control owners | Web MIDI input and output, clock, motion, gamepad, serial, MQTT bridge, OSC bridge and mapped controls | Capability discovery explains browser permission and companion requirements |
| Musical visualization | Runtime and pattern projections | Source highlighting, piano roll, punchcard, spiral, waveform, scope, spectrum and pattern-driven visual synthesis | Visual output is synchronized from musical time and never controls audio timing |
| Share, embed, export and offline use | Project and output owners | Link sharing, immutable bundles, embeddable mini workbench, audio export and installable offline app | Small shares may stay entirely in the URL fragment; no account is required |

## System architecture

```mermaid
flowchart LR
    UI["React and CodeMirror presentation"] --> CA["Generated client adapter"]
    CA -->|"Browser mode"| BW["neume-web-runtime worker"]
    BW --> WA["Application message dispatcher"]
    WA --> APP["ApplicationCompositionRoot and neume-live owners"]
    BW -->|"Binary scheduled batches"| AW["neume-web-audio AudioWorklet"]
    AW --> AK["neume-engine AudioKernel"]
    BW --> IDB["IndexedDB manifests and revisions"]
    BW --> OPFS["OPFS immutable blobs"]
    CA -->|"Companion mode"| WS["Authenticated WebSocket JSON-RPC"]
    WS --> HOST["Native neume-web companion"]
    HOST --> NAPP["Same application dispatcher and owners"]
    NAPP --> NRT["neume-rt native platform adapter"]
    NRT --> AK
    NRT --> DEV["CPAL, MIDI, OSC, CLAP, VST3 and files"]
    TUI["neume-tui"] --> NAPP
    CLI["neume CLI"] --> NAPP
```

The application dispatcher is a logical interface with two deployments. It is
an in-worker Rust owner in browser mode and an authenticated native owner in
companion mode. It is never a network loop from browser WebAssembly back to
itself. Both deployments retain the same domain types, identities, commands,
queries and invariants.

### Portable crate boundary

Do not attempt to compile the current `neume-live` and `neume-rt` graphs to
WebAssembly by adding scattered `cfg` blocks. Make one clean prerelease split:

| Crate | Final responsibility | Dependency rule |
| --- | --- | --- |
| `neume-engine` | Portable transport, tempo map, scheduler, bounded command admission, allocation-free `AudioKernel`, click, mixer, built-in effects, synth dispatch and telemetry primitives | May depend on portable Neume domain crates, `neume-dsp`, `neume-synth` and audited portable libraries only |
| `neume-live` | Platform-neutral sessions, launcher, routing, automation, project state, state transfer, recording state and owner projections | Depends on `neume-engine`; has no CPAL, MIDI device, mDNS, socket, dynamic library, plugin SDK or ambient filesystem dependency |
| `neume-rt` | Native adapter for audio devices, MIDI, OSC, CLAP, VST3, plugin windows, filesystem workspaces, native clocks and device recovery | Depends on `neume-engine` and `neume-live`; never becomes a browser dependency |
| `neume-web-runtime` | Browser application worker, WebAssembly entry point, application dispatcher, browser persistence adapters, input adapters, asset preparation and lookahead scheduling | Depends on portable application and live crates; never depends on `neume-rt` |
| `neume-web-audio` | Minimal `AudioWorkletProcessor` wrapper and fixed binary ABI around `neume-engine::AudioKernel` | Depends only on the portable engine, DSP, synth and WebAssembly bindings required by the wrapper |
| `neume-web` | Optional native companion, static asset server, authenticated WebSocket transport and native workspace edge | Depends on the native runtime and the same application dispatcher |

Move current portable code out of `neume-rt` and native or filesystem modules
out of `neume-live`. Preserve the abstractions, not the current file locations.
An automated dependency policy fails when `neume-engine`, the portable part of
`neume-live`, `neume-synth`, `neume-dsp` or browser crates acquire forbidden
native dependencies. The browser target is `wasm32-unknown-unknown`. Randomness
is seeded explicitly and never depends on ambient entropy during rendering.

### Runtime authority modes

The first release has exactly two mutually exclusive authority modes:

- Browser mode owns the project revision, application owners, musical clock
  preparation and built-in audio in browser workers.
- Companion mode owns those values in the native process and sends projections
  to the browser over authenticated WebSocket JSON-RPC.

There is no mixed browser-audio plus companion-audio session in the first
release. Attaching or detaching the companion stops transport, serializes a
versioned state-transfer bundle, validates requirements in the destination,
applies it atomically, and then allows an explicit restart. This prevents two
clocks, split undo histories and ambiguous project ownership. A future mixed
engine design requires a separate architecture and latency-compensation model.

### Three protocol planes

Keep three protocols separate even though they share owner identities:

1. The application protocol carries revisioned commands, queries,
   subscriptions, jobs and capability negotiation. Browser mode dispatches it
   in-process through generated bindings. Companion mode frames the same method
   catalog as JSON-RPC over WebSocket.
2. The render protocol is a fixed binary ABI between the browser application
   worker and `AudioWorklet`. It carries dense scheduled events, parameter
   gestures, graph publications, asset pages, clock anchors and telemetry. It
   contains no JSON, strings, filesystem paths or unbounded collections.
3. The persistence protocol stores versioned project manifests and immutable
   blobs. It is independent of UI component state and network framing.

Application DTO generation must not generate the render ABI. The render ABI
has its own version, layout tests, byte-order declaration, size assertions and
native test decoder.

### Browser application worker

The default runtime lives in a dedicated worker so parsing, realization,
scheduling, translation, asset decoding, graph preparation, export, and
projection serialization do not block editing or rendering. Compile the
browser-safe Rust crate graph to WebAssembly. Keep the TypeScript boundary
narrow and generated:

- initialize and negotiate capabilities;
- submit typed commands and queries;
- subscribe to bounded projections;
- transfer immutable audio graph and sample blocks to the worklet;
- coordinate project import, export and durable browser storage; and
- report browser permissions, audio state, latency and resource pressure.

The browser runtime must not be a reduced demo engine. It supports composition,
realization, live patterns, all built-in Neume synths and effects, browser-safe
samples, recording, offline rendering, MIDI, and all other capabilities that do
not inherently require native operating-system access.

### AudioWorklet runtime

The audio renderer uses the same allocation-free Neume DSP core as native
audio. A small `AudioWorkletProcessor` wrapper calls into a WebAssembly module
whose memory, voices, buffers, event queues, graph slots, and sample handles are
preallocated before playback. Parsing, sample decoding, graph construction,
preset loading, and memory growth are forbidden in `process()`.

The worker communicates through bounded single-producer, single-consumer
queues. The full-app origin is configured for cross-origin isolation and uses
`SharedArrayBuffer` when capability negotiation confirms it. A Core browser
that does not expose shared memory uses bounded transferable batches over
`MessagePort`. The separately scoped embed origin always uses that transferable
path. Both transports preserve event order and report drops or late work
explicitly.

Audio starts only after a browser-permitted user gesture. The primary Play
button performs audio unlock and playback as one action. The interface shows
`suspended`, `warming`, `running`, `interrupted`, and `failed` states, including
measured output latency, sample rate, buffer behavior, late events and dropouts.

### Render clock and scheduling contract

The `AudioWorklet` sample-frame counter is the sole sounding-time authority in
browser mode. The application worker owns musical ticks, tempo maps and pattern
queries, then lowers them to absolute frame events against clock anchors
published by the worklet. UI time and `performance.now()` never schedule sound
directly.

Each prepared stream uses:

- `RenderEpochId`, changed by stop, seek, sample-rate change or complete
  session replacement;
- `ScheduleGeneration`, changed whenever source, tempo, realization, routing
  or a live slot replaces future material;
- monotonically increasing `BatchSequence`;
- half-open `start_frame..end_frame` coverage;
- events sorted by frame, event priority and stable source ordinal; and
- a checksum, declared event count and maximum encoded size.

The worker maintains an adaptive rolling horizon. It starts with a measured
default, never falls below four render quanta, grows when observed worker jitter
or page visibility requires it, and stays below a configured maximum that
preserves acceptable live-edit latency. Baseline values are selected by the
walking-skeleton measurements and stored in a versioned resource profile, not
hidden as browser-specific constants.

Future batches from an old generation remain physically queued but are ignored
after an atomic generation activation at the requested frame. A replacement
must be fully available before activation. Tempo changes are lowered with the
new generation, so the worklet never evaluates a tempo map. On underrun, active
voices and effect tails continue, no missing note is replayed late, new event
admission pauses, and the worklet emits one retained fault plus counters.

Suspend and resume create a new epoch after the actual context state and frame
anchor are known. Seek and stop clear future event generations. Panic uses a
reserved local worklet command that cannot be blocked by an ordinary full
queue.

### Worklet ABI and memory contract

The render ABI is little-endian, fixed-layout and versioned independently of
the application protocol. Session owner identities are resolved to dense,
epoch-local numeric handles before publication. Records use fixed-width scalar
fields and bounded payload unions. Variable strings, Rust enum layouts, raw
pointers and Serde encodings never cross this boundary.

There are four finite lanes:

1. A reserved safety lane for panic, stop, epoch activation and fatal faults.
2. A gesture lane for parameter begin, set, end and automation control.
3. A scheduled lane for event batches, graph activation and asset handles.
4. A latest-value telemetry lane for clocks, meters, queue fill, deadline
   misses, voice stealing, memory pressure and faults.

`SharedArrayBuffer` rings are used when the isolated application origin exposes
that capability. The Core fallback and the embed runtime send the same binary
batches as transferable `ArrayBuffer`s over `MessagePort`. The fallback always
schedules batches ahead and never sends one JavaScript message per musical
event.

One fixed WebAssembly memory is allocated with equal initial and maximum page
counts before playback. The worklet preallocates event queues, dense owner
tables, voice pools, graph banks, DSP scratch, meter buffers and a paged asset
arena. Graph and preset preparation happens in the application worker. An
inactive graph bank or asset handle is activated only after validation.

Shared-memory deployments let the worker fill inactive asset pages directly.
The message fallback transfers bounded PCM or wavetable chunks into a staging
mailbox and copies at most the resource profile's maintenance budget between
render quanta. Large assets may take longer to become ready but cannot create
unbounded render work. Asset replacement is content-addressed and two-phase:
stage, verify, then publish the handle.

### Resource profiles

Resource limits are explicit versioned manifests, not inferred musical truth.
Each profile declares tonal and drum voice pools, tracks, buses, effects,
scheduled events, graph banks, sample arena, wavetable arena, telemetry rate,
maintenance-copy budget and total WebAssembly memory. The first implementation
offers Compact, Standard and Extended profiles. Standard begins with Neume's
current 24 tonal voices and 12 drum voices. Other numeric defaults are frozen
only after the feasibility benchmarks.

The app preflights the complete fixed allocation. It may offer a lower profile
after allocation failure, but never silently changes an already selected
profile or voice-stealing policy. A project records its minimum requirements
and can open read-only or with an explicit adaptation report when the current
profile is insufficient.

### Optional native companion

Add a `neume-web` binary crate. It assembles the same standard application
root and live runtime used by the other shipped interfaces. It owns:

- process lifecycle and explicit audio profile selection;
- exact loopback or approved LAN binding;
- static client asset serving;
- authenticated WebSocket upgrade and connection lifecycle;
- workspace-scoped file operations and download streams;
- client writer leases and reconnect retention;
- rate-limited telemetry sampling from owner snapshots; and
- graceful runtime shutdown and panic handling.

Use `axum` for HTTP and WebSocket support. Pin its exact dependency during
implementation and keep transport framing outside the application dispatcher.

The companion is not a daemon by default. `neume-web FILE.neu` starts one
foreground process, prints the exact local URL, optionally opens the user's
browser, and stops only when the operator exits it. Closing a tab does not
silently stop native audio. An explicit `--stop-on-last-disconnect` policy may
be offered for users who want that behavior.

The browser performs a capability and project-requirement handshake before
switching authority modes. Switching requires stopped transport and the atomic
state-transfer workflow defined above. The UI must never imply that a native
plugin can run in browser mode.

### Browser client

Place the browser source under `web/`. Use TypeScript in strict mode, React for
component composition, Vite for development and production asset builds, and
CodeMirror 6 for source editing. CodeMirror is preferred over Monaco because
the full app should remain usable on narrow and mobile browsers. Its language,
lint, completion, decoration, screen-reader announcement, and undo extensions
fit Neume's source workflow without requiring the browser to own musical
semantics.

The client uses semantic HTML first. Canvas is limited to dense waveform and
spectrum rendering. Every canvas has a nearby textual summary and an optional
data-table view. CSS custom properties define one tokenized theme shared by
all components. No runtime style framework becomes a second theme authority.

Client state is divided into four categories:

1. Mirrored owner state, keyed by exact owner revision and replaced or
   patched only by protocol messages.
2. Optimistic intents, visibly pending until accepted or rejected by the
   active Rust owner.
3. Local presentation state such as focus, open panels, selected inspector
   rows, chart scale, reduced motion, and keymap preference.
4. Browser-owned project resources, drafts, user presets, sample metadata and
   cache records stored by the hybrid IndexedDB and OPFS repository described
   below, behind the same persistence port used by native projects.

Only small presentation preferences may use browser local storage. Canonical
source, projects, user presets, imported samples and recordings use the
versioned repository. Credentials and private native paths are never placed in
browser persistence. Each durable schema has explicit migration, quota,
backup, export, eviction and recovery behavior.

### One application protocol

Make a clean prerelease protocol break and move the application protocol to a
new major generation when the first web slice lands. The current five-command
surface should not be kept as a compatibility facade.

Refactor `JsonRpcApplicationAdapter` so decoded-request dispatch is independent
of Content-Length stream framing. Keep the existing stdio framing adapter and
add one WebSocket frame adapter around the same dispatcher. HTTP is used only
for immutable assets, bootstrap, health, and bounded file transfer. All live
application control and subscription messages use the one JSON-RPC method
catalog.

Group typed commands by application use case:

- document and source revision;
- transport and clock;
- session launch;
- mixer, sends, groups and routing;
- realization inspection and edit;
- plugins, synths, effects and presets;
- MIDI and mapped controls;
- audio profile and recovery;
- recording, project and snapshot persistence; and
- export and bounded background jobs.

Group queries and subscriptions by owner projection:

- application capabilities and revisions;
- document, diagnostics, completion and source mappings;
- structure, analyses, derivation, candidates and provenance;
- session, mixer, routing and endpoint namespace;
- runtime health, transport and audio configuration;
- plugins, MIDI, recording and project status;
- logs and bounded job progress; and
- meter, LUFS, spectrum and scope telemetry.

Do not serialize `neume_live::runtime::Command`. Do not expose internal plugin
handles, raw SDK pointers, filesystem handles, or unbounded owner graphs.
Wire DTOs are bounded projections with explicit schema versions.

### Parameter gesture and automation protocol

Continuous controls use explicit transactions rather than independent scalar
writes:

- `BeginGesture` validates owner revision, parameter identity, applicability
  and writer authority, then returns a gesture token and starting value.
- `SetGestureValue` carries the token, monotonic gesture sequence, canonical
  value and client timestamp. The owner clamps and formats from its descriptor,
  assigns a safe target frame, applies declared smoothing, and coalesces only
  superseded intermediate values for the same token.
- `EndGesture` carries the final value and is admitted through reserved
  capacity. It closes one undo record and cannot be dropped behind ordinary
  gesture traffic.
- `CancelGesture` restores the owner-approved starting value unless a newer
  revision made restoration unsafe, in which case it returns a conflict.
- `SetExactValue`, `ResetValue`, `AssignModulation`, `BeginAutomationWrite`,
  `CommitAutomationWrite` and `CancelAutomationWrite` are separate typed
  operations with the same revision and applicability rules.

Preset or engine changes revoke open gestures for affected parameters with a
visible reason. Automation records musical time, not UI wall time. The owner
publishes base, automation, modulation and effective values independently.
MIDI learn reserves one target identity at a time and requires explicit
replacement when another client owns the learn lease.

The web client may render optimistically, but the sounding value and undo
history come only from accepted owner receipts. Pointer, touch, keyboard,
numeric entry, macros, MIDI and automation all lower through this protocol.

### Document and sounding revisions

The web editor exposes a distinction that the TUI already implements
implicitly:

- `document_revision` identifies the exact editable buffer, including invalid
  drafts;
- `compiled_revision` identifies the newest buffer generation that parsed and
  scheduled successfully; and
- `runtime_revision` identifies the session currently committed at the audio
  boundary.

Extract a transport-independent document session from the TUI. It owns the
active buffer, bound path or label, dirty state, source history, disk
fingerprint, pending automatic compile, conflict state, diagnostics, and
last-known-good compilation link. It delegates parsing and scheduling to the
application root and sparse or full replacement to existing live owners.

Browser edits use bounded UTF-8 byte-range patches with an exact base document
revision. The server validates ordering, overlap, boundaries, result size, and
writer lease before applying them. A full-document replace remains available
for initial load, foreign route switches, and conflict recovery. Stale patches
return the current document revision and require an explicit resync.

Automatic compilation remains opt-in. Each change replaces any older pending
generation. Manual parse and save cancel pending work and process the current
generation immediately. Invalid source never replaces the sounding session.

### Projection and subscription model

No single giant snapshot should be resent on every audio tick. Each projection
has its own owner revision, schema version, maximum payload, and resync query.

Use two delivery policies:

- Retained state channels preserve ordered deltas until their finite queue is
  exhausted. Overflow yields `resync_required` with current revision.
- Latest-value telemetry channels may coalesce or drop intermediate frames.
  Every frame carries a sequence number, sample timestamp, source owner, and
  drop count.

Initial budgets are design constraints to verify, not promises to hide poor
measurements:

| Channel | Initial maximum publication rate | Delivery policy |
| --- | ---: | --- |
| Application and document state | on change | retained delta |
| Transport position | 30 Hz | latest value |
| Track and master meters | 20 Hz | latest value |
| LUFS | 10 Hz | latest value with retained integrated value |
| Spectrum | 10 Hz | latest value |
| Scope | 15 Hz | latest value, bounded sample count |
| MIDI and plugin events | 60 batches per second | bounded event batches with drop report |
| Logs and diagnostics | on change | bounded retained entries |
| Background jobs | 10 Hz or on terminal change | latest progress plus retained terminal result |

Browser background-tab throttling must not alter engine timing or application
truth. On reconnect, the client supplies its last revision for each subscribed
channel. The server replays retained deltas or directs a full projection
reload.

## Browser support and capability tiers

The product never equates API existence with browser support. Release evidence
tracks the current and previous stable desktop releases of Chromium, Firefox
and Safari, plus the current and previous stable iOS Safari and selected
Chromium-based Android browser. Exact versions are pinned in each release
ledger. A browser outside the tested matrix receives detected facts, not a
false support claim.

Capabilities are grouped as follows:

| Tier | Required facilities | Product promise |
| --- | --- | --- |
| Core | Secure context, WebAssembly, dedicated workers, `AudioWorklet`, transferable messages and IndexedDB | Editing, all built-in Neume synths and effects, live patterns, bundled sounds, projects, recording, deterministic export and the message-based render path |
| Isolated | Core plus cross-origin isolation and `SharedArrayBuffer` | Lower-overhead render queues, larger proven resource profiles and stricter latency targets |
| Storage | OPFS and persistent-storage support in addition to Core | Large immutable asset store and stronger offline durability; chunked IndexedDB blobs provide the Core fallback |
| Device | Individual permission-controlled APIs such as Web MIDI, Web Serial, microphone, output selection, motion and gamepad | Only the detected and granted device family is enabled; denial never disables Core music making |
| Companion | Authenticated native process | Native audio profiles, CLAP, VST3, plugin windows, UDP OSC, unrestricted workspace roots and unsupported native devices |

The hosted application promises immediate real-time sound only on Core-tested
browsers and only after a browser-permitted user gesture. Unsupported browsers
retain a readable project, source export and a precise capability report where
their available platform permits. Installability is not required for offline
use.

Capability negotiation returns availability, permission state, reason,
adapter, latency class and tested status. UI controls are derived from that
record. Browser names and user-agent sniffing are used only by test selection
or documented platform workarounds, never as the primary capability test.

## Strudel functional parity contract

"All Strudel functionality" means that each publicly documented musical and
workflow capability has an ergonomic Neume route with comparable live behavior.
It does not require JavaScript source compatibility, identical names, or
embedding Strudel's implementation. The parity inventory is pinned to named
documentation pages and an as-of date, and every row needs an automated fixture
or a recorded device test before it is marked complete.

The implementation is an independent Neume design based on public behavior and
documentation. Do not copy or bundle AGPL implementation code into Neume unless
the project explicitly chooses the resulting license obligations after review.

The manifest distinguishes four claims:

1. Musical behavior parity means a Neume program can produce the corresponding
   documented pattern, sound, effect, visualization or control behavior.
2. Workflow parity means the user can evaluate, inspect, share, embed, export,
   learn or configure through an equally direct workflow.
3. Integration parity means an external system is available through a browser
   API, bundled sandboxed engine, companion or documented bridge.
4. Source translation means only the separately declared Strudel foreign-route
   subset can round-trip through Panproto lenses. Arbitrary JavaScript and its
   side effects are neither source parity nor a musical capability claim.

Every manifest row names exactly one claim type, required capability tier,
fixture and evidence owner. "Equivalent" without a fixture and stated semantic
comparison is not an accepted classification.

### Live coding and pattern semantics

Neume must provide:

- whole-document, declaration, selection and cursor evaluation;
- multiple named live slots with mute, solo, replace, clear and quantized
  atomic update;
- last-known-good playback and isolated diagnostics for a failed slot;
- complete mini-notation behavior for sequence, rest, grouping, nesting,
  polyphony, elongation, replication, alternation, randomness, Euclidean
  rhythm, offsets, polymeter, subdivision and control values;
- pattern factories and composition for sequence, stack, choice, interleave,
  polymeter, polyrhythm and structural combination;
- time transforms, conditional transforms, periodic transforms,
  probabilistic transforms and deterministic seeded randomness;
- discrete patterns and continuous signals, including ramps, waves, noise,
  ranges, quantization, sampling and signal composition;
- notes, frequencies, scales, chords, inversions, voicings, voice leading,
  tuning systems, xenharmonic pitch and named theory data; and
- inline and global visualization tied to source spans and musical time.

This requirement may force a clean replacement of eager flat patterns with a
queryable temporal representation that can denote events over arbitrary arcs.
The representation must remain finite to query, deterministic under a seed,
compositional, transport independent, and compatible with Neume's categorical
and realization abstractions. Web deadlines must not justify a second pattern
algebra.

### Sound, effects and media

Parity includes sample maps, built-in banks, remote maps, user imports, lazy
loading, caching, slicing, chopping, striation, looping, playback-rate and
tempo-aware operations. It includes browser synthesis, soundfonts, filters,
envelopes, distortion, dynamics, panning, phasing, delay, reverb, global sends,
shared effect orbits and recording or offline export.

Browser mode fetches remote audio only over HTTPS with readable CORS responses,
no ambient credentials and the declared redirect, size and media limits. A URL
that does not permit browser reading offers file import or companion fetch with
an explicit copy into the project. The hosted service is not an unrestricted
cross-origin fetch proxy.

Neume goes beyond parity by exposing its complete built-in synth family,
typed effect graph, realization evidence, tradition-neutral harmonic tools,
foreign translation routes, arbitrary tuning, structured projects and native
plugin companion.

### Input, output and visual integration

The browser capability matrix includes Web MIDI input and output, MIDI clock,
program and controller mapping, computer keyboard input, gamepad, device
motion, Web Serial when available, MQTT through a secure WebSocket broker, OSC
and SuperDirt through an explicit bridge, synchronized visual synthesis, and
a sandboxed Csound engine or explicit bridge. An independent pattern-driven
visual engine supplies Hydra-equivalent musical behavior. Direct Hydra
interoperation is an additional adapter subject to license review, not the
only route to visual parity. Each integration has a permission model,
disconnect behavior, deterministic test double and visible latency.

Where browser policy forbids direct UDP, native plugin loading, or arbitrary
device access, the functionality remains available through the native
companion or a narrowly scoped bridge. That is an implementation boundary, not
a reason to omit the workflow.

### Distribution and learning surface

The hosted app includes interactive examples, reference lookup, console,
settings, share links, embeddable mini workbenches, audio export, installable
PWA behavior and an offline shell. Small source-only shares are encoded and
compressed in the URL fragment so a server never receives their content.
Larger projects use an explicit export bundle or an immutable, content-addressed
encrypted share service whose decryption key stays in the URL fragment, with
retention and privacy stated before upload. Community publishing is a separate
opt-in service and is not required to make music.

## Browser-native Neume synthesis

### Required engine coverage

Every built-in voice engine and drum facility is a first-class browser
instrument:

| Engine | Required browser surface | Required real-time behavior |
| --- | --- | --- |
| Subtractive | Oscillator waveforms and mixer, detune and octave, sub and noise, multimode filter and topology, amp and filter envelopes, two LFOs, wheel routing, portamento, unison, drift, drive and output | Polyphony, tuning, bend, continuous gestures, modulation and preset changes match native rendering |
| Six-operator FM | Algorithm graph, six operator panels, ratios or fixed frequency, levels, envelopes, feedback, key and velocity scaling, operator enable and routing | Algorithm and operator edits are prepared off-thread and swapped without tearing or unbounded work |
| Wavetable | Table browser, frame viewer, position, oscillator routing, import, normalization and mipmap status | Position and permitted oscillator controls modulate continuously; imported data is validated and prepared before publication |
| Sample | Waveform, region, loop, root pitch, tune, playback direction and interpolation, envelopes and asset status | Local and remote samples are decoded off-thread, content addressed, bounded and replaced only at a safe boundary |
| Tonal drum | Drum kind plus tune, brightness, decay, drive, click, noise, gain, pan and tonal-bus routing | Drum parameter gestures and program changes match the native tonal channel engine |
| GM-style drum kit | Pad grid, voice labels, audition, per-voice controls, choke groups, output routing and kit presets | Concurrent voices, choking, tuning and bus behavior match native rendering |

This table is a minimum, not a frozen list. Adding a new built-in engine is
incomplete until its DSP, complete parameter schema, default control layout,
presets, browser fixtures, accessibility labels, documentation and native to
WebAssembly parity tests land together.

Generalize the sample engine around a portable multisample instrument whose
zones declare asset, key and velocity range, root pitch, tuning, loop,
envelope and gain. A one-clip patch is one zone. SF2 import lowers supported
banks and presets into this representation off-thread and reports unsupported
generators or modulators explicitly. There is no separate browser-only
soundfont synthesizer.

### One authoritative synth parameter schema

Replace the narrow `PatchField` and generic plugin-only record with a
synth-owned, versioned descriptor system. Do not retain an incomplete legacy
facade. Every meaningful field in `PatchParams`, all six FM operators, engine
algorithms, enumerations, asset selections, drum voices and modulation routes
must be addressable through stable `SynthParameterId` values or typed compound
editor descriptors.

Each descriptor provides at least:

- stable identity, schema version, engine applicability and parameter group;
- full label, short label, explanation and accessibility description;
- value type, unit, minimum, maximum, default, step and legal enumeration;
- linear, logarithmic, exponential, bipolar or discrete response curve;
- canonical serialization, display precision, formatter and parser;
- recommended control type, such as knob, fader, toggle, select, envelope,
  XY pad, matrix, algorithm graph, waveform or wavetable viewer;
- automation rate, smoothing, modulation eligibility, modulation range and
  combination rule;
- compact, standard and advanced visibility plus useful preset tags; and
- base, automated, modulated and effective value projections.

Compound editors still lower to typed owner commands. The descriptor is not a
license for arbitrary executable UI metadata. Both web and TUI consume the
same schema so controls, defaults, automation and documentation cannot drift.

### Synth Workbench interaction design

The Performance workspace contains one consistent Synth Workbench with
progressive disclosure:

1. A sound browser supports engine, category, tag and text filtering, keyboard
   audition, favorites, recent sounds, initialize, A and B comparison, undo,
   redo, user preset import or export, and randomization with parameter locks.
2. A performance strip exposes pitch, wheel, expression, macros, voice count,
   output and panic without hiding engine identity or current preset changes.
3. Engine pages use the specialized surfaces in the coverage table rather than
   rendering hundreds of indistinguishable generic knobs.
4. Modulation shows base, automation, modulation range and effective value.
   Users can drag a source to a destination or use an equivalent searchable,
   keyboard-accessible source and destination form.
5. Every parameter menu supports reset, numeric entry, fine and coarse change,
   copy, paste, favorites, automation, modulation and MIDI learn when legal.
6. Compact, standard, advanced and favorites layouts are schema views, not
   separate parameter implementations.

Semantic descriptors are Rust-owned data. A small TypeScript renderer registry
maps declared control families to reviewed accessible components. Versioned
engine layout manifests group descriptors, select compound editors and define
responsive priority, but cannot contain executable code or override parameter
truth. Unknown descriptors always remain reachable through a generated
advanced table, so a schema addition cannot silently disappear.

Factory and user presets are immutable snapshots of engine identity,
parameter values, modulation graph and asset references. A working patch is a
mutable owner revision derived from a preset. Initialize, randomize, paste and
A or B comparison create ordinary revisioned transactions. Parameter locks are
stable IDs recorded in the working patch, not component-local flags.

Controls work with pointer, touch and keyboard, never depend on color alone,
and announce value, unit, default, modulation and automation state to assistive
technology. Expensive visualizers pause when hidden; audio and automation do
not. All continuous controls use the parameter gesture protocol, which makes
one physical interaction one undo record and guarantees its final value.

### DSP and parameter verification

Native and WebAssembly builds render the same deterministic event, preset,
tuning, gesture and automation fixtures. Tests compare event traces exactly
and audio with documented tolerances for floating-point and platform behavior.
Every engine has silence, single voice, maximum declared polyphony, preset
switch, rapid automation, pitch bend, tuning, sample-rate, suspend or resume,
offline render and long-run stability cases.

The worklet test harness rejects allocation, lock, memory growth, sample decode,
graph construction and unbounded iteration in the audio callback. Browser
acceptance records unlock time, first-sound time, control-to-sound latency,
deadline misses, queue drops, memory growth and parity with a named native
render.

## Interface design

### Instant entry

Opening the hosted URL displays a loaded, editable, musically useful example
without a login or setup wizard. The page may compile and prefetch its bounded
built-in sound set immediately. The first Play gesture unlocks Web Audio and
starts the example. If audio initialization fails, the same control becomes a
specific recovery action with copyable technical facts.

The initial experience has explicit budgets for application shell visibility,
editor interactivity, WebAssembly readiness and first sound on a representative
mobile device and desktop. A slow sample bank cannot block a synth-only example.
Permission prompts appear only when the user selects a feature that needs them.
Native companion discovery is secondary and never blocks browser playback.

### Desktop workbench

The default desktop layout has:

- a top application bar for workspace, connection, writer lease and audio
  recovery status;
- a persistent transport bar with textual play state, bar and beat, tempo,
  meter, quantization, click, count-in, record and panic;
- a primary center area switching between Composition and Performance;
- a resizable source editor or session grid in the main pane;
- a dockable inspector area with structure, realization, plugin, mixer,
  routing, MIDI, audio, project, diagnostics and log tabs; and
- an optional lower monitor area for meters, LUFS, spectrum and scope.

Panel arrangements are client preferences. Hiding a panel never changes the
underlying runtime subscription unless the client explicitly unsubscribes
from that expensive telemetry family.

### Composition workspace

The composition workspace includes:

- CodeMirror source editor with syntax, line numbers, search, selection,
  completion, diagnostics and playback decorations;
- parse, save, reload, watch and automatic compile controls;
- visible document, compiled and runtime revision state;
- swap policy selection and pending boundary status;
- native or foreign language route picker with capability and loss report;
- source history and command-level application history;
- structure tabs for outline, regions, analyses, derivation, realization,
  candidates, rejections, anchors and provenance;
- schedule, denotation, theory, metadata, genre and recipe inspection; and
- export and project persistence actions.

### Performance workspace

The performance workspace includes:

- scalable scene grid with clip state, pending launch state and track status;
- arrangement timeline and current section;
- clip, scene and track launch or stop actions with exact quantization;
- mixer strips with fader, pan, mute, solo, arm, sends and group membership;
- plugin and synth chain, parameter controls, preset and instrument pickers;
- the engine-aware Synth Workbench, complete parameter search, macros,
  modulation, automation, MIDI learn and sound browser;
- MIDI input, route, mapping, activity and clock controls;
- audio profile, device configuration, recovery and recording controls;
- cues, macros, automation and modulation inspection; and
- runtime, meter, LUFS, spectrum, scope and log panels.

### Command palette and keyboard model

Extract a shared action catalog containing stable action identity, label,
description, mode applicability, argument schema, enabled-state reason, and
default shortcuts. TUI ex commands and web forms both lower into the same
typed application commands.

The browser supports:

- a searchable command palette;
- `:` as an optional textual command entry using the shared parser;
- visible and remappable shortcuts stored as local preferences;
- complete keyboard navigation without requiring function keys;
- pointer and touch alternatives for every action; and
- explicit focus restoration when dialogs close.

Browser-reserved shortcuts are not treated as failures. Every operation has a
palette or visible-control route.

### Narrow and touch layouts

At narrow widths the editor, session grid and inspectors become separate
routes under the persistent transport bar. The session grid supports both
two-dimensional scrolling and direct scene launch controls. Drag interactions
always have buttons or numeric inputs as alternatives. Touch targets meet the
selected accessibility baseline.

Mobile can serve as a complete browser-synth performance controller, inspector
and light editor. Feature parity remains semantic, but native plugin windows
still open through the companion and large structural diagrams may use a
table-first presentation.

## Security model

### Hosted browser application

Use separate logical origins for the full app and public embeds. The app origin
serves content-hashed application assets, WebAssembly and built-in sounds with
strict Content Security Policy, Cross-Origin-Opener-Policy and
Cross-Origin-Embedder-Policy headers. It enables the `SharedArrayBuffer` render
path when the runtime exposes shared memory and retains the Core transferable
fallback otherwise. The embed origin permits approved framing, does not depend
on cross-origin isolation, and always uses the transferable-message path. Each
origin has its own service-worker scope and cache namespace. Neither uses
third-party script, font, analytics or runtime CDN.

Untrusted source is parsed as Neume data and never passed to `eval`,
`Function`, shell commands or unrestricted WebAssembly imports. Remote samples,
maps, soundfonts and share bundles have explicit size, type, redirect, origin,
decode and cache limits. Importing a file or connecting a MIDI, serial, motion,
MQTT, OSC or companion capability is a visible user action. The browser build
has a reviewed WebAssembly import table and deterministic resource ceilings.

The service worker activates only an asset set whose manifest, protocol,
WebAssembly and worklet digests agree. Updates are downloaded to a new cache,
verified and activated atomically after the user accepts a safe reload. A stale
client must never drive a different worklet or semantic kernel.

### Native companion loopback default

The default server:

- binds only to loopback;
- generates a high-entropy one-run bootstrap secret;
- transfers the bootstrap secret in the URL fragment, exchanges it once for
  an HttpOnly, SameSite cookie, then removes it from browser history;
- validates exact `Host` and `Origin` values to resist DNS rebinding and
  cross-site WebSocket use;
- serves a strict Content Security Policy with no third-party script, style,
  font, frame or connection origin;
- limits HTTP bodies, WebSocket frames, subscriptions, connections, file
  transfers and job queues;
- redacts tokens from logs and error reports; and
- refuses non-loopback peers unless explicit secure LAN mode is configured.

The security implementation must be threat-modeled and tested. Details above
may change if browser behavior or a focused security review shows a safer
equivalent, but silent unauthenticated loopback control is not acceptable.

### Browser and native storage boundaries

The browser repository uses IndexedDB as the transactional authority for
project manifests, source revisions, owner snapshots, preset metadata, blob
references and migration state. OPFS stores immutable large blobs such as
samples, soundfonts, wavetables, recordings and render chunks. When OPFS is not
available, a chunked IndexedDB blob adapter implements the same repository
contract with lower declared limits. Cache Storage contains application assets
only and is never a project authority.

A save follows one two-phase procedure:

1. Stream each new immutable blob to a unique staging identity while computing
   its length and digest.
2. Close and verify the blob, then mark it complete in the blob index.
3. In one IndexedDB transaction, write the new project manifest, referenced
   blob identities, revision, migration version and current-project pointer.
4. Treat unreferenced complete or partial blobs as recoverable garbage. A
   bounded mark-and-sweep job removes them only after an age threshold.

Existing blobs are never modified in place. A failed manifest transaction
leaves the previous project revision authoritative. Startup recovery validates
the current manifest and referenced blob length and digest before loading.

The application requests persistent storage only after explaining why, checks
quota before imports and renders, reports whether persistence was granted, and
supports explicit `.neume-project` backup and restore. Canonical projects are
never selected for application-cache eviction. Decoded and resampled caches
are disposable and rebuildable. Clearing site data is explained honestly as
destructive even when persistent storage was granted.

The host starts with one or more explicit workspace roots. Every path is
normalized, checked against an allowed root, and rechecked without following
an escaping symlink before each operation. File listings are bounded and
filtered. The client receives opaque workspace-relative identities, not
ambient absolute paths, except when a local operator explicitly requests a
diagnostic view.

Opening, saving, exporting, project persistence, recordings and assets use
typed file operations. A browser download from a companion is a copy action,
not the authoritative native save path. Uploads enter a staging area, are size
and type checked, and require an explicit destination operation.

### Private sharing

Bounded source-only shares are compressed and encoded entirely in the URL
fragment. The server receives neither source nor fragment. The size limit is
set from cross-browser URL tests and exceeding it offers project-bundle sharing
instead of silently truncating.

Larger private shares use a client-generated random 256-bit AES-GCM key and a
fresh 96-bit nonce through Web Cryptography. The client serializes and
validates a project bundle, authenticates the bundle schema and declared
length as additional data, uploads only ciphertext plus bounded transport
metadata, and places the base64url decryption key in the URL fragment. The
share service returns an opaque locator and separate deletion capability,
applies declared retention and size limits, and cannot decrypt the project.
The client verifies authenticated metadata, bundle schema and every asset
digest before import. A new share always uses a new key, so server-side
deduplication never reveals equality of plaintext projects.

Public gallery publishing is a separate explicit operation with a license,
attribution, preview and removal workflow. It never reuses the private-share
endpoint or implies privacy.

### Secure LAN mode

LAN access is a later acceptance milestone. It requires TLS, explicit bind
configuration, short-lived pairing, per-client identity, writer and observer
roles, revocation, idle expiry, connection audit facts, and tests from a
separate device. It must not weaken the loopback defaults. Internet exposure,
automatic router configuration and public relay services remain out of scope.

## Real-time and performance rules

1. Browser UI code never invokes DSP or mutates callback-owned state. Only the
   browser application worker publishes bounded, validated event and graph
   records to the `AudioWorklet` queue.
2. Network decode, JSON serialization, compression, file transfer, chart
   sampling, plugin discovery, source compilation, sample decode and graph
   preparation stay on bounded workers.
3. Every application mutation uses an exact revision precondition.
4. Telemetry queues are finite and report coalescing or drops.
5. A slow or suspended UI cannot stall browser or native audio. A disconnected
   companion client cannot stall the native runtime.
6. Panic and stop commands use the existing high-priority bounded admission
   path.
7. Source compilation preserves last-known-good audio and the existing sparse
   or full replacement semantics.
8. Browser audio, native audio and plugin failure remain visible as textual
   state even when chart panels are closed.
9. The worklet uses fixed-capacity memory and bounded work per render quantum.
   Overflow, voice stealing, graph refusal and late events are explicit facts.
10. Parameter gestures apply their declared smoothing and automation rate.
    Preset and structural engine changes are prepared off-thread and committed
    atomically at a documented sample or block boundary.

Performance acceptance should measure editor input latency, protocol round
trip, projection serialization, reconnect, chart rendering, first sound,
parameter latency, memory growth, slow-client behavior, background-tab behavior
and audio callback invariants.
Budgets become release gates only after baseline measurements are recorded on
named machines and browsers.

## Accessibility and internationalization

Target WCAG 2.2 Level AA for the shipped browser client. Automated checks are
necessary but not sufficient.

Required behavior includes:

- semantic landmarks, headings, controls, dialogs, tables and status regions;
- one logical focus order and visible focus indication;
- no keyboard traps, including inside the source editor and grid;
- accessible names and state for every transport, mixer and session control;
- textual equivalents for color, animation, meters, waveform and spectrum;
- polite announcements for diagnostics and ordinary state, assertive
  announcements only for safety-critical faults;
- reduced motion tied to the operating system with an explicit override;
- reflow and zoom without losing essential functionality;
- minimum target sizes and non-drag alternatives;
- high-contrast and forced-colors verification;
- screen-reader testing on supported desktop platforms; and
- all user-facing strings routed through a translation catalog from the first
  implementation, even if the first release ships only English.

Accessibility tests use semantic DOM assertions and Playwright ARIA snapshots,
then named manual VoiceOver, NVDA and keyboard-only sessions. Canvas pixels and
visual snapshots cannot be the only evidence.

## Build, packaging and versioning

The browser client, browser WebAssembly modules, worklet, native companion and
application protocol evolve together during prerelease. Exact dependency
versions are pinned in the frontend lockfile and Cargo lock. Track independent
versions for the application protocol, render ABI, persistence schema, project
schema, synth descriptor schema and asset set. Every handshake states the
relevant tuple and fails closed on an unsupported combination.

The production build creates one canonical release manifest containing the
length, media type and cryptographic digest of JavaScript, CSS, application
WebAssembly, DSP WebAssembly, worklet wrapper, built-in sound index, PWA
manifest, service workers and migration modules. The app and embed variants
use separate bootstraps and service workers but reference the same verified
content objects. Hosted deployment publishes the content objects first and
atomically changes one release pointer last. Rollback changes that pointer to a
previous complete manifest.

The service worker downloads a complete candidate cache, verifies every length
and digest against the already fetched release manifest, and marks it ready.
It never mixes assets from two manifests. Activation requires a safe reload
because live replacement of the application worker or worklet is forbidden.
TLS, deployment access control and the atomic release pointer are the hosted
root of trust. Content hashes prevent accidental mixture but are not described
as protection from a compromised hosting account.

Release assembly packages the same content objects and manifest beside or
inside `neume-web` using one reproducible asset-pack step. The companion
refuses a manifest whose version tuple or digest does not match the binary.
Development mode may proxy the Vite server only when explicitly selected.

The hosted release contains the exact browser asset set. The native release
contains that same asset set plus the `neume-web` binary. Their release
materials include:

- exact matching browser assets and, for native packages, the companion binary;
- an installable PWA manifest, offline shell and atomic cache policy;
- licenses for Rust and frontend dependencies;
- checksums and software bill of materials;
- a local-first launch guide; and
- known browser, accessibility, plugin-window and LAN limitations.

The hosted URL works without installing the binary. The packaged companion
works without network access. Neither route needs a runtime package manager,
third-party CDN request or public source-map publication.

## Architecture acceptance gates

Complete these gates before broad workspace UI implementation. A failed gate
changes the architecture or product claim; it is not deferred behind more UI.

| Gate | Proof | Blocking result |
| --- | --- | --- |
| F0 Portable graph | `wasm32-unknown-unknown` builds for the application worker and audio worklet from a dependency allowlist, including Panproto-backed semantics and deterministic randomness | Any required domain crate needs an unaudited native dependency or browser-incompatible ambient service |
| F1 All-engine audio | One minimal page renders every subtractive, FM, wavetable, sample, tonal drum and GM drum fixture through `AudioWorklet` under both render transports | Any built-in engine needs a separate JavaScript DSP implementation or misses the measured render deadline |
| F2 Scheduling | Fake and real clocks prove epoch, generation replacement, tempo change, panic, underrun, suspend, resume and adaptive horizon behavior | Old-generation events sound, final gestures drop, or worker jitter causes unreported timing corruption |
| F3 Storage | A large project saves, crashes between every commit step, recovers, migrates, exports, clears caches and reloads offline through OPFS and IndexedDB fallback adapters | A partial write can replace the last good manifest or Cache Storage becomes canonical |
| F4 Browser matrix | Core mode reaches first sound, a ten-minute edit and automation stress run, reload and export on every supported browser family and resource profile | A claimed Core browser cannot provide stable worklet audio or bounded memory |
| F5 Hosting and embed | Isolated app, non-isolated embed, service-worker update, rollback, encrypted share and companion bootstrap pass header and network inspection | Policy headers, cache scope or framing rules require one origin to weaken another |
| F6 Interaction | Generated controls plus one complex editor prove gesture transactions, numeric entry, undo, automation, modulation, MIDI learn, touch and screen-reader operation | UI needs parameter truth or transaction logic outside the owner schema and protocol |

Record first-content, editor-ready, WebAssembly-ready and first-sound timings;
fixed and peak memory; render utilization; deadline misses; control-to-sound
latency; worker jitter; queue fill; asset throughput and battery-impact notes on
named devices. Budgets are frozen from these results before W0 is complete.

## Decision register

These decisions are accepted for implementation. Reopen one only when a gate
produces contrary evidence, then update the architecture, backlog, fixtures and
affected documentation in the same change.

| Decision | Accepted choice | Backlog owner |
| --- | --- | --- |
| A01 Runtime modes | Browser-authoritative and companion-authoritative modes are exclusive; no mixed audio session in the first release | WEB-061 |
| A02 Portable ownership | Extract `neume-engine`, make `neume-live` platform-neutral, retain native edges in `neume-rt` | WEB-054 |
| A03 Browser composition | Rust semantic owners run in a dedicated application worker | WEB-055, WEB-040 |
| A04 Browser rendering | One fixed-memory Rust `AudioKernel` runs behind an `AudioWorkletProcessor` | WEB-056, WEB-041 |
| A05 Sounding clock | Worklet sample frames are authoritative; workers lower ticks and tempo maps to frames | WEB-056 |
| A06 Render transport | Shared binary rings when the isolated app exposes shared memory; the same transferable binary batches for Core fallback and embeds | WEB-056, WEB-058 |
| A07 Replacement | Epochs and schedule generations make future replacement atomic without queue deletion | WEB-056 |
| A08 Resources | Versioned Compact, Standard and Extended profiles preflight fixed memory; no silent downgrade | WEB-062 |
| A09 Application protocol | One generated method catalog, in-process in browser mode and JSON-RPC over WebSocket in companion mode | WEB-003, WEB-004 |
| A10 Parameters | Synth-owned complete descriptors plus transactional gestures, automation, modulation and MIDI learn | WEB-059, WEB-042 |
| A11 Browser persistence | IndexedDB manifest authority, OPFS immutable blobs and chunked IndexedDB fallback | WEB-057 |
| A12 Offline updates | Separate app and embed service workers activate complete content-hashed release sets only after safe reload | WEB-035, WEB-058 |
| A13 Private sharing | Fragment-only small shares and client-encrypted large shares with fragment-held keys | WEB-060 |
| A14 Browser claims | Capability tiers and exact release evidence replace universal browser claims | WEB-058 |
| A15 Strudel scope | Musical, workflow and integration parity are required; arbitrary JavaScript is excluded; lens translation is a declared subset | WEB-038, WEB-053, WEB-063 |
| A16 Soundfonts | SF2 imports lower into the shared Neume multisample representation with explicit loss reports | WEB-045 |
| A17 External visuals and engines | Independent visual parity is required; Csound is sandboxed or bridged; direct Hydra interoperation is additional | WEB-063, WEB-049 |
| A18 Native server | The optional companion uses `axum`, loopback authentication and the shared dispatcher | WEB-006, WEB-007 |

## Verification strategy

### Rust and protocol

- Unit tests for every command, query, projection, revision conflict and
  bounded queue.
- Contract tests for JSON-RPC dispatch independent of stream or WebSocket
  framing.
- Schema snapshots and generated TypeScript drift checks.
- Fake-runtime tests for complete workflows without audio hardware.
- Existing TUI and CLI acceptance tests migrated to shared use cases.
- Security tests for origin, host, token, path, symlink, body and queue limits.
- Native and WebAssembly semantic conformance fixtures for parse, patterns,
  realization, synthesis control, projects and export.
- Complete descriptor coverage tests proving every synth parameter and engine
  field is addressable, documented and legal for its applicable voice kind.

### Frontend

- TypeScript strict checking and linting.
- Component tests for typed state reducers and projection rendering.
- CodeMirror tests for edits, stale revisions, diagnostics, completion,
  playback decoration, foreign views and conflict recovery.
- Keyboard and pointer tests for every shared action.
- Accessibility tree snapshots and automated rule checks.
- Chart tests against deterministic telemetry fixtures and text equivalents.
- Generated synth control tests for every descriptor type, engine applicability,
  reset, numeric entry, automation, modulation, MIDI learn and accessibility
  state.
- Service worker, durable storage, migration, quota, share and offline tests.

### End to end

- Playwright on Chromium, Firefox and WebKit against the browser WebAssembly
  runtime and a deterministic native fake-runtime companion.
- A real browser audio suite plus a native runtime suite using null or file
  audio where supported.
- Source edit to last-known-good playback, scene launch, mixer, plugin
  projection, MIDI route, project save or load, export and reconnect scenarios.
- Slow and suspended client tests proving bounded memory and uninterrupted
  runtime progress.
- Packaged-asset tests with all external network access disabled.
- First-visit, repeat-visit, offline, update, stale-cache, embed and share-link
  scenarios.
- A pinned Strudel parity suite covering every manifest row with musical trace,
  audio, projection or recorded device evidence.
- Cross-build renders for every subtractive, FM, wavetable, sample, tonal drum
  and GM drum fixture, with exact trace and documented audio tolerances.
- Manual native plugin, audio device, MIDI device, assistive technology and
  secure LAN rehearsals before the corresponding claims are marked complete.

## Extraction and deletion map

| Current location | Action | End state |
| --- | --- | --- |
| `neume-tui::App` source buffer, automatic reparse, watch and conflict workflow | Extract transport-independent document session and use cases | TUI and web call one owner; TUI keeps textarea and focus only |
| TUI command registry metadata and parsing | Extract shared action descriptors and typed lowering | TUI ex bar and web palette share action identity and argument contracts |
| TUI optimistic runtime mirrors | Replace with application-port projections and explicit pending intents | No second mixer or transport authority in either interface |
| TUI structural projection copies already superseded by owner projections | Delete as each web-ready owner projection lands | CLI, TUI and web compare the same immutable DTOs |
| `JsonRpcApplicationAdapter` combined dispatch and stdio framing | Split dispatch from framing | Stdio and WebSocket call one authenticated dispatcher |
| `neume-rt` transport, tempo, scheduler, click and callback-safe rendering | Move platform-neutral code to `neume-engine` | Native and browser audio adapters invoke one portable kernel |
| `neume-live` direct dependency on `neume-rt`, MIDI, mDNS, filesystem and native workers | Move device and operating-system edges into `neume-rt` or explicit platform adapters | `neume-live` owner state compiles for native and browser targets |
| TUI-only monitor sampling | Lift bounded monitor projections beside runtime owner | TUI and web subscribe with interface-specific rendering |
| Web-specific file path handling | Keep at `neume-web` edge behind a workspace policy | Application commands receive validated workspace resource identities |
| Browser component state | Keep presentation-only in `web/` | No canonical music or project data is authored in a React store |
| Eager mini-notation and flat pattern assumptions | Replace with the one queryable temporal pattern abstraction required by the parity contract | DSL, web, foreign routes and live runtime use one compositional pattern semantics |
| Narrow `PatchField` and generic `PluginParam` metadata | Replace with complete synth-owned parameter and compound-editor descriptors | Web, TUI, automation, MIDI mapping and documentation consume one versioned schema |
| Platform-specific synth DSP wrappers | Place allocation-free synthesis and effect dispatch in `neume-engine::AudioKernel` | Native and `AudioWorklet` adapters render every built-in engine from one implementation |
| Browser project persistence | Implement IndexedDB manifests plus OPFS immutable blobs and chunked IndexedDB fallback | No React store, Cache Storage or local storage becomes a project authority |

Temporary duplicate handlers are allowed only inside one backlog item while
tests compare old and new paths. They must be deleted before that item is
complete.

## Risks and mitigations

| Risk | Mitigation |
| --- | --- |
| TUI orchestration is extracted into a web-shaped API | Define transport-independent use cases first and migrate TUI tests before adding browser rendering |
| High-rate telemetry overwhelms JSON or the browser | Separate retained state from coalesced telemetry, bound frames, sample only when subscribed, profile before adding another encoding |
| Multiple tabs race source and mixer edits | Exact application revisions, one writer lease, stale errors and explicit resync |
| Browser security exposes native audio or files | Loopback default, capability bootstrap, strict Origin and Host checks, workspace roots, bounded transfer and threat-model tests |
| Browser DSP drifts from native sound | Compile one Rust DSP core to both targets and gate every engine with cross-build fixtures |
| Native dependencies leak into the browser graph | Enforce the portable crate split and dependency allowlist at F0 instead of accumulating `cfg` stubs |
| Worker jitter or message fallback breaks timing | Schedule binary batches against the worklet frame clock with adaptive horizon, epochs and atomic generations |
| Preallocating every synth engine exhausts mobile memory | Negotiate explicit resource profiles, preflight one fixed memory and gate all engines on named devices |
| A generic parameter grid makes deep synths unusable | Synth-owned descriptors plus engine-specific compound editors, progressive disclosure, search and favorites |
| Fast gestures lose their final value or fragment undo | Use begin, set and end transactions with reserved final-message capacity and one owner undo record |
| Full Strudel parity becomes an untestable slogan | Pin a capability manifest to public documentation and require evidence for each row |
| Full mini-notation is forced into an eager model | Generalize the core pattern representation cleanly before adding surface syntax |
| Browser autoplay prevents immediate sound | Make the first Play action the audio-unlock gesture, preload bounded assets, and show exact initialization state |
| PWA cache serves mismatched code and DSP | Content-hashed atomic asset sets, manifest verification and safe activation |
| Browser storage is partially written, cleared or quota-limited | IndexedDB manifest authority, immutable blobs, two-phase commit, startup recovery, persistence request and explicit backup |
| App isolation conflicts with public embedding | Separate app and embed origins, service-worker scopes and render transports |
| Private share service can read or correlate projects | Encrypt bundles in the client with a new key per share and keep the key in the URL fragment |
| Device API differences invalidate universal claims | Publish capability tiers and exact release evidence; companion or bridge routes never weaken Core playback |
| Frontend types drift from Rust | Generate checked protocol artifacts from Rust DTOs and fail CI on a dirty regeneration |
| Plugin discovery or GUI blocks the server | Reuse native workers and window manager; publish progress and terminal status |
| Visual charts exclude nonvisual users | Pair every chart with semantic summaries, data tables and status announcements |
| Mobile editor quality limits parity | CodeMirror-based responsive editor, real-device tests, performance-controller layout and honest limitation records |
| Generated assets make releases irreproducible | Pinned lockfile, clean build, manifest digest, offline packaged smoke and artifact comparison |

## Completion definition

The web application is fully featured when:

1. A new visitor can open the hosted URL, press Play once and hear the loaded
   Neume example in real time without installation, login or configuration.
2. Every row in both the TUI and pinned Strudel parity inventories is proven
   through the web app. Inherently native capabilities have a tested companion
   route and an honest capability explanation.
3. Subtractive, six-operator FM, wavetable, sample, tonal drum and GM-style
   drum synthesis run in the browser, expose all meaningful parameters and
   pass native to WebAssembly conformance gates.
4. New built-in synth engines cannot land without descriptor, UI, browser,
   accessibility, documentation and parity coverage.
5. TUI and web mutations lower through the same typed application use cases.
6. No web-only parser, scheduler, realizer, DSP implementation, endpoint
   store, project format, plugin state owner or filesystem authority exists.
7. The hosted app works offline after its first successful visit. The local
   release artifact launches without network access. Both refuse protocol,
   worklet, WebAssembly or asset mismatch.
8. Full Rust, frontend, browser, DSP, security, accessibility and packaged
   artifact gates pass.
9. Real browser audio, native audio, MIDI, plugin window, input integration,
   assistive technology and optional LAN evidence is recorded on named
   environments.
10. Documentation covers tutorials, how-to guides, reference and explanation
   using the Diataxis structure.
11. F0 through F6 pass before downstream parity claims are accepted, and their
   budgets are recorded in versioned resource profiles.
12. The portable crate dependency gate proves that browser owners do not link
   native devices, sockets, dynamic libraries or ambient filesystem access.
13. Browser audio follows the frame-clock, epoch, generation, gesture and
   underrun contracts under shared-memory and message transports.
14. Project recovery survives interruption at every storage commit step, and
   encrypted private sharing prevents the service from reading project data.
15. Browser support is stated by capability tier and exact release evidence,
   never as an unqualified universal browser claim.
16. Browser and companion authority switches are stopped, validated and
   atomic; no mixed-clock session exists accidentally.

## Decision references

- [axum WebSocket support](https://docs.rs/axum/latest/axum/extract/ws/index.html)
- [React with TypeScript](https://react.dev/learn/typescript)
- [Vite guide](https://vite.dev/guide/)
- [CodeMirror reference](https://codemirror.net/docs/ref/)
- [CodeMirror completion](https://codemirror.net/examples/autocompletion/)
- [CodeMirror lint integration](https://codemirror.net/examples/lint/)
- [Playwright WebSocket inspection](https://playwright.dev/docs/network#websockets)
- [Playwright ARIA snapshots](https://playwright.dev/docs/aria-snapshots)
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/)
- [Web Audio API](https://www.w3.org/TR/webaudio-1.1/)
- [Web Audio AudioWorklet](https://www.w3.org/TR/webaudio-1.1/#AudioWorklet)
- [Web MIDI API](https://www.w3.org/TR/webmidi/)
- [Media Capture and Streams](https://www.w3.org/TR/mediacapture-streams/)
- [Service Workers](https://www.w3.org/TR/service-workers/)
- [WebAssembly Web API](https://webassembly.github.io/spec/web-api/)
- [File System Standard](https://fs.spec.whatwg.org/)
- [Storage Standard](https://storage.spec.whatwg.org/)
- [Web Cryptography API](https://www.w3.org/TR/WebCryptoAPI/)
- [HTML cross-origin isolation](https://html.spec.whatwg.org/multipage/webappapis.html#crossoriginisolated)
- [Web Serial API](https://wicg.github.io/serial/)
- [Strudel REPL technical manual](https://strudel.cc/technical-manual/repl/)
- [Strudel getting started](https://strudel.cc/learn/getting-started/)
- [Strudel mini-notation](https://strudel.cc/learn/mini-notation/)
- [Strudel pattern factories](https://strudel.cc/learn/factories/)
- [Strudel tonal functions](https://strudel.cc/learn/tonal/)
- [Strudel continuous signals](https://strudel.cc/learn/signals/)
- [Strudel samples](https://strudel.cc/learn/samples/)
- [Strudel synths](https://strudel.cc/learn/synths/)
- [Strudel effects](https://strudel.cc/learn/effects/)
- [Strudel visual feedback](https://strudel.cc/learn/visual-feedback/)
- [Strudel input and output](https://strudel.cc/learn/input-output/)
- [Strudel Hydra integration](https://strudel.cc/learn/hydra/)
- [Strudel Csound integration](https://strudel.cc/learn/csound/)
- [Strudel packages](https://strudel.cc/technical-manual/packages/)
- [Strudel offline PWA](https://strudel.cc/learn/pwa/)
- [Strudel embedding](https://strudel.cc/technical-manual/project-start/)

The Strudel parity baseline was reviewed on 2026-08-22. Backlog work updates
the pinned manifest when public capability changes, and records whether a
change expands required behavior or only documentation.
