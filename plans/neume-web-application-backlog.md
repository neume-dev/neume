# Neume web application implementation backlog

Status: accepted, implementation-ready and unstarted.

Architecture: [`neume-web-application-architecture.md`](./neume-web-application-architecture.md).

This backlog implements a zero-install browser-native Neume application with
complete public Strudel functional parity, practical TUI capability parity,
every built-in Neume synth engine, and Neume-specific workflows beyond both.
Neume is fully prerelease. Backward compatibility is not a goal. When a
coherent application port, command model, pattern representation, synth
descriptor, protocol, crate boundary, or source workflow requires a breaking
change, make the clean break and update every in-repository consumer in the
same item. Do not preserve obsolete commands or types behind aliases, facades,
translation shims, or duplicate handlers.

## How to read this backlog

Each item records:

- **Status:** `Open`, `In progress`, `Complete`, `Blocked`, or `Deferred`.
- **Depends on:** hard ordering dependencies.
- **Extends:** existing owners that must be reused.
- **Work:** the implementation scope.
- **Acceptance:** observable completion conditions.
- **Evidence:** tests, artifacts, measurements, or manual records required.

An item is not complete because a mock screen exists. The Rust owner,
application use case, browser or companion adapter, protocol, browser behavior,
accessibility route, documentation, and relevant regression tests must all
agree.

## Global implementation rules

1. React and TypeScript never own canonical musical, runtime, project, plugin,
   routing, synthesis, or realization state. Browser-safe Rust owners run in
   WebAssembly; native-only owners run in the optional companion.
2. Extend `neume-control::LiveApplicationPort`; do not add a second web
   application service.
3. Extract TUI application logic before wiring a browser control to it. The
   TUI must migrate to the extracted use case in the same item.
4. Use existing identities from source, structure, realization, schedule,
   session, track, bus, endpoint, plugin and project owners.
5. Keep all network, file, parse, schedule, plugin discovery, sample decode,
   graph construction, serialization and chart preparation work off every
   audio callback and `AudioWorklet` render quantum.
6. Bound every source, request, response, subscription, queue, file, log,
   event batch and telemetry frame.
7. State-channel overflow requires an explicit resync. Telemetry-channel
   coalescing and drops must be counted and visible.
8. No third-party runtime CDN, required cloud account, analytics, remote font,
   public relay or runtime package download is introduced.
9. Use semantic HTML and accessible controls before custom canvas or ARIA.
10. Do not use em dashes or en dashes in prose.
11. Commit each coherent item or tightly coupled pair after focused and
    regression tests pass.
12. Every built-in `VoiceKindTag`, current or future, requires complete native
    and browser DSP, descriptors, specialized controls, presets,
    accessibility, documentation and conformance evidence.
13. Strudel parity is defined by a pinned public capability manifest and test
    evidence, not by feature names or screenshots.
14. Browser fallback paths must remain musical. Lack of `SharedArrayBuffer`, a
    companion, a login or a native filesystem cannot prevent built-in Neume
    playback.
15. Browser and companion modes are mutually exclusive authorities. Switching
    requires stopped transport and atomic state transfer. Do not implement a
    mixed-clock shortcut.
16. IndexedDB owns browser manifests and revisions. OPFS owns immutable large
    blobs, with chunked IndexedDB as the bounded fallback. Cache Storage never
    owns projects.
17. The worklet render ABI is binary, fixed-layout, independently versioned and
    separate from JSON-RPC and generated application DTOs.
18. F0 through F6 are blocking architecture gates. Broad workspace UI does not
    begin while a gate is failing.

## Work sequence

```mermaid
flowchart TD
    A["WEB-001 and WEB-038 parity contracts"] --> P["WEB-039 pattern semantics"]
    A --> B["WEB-002 through WEB-005 shared owners and protocol"]
    G54["WEB-054 portable crate boundary"] --> G55["WEB-055 semantic WASM gate"]
    G54 --> G56["WEB-056 render ABI gate"]
    B --> G55
    B --> G57["WEB-057 repository gate"]
    B --> G59["WEB-059 gesture protocol gate"]
    B --> G61["WEB-061 authority transfer gate"]
    F9["WEB-009 frontend scaffold"] --> G58["WEB-058 browser and origin gate"]
    G57 --> G60["WEB-060 encrypted sharing"]
    G58 --> G60
    G55 --> G62["WEB-062 resource profiles"]
    G56 --> G62
    G58 --> G62
    A --> G63["WEB-063 integration architecture"]
    G58 --> G63
    G55 --> W["WEB-040 browser WebAssembly kernel"]
    B --> W
    G56 --> D["WEB-041 AudioWorklet runtime"]
    G62 --> D
    W --> D
    G59 --> SD["WEB-042 complete synth schema"]
    D --> SE["WEB-043 all synth engines"]
    SD --> SE
    SE --> U["WEB-044 Synth Workbench"]
    G61 --> N["WEB-006 through WEB-008 optional native companion"]
    B --> F["WEB-009 through WEB-012 browser shell and editor"]
    P --> L["WEB-047 live slots and language parity"]
    D --> M["WEB-045, WEB-046 and WEB-050 sound and export"]
    F --> X["WEB-013 through WEB-029 workspaces"]
    G60 --> O["WEB-048 instant app and sharing"]
    G63 --> I49["WEB-049 inputs, outputs and visuals"]
    U --> Q["WEB-051 conformance gates"]
    L --> Q
    M --> Q
    X --> Q
    O --> Q
    I49 --> Q
    Q --> R["WEB-030 through WEB-037 and WEB-052 release"]
    L --> T["WEB-053 lawful Strudel translation route"]
```

The first vertical slice is WEB-001 through WEB-005, WEB-009 through WEB-012,
WEB-019, WEB-040 through WEB-043, WEB-048 and WEB-054 through WEB-062.
A visitor opens the hosted URL, presses Play once, hears a built-in Neume
synth, edits source, retains last-known-good sound after an invalid edit, sees
a diagnostic, and can reload offline without the companion. That slice proves
the browser-native architecture before broad UI implementation.

## Collision clusters

These files and concepts are likely collision points during parallel work:

| Cluster | Items | Coordination rule |
| --- | --- | --- |
| Application protocol and Rust DTOs | WEB-002 through WEB-005, WEB-013 through WEB-027, WEB-040, WEB-047 through WEB-050, WEB-059, WEB-061 | One owner changes `neume-control` command and projection enums at a time; feature agents work against an agreed protocol commit |
| Portable runtime crate split | WEB-040, WEB-041, WEB-043, WEB-054 through WEB-056, WEB-061 | Land `neume-engine` ownership and dependency policy through one integration owner; agents move disjoint modules only after the destination APIs are fixed |
| Render clock and binary ABI | WEB-019, WEB-024, WEB-041, WEB-043, WEB-050, WEB-051, WEB-056, WEB-059, WEB-062 | One owner controls record layout, priorities, epochs and generation rules; producers and consumers work against checked fixtures |
| TUI `App` extraction | WEB-002, WEB-005, WEB-014, WEB-017, WEB-019 through WEB-025 | Partition by use-case module, then integrate through one root agent; no broad concurrent edits to `app.rs` |
| Pattern and mini-notation core | WEB-038, WEB-039, WEB-047, WEB-053 | One owner lands the queryable temporal algebra and notation grammar; language features use fixtures against that commit |
| Browser application and audio workers | WEB-040, WEB-041, WEB-043, WEB-045, WEB-046, WEB-050, WEB-054 through WEB-056, WEB-062 | Separate semantic-worker, queue and DSP modules before parallel engine or media work; no feature edits the worklet wrapper ad hoc |
| Synth parameters and UI | WEB-021, WEB-022, WEB-025, WEB-042 through WEB-044 | The synth descriptor owner lands first; engine panels consume it and never add handwritten duplicate ranges or defaults |
| Browser connection and runtime store | WEB-010, WEB-012 through WEB-029, WEB-040, WEB-047 through WEB-050 | Land adapter-neutral channel reducers and generated types before feature components; feature branches do not invent local wire shapes |
| Browser persistence and asset cache | WEB-018, WEB-024, WEB-035, WEB-045, WEB-048, WEB-050, WEB-052, WEB-057 | One owner controls schemas, migrations, cache manifests and quotas; audio asset work uses its content identities |
| Hosting, embedding and private shares | WEB-031, WEB-035, WEB-048, WEB-052, WEB-058, WEB-060 | One security owner controls origin headers, service-worker scopes, encryption envelope and deployment manifest |
| Main workbench layout | WEB-011, WEB-028, WEB-029, WEB-032, WEB-044, WEB-047, WEB-049 | One layout owner; feature panels expose bounded components without changing global navigation |
| Native host security | WEB-006 through WEB-008, WEB-030, WEB-031 | Security changes are serialized and reviewed against the threat model |
| CI and release workflow | WEB-009, WEB-030 through WEB-037, WEB-048, WEB-051, WEB-052, WEB-054 through WEB-063 | Add isolated jobs first; one final owner reconciles required gates and artifacts |
| Documentation and parity inventory | WEB-001, WEB-034, WEB-036 through WEB-038, WEB-051 through WEB-053, WEB-063 | The parity manifests are authoritative and updated only from merged evidence |

## Foundation and shared application boundary

### WEB-001: Freeze the TUI and Neume product parity contract

- **Status:** Open.
- **Depends on:** none.
- **Extends:** `book/src/reference/tui.md`, `crates/neume-tui/KEYBINDINGS.md`,
  TUI command registry, widget inventory, existing accessibility ledger.
- **Work:** Generate or maintain one checked capability inventory covering
  every advertised TUI action, command, inspector, mode, persistence path,
  monitor and accessibility alternative. Classify each capability as exact
  browser parity, equivalent browser workflow, companion workflow, or an
  inherently native capability with a tested companion route. Add every
  advertised Neume library feature that is not visible in the TUI, including
  all synth engines, translation, categorical composition, tuning and export.
  Link every row to the owning Rust use case and planned backlog item. Add a
  drift test that fails when advertised commands, widgets, engines or library
  capabilities are added without a parity classification. WEB-038 adds the
  separately pinned external Strudel inventory.
