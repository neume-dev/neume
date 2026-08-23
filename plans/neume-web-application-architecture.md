# Neume web application architecture plan

Status: proposed prerelease architecture.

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
    U["Hosted or packaged browser client"] --> RA["Runtime adapter"]
    RA -->|"Default"| BW["Browser application worker"]
    BW --> WK["Rust semantic kernel in WebAssembly"]
    WK --> AW["AudioWorklet with Neume DSP core"]
    RA -->|"Optional companion"| W["Authenticated WebSocket adapter"]
    W --> H["Native neume-web companion"]
    H --> P["neume-control application port"]
    WK --> P
    T["neume-tui"] --> P
    C["neume CLI and other clients"] --> P
    P --> CR["ApplicationCompositionRoot"]
    P --> L["neume-live owners"]
    P --> E["Endpoint publication"]
    P --> R["Owner-backed projections"]
    BW --> S["IndexedDB or OPFS project store"]
    H --> F["Workspace-scoped native filesystem edge"]
    L --> N["Browser or native audio, MIDI and devices"]
```

The diagram shows logical ownership. The browser build links WebAssembly-ready
implementations of the application port and its supported owners rather than
making a network hop from WebAssembly back into the native port. Crate feature
boundaries select browser-safe device and persistence adapters while retaining
the same domain types, identities, commands, queries, and invariants.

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
queues. `SharedArrayBuffer` is an optional lower-overhead path when the hosted
origin has cross-origin isolation. A bounded `MessagePort` transfer path is
required so embeds and deployments without those headers still make music.
Both paths preserve event order and report drops or late work explicitly.

Audio starts only after a browser-permitted user gesture. The primary Play
button performs audio unlock and playback as one action. The interface shows
`suspended`, `warming`, `running`, `interrupted`, and `failed` states, including
measured output latency, sample rate, buffer behavior, late events and dropouts.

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

Use one Rust HTTP implementation with WebSocket support. The first
implementation should use `axum` unless a focused spike finds a repository
constraint it cannot satisfy. The exact dependency version is pinned during
implementation, not in this architecture document.

The companion is not a daemon by default. `neume-web FILE.neu` starts one
foreground process, prints the exact local URL, optionally opens the user's
browser, and stops only when the operator exits it. Closing a tab does not
silently stop native audio. An explicit `--stop-on-last-disconnect` policy may
be offered for users who want that behavior.

The browser performs a capability handshake before switching adapters. A
project may use the browser runtime for built-in synthesis and attach the
companion only for selected native tracks or resources if the application port
can preserve one musical clock and one authoritative project revision. Until
that mixed mode is proven, switching runtime requires an explicit stop and
state transfer. The UI must never imply that a native plugin can run in the
browser.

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

1. Mirrored owner state, keyed by exact server revision and replaced or
   patched only by protocol messages.
2. Optimistic intents, visibly pending until accepted or rejected by the
   active Rust owner.
3. Local presentation state such as focus, open panels, selected inspector
   rows, chart scale, reduced motion, and keymap preference.
4. Browser-owned project resources, drafts, user presets, sample metadata and
   cache records stored in a versioned IndexedDB or Origin Private File System
   repository behind the same persistence port used by native projects.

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

Neume goes beyond parity by exposing its complete built-in synth family,
typed effect graph, realization evidence, tradition-neutral harmonic tools,
foreign translation routes, arbitrary tuning, structured projects and native
plugin companion.

### Input, output and visual integration

The browser capability matrix includes Web MIDI input and output, MIDI clock,
program and controller mapping, computer keyboard input, gamepad, device
motion, Web Serial when available, MQTT through a secure WebSocket broker, OSC
and SuperDirt through an explicit bridge, synchronized visual synthesis, and
an optional browser Csound engine or bridge. Each integration has a permission
model, disconnect behavior, deterministic test double and visible latency.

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
share service with retention and privacy stated before upload. Community
publishing is a separate opt-in service and is not required to make music.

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

Controls work with pointer, touch and keyboard, never depend on color alone,
and announce value, unit, default, modulation and automation state to assistive
technology. Expensive visualizers pause when hidden; audio and automation do
not.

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

The hosted origin serves content-hashed application assets, WebAssembly and
built-in sound assets with a strict Content Security Policy. It uses no
third-party script, font, analytics or runtime CDN. Cross-origin opener and
embedder policies may enable `SharedArrayBuffer` on the full application, but
the embeddable mini workbench retains the safe message-based audio path when
cross-origin isolation is unavailable.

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

Browser projects use a versioned IndexedDB or Origin Private File System
repository. The application checks quota, reports durable-storage status,
supports explicit backup and export, never evicts canonical projects as cache,
and can rebuild disposable decoded-audio caches from content-addressed assets.
Schema migration is transactional and retains a recoverable export when
possible. Clearing site data is explained honestly as destructive.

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
versions are pinned in the frontend lockfile and Cargo lock. Generated protocol
types include the application protocol version and fail closed on mismatch.

The production client build produces content-hashed assets and a signed or
checksummed manifest covering JavaScript, CSS, semantic WebAssembly, DSP
WebAssembly, worklet wrapper, built-in sound index and service worker. Hosted
deployment publishes that one atomic set. Release assembly also packages the
same assets beside or inside `neume-web` using one reproducible asset-pack step.
The companion refuses an asset manifest whose protocol generation or digest
does not match the binary. Development mode may proxy the Vite server only when
explicitly selected.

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
| TUI-only monitor sampling | Lift bounded monitor projections beside runtime owner | TUI and web subscribe with interface-specific rendering |
| Web-specific file path handling | Keep at `neume-web` edge behind a workspace policy | Application commands receive validated workspace resource identities |
| Browser component state | Keep presentation-only in `web/` | No canonical music or project data is authored in a React store |
| Eager mini-notation and flat pattern assumptions | Replace with the one queryable temporal pattern abstraction required by the parity contract | DSL, web, foreign routes and live runtime use one compositional pattern semantics |
| Narrow `PatchField` and generic `PluginParam` metadata | Replace with complete synth-owned parameter and compound-editor descriptors | Web, TUI, automation, MIDI mapping and documentation consume one versioned schema |
| Platform-specific synth DSP wrappers | Separate allocation-free DSP core from native and `AudioWorklet` adapters | All built-in engines render from the same implementation in native and WebAssembly builds |
| Browser project persistence | Implement the project repository port over IndexedDB or OPFS | No React store or local storage becomes a project authority |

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
| A generic parameter grid makes deep synths unusable | Synth-owned descriptors plus engine-specific compound editors, progressive disclosure, search and favorites |
| Full Strudel parity becomes an untestable slogan | Pin a capability manifest to public documentation and require evidence for each row |
| Full mini-notation is forced into an eager model | Generalize the core pattern representation cleanly before adding surface syntax |
| Browser autoplay prevents immediate sound | Make the first Play action the audio-unlock gesture, preload bounded assets, and show exact initialization state |
| PWA cache serves mismatched code and DSP | Content-hashed atomic asset sets, manifest verification and safe activation |
| Browser storage is cleared or quota-limited | Durable-storage request, visible quota, explicit backup, project export and rebuildable caches |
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
- [AudioWorklet](https://developer.mozilla.org/en-US/docs/Web/API/AudioWorklet)
- [Web MIDI API](https://www.w3.org/TR/webmidi/)
- [Service Workers](https://www.w3.org/TR/service-workers/)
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
