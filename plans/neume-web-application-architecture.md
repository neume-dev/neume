# Neume web application architecture plan

Status: proposed prerelease architecture.

Companion backlog: [`neume-web-application-backlog.md`](./neume-web-application-backlog.md).

This plan defines a local-first browser application that covers as much of
the existing TUI as browser and host boundaries honestly permit. Neume has not
been released. Backward compatibility is not a goal. Protocols, crate APIs,
commands, file formats, and frontend state may all change cleanly when that
produces a more coherent design. No compatibility facade, deprecated alias,
or parallel legacy path should be added unless a concrete prerelease migration
test requires one temporarily.

## Executive decision

Build one native `neume-web` host and one TypeScript browser client.

The native host owns composition, realization, live runtime, audio, plugins,
MIDI, project persistence, filesystem access, and application revisions. It
serves a self-contained browser client and adapts WebSocket messages to the
existing `neume-control` application port. The browser owns only presentation,
focus, selection, panel arrangement, an optimistic mirror of the current
source buffer, and explicitly local preferences.

Do not port `neume-tui::App` into a web server. Extract its reusable
application use cases, source revision workflow, command descriptions, and
owner-backed projections into their proper shared boundaries. Migrate the TUI
to those boundaries as each surface becomes available. This makes the browser
another interface shell over Neume rather than a second implementation of
Neume.

The initial product is local-first and works without an internet connection.
It binds to loopback by default. A later explicitly enabled LAN mode may serve
controllers on another device, but only after transport security, pairing,
authorization, and hostile-origin tests pass.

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
6. Ship the host and exact matching client assets in the same release artifact
   with no CDN, hosted account, analytics, remote fonts, or network dependency.
7. Provide deterministic contract tests and browser acceptance tests that
   compare web behavior with the same owner values used by CLI and TUI tests.

## Non-goals

1. Reimplementing the compiler, scheduler, realizer, synth, mixer, plugin
   host, project model, translation routes, or audio runtime in JavaScript or
   WebAssembly.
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
8. Claiming that a browser without the native host can play a Neume project.
9. Depending on cloud synchronization, cloud storage, remote telemetry, or an
   AI service.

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
- `neume-tui` proves the desired workflows and currently contains several
  interface-local orchestration paths that must be extracted.

The present application port is intentionally narrow. It exposes source load,
whole-source edit, play, stop, and mapped endpoint writes. It does not yet
expose enough typed use cases for TUI parity. The web project must extend that
one port rather than bypass it.

## Capability parity target

Parity means equivalent musical capability and evidence, not identical visual
layout or terminal key sequences.