- **Acceptance:** No documented TUI capability is unclassified. Terminal-only
  focus behavior and aliases are distinguished from musical functionality.
  The inventory contains no claim derived only from widget names.
- **Evidence:** Inventory snapshot, command-registry extraction test, widget
  coverage test, documentation inventory test.

### WEB-002: Extract the shared source document session

- **Status:** Open.
- **Depends on:** WEB-001.
- **Extends:** `neume-tui::App` source buffer, `App::reparse`, automatic
  reparse, file watch, disk conflict, source history, last-known-good state,
  `ApplicationCompositionRoot`, `ScheduleDelta`, `SwapPolicy`.
- **Work:** Move transport-independent document state and revision logic into
  an application-owned session below both TUI and web. Model document,
  compiled and runtime revisions explicitly. Add validated UTF-8 byte edits,
  full replacement, dirty state, disk fingerprint, watch conflict, bounded
  history, pending compile generation, diagnostics and sounding link. Inject
  filesystem access so the core session has no ambient path authority. Migrate
  TUI behavior and delete the corresponding orchestration fields and methods
  from `neume-tui::App`.
- **Acceptance:** Manual parse, opt-in debounce, watch conflict, reload, save,
  sparse swap, full replacement, invalid-source recovery and history behave
  identically through the shared session. Stale, overlapping, invalid-boundary
  and oversized edits fail without changing the buffer. Only the newest
  automatic generation may compile.
- **Evidence:** Pure state-machine tests, migrated TUI tests, concurrency tests,
  source-size tests, last-known-good acceptance test, strict Clippy.

### WEB-003: Replace the application protocol with generation 2

- **Status:** Open.
- **Depends on:** WEB-001, WEB-002.
- **Extends:** `neume-control::ApplicationCommand`, `ApplicationSnapshot`,
  owner-backed projections, endpoint namespace and current JSON-RPC methods.
- **Work:** Make a clean protocol-major break. Replace the flat five-command
  enum with typed command families for document, transport, session, mixer,
  realization, built-in synth, plugin, MIDI, browser input, audio, recording,
  project, sharing and export use cases.
  Split queries into bounded owner projections with independent revisions.
  Define subscription channel descriptors, resync responses, job identities,
  error codes and capability negotiation. Ensure every DTO denies unknown
  fields where forward acceptance would be unsafe.
- **Acceptance:** No protocol generation 1 compatibility path remains. Every
  command states its expected application or owner revision. DTOs exclude raw
  callback commands, plugin handles and unbounded owner graphs. Unsupported
  capabilities are explicit and machine-readable.
- **Evidence:** Rust serialization round trips, malformed input corpus,
  snapshot fixtures, stale revision tests, maximum-size tests, API
  documentation.

### WEB-004: Separate JSON-RPC dispatch from transport framing

- **Status:** Open.
- **Depends on:** WEB-003.
- **Extends:** `JsonRpcApplicationAdapter`, `neume-jsonrpc`, bounded
  application subscriptions.
- **Work:** Extract one authenticated decoded-request dispatcher. Keep the
  existing Content-Length stream adapter and add a WebSocket text-frame
  adapter around it. Replace subscription polling with bounded server-pushed
  JSON-RPC notifications while retaining an explicit catch-up query. Define
  connection-local subscription cleanup, ping or pong, close behavior,
  maximum message size and terminal `resync_required` notifications.
- **Acceptance:** Stdio and WebSocket tests produce the same response for the
  same request context. Slow or disconnected clients cannot block command
  execution. Dropped state updates force resync; coalesced telemetry reports
  counts. Disconnect releases every subscription and writer lease.
- **Evidence:** Transport conformance suite, slow-reader test, disconnect test,
  queue-bound tests, JSON-RPC error snapshots, fuzz targets for decoded
  requests.

### WEB-005: Extract one shared action and command catalog

- **Status:** Open.
- **Depends on:** WEB-003.
- **Extends:** TUI command registry, keymap, contextual completion and command
  handlers.
- **Work:** Define stable action identities, labels, descriptions, category,
  mode applicability, typed argument schema, enabled-state query, default
  shortcuts and lowering to protocol generation 2 commands. Retain a textual
  command parser for the TUI ex bar and optional web `:` entry. Migrate TUI
  handlers to typed use cases and delete handlers that mutate TUI mirrors
  directly.
- **Acceptance:** Every parity-inventory mutation maps to one shared action or
  an explicitly presentation-only action. TUI command completion and web
  palette data come from the same catalog. Browser-reserved shortcuts never
  make an action unreachable.
- **Evidence:** Catalog snapshot, parser tests, action-to-command tests,
  keybinding collision tests, TUI regression suite.

### WEB-006: Add the optional native `neume-web` companion shell

- **Status:** Open.
- **Depends on:** WEB-004, WEB-061.
- **Extends:** standard application assembly, live runtime startup, explicit
  audio profiles, application port and existing shutdown behavior.
- **Work:** Add the `neume-web` binary crate. Assemble one standard composition
  root, live runtime, endpoint publication and application port. Serve a
  health endpoint, bootstrap route, immutable content-hashed assets and one
  WebSocket endpoint. Add foreground lifecycle, exact port selection, URL
  printing, optional browser launch, panic and graceful shutdown. Keep the
  server loopback-only until WEB-030.
- **Acceptance:** One command starts a deterministic local companion, loads an
  optional `.neu` file and audio profile, serves no directory listing, and
  exits without orphaning audio or workers. Closing a browser does not stop
  playback unless the explicit policy requests it. The hosted browser app
  never requires this binary for built-in Neume playback.
- **Evidence:** Host unit tests, ephemeral-port integration test, shutdown
  test, null-runtime smoke, process-level packaged-assets smoke.

### WEB-007: Implement loopback authentication and browser hardening

- **Status:** Open.
- **Depends on:** WEB-006.
- **Extends:** `LocalAuthPolicy`, local origin classification and web host.
- **Work:** Add high-entropy one-run bootstrap, one-time exchange, protected
  session cookie, exact Host and Origin validation, Content Security Policy,
  frame denial, MIME hardening, referrer policy, cache policy, connection and
  request limits, secret redaction and session expiry. Bind only to explicit
  loopback addresses. Document and test the DNS-rebinding and cross-site
  WebSocket threat model.
- **Acceptance:** Unauthenticated, stale-token, wrong-Origin, wrong-Host,
  cross-site and non-loopback requests fail closed. Secrets never appear in
  logs, URLs after bootstrap, response bodies or browser storage. Static
  assets load under the final Content Security Policy.
- **Evidence:** Threat model, adversarial HTTP and WebSocket tests, redaction
  tests, dependency audit, manual browser storage inspection.

### WEB-008: Add the workspace-scoped file and transfer edge

- **Status:** Open.
- **Depends on:** WEB-006, WEB-007.
- **Extends:** shared document session file trait, exporters, project and
  recording owners.
- **Work:** Define explicit workspace roots and opaque resource identities.
  Add bounded list, read, create, save, rename, upload, download and export
  operations. Normalize and revalidate paths without following symlinks out
  of a root. Stage uploads before an explicit destination commit. Stream large
  downloads with size and cancellation limits. Keep authoritative saves on
  the host.
- **Acceptance:** Traversal, alternate separators, encoded traversal,
  symlink escape, overwrite races, oversized uploads and unsupported file
  types fail closed. Save conflict results preserve both current buffer and
  disk facts. Export and recording downloads do not expose unrelated paths.
- **Evidence:** Filesystem adversarial tests on supported platforms,
  temporary-workspace integration suite, upload and download cancellation
  tests, redacted error snapshots.

## Browser foundation

### WEB-009: Scaffold the strict TypeScript client and generated contracts

- **Status:** Open.
- **Depends on:** WEB-003.
- **Extends:** protocol generation 2 DTOs and repository CI.
- **Work:** Add `web/` with a pinned package manager and lockfile, strict
  TypeScript, React, Vite, CodeMirror, unit-test runner, DOM test helpers and
  Playwright. Generate JSON Schema and TypeScript wire types from Rust DTOs.
  Add a clean regeneration command that fails CI on drift. Establish license,
  formatting, lint, typecheck, test and production-build commands.
- **Acceptance:** A clean checkout can install from the lockfile, regenerate
  identical protocol artifacts, typecheck and produce content-hashed assets.
  No handwritten wire DTO duplicates a generated type.
- **Evidence:** Frontend CI job, clean regeneration diff, dependency license
  report, deterministic asset manifest on the same toolchain.

### WEB-010: Build the runtime-adapter, revision and subscription store

- **Status:** Open.
- **Depends on:** WEB-004, WEB-009, WEB-040, WEB-061. Native companion
  connection also depends on WEB-007.
- **Extends:** protocol negotiation, application snapshots, deltas,
  subscriptions and reports.
- **Work:** Define one generated client adapter interface for local WebAssembly
  and authenticated WebSocket runtimes. Implement bootstrap, capability
  negotiation, request correlation, timeouts, cancellation, per-channel
  revisions, retained-delta catch-up, resync and optimistic intent status.
  Add reconnect with bounded backoff and writer leases for the companion.
  Keep reducer state normalized by owner identity. Do not hide stale revisions
  with automatic replay of mutations.
- **Acceptance:** Reload and temporary disconnect restore exact visible state
  without duplicate commands. Stale mutation conflicts surface a user choice.
  Subscription overflow resyncs only the affected projection. A read-only tab
  cannot submit writer commands.
- **Evidence:** Reducer unit tests, fake WebSocket tests, Playwright reconnect,
  multi-tab writer-lease test, slow-client and overflow scenarios.

### WEB-011: Build the accessible workbench shell and design tokens

- **Status:** Open.
- **Depends on:** WEB-009, WEB-010.
- **Extends:** TUI composition and improv modes, theme roles, focus labels and
  textual status behavior.
- **Work:** Implement application bar, persistent transport region, primary
  Composition and Performance routes, dockable inspector tabs, lower monitor
  area, dialogs, notifications and status center. Define color, spacing,
  typography, focus, density and chart tokens with light, dark,
  high-contrast and forced-colors behavior. Add stable landmarks and focus
  restoration.
- **Acceptance:** Every region is keyboard reachable and named. Layout state
  cannot mutate music. Transport and connection state remain textual. At 200
  percent zoom, essential controls remain operable without lost content.
- **Evidence:** Component tests, keyboard navigation tests, ARIA snapshots,
  contrast checks, visual snapshots for supported themes and widths.

## Composition workspace

### WEB-012: Implement the revisioned source editor

- **Status:** Open.
- **Depends on:** WEB-002, WEB-010, WEB-011, WEB-048. Native workspace actions
  also depend on WEB-008.
- **Extends:** shared document session and source limits.
- **Work:** Integrate CodeMirror with initial full-document load, bounded
  UTF-8 edit batches, exact base revision, writer lease, dirty state, local
  selection and editor undo. Add explicit parse, save, reload, open and new
  actions. Show document, compiled and runtime revisions plus conflict state.
  Preserve browser composition events and Unicode byte mappings correctly.
- **Acceptance:** Fast typing remains local and ordered while server
  acknowledgements arrive. Stale edits stop and resync without silent merge.
  Invalid source remains editable and does not replace sounding audio. Save
  conflicts offer keep-buffer and reload-disk choices.
- **Evidence:** Unicode edit property tests, CodeMirror integration tests,
  stale-revision Playwright scenario, large-document limit test, input-method
  manual test.

### WEB-013: Add syntax, diagnostics, completion and playback highlighting

- **Status:** Open.
- **Depends on:** WEB-012.
- **Extends:** DSL diagnostics, package completion registry, source spans,
  playback highlighting and foreign route mappings.
- **Work:** Generate or project editor syntax support from canonical grammar
  artifacts. Request contextual completion and diagnostics against an exact
  document revision. Render severity, code, message and exact range in the
  editor and problems panel. Project currently playing source spans for native
  and foreign views. Add hover details and jump navigation without parsing
  music in the browser.
- **Acceptance:** Stale diagnostics, completions and highlights are discarded.
  Every visible diagnostic has a text-list equivalent. Reduced motion removes
  continuous playback tint while retaining textual voice and position state.
  Generated syntax support has a grammar drift test.
- **Evidence:** Golden token fixtures, completion corpus, diagnostic range
  tests, playback mapping tests for every supported language route, reduced
  motion and screen-reader tests.

### WEB-014: Expose automatic compilation, watch and live swap state

- **Status:** Open.
- **Depends on:** WEB-002, WEB-012, WEB-013.
- **Extends:** automatic reparse, file watch, `ScheduleDelta`, `SwapPolicy`,
  state transfer and runtime load receipts.
- **Work:** Add opt-in debounce controls, disk watch controls, conflict
  notifications, manual compile and selectable cut, session, explicit
  boundary or crossfade policy. Show pending generation, prepared swap,
  scheduled boundary, commit receipt, state-transfer report and rejection.
- **Acceptance:** Only the newest generation compiles. Structural edits use
  full replacement and schedule-only edits use the existing sparse path when
  eligible. A failed edit leaves last-known-good sound and explains why.
- **Evidence:** Shared state-machine tests, browser generation-race scenario,
  watch conflict scenario, sparse and full replacement acceptance, timing
  measurement from edit to prepared and committed state.

### WEB-015: Implement structure, theory and provenance inspectors

- **Status:** Open.
- **Depends on:** WEB-003, WEB-010, WEB-011, WEB-059.
- **Extends:** owner-backed regions, analyses, derivation, realization,
  schedule, denotation, theory, metadata, genre, recipe and provenance
  projections.
- **Work:** Add linked outline, region, analysis, derivation, realization,
  schedule, theory and provenance tabs. Render identities, support,
  authorities, costs, operations, packages, output references and extension
  metadata from typed projections. Add copy-as-text and copy-as-JSON actions.
  Active transport regions use owner support rather than inferred event data.
- **Acceptance:** Selecting a source range or structural identity navigates
  related projections where a canonical link exists. Unknown and
  package-specific extension fields remain visible without tradition-specific
  assumptions. CLI, TUI and web fixture projections compare equal.
- **Evidence:** Cross-package fixture suite, projection equality tests,
  identity-navigation Playwright tests, ARIA table or tree snapshots.

### WEB-016: Implement realization candidate editing and audition

- **Status:** Open.
- **Depends on:** WEB-015, WEB-019.
- **Extends:** `RealizationEditorState`, ranked candidates, rejected
  candidates, manual anchors, frozen prefix and registered materializers.
- **Work:** Add candidate ranking table, exact cost details, rejection reasons,
  provenance, audition, current audition state, manual anchor editor and
  future-only reoptimization. Replace TUI-local mutation orchestration with a
  typed application use case carrying canonical identities and expected
  frozen revision.
- **Acceptance:** Audition uses the selected registered materializer. Stale
  candidate identities and edits behind the frozen prefix fail without
  altering realization history. Tradition-neutral fixtures from all existing
  acceptance packages work through one component.
- **Evidence:** Existing six-package acceptance fixture through web protocol,
  audition tests, stale identity tests, frozen-prefix tests, keyboard and
  screen-reader table tests.

### WEB-017: Implement the shared command palette and action forms

- **Status:** Open.
- **Depends on:** WEB-005, WEB-011.
- **Extends:** shared action catalog and TUI ex-command parser.
- **Work:** Add searchable command palette, category and enabled-state
  filtering, typed argument forms, shortcut hints, command history and
  optional `:` text entry. Generate simple forms from argument schemas and use
  dedicated components only for complex actions. Expose failure details and
  current revision without raw internal errors.
- **Acceptance:** Every shared action is reachable without a shortcut. Action
  availability updates from capabilities and current state. Typed and textual
  entry lower to identical commands. Invalid arguments never reach the native
  owner.
- **Evidence:** Action inventory coverage, palette keyboard tests, form
  validation tests, textual parity tests, ARIA dialog snapshot.

### WEB-018: Implement files, export, project and source history workflows

- **Status:** Open.
- **Depends on:** WEB-012, WEB-017, WEB-048, WEB-050. Native workspace actions
  also depend on WEB-008.
- **Extends:** source history, file commands, exporters, project persistence,
  snapshot persistence and project drift.
- **Work:** Add browser project repository and bounded native workspace
  browser, recent resources, new, open, save,
  save-as, reload, source history, command undo or redo, project save or load,
  improv snapshot save or load, drift status and export jobs for every
  supported output. Add safe download for exports and explicit overwrite
  confirmation.
- **Acceptance:** File and project actions preserve active repository authority
  and revision preconditions. Export reports support and loss truth before
  download. Undo distinguishes editor history, source checkpoints and runtime
  command history. Project drift is factual and refreshed without blocking
  audio.
- **Evidence:** Temporary-workspace E2E suite, project round trip, all-format
  export fixture, drift tests, overwrite race test, accessible file-dialog
  tests.

## Performance workspace

### WEB-019: Implement transport, timeline and safety controls

- **Status:** Open.
- **Depends on:** WEB-010, WEB-011.
- **Extends:** transport snapshot, play, stop, seek, rewind, BPM, meter,
  quantization, click, count-in, tap tempo and panic paths.
- **Work:** Add persistent transport bar and arrangement timeline with exact
  textual play state, bar, beat, tick, tempo, ramp, meter, active section,
  quantization, click, count-in, record and recovery status. Add keyboard,
  pointer and touch commands using typed application use cases.
- **Acceptance:** Optimistic display is visibly pending and reconciles to
  runtime truth. Panic remains available when another dialog has focus. A
  background or slow tab cannot affect engine time. Rewind and seek use exact
  owner tick conversion.
- **Evidence:** Fake-clock tests, Playwright transport flow, stale revision
  test, focus and panic test, runtime comparison against TUI fixtures.

### WEB-020: Implement the session grid and launch workflows

- **Status:** Open.
- **Depends on:** WEB-019.
- **Extends:** session launcher, scene and clip identities, pending launches,
  track stop and launch quantization.
- **Work:** Add virtualized scene grid with current, pending, empty, stopped,
  muted, soloed and armed states. Support clip launch, scene launch, scene
  number shortcuts, track stop, grid navigation and quantization selection.
  Preserve focus by stable track and scene identity across projection updates.
- **Acceptance:** Actions commit through the existing launcher and display the
  exact pending boundary. Virtualization does not remove focused accessible
  controls without notification. Every pointer or touch action has a keyboard
  route.
- **Evidence:** Launcher fixture suite, quantized-boundary E2E test, large-grid
  performance test, ARIA grid and table alternative snapshots, narrow-screen
  test.

### WEB-021: Implement mixer, groups, sends and routing

- **Status:** Open.
- **Depends on:** WEB-003, WEB-010, WEB-011.
- **Extends:** typed endpoints, track mixer, send slots, groups, routing and
  automation owners.
- **Work:** Add track and group strips, master, fader, pan, mute, solo, arm,
  send level, send mode, send enable, group membership and typed routing
  panels. Prefer owner-derived endpoint writes for continuous controls and
  typed structural use cases for slot or group changes. Throttle pointer drag
  intents without losing the final value.
- **Acceptance:** Every displayed range, unit, enum and writable state comes
  from the owner descriptor. Controls expose numeric entry and reset. Stale
  writes resync rather than overwriting newer state. No web-only mixer mirror
  survives TUI migration.
- **Evidence:** Endpoint descriptor contract tests, mixer command tests,
  drag-throttle test, keyboard numeric entry, multi-client stale-write test,
  TUI and web projection equality.

### WEB-022: Integrate instruments, effects, presets and native plugins

- **Status:** Open.
- **Depends on:** WEB-017, WEB-021, WEB-042 through WEB-046.
- **Extends:** Synth Workbench, built-in effect browser, native plugin
  discovery worker, live plugin owners, MIDI mappings and window manager.