| TUI capability family | Existing owner or implementation | Web target | Boundary note |
| --- | --- | --- | --- |
| Source editor, selection, history, undo, redo | TUI textarea and source history | CodeMirror editor with server revision handshake and local editor history | Browser selection and edit history are UI state; committed and sounding revisions remain native |
| Parse, automatic reparse, disk watch, reload conflict, swap policy | TUI `App::reparse`, `ScheduleDelta`, `SwapPolicy` | Shared document session commands and visible revision timeline | Extract the workflow, do not add another parser or watcher |
| Diagnostics and completion | DSL diagnostics, package registry, TUI completion | Inline diagnostics, problems panel, completion popup, command palette | Results carry source generation and exact byte ranges |
| Playback highlighting | TUI voice and event spans, foreign route mappings | Editor decorations tied to runtime tick and source generation | Reduced motion disables continuous tint and retains textual state |
| Native and foreign language views | `neume-foreign` routes and complements | Route picker, editable supported views, capability and loss report | Switching delegates to the existing route implementation |
| Save, open, export, project and snapshot persistence | TUI commands, output crates, `neume-live::Project` | Workspace browser, explicit save, upload or download, export jobs, project panel | Host filesystem policy remains authoritative |
| Schedule, denotation, theory, metadata and registry inspection | Existing owner values and CLI or TUI render inputs | Structured panels with text and JSON copy actions | Do not scrape formatted TUI text when typed projections exist |
| Regions, analyses, derivation, realization and provenance | Owner-backed structural projections | Linked inspector tabs with identity navigation | Stable owner identities drive selection and highlighting |
| Candidate audition, rejection, manual anchors and future reoptimization | TUI realization editor and `neume-realize` | Candidate table, audition action, rejection details, anchor editor | Commands carry canonical realization and diagram identities |
| Composition and improv modes | TUI mode and focus model | Composition and Performance workspaces | Mode is client layout state, not a second runtime mode |
| Transport, tempo, meter, seek, click, count-in and tap tempo | `neume-live` and TUI commands | Persistent transport bar and typed command controls | Every mutation uses application revision preconditions |
| Timeline, session grid, clip and scene launch, track stop | Session and launcher owners | Arrangement timeline and keyboard or touch session grid | Quantization comes from the session owner |
| Faders, pan, mute, solo, arm, sends and groups | Mixer, routing, groups and endpoint namespace | Mixer strips and routing panels | Values write through owner-derived endpoints or typed use cases |
| Synth programs, instruments, effects and presets | Built-in synth and plugin hosts | Searchable pickers and chain editor | Discovery stays on a native worker and returns bounded projections |
| Plugin parameters, MIDI maps and native GUI | Plugin owners and window manager | Parameter panel, mapping editor, host-window open or close | Native editor opens on the host machine |
| MIDI input, routing, activity and MIDI clock | Device, routing and clock owners | MIDI setup and monitor panels | Browser events never become raw callback commands |
| Audio catalog, profiles, negotiated configuration and recovery | `neume-rt`, `neume-live`, TUI recovery coordinator | Audio settings, factual device catalog and recovery status | No silent fallback or browser-selected fake identity |
| Recording and takes | Live recorder and project persistence | Record controls, take list and safe download | Audio files remain host-owned until explicitly downloaded |
| Meter strips, LUFS, spectrum and scope | Runtime snapshot and TUI monitors | Bounded sampled charts plus accessible text or table equivalents | Telemetry may drop; state mutations may not |
| Log, runtime health and performance facts | TUI messages, runtime telemetry and diagnostics | Status center with filters and copyable facts | Redact secrets and filesystem details at the edge |
| Help, tutorial, keymap, theme and reduced motion | TUI overlays and theme | Searchable help, guided tour, shortcuts, themes and preferences | Help text is generated from the shared action catalog where possible |

## System architecture

```mermaid
flowchart LR
    B["Browser client"] -->|"HTTP static assets and bootstrap"| H["neume-web host"]
    B <-->|"Authenticated WebSocket JSON-RPC"| W["Web transport adapter"]
    W --> P["neume-control application port"]
    T["neume-tui"] --> P
    C["neume CLI and other clients"] --> P
    P --> A["ApplicationCompositionRoot"]
    P --> L["neume-live owners"]
    P --> E["Endpoint publication"]
    P --> R["Owner-backed projections"]
    H --> F["Workspace-scoped filesystem edge"]
    L --> N["Native audio, MIDI, plugins and windows"]
```

### Native host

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

Use one Rust HTTP implementation with WebSocket support. The first
implementation should use `axum` unless a focused spike finds a repository
constraint it cannot satisfy. The exact dependency version is pinned during
implementation, not in this architecture document.

The host is not a daemon by default. `neume-web FILE.neu` starts one foreground
process, prints the exact local URL, optionally opens the user's browser, and
stops only when the operator exits the host. Closing a tab does not silently
stop audio. An explicit `--stop-on-last-disconnect` policy may be offered for
users who want that behavior.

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

Client state is divided into three categories:

1. Mirrored owner state, keyed by exact server revision and replaced or
   patched only by protocol messages.
2. Optimistic intents, visibly pending until accepted or rejected by the
   native owner.
3. Local presentation state such as focus, open panels, selected inspector
   rows, chart scale, reduced motion, and keymap preference.

Only the third category may be stored in browser local storage. Source,
projects, credentials, plugin metadata, and private paths are not persisted by
the browser without a separate explicit design and security review.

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

## Interface design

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

Mobile can serve as a practical performance controller, inspector and light
editor. Feature parity remains semantic, but native plugin windows still open
on the host and large structural diagrams may use a table-first presentation.

## Security model

### Loopback default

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

### Filesystem boundary

The host starts with one or more explicit workspace roots. Every path is
normalized, checked against an allowed root, and rechecked without following
an escaping symlink before each operation. File listings are bounded and
filtered. The client receives opaque workspace-relative identities, not
ambient absolute paths, except when a local operator explicitly requests a
diagnostic view.

Opening, saving, exporting, project persistence, recordings and assets use
typed file operations. Browser download is a copy action, not the authoritative
save path. Uploads enter a staging area, are size and type checked, and require
an explicit destination operation.

### Secure LAN mode