- **Work:** Integrate the complete Synth Workbench and built-in effect browser
  into each track device chain. Add plugin information, generic descriptor
  controls, parameter mapping, MIDI CC mapping, discovery progress and native
  GUI open or close for companion-hosted plugins. Keep plugin identifiers
  opaque and companion-owned. Do not flatten built-in Neume synths into the
  less expressive generic plugin parameter UI.
- **Acceptance:** Discovery never blocks the request loop or audio callback.
  Parameters use owner units, curves, ranges, steps, labels and control types.
  Every built-in engine links to its specialized editor. Native GUI operations
  clearly state that the window opens on the host. Missing, crashed or
  unsupported plugins yield durable requirements and diagnostics.
- **Evidence:** Fake plugin catalog E2E, existing CLAP and VST3 host tests,
  discovery cancellation test, manual native GUI record, accessible picker
  and parameter tests.

### WEB-023: Implement MIDI inputs, routes, mappings and clock

- **Status:** Open.
- **Depends on:** WEB-017, WEB-021, WEB-049.
- **Extends:** MIDI device catalog, route owner, mapped endpoints, MIDI
  activity, plugin mappings and `PulseClock`.
- **Work:** Add Web MIDI and native companion input selection, route creation
  and removal, channel and
  target configuration, activity facts, learn or explicit mapping, plugin CC
  mapping and MIDI clock master, slave or off controls. Batch event monitor
  updates through a bounded telemetry channel.
- **Acceptance:** Device and route identity is adapter-owned and stable where
  the backend permits. Browser permission, disconnect and reconnect are
  factual. Event floods report
  drops without starving state commands. Clock role conflicts are rejected by
  the existing owner.
- **Evidence:** Virtual MIDI integration tests, route and mapping round trips,
  flood and drop test, clock state tests, manual hardware record before real
  device support is claimed.

### WEB-024: Implement browser and native audio profiles and recovery

- **Status:** Open.
- **Depends on:** WEB-019, WEB-021, WEB-041, WEB-050, WEB-056, WEB-062. Native
  device profiles and companion downloads also depend on WEB-008.
- **Extends:** audio device catalog, explicit profiles, exact negotiation,
  recovery coordinator, recorder, take persistence and runtime diagnostics.
- **Work:** Add factual browser audio context and native input or output device
  catalog, configuration and channel roles, profile selection, exact native
  reopen, browser suspend or resume, permission-scoped microphone capture,
  detected output selection, input monitoring that defaults off, recovery
  policy and report, recording, take list and download. Require deliberate
  runtime restart when native profiles change. Surface audio state, permission,
  latency, sample rate, fallback count and deadline misses, and prohibit silent
  device substitution.
- **Acceptance:** The app shows selected and negotiated facts separately.
  Device or audio-context failure stops and silences according to policy and
  provides a textual recovery report. Browser recordings persist in the
  project repository; companion recordings persist through tab disconnect.
  Denied microphone or output-selection permission leaves built-in output
  operational and never enables monitoring silently.
- **Evidence:** Fake catalog and recovery E2E, profile fixture suite, recording
  lifecycle and download test, exact-only reopen test, manual device record.

### WEB-025: Implement project, cues, macros and performance snapshots

- **Status:** Open.
- **Depends on:** WEB-018, WEB-020, WEB-021, WEB-022, WEB-024.
- **Extends:** `neume-live::Project`, improv snapshots, cues, macros,
  modulation, automation, sends, constraints and project drift.
- **Work:** Add project overview, requirements, source and runtime revisions,
  drift, save or load plan, state-transfer report, cue controls, macro controls,
  automation and modulation views, constraints, takes and improv snapshot
  operations.
- **Acceptance:** Project load uses the existing plan and atomic apply path.
  Missing requirements are visible before apply. Cues and macros use canonical
  identities. Snapshot restoration cannot bypass plugin, device or adapter
  requirements.
- **Evidence:** Project round-trip E2E, incomplete requirement fixture,
  state-transfer tests, cue and macro tests, drift and snapshot scenarios.

## Monitoring, help and responsive operation

### WEB-026: Implement diagnostics, logs and runtime health center

- **Status:** Open.
- **Depends on:** WEB-010, WEB-011.
- **Extends:** application diagnostics, TUI messages, runtime snapshot,
  performance counters, audio recovery and background jobs.
- **Work:** Add unified status center with source, runtime, audio, plugin,
  MIDI, filesystem and job categories. Support filtering, severity, bounded
  retention, copyable redacted details and navigation to related source or
  owner identity. Show CPU, dropouts, stale commands, queue overflow and
  subscription health.
- **Acceptance:** Safety-relevant state is textual and does not depend on an
  open chart. Client and server drop counts are distinguishable. Logs contain
  no auth token and redact configured private path prefixes.
- **Evidence:** Diagnostic projection tests, redaction tests, navigation E2E,
  status announcement tests, overflow fixture.

### WEB-027: Implement meters, LUFS, spectrum and waveform scope

- **Status:** Open.
- **Depends on:** WEB-010, WEB-021, WEB-026.
- **Extends:** runtime peak, LUFS, true-peak, spectrum and scope monitors.
- **Work:** Add master and track meter strips, LUFS history, log-frequency
  spectrum and selectable stereo waveform scope. Subscribe only while a panel
  or required summary is active. Render dense graphs on Canvas with bounded
  frames. Provide current values, trend descriptions, threshold warnings and
  optional data tables in semantic DOM.
- **Acceptance:** Hidden charts stop expensive subscriptions. Slow rendering
  coalesces frames and reports drops. Chart scaling and units match owner
  facts. Reduced motion limits animation while current text values continue
  updating at a usable rate.
- **Evidence:** Deterministic telemetry fixture tests, canvas visual snapshots,
  data-table and screen-reader tests, suspended-tab test, memory and frame-rate
  profile.

### WEB-028: Implement help, tutorial, themes and preferences

- **Status:** Open.
- **Depends on:** WEB-005, WEB-011, WEB-017.
- **Extends:** TUI help, tutorial, theme roles, keymap and reduced-motion
  behavior.
- **Work:** Generate searchable action help from the shared catalog. Add a
  task-oriented guided tour for first source, play, diagnostics, session grid,
  mixer and safety controls. Implement shortcut editor, light, dark and
  high-contrast themes, density, font size, reduced motion and chart detail
  preferences. Persist presentation preferences only.
- **Acceptance:** Help cannot drift from the action catalog. The tutorial is
  fully keyboard operable, resumable and dismissible. Preferences never store
  source, token, project, plugin metadata or private path.
- **Evidence:** Help inventory test, tutorial flow tests, preference storage
  audit, theme snapshots, reduced-motion tests.

### WEB-029: Complete responsive and touch-first controller layouts

- **Status:** Open.
- **Depends on:** WEB-020 through WEB-028, WEB-044, WEB-047, WEB-049.
- **Extends:** the same browser components and application actions.
- **Work:** Add narrow routes for editor, session, mixer, inspectors and
  monitors under a persistent transport region. Optimize the session grid,
  faders, scene launch, panic and cue controls for touch while preserving
  keyboard behavior. Add orientation and virtual keyboard handling. Do not
  create a reduced mobile command protocol.
- **Acceptance:** Essential performance operation works at 320 CSS pixels
  without two-dimensional page scrolling, except inside semantically
  two-dimensional grids or charts. Drag has button or numeric alternatives.
  Mobile supports all built-in synth engines without the companion. Screen
  sleep produces a factual browser audio suspension and recoverable resume;
  mobile disconnect does not stop companion-hosted audio.
- **Evidence:** Playwright device profiles, real iOS and Android browser record,
  zoom and reflow audit, touch target measurements, mobile editor input test.

## Optional secure network access

### WEB-030: Add explicit secure LAN pairing

- **Status:** Open.
- **Depends on:** WEB-007, WEB-010, WEB-029.
- **Extends:** the same web host, authentication context, writer lease and
  application protocol.
- **Work:** Add opt-in non-loopback binding requiring TLS, short-lived pairing
  code, per-client key, observer or writer role, revocation, idle expiry and
  connection audit facts. Provide certificate configuration and a clear local
  development path. Do not add automatic public exposure or a relay.
- **Acceptance:** Non-loopback bind without secure configuration fails. A
  paired observer cannot mutate. Revocation disconnects and invalidates the
  client. Loopback defaults and tests remain unchanged.
- **Evidence:** Separate-device integration record, TLS and pairing tests,
  expired and revoked credential tests, hostile LAN client test, threat-model
  update.

## Architecture closure and feasibility gates

These items close the implementation architecture and produce permanent test
harnesses. They are not disposable prototypes. Their evidence satisfies F0
through F6 in the architecture plan and blocks broad UI work.

### WEB-054: Extract and enforce the portable runtime crate boundary

- **Status:** Open.
- **Depends on:** none.
- **Extends:** portable portions of `neume-rt`, owner portions of `neume-live`,
  `neume-synth`, `neume-dsp`, transport, scheduler, mixer and effect graph.
- **Work:** Add `neume-engine` as the portable owner of transport, tempo map,
  scheduler, bounded command admission and allocation-free `AudioKernel`. Move
  platform-neutral render, click, mixer, effect and synth dispatch into it.
  Make `neume-live` platform-neutral by removing direct native runtime, MIDI,
  mDNS, socket, dynamic-library and ambient-filesystem dependencies. Keep
  CPAL, MIDI, OSC, CLAP, VST3, device discovery and plugin windows in
  `neume-rt`. Add `neume-web-runtime` and `neume-web-audio` crate shells with
  the dependency directions specified by the architecture. Update native
  consumers in the same breaking change.
- **Acceptance:** The portable allowlist has no forbidden native dependency.
  Native CLI and TUI behavior still pass through the extracted owners. No
  compatibility facade or duplicate scheduler remains. `neume-rt` is never in
  the browser dependency graph.
- **Evidence:** Cargo dependency policy, native regression suite, moved-module
  inventory, dead-code audit, strict Clippy and architecture dependency graph.

### WEB-055: Prove the complete semantic application graph on WebAssembly

- **Status:** Open.
- **Depends on:** WEB-002, WEB-003, WEB-054.
- **Extends:** application composition root, Panproto-backed semantics, DSL,
  patterns, realization, project owners and generated protocol types.
- **Work:** Install and pin the repository's WebAssembly target and toolchain.
  Make the browser application graph compile for `wasm32-unknown-unknown` with
  explicit deterministic randomness, browser clock injection and bounded error
  reporting. Remove terminal-only diagnostic features and ambient entropy from
  the browser feature set without weakening native diagnostics. Add one worker
  harness that loads, parses, realizes, schedules, edits and serializes a real
  project through the production application dispatcher.
- **Acceptance:** F0 passes. Browser and native fixtures produce the same
  owner identities, revisions, diagnostics, pattern traces, realization and
  project manifest. No TypeScript implementation of musical semantics exists.
- **Evidence:** WebAssembly build matrix, dependency feature audit, generated
  binding drift test, cross-target fixtures, memory ceiling and worker panic
  recovery.

### WEB-056: Specify and prove the render clock and binary ABI

- **Status:** Open.
- **Depends on:** WEB-054.
- **Extends:** `AudioKernel`, scheduler, current synth fixtures and Web Audio
  worklet harness.
- **Work:** Implement the independently versioned little-endian render ABI,
  dense epoch-local handles, safety, gesture, scheduled and telemetry lanes,
  frame clock anchors, epochs, schedule generations, batch sequencing,
  adaptive lookahead, atomic replacement, underrun and panic rules. Build a
  minimal production worklet wrapper and native decoder. Exercise shared rings
  and transferable-message batch transport. Render at least one fixture from
  every subtractive, six-operator FM, wavetable, sample, tonal drum and GM drum
  path through the worklet.
- **Acceptance:** F1 and F2 pass. Old generations cannot sound after their
  activation boundary. Message fallback sends batches rather than event-sized
  messages. Panic and final gesture capacity remain available under flood.
  Worklet processing performs no allocation, lock, memory growth, parsing,
  decoding or graph construction.
- **Evidence:** ABI layout snapshots, native decoder round trip, fake-clock
  property tests, all-engine audio artifacts, queue saturation, tempo and seek
  cases, suspend or resume record and render-deadline trace.

### WEB-057: Implement and crash-test the hybrid browser repository

- **Status:** Open.
- **Depends on:** WEB-003.
- **Extends:** project repository port, project schema, asset identities and
  browser storage.
- **Work:** Make IndexedDB the transactional owner of manifests, revisions,
  blob references and migrations. Store immutable large blobs in OPFS and add
  the bounded chunked-IndexedDB fallback. Implement stage, digest, complete,
  manifest commit, orphan recovery and age-gated garbage collection. Separate
  canonical project data from disposable decoded caches. Add quota preflight,
  persistent-storage explanation and request, `.neume-project` backup and
  restore, and migration rollback.
- **Acceptance:** F3 passes. Injecting termination after every persistence step
  never replaces the last valid manifest with a partial project. Missing or
  corrupt blobs fail with recoverable facts. Clearing Cache Storage cannot
  delete a project. Both blob adapters obey the same repository tests.
- **Evidence:** Fault-injection matrix, OPFS and IndexedDB adapter suites,
  migration corpus, quota and eviction scenarios, offline reload, backup and
  site-data recovery drill.

### WEB-058: Freeze browser tiers, origin topology and deployment headers

- **Status:** Open.
- **Depends on:** WEB-009.
- **Extends:** supported-browser ledger, application bootstrap, service worker,
  embed and hosting configuration.
- **Work:** Define exact Core, Isolated, Storage, Device and Companion capability
  records and generated UI projections. Establish an isolated full-app origin
  and a separately scoped non-isolated embed origin. Implement their CSP,
  COOP, COEP, CORP, CORS, Permissions Policy, framing, MIME, cache and
  service-worker headers in a local production-equivalent harness. Pin the
  release browser matrix and build runtime feature detection that reports
  availability, permission, adapter, reason, latency class and tested status.
- **Acceptance:** F4 and the origin portion of F5 pass. Every Core browser
  reaches first sound, edits, automates, reloads and exports. The embed uses the
  message transport without weakening app isolation. Denied device permissions
  do not disable Core playback. Unsupported browsers receive precise facts.
- **Evidence:** Header snapshots, web-platform capability tests, browser and
  mobile matrix, first-sound trace, embed tests, service-worker scope audit and
  ten-minute stress records.

### WEB-059: Implement parameter gesture and automation transactions

- **Status:** Open.
- **Depends on:** WEB-003.
- **Extends:** application command families, endpoint descriptors, undo,
  automation, modulation and MIDI mapping.
- **Work:** Add typed begin, set, end and cancel gesture operations plus exact
  set, reset, modulation assignment, automation write and MIDI-learn leases.
  Define revision checks, gesture tokens, monotonic sequences, canonical value
  parsing, target-frame assignment, smoothing, intermediate coalescing,
  reserved final capacity, engine-change revocation and one-record undo.
  Publish base, automation, modulation and effective values independently.
- **Acceptance:** F6 protocol behavior passes before synth controls are built.
  Pointer, keyboard, numeric, macro, MIDI and automation inputs can share the
  protocol without competing authorities. Flooding intermediate changes never
  drops the accepted final value or fragments undo.
- **Evidence:** State-machine and property tests, stale revision and preset
  replacement cases, queue saturation, sample-frame receipts, undo and MIDI
  learn lease fixtures.

### WEB-060: Implement private encrypted project sharing

- **Status:** Open.
- **Depends on:** WEB-057, WEB-058.
- **Extends:** project bundle, browser cryptography, share link and hosted
  storage threat model.
- **Work:** Keep bounded source-only shares in the URL fragment. For larger
  shares, serialize and validate a bundle, generate a new 256-bit AES-GCM key
  and fresh 96-bit nonce through Web Cryptography, authenticate schema and
  declared length, upload ciphertext only, and keep the base64url key in the
  fragment. Add opaque locator, deletion
  capability, retention and size enforcement, authenticated metadata, bundle
  digest validation and clear separation from public gallery publishing.
- **Acceptance:** The service cannot decrypt or compare plaintext projects.
  Wrong keys, changed ciphertext, replayed metadata, expired shares and corrupt
  bundles fail closed. Network and server logs contain no source, key or
  private project metadata beyond declared bounded transport facts.
- **Evidence:** Cryptographic test vectors, tamper and replay tests, network
  capture, fragment privacy test, service threat model, deletion and retention
  scenarios.

### WEB-061: Implement exclusive runtime modes and atomic state transfer

- **Status:** Open.
- **Depends on:** WEB-003, WEB-004, WEB-054.
- **Extends:** application capabilities, project load plan, state transfer,
  browser adapter and companion adapter.
- **Work:** Model Browser and Companion as mutually exclusive authority modes.
  Require stopped transport, generate a versioned transfer bundle, negotiate
  requirements and resource profile, show an adaptation plan, atomically apply
  in the destination and retain the source state until success. Rebind the
  generated client adapter and reload projections only after commit. Explicitly
  reject mixed browser and companion audio graphs.
- **Acceptance:** Failed attach or detach leaves the original mode and project
  authoritative and restartable. Successful transfer preserves source,
  transport position, synth patches, routing, automation, assets and supported
  runtime state. Native plugin requirements block browser transfer with exact
  facts. No two musical clocks run for one project.
- **Evidence:** Bidirectional transfer matrix, injected failure tests, plugin
  and resource requirement fixtures, revision and undo checks, browser E2E.

### WEB-062: Freeze resource profiles and performance budgets

- **Status:** Open.
- **Depends on:** WEB-055, WEB-056, WEB-058.
- **Extends:** current 24 tonal and 12 drum voice defaults, worklet memory,
  performance ledger and project requirements.
- **Work:** Define Compact, Standard and Extended versioned profiles covering
  voices, tracks, buses, effects, events, graph banks, asset arenas, telemetry,
  maintenance copy and fixed WebAssembly memory. Preflight complete allocation,
  expose chosen and required profiles, implement explicit downgrade plans and
  freeze first-content, editor-ready, WebAssembly-ready, first-sound,
  control-latency, render-utilization, memory and queue budgets from named
  desktop and mobile measurements.
- **Acceptance:** Allocation failure never silently changes musical behavior.
  Standard preserves the current voice counts. All built-in synths meet the
  selected profile under stress. Projects open read-only or with an explicit
  adaptation report when requirements exceed the available profile.
- **Evidence:** Named-device benchmark ledger, fixed-memory assertions,
  all-engine polyphony stress, profile serialization, allocation-failure and
  downgrade tests.

### WEB-063: Close external integration and visual parity architecture

- **Status:** Open.
- **Depends on:** WEB-038, WEB-058.
- **Extends:** Strudel integration manifest, browser input adapters, foreign
  engines, visuals and license policy.
- **Work:** For Web MIDI, serial, motion, gamepad, MQTT, OSC, SuperDirt, Csound
  and Hydra-equivalent behavior, freeze the browser, sandboxed engine,
  companion or bridge adapter; permission and trust boundary; timing model;
  reconnect policy; test double; supported browser tier; and license decision.
  Require an independent pattern-driven visual engine for musical parity.
  Treat direct Hydra integration as an additional adapter. Bundle or bridge a
  sandboxed Csound route so it is not left as an optional aspiration.
- **Acceptance:** Every integration row has one implementable architecture and
  evidence plan. No bridge accepts unbounded unauthenticated network input.
  No license-sensitive dependency is copied or bundled without a recorded
  decision. Visual rendering and foreign engines cannot become audio clocks.
- **Evidence:** Integration ADRs, license record, adapter schemas, threat model,
  timing fixtures and deterministic test-double demonstrations.

## Browser-native runtime and Strudel parity expansion

The identifiers in this section were assigned after the original TUI-parity
backlog. Their dependency order, not their numeric order in this document,
governs implementation.

### WEB-038: Pin the complete Strudel functional parity manifest

- **Status:** Open.
- **Depends on:** WEB-001.
- **Extends:** official Strudel learning and technical manuals reviewed on
  2026-08-22, Neume capability inventory and documentation drift tests.