LAN access is a later acceptance milestone. It requires TLS, explicit bind
configuration, short-lived pairing, per-client identity, writer and observer
roles, revocation, idle expiry, connection audit facts, and tests from a
separate device. It must not weaken the loopback defaults. Internet exposure,
automatic router configuration and public relay services remain out of scope.

## Real-time and performance rules

1. The browser never communicates with the audio callback directly.
2. Network decode, JSON serialization, compression, file transfer, chart
   sampling, plugin discovery and source compilation stay on bounded control
   workers.
3. Every application mutation uses an exact revision precondition.
4. Telemetry queues are finite and report coalescing or drops.
5. A slow, suspended or disconnected browser cannot stall the runtime.
6. Panic and stop commands use the existing high-priority bounded admission
   path.
7. Source compilation preserves last-known-good audio and the existing sparse
   or full replacement semantics.
8. Native audio and plugin failure remains visible as textual state even when
   chart panels are closed.

Performance acceptance should measure editor input latency, protocol round
trip, projection serialization, reconnect, chart rendering, memory growth,
slow-client behavior, background-tab behavior and audio callback invariants.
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

The browser client and native protocol evolve together during prerelease.
Exact dependency versions are pinned in the frontend lockfile and Cargo lock.
Generated protocol types include the application protocol version and fail
closed on mismatch.

The production client build produces content-hashed assets and a manifest.
Release assembly packages those assets beside or inside `neume-web` using one
reproducible asset-pack step. The Rust host refuses an asset manifest whose
protocol generation or digest does not match the binary. Development mode may
proxy the Vite server only when explicitly selected.

The release archive includes:

- the `neume-web` binary;
- exact matching browser assets;
- licenses for Rust and frontend dependencies;
- checksums and software bill of materials;
- a local-first launch guide; and
- known browser, accessibility, plugin-window and LAN limitations.

No runtime package manager, CDN request or source-map publication is required
to launch the production app.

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

### Frontend

- TypeScript strict checking and linting.
- Component tests for typed state reducers and projection rendering.
- CodeMirror tests for edits, stale revisions, diagnostics, completion,
  playback decoration, foreign views and conflict recovery.
- Keyboard and pointer tests for every shared action.
- Accessibility tree snapshots and automated rule checks.
- Chart tests against deterministic telemetry fixtures and text equivalents.

### End to end

- Playwright on Chromium, Firefox and WebKit against a deterministic native
  fake-runtime host.
- A smaller real-runtime suite using null or file audio where supported.
- Source edit to last-known-good playback, scene launch, mixer, plugin
  projection, MIDI route, project save or load, export and reconnect scenarios.
- Slow and suspended client tests proving bounded memory and uninterrupted
  runtime progress.
- Packaged-asset tests with all external network access disabled.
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
| TUI-only monitor sampling | Lift bounded monitor projections beside runtime owner | TUI and web subscribe with interface-specific rendering |
| Web-specific file path handling | Keep at `neume-web` edge behind a workspace policy | Application commands receive validated workspace resource identities |
| Browser component state | Keep presentation-only in `web/` | No canonical music or project data is authored in a React store |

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
| Frontend types drift from Rust | Generate checked protocol artifacts from Rust DTOs and fail CI on a dirty regeneration |
| Plugin discovery or GUI blocks the server | Reuse native workers and window manager; publish progress and terminal status |
| Visual charts exclude nonvisual users | Pair every chart with semantic summaries, data tables and status announcements |
| Mobile editor quality limits parity | CodeMirror-based responsive editor, real-device tests, performance-controller layout and honest limitation records |
| Generated assets make releases irreproducible | Pinned lockfile, clean build, manifest digest, offline packaged smoke and artifact comparison |

## Completion definition

The web application is fully featured when:

1. Every row in the parity table is either proven through the web app or has a
   documented host or browser limitation with a tested alternative.
2. TUI and web mutations lower through the same typed application use cases.
3. No web-only parser, scheduler, realizer, runtime, endpoint store, project
   format, plugin state owner or filesystem authority exists.
4. The local release artifact launches without network access and refuses
   protocol or asset mismatch.
5. Full Rust, frontend, browser, security, accessibility and packaged-artifact
   gates pass.
6. Real audio, MIDI, plugin-window, assistive-technology and optional LAN
   evidence is recorded on named environments.
7. Documentation covers tutorials, how-to guides, reference and explanation
   using the Diataxis structure.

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