- **Work:** Build a checked manifest of every public user-observable Strudel
  capability: REPL evaluation, mini-notation, factories, time transforms,
  randomness, signals, tonal and xenharmonic tools, samples, soundfonts,
  synths, effects, global orbits, visual feedback, MIDI, OSC, SuperDirt,
  MQTT, serial, keyboard, gamepad, motion, Hydra-style visual synthesis,
  Csound, sharing, embedding, audio export, installable PWA, offline use,
  console, settings, examples and reference. Record the Neume owner, ergonomic
  route, backlog item, expected evidence and any inherently native adapter.
  Exclude arbitrary JavaScript execution itself while requiring equivalent
  musical results through typed Neume features. Record the independent
  implementation and license policy.
- **Acceptance:** No capability on a pinned public page is unclassified. Each
  row is exact musical parity, equivalent Neume workflow, or a browser-limited
  feature with a tested companion or bridge route. "Planned" is not accepted
  as release evidence. Manifest drift fails CI when the reviewed baseline is
  intentionally advanced.
- **Evidence:** Versioned manifest, source-page index, reviewer record,
  manifest schema tests, documentation and backlog coverage tests.

### WEB-039: Generalize Neume patterns and implement full mini-notation

- **Status:** Open.
- **Depends on:** WEB-038.
- **Extends:** Neume pattern combinators, DSL parser, eager mini-notation,
  categorical structures, scheduler, tonal and stochastic owners.
- **Work:** Replace eager flat pattern assumptions with one queryable temporal
  representation capable of denoting events and continuous controls over an
  arbitrary requested arc. Define compositional sequence, stack, choice,
  interleave, polymeter, polyrhythm, Euclidean rhythm, structural and
  conditional transforms, deterministic randomness and continuous signals.
  Extend mini-notation with documented nesting, grouping, polyphony,
  elongation, replication, alternation, offsets, probability, Euclidean,
  polymetric, subdivision and control-value behavior. Integrate notes, scales,
  chords, voicings, tunings and xenharmonic pitches without hard-coding one
  tradition. Make clean DSL and crate API breaks and update every example,
  book test, foreign route and runtime consumer.
- **Acceptance:** Pattern queries are deterministic for arc and seed, finite
  to evaluate, transport independent and lawful under specified composition
  laws. Full-arc and partitioned-arc queries agree. Continuous and discrete
  patterns compose. No eager compatibility representation survives as a
  second authority.
- **Evidence:** Algebraic property tests, notation corpus, parity musical-trace
  fixtures, scheduler regressions, fuzz tests, all examples and book tests.

### WEB-040: Compile the shared Neume application kernel to WebAssembly

- **Status:** Open.
- **Depends on:** WEB-003, WEB-004, WEB-054, WEB-055.
- **Extends:** `ApplicationCompositionRoot`, application port, document
  session, realization, translation, live owners and platform traits.
- **Work:** Build on the enforced `neume-engine`, portable `neume-live` and
  `neume-web-runtime` boundary. Implement browser adapters for clock,
  persistence, assets, jobs, MIDI and audio publication. Compile the
  authoritative Rust parser, patterns, realization, scheduler, application
  use cases and bounded projections to WebAssembly in a dedicated application
  worker. Generate the TypeScript boundary. Remove operating-system and native
  plugin dependencies from the browser graph without stubbing core musical
  behavior. Add deterministic startup, resource ceilings, cancellation and
  panic reporting.
- **Acceptance:** A worker loads, parses, realizes, schedules and edits a real
  project without a companion. Its commands, revisions, diagnostics and
  projections match a native fixture. No parser, scheduler, realizer or
  project model is duplicated in TypeScript.
- **Evidence:** WebAssembly build gate, dependency graph audit, native and
  browser projection fixtures, worker integration tests, memory ceilings and
  panic recovery tests.

### WEB-041: Build the allocation-free browser AudioWorklet runtime

- **Status:** Open.
- **Depends on:** WEB-040, WEB-056, WEB-062.
- **Extends:** allocation-free DSP core, scheduler event batches, runtime
  command admission and telemetry.
- **Work:** Turn the WEB-056 render ABI harness into the production
  `neume-web-audio` wrapper around `neume-engine::AudioKernel`. Allocate the
  selected WEB-062 fixed resource profile. Use shared rings on the isolated app
  origin and transferable batches on the embed fallback. Implement paged asset
  staging, two graph banks, audio unlock through the first Play gesture,
  suspend or resume epochs, sample-rate handling, clock anchors, adaptive
  horizon, telemetry, underrun and panic. Forbid parse, allocation, lock,
  memory growth, sample decode and graph construction in `process()`.
- **Acceptance:** A hosted browser plays synthesized Neume audio without the
  companion under both queue paths. Updates preserve order and documented
  sample or block boundaries. Deadline misses, late events, voice stealing and
  queue overflow are visible. UI suspension cannot block audio processing.
- **Evidence:** Worklet harness, allocation and bounded-work tests, Chromium,
  Firefox and WebKit audio tests where supported, queue stress, background-tab
  and long-run profiles.

### WEB-042: Replace partial synth parameters with one complete schema

- **Status:** Open.
- **Depends on:** WEB-003, WEB-059.
- **Extends:** `PatchParams`, `PatchField`, `PluginParam`, endpoint
  descriptors, automation, modulation, MIDI mapping and preset serialization.
- **Work:** Cleanly replace `PatchField` and incomplete generic metadata with
  versioned `SynthParameterId` and typed compound-editor descriptors. Cover
  every meaningful `PatchParams` field, every six-operator FM field, waveform
  and topology enum, wavetable and sample selection, drum voice and modifier,
  macro and modulation route. Describe engine applicability, group, labels,
  explanation, accessibility text, value type, unit, range, default, step,
  legal enum, response curve, formatter, parser, control type, automation
  rate, smoothing, modulation eligibility, display tier and base, automated,
  modulated and effective values. Generate preset validation, protocol DTOs,
  TUI controls and reference data from the owner schema.
- **Acceptance:** A coverage test reaches every parameter and legal compound
  editor for its applicable `VoiceKindTag`. No web component hard-codes an
  owner range, unit or default. The old partial authority is deleted, and all
  in-repository consumers use the new identities.
- **Evidence:** Compile-time and runtime coverage tests, schema snapshots,
  preset round trips, automation and MIDI mapping tests, generated reference
  drift gate, strict Clippy.

### WEB-043: Port and verify every built-in Neume synth engine

- **Status:** Open.
- **Depends on:** WEB-041, WEB-042, WEB-056, WEB-062.
- **Extends:** `neume-synth` subtractive, six-operator FM, wavetable, sample,
  tonal drum and GM-style drum engines, presets, tuning, bend and gestures.
- **Work:** Make the shared DSP core compile and run for native and WebAssembly
  targets without forking its synthesis algorithms. Cover subtractive
  oscillators, filters, envelopes, LFOs, unison, drift and drive; FM algorithms
  and all six operators; wavetable frames and modulation; sample regions,
  loops, root pitch and interpolation; tonal drum kinds and modifiers; and GM
  drum voices, choking and routing. Prepare asset and structural changes off
  the worklet. Define deterministic voice allocation and explicit resource
  limits for browser devices.
- **Acceptance:** Every `VoiceKindTag` and built-in preset sounds in the hosted
  app. Tuning, bend, continuous gestures, automation and preset changes match
  native event behavior. New voice kinds fail a coverage gate until browser
  DSP, schema, preset, controls, accessibility and docs are registered.
- **Evidence:** Exact event traces, cross-build audio comparisons with stated
  tolerances, per-engine preset corpus, polyphony and voice-steal stress,
  sample-rate matrix, suspend or resume and eight-hour stability tests.

### WEB-044: Build the descriptor-driven Synth Workbench

- **Status:** Open.
- **Depends on:** WEB-011, WEB-017, WEB-042, WEB-043, WEB-059.
- **Extends:** synth parameter schema, presets, automation, modulation, MIDI
  learn, action catalog and design tokens.
- **Work:** Build a searchable sound browser with engine, category and tag
  filters, favorites, recent sounds, keyboard audition, initialize, user
  preset import or export, A and B comparison, undo, redo and randomization
  with locks. Add performance macros and specialized engine pages: oscillator,
  filter and envelope views for subtractive; algorithm graph and six operator
  panels for FM; frame viewer and position editor for wavetable; waveform and
  region editor for sample; tonal drum editor; and GM kit grid with per-voice
  panels and choke groups. Add modulation visualization, source-to-destination
  assignment, automation, MIDI learn, value search and compact, standard,
  advanced and favorites layouts. Every drag route has numeric and keyboard
  alternatives.
- **Acceptance:** Every schema descriptor is reachable through search or an
  applicable engine page. Menus support reset, numeric entry, fine or coarse
  adjustment, copy, paste, favorite, automate, modulate and MIDI learn when
  legal. Base, automation, modulation and effective values are distinguishable
  without color. Touch, keyboard and screen-reader flows can select a preset,
  edit each control family and recover the default.
- **Evidence:** Generated descriptor coverage, component and interaction tests,
  per-engine Playwright journeys, ARIA snapshots, screen-reader record, touch
  device record and control-to-sound latency profile.

### WEB-045: Complete browser samples, maps, banks and soundfonts

- **Status:** Open.
- **Depends on:** WEB-041, WEB-043, WEB-048, WEB-057.
- **Extends:** sample engine, asset identities, project repository and remote
  sample maps.
- **Work:** Add built-in banks, bounded remote maps, user imports, preview,
  content hashes, lazy fetch, decode workers, cache quotas and deterministic
  missing-asset reports. Implement slicing, chopping, striation, looping,
  playback rate, tempo synchronization and legal sample transformations.
  Decode supported SF2 soundfonts in the asset worker into Neume multisample
  banks with explicit zones, root pitch, loop, envelope, bank and preset
  identities. Report unsupported generators or modulators as import loss
  rather than adding a second soundfont DSP engine. Prepare normalized,
  resampled and mipmapped data before worklet publication.
- **Acceptance:** Built-in, remote and local samples work without the
  companion and reload offline once cached. A synth-only project never waits
  for sample banks. Oversized, unsupported, redirected or corrupt assets fail
  safely. Browser remote fetches require HTTPS, readable CORS and no ambient
  credentials; other URLs offer import or explicit companion copy rather than
  an unrestricted hosted proxy. Project export records licenses, hashes and
  inclusion policy.
- **Evidence:** Sample map fixtures, offline cache tests, decode fuzzing,
  soundfont corpus, slicing trace tests, quota and corruption scenarios,
  attribution inventory.

### WEB-046: Complete browser effects, sends and global orbits

- **Status:** Open.
- **Depends on:** WEB-041, WEB-042, WEB-021.
- **Extends:** built-in effects, typed effect graph, buses, groups, sends and
  plugin parameter descriptors.
- **Work:** Port every built-in effect needed by Neume and the parity manifest,
  including filters, envelopes, distortion, drive, dynamics, panning, phasing,
  delay, reverb and spatial controls. Implement insert chains, send buses,
  shared global effects and Strudel-equivalent orbit workflows through Neume's
  typed routing abstractions. Give effects the same complete descriptor,
  automation, modulation, preset and accessibility treatment as synths.
- **Acceptance:** Browser tracks can build, reorder, bypass, route and automate
  bounded effect graphs without a companion. Structural graph edits are
  prepared off-thread and swap atomically. Native and browser fixtures agree,
  and existing bus abstractions are wired rather than deleted.
- **Evidence:** Per-effect impulse and audio fixtures, routing and orbit tests,
  graph swap stress, descriptor coverage, accessibility tests and CPU budgets.

### WEB-047: Implement complete live evaluation and named slots

- **Status:** Open.
- **Depends on:** WEB-002, WEB-005, WEB-012, WEB-039, WEB-040.
- **Extends:** document session, CodeMirror source ranges, live replacement,
  scheduler boundaries and playback source maps.
- **Work:** Add whole-document, current declaration, selection and cursor
  evaluation. Add multiple named live slots with create, replace, mute, solo,
  clear, restart and quantized atomic swap. Preserve last-known-good sound per
  slot, isolate diagnostics, map playing events back to exact source, and expose
  keyboard and touch evaluation actions. Provide embeddable mini workbench
  behavior through the same component and owners.
- **Acceptance:** Editing one invalid slot does not silence other slots or its
  previous valid generation. Evaluation commits at its requested boundary.
  Repeated evaluation cannot duplicate hidden voices. Highlighting and error
  state remain correct after edits, route translation and undo.
- **Evidence:** Fake-clock slot suite, CodeMirror selection and cursor tests,
  invalid-slot E2E, quantized swap traces, source mapping and cleanup tests.

### WEB-048: Deliver instant startup, durable projects, sharing and PWA

- **Status:** Open.
- **Depends on:** WEB-009, WEB-040, WEB-041, WEB-057, WEB-058, WEB-060.
- **Extends:** project repository port, asset manifest, browser storage and
  frontend shell.
- **Work:** Integrate the WEB-057 repository with IndexedDB manifests, OPFS
  immutable blobs and chunked IndexedDB fallback. Expose migrations, quota,
  persistence, backup, recovery and cache eviction facts. Load a useful
  synth-only example on first
  visit. Make the first Play gesture unlock and start audio. Add content-hashed
  service-worker asset sets, atomic updates, installable PWA, offline shell,
  compressed URL-fragment shares for bounded source, WEB-060 encrypted bundle
  shares, and the non-isolated mini workbench on its separate embed origin.
- **Acceptance:** A visitor needs no install, account or configuration to hear
  Neume. The application works offline after one successful visit. Canonical
  projects are never evicted as disposable cache. A stale client cannot pair
  with mismatched WebAssembly or worklet assets. Source-only fragment shares do
  not disclose source to the server.
- **Evidence:** First-visit and first-sound budgets, storage migration and quota
  tests, offline Playwright run, atomic update and rollback tests, share privacy
  inspection, embed suite and site-data recovery drill.

### WEB-049: Complete browser musical input, output and visuals

- **Status:** Open.
- **Depends on:** WEB-003, WEB-010, WEB-019, WEB-039, WEB-058, WEB-063.
- **Extends:** MIDI, OSC, clock, endpoint mapping, telemetry and visual pattern
  owners.
- **Work:** Add Web MIDI input, output, clock, program change and controller
  mapping; computer keyboard performance; gamepad and motion control; Web
  Serial where available; secure WebSocket MQTT; OSC and SuperDirt through a
  companion or narrow bridge; and explicit permission, disconnect and latency
  state. Add source highlighting, piano roll, punchcard, spiral, scope,
  spectrum and synchronized pattern-driven visual synthesis. Implement the
  independent Hydra-equivalent visual engine and the sandboxed Csound engine
  or explicit bridge selected by WEB-063. Add direct Hydra interoperation only
  when its separate license and sandbox decision permits it.
- **Acceptance:** Every integration in WEB-038 has a browser, companion or
  bridge path and capability explanation. Input floods are bounded. Visual
  rendering cannot alter audio timing. Permission denial and disconnect are
  recoverable. Test doubles exercise workflows without physical devices or
  public brokers.
- **Evidence:** Virtual device suites, MIDI timing and clock traces, bridge
  protocol tests, permission scenarios, visual snapshots and timing profiles,
  license review and named hardware records.

### WEB-050: Implement browser recording and deterministic offline export

- **Status:** Open.
- **Depends on:** WEB-041, WEB-045, WEB-046, WEB-048, WEB-057.
- **Extends:** output renderers, recorder, project persistence, synth and
  effect graphs.
- **Work:** Add bounded live master and stem capture, take persistence,
  waveform preview, rename, delete, project association and download. Add
  deterministic faster-than-real-time offline rendering in a worker for WAV
  and every browser-safe supported output. Preserve tempo, tuning, automation,
  synth, sample and effect behavior. Report foreign export support, loss and
  complements before download.
- **Acceptance:** Browser recordings survive reload. Offline and real-time
  renders agree within documented tolerances. Cancelled jobs release memory.
  Large renders stream or chunk without copying an unbounded buffer. Exports
  include exact project, engine and asset facts needed to reproduce them.
- **Evidence:** Render corpus for every synth engine and effect family,
  real-time comparison, cancellation and memory tests, multi-stem fixture,
  download and project round trip.

### WEB-051: Gate native and browser musical conformance

- **Status:** Open.
- **Depends on:** WEB-038 through WEB-050, WEB-054 through WEB-063.
- **Extends:** parity manifests, runtime test harness, synth fixtures,
  performance ledger and browser matrix.
- **Work:** Build one conformance runner that executes canonical event,
  pattern, tuning, live-evaluation, synth, sample, effect, input and export
  fixtures through native and browser targets. Compare exact traces and
  bounded audio tolerances. Add worklet allocation and deadline gates,
  first-sound and control-latency budgets, suspended-tab behavior, service
  worker mismatch tests and long-run memory checks. Link each Strudel and
  Neume parity row to current evidence.
- **Acceptance:** Every built-in synth engine and every mandatory parity row
  has passing exact-artifact evidence and F0 through F6 remain green. No
  browser-only golden file can hide a
  native mismatch. A new engine, parameter, effect, pattern capability or
  public claim fails CI until fixtures and inventory are updated.
- **Evidence:** Conformance reports, audio artifacts and tolerances, browser
  traces, callback gate output, coverage drift tests and eight-hour soak.

### WEB-052: Publish and rehearse the hosted application

- **Status:** Open.
- **Depends on:** WEB-031 through WEB-036, WEB-048, WEB-051, WEB-058, WEB-060.
- **Extends:** deterministic asset packaging, security headers, documentation,
  examples and release evidence.
- **Work:** Publish immutable content objects and atomically change the release
  pointer for the exact manifest. Apply the WEB-058 strict headers on separate
  isolated app and non-isolated embed origins and keep their service-worker
  scopes disjoint.
  Add deployment preview, rollback, cache purge, availability facts and a
  privacy-preserving status check without behavioral analytics. Curate a
  bounded, licensed, locally cached example gallery covering different genres,
  traditions and every synth engine. Rehearse fresh visit, repeat visit,
  offline, update, rollback, share, embed and companion attachment.
- **Acceptance:** The public URL produces sound through the built-in synth on
  all supported browsers after one Play gesture. No third-party runtime asset
  is requested. Deployment is atomic and reversible. Every example compiles,
  plays, exports and has tested documentation.
- **Evidence:** Header and network captures, deployment and rollback logs,
  browser matrix, offline rehearsal, example tests, licenses and exact asset
  digests.

### WEB-053: Add a lawful Strudel foreign translation route

- **Status:** Open.
- **Depends on:** WEB-038, WEB-039, WEB-045 through WEB-047.
- **Extends:** `neume-foreign`, Panproto lenses, loss reports, complements,
  source maps and Tidal-family routes.
- **Work:** Specify an independent Strudel source model for the lawful
  translatable subset. Parse, lower, emit and preserve complements through the
  existing lens architecture. Cover mini-notation, supported combinators,
  sound controls, samples, synths and effects where semantics are representable.
  Preserve unsupported JavaScript expressions as explicit complements or
  holes with precise support and loss evidence. Do not claim that functional
  parity makes arbitrary JavaScript source round-trip lossless.
- **Acceptance:** Bona fide representative programs round-trip exactly where
  the lens laws apply. Partial programs retain complements and diagnose exact
  unsupported regions without inventing sound. Source mappings support live
  highlighting, and documentation clearly separates musical capability parity
  from source-language translation coverage.
- **Evidence:** Lens law suite, cross-language fixtures, complement and loss
  snapshots, source-map tests, browser editor E2E and license review.

## Quality, release and documentation

### WEB-031: Complete the web threat model and security audit

- **Status:** Open.
- **Depends on:** WEB-007, WEB-008, WEB-041, WEB-045, WEB-048 through WEB-050,
  WEB-058, WEB-060.
  Include WEB-030 when LAN mode is enabled.
- **Extends:** repository security policy and dependency audit workflow.
- **Work:** Review assets, bootstrap, cookies, Origin and Host checks, DNS
  rebinding, WebSocket messages, file operations, uploads, downloads, plugin
  metadata, WebAssembly imports, worklet messages, remote audio assets,
  browser storage, service workers, shares, embeds, device permissions, logs,
  source maps, CSP, LAN pairing and denial-of-service limits.
  Add frontend dependency advisories and license checks to the existing
  process. Record residual risks without claiming a penetration test that did
  not occur.
- **Acceptance:** Every trust boundary and secret has an owner, lifetime,
  storage rule and test. High-risk findings are fixed or block release. No
  production response enables third-party script execution.
- **Evidence:** Reviewed threat model, automated adversarial suite, dependency
  reports, CSP capture, manual browser storage and network inspection.

### WEB-032: Meet the accessibility acceptance matrix

- **Status:** Open.
- **Depends on:** WEB-011 through WEB-029, WEB-044, WEB-047 through WEB-050.
- **Extends:** existing Neume accessibility ledger and WCAG 2.2.
- **Work:** Create a web-specific requirement and evidence matrix. Audit
  keyboard, focus, screen-reader names and state, status messages, contrast,
  forced colors, zoom, reflow, motion, touch targets, editor behavior, grids,
  tables, charts, dialogs and errors. Fix issues in shared components rather
  than adding panel-specific workarounds.
- **Acceptance:** Automated rules and ARIA snapshots pass on supported
  browsers. Named VoiceOver and NVDA sessions complete edit, diagnose, play,
  stop, session launch, mix, save and panic routes. All remaining limitations
  are documented with alternatives.
- **Evidence:** Accessibility matrix, Playwright ARIA snapshots, automated
  audit results, manual screen-reader records, keyboard-only video or notes,
  contrast and reflow evidence.

### WEB-033: Establish browser and protocol performance gates

- **Status:** Open.
- **Depends on:** WEB-010, WEB-012, WEB-020, WEB-027, WEB-041, WEB-043,
  WEB-044, WEB-048, WEB-050, WEB-062.
- **Extends:** existing real-time performance harness and runtime telemetry.
- **Work:** Measure hosted load, WebAssembly startup, first sound, editor input,
  edit acknowledgement, compile, parameter-to-sound latency, WebSocket round
  trip, projection serialization, transport updates, large session grid,
  charts, reconnect, memory, slow client, suspended tab and multi-client
  behavior. Set named-machine budgets from baselines. Retain native callback
  and worklet invariants during every stress scenario.
- **Acceptance:** CI enforces deterministic microbenchmarks where stable.
  Scheduled or manual browser profiles enforce environment-specific budgets.
  Eight hours of fake telemetry and edits show bounded server and client
  memory. Callback deadline and allocation tests do not regress.
- **Evidence:** Benchmark baselines, browser traces, heap profiles, server
  queue metrics, slow-client soak, callback regression output.

### WEB-034: Close the TUI parity inventory and delete duplicates

- **Status:** Open.
- **Depends on:** WEB-012 through WEB-029.
- **Extends:** WEB-001 parity inventory and extraction map.
- **Work:** Re-audit every TUI action, command, widget, inspector and workflow.
  Mark it as proven parity, equivalent host workflow or documented limitation
  with evidence. Delete superseded TUI-local handlers, mirrors and projection
  copies. Verify TUI and web both use the final application port and shared
  action catalog.
- **Acceptance:** No unclassified row remains. No temporary duplicate handler
  remains. Every limitation names its browser or host constraint and a tested
  alternative. Adding a new TUI capability without a web classification fails
  CI.
- **Evidence:** Final parity matrix, dead-code and dependency audit, TUI and
  web cross-interface scenario suite, clean strict Clippy.

### WEB-035: Package deterministic hosted and native browser assets

- **Status:** Open.
- **Depends on:** WEB-009, WEB-031, WEB-033, WEB-034, WEB-058.
- **Extends:** existing release archive, checksums, software bill of materials
  and clean-host rehearsal.
- **Work:** Add a reproducible frontend build and one asset manifest covering
  length, media type and digest for client content, semantic WebAssembly, DSP
  WebAssembly, worklet, app and embed bootstraps, their separate service
  workers, migrations and built-in sound index. Bind the complete version tuple
  and manifest digest to the native binary. Publish immutable objects before
  atomically changing the hosted release pointer. Package `neume-web` and the
  identical content set for each native target, include licenses and source
  notices, omit public source maps unless explicitly reviewed, and add update,
  rollback, offline hosted and packaged smoke.
- **Acceptance:** The binary and service workers refuse mismatched assets. No
  live update mixes application worker, worklet or protocol generations. A
  clean native host launches with network disabled, and the hosted set works
  offline after caching. No Node runtime or package install is needed by the
  end user. Checksums, notices and software bills of materials cover both
  ecosystems.
- **Evidence:** Exact-artifact matrix, offline smoke, digest mismatch test,
  reproducibility comparison, archive inventory and license report.

### WEB-036: Write complete Diataxis documentation

- **Status:** Open.
- **Depends on:** WEB-034, WEB-035, WEB-038 through WEB-050, WEB-053 through
  WEB-063.
- **Extends:** Rust book, crate README style and tested book examples.
- **Work:** Add multiple tutorials for first browser sound, live coding and
  contrasting genres or traditions; how-to guides for every built-in synth,
  presets, modulation, automation, samples, effects, MIDI learn, launch,
  files, foreign views, native plugins, audio, recording, projects, sharing,
  embedding, offline use, recovery, accessibility and LAN pairing; reference
  for mini-notation, Strudel parity, every synth parameter, action, command,
  protocol capability, panel, preference and limitation; and explanation of
  portable crate ownership, browser capability tiers, render clock, binary ABI,
  resource profiles, hybrid storage, encrypted sharing, authority transfer,
  revisions, last-known-good sound, subscriptions, translation loss and
  browser boundaries. Add professional `neume-engine`, `neume-web-runtime`,
  `neume-web-audio`, `neume-web`, browser developer and synth UI documentation.
- **Acceptance:** Each page has one Diataxis purpose. All commands and code
  snippets run in documentation tests or explicit packaged smoke. TUI and web
  docs cross-link shared concepts without copying owner truth. Prose contains
  no em dash or en dash.
- **Evidence:** mdBook build and test, link check, command inventory drift
  test, README style test, authored-prose dash check.

### WEB-037: Run final web release readiness and handoff

- **Status:** Open.
- **Depends on:** WEB-031 through WEB-036, WEB-051 through WEB-053. Also
  depends on WEB-030 for any release that claims LAN access.
- **Extends:** existing release readiness gate and operational evidence
  ledger.
- **Work:** Run exact packaged artifacts on supported clean hosts and browsers.
  Exercise first visit, offline reload, every synth engine, parameter editing,
  invalid source recovery, live slots, session launch, mixer, effects, samples,
  native plugin, MIDI and other browser inputs, audio recovery, recording,
  project round trip, sharing, embedding, export, reconnect, assistive
  technology and secure LAN where claimed.
  Reconcile all evidence and known limits into the release gate.
- **Acceptance:** Every mandatory web requirement has current evidence tied to
  the exact artifact. Missing real hardware, browser, screen-reader or LAN
  evidence blocks only the corresponding claim and is never replaced by a
  mock result. The release readiness command fails closed on missing evidence.
- **Evidence:** Digest-verified artifact matrix, clean-host records,
  browser matrix, hardware and plugin notes, accessibility records, final
  backlog and release ledger reconciliation.

## Milestones

### W-1: Architecture closure and feasibility

WEB-054 through WEB-063 plus their shared protocol and scaffold dependencies.
The portable crate split, semantic WebAssembly graph, all-engine worklet,
render clock, binary ABI, hybrid repository, browser tiers, origin topology,
gesture transactions, encrypted sharing, authority transfer, resource profiles
and external integration decisions are implemented. F0 through F6 pass and
freeze the first measured budgets.

### W0: Browser-native architectural slice

WEB-001 through WEB-005, WEB-009 through WEB-012, WEB-019, WEB-040 through
WEB-043 and WEB-048. A visitor opens the hosted app, presses Play once,
hears the subtractive synth, edits and reevaluates source, sees exact
diagnostics, retains last-known-good sound and reloads offline without the
companion.

### W1: Pattern and live-coding parity

WEB-013 through WEB-017, WEB-038, WEB-039, WEB-047, WEB-053 and WEB-063. Full
mini-notation, queryable patterns, named slots, language-aware editing,
structural inspection, realization editing and lawful foreign translation are
covered by the pinned Strudel manifest.

### W2: Complete sound and instrument system

WEB-021, WEB-022, WEB-024, and WEB-042 through WEB-046 and WEB-050. Every
subtractive, six-operator FM, wavetable, sample, tonal drum and GM drum engine
runs in the browser and native runtime with complete parameters, specialized
controls, samples, effects, recording and export.

### W3: Complete composition and performance workspaces

WEB-018, WEB-020 through WEB-029 and WEB-049. Files, projects, sharing, session
launch, mixer, routing, MIDI and other inputs, visuals, cues, automation,
monitoring, help, preferences, accessibility routes and mobile layouts are
complete.

### W4: Optional native and network extensions

WEB-006 through WEB-008, WEB-030 and WEB-061. Native files, audio devices,
plugins, windows, atomic authority transfer and opt-in secure LAN controllers
work without weakening the hosted browser defaults.

### W5: Hardened hosted and packaged release

WEB-031 through WEB-037 and WEB-051 through WEB-052. Security, accessibility,
performance, both parity inventories, DSP conformance, packaging, hosted
deployment, documentation and exact-artifact evidence pass.

## Backlog maintenance rule

When implementation reveals a missing abstraction, add the smallest item that
extends the existing owner and place it before its consumers. Do not solve a
collision by deleting a useful abstraction, duplicating a TUI handler in the
web host, or widening a protocol DTO into an untyped escape hatch. Because the
project is prerelease, prefer a clean generalization and update all consumers
in one change. Reopen an accepted architecture decision only with failing gate
or implementation evidence, and update its decision-register row, dependent
items, fixtures and documentation together.
