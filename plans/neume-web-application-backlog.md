# Neume web application implementation backlog

Status: proposed and unstarted.

Architecture: [`neume-web-application-architecture.md`](./neume-web-application-architecture.md).

This backlog implements a local-first web application with the greatest
practical TUI capability parity. Neume is fully prerelease. Backward
compatibility is not a goal. When a coherent application port, command model,
projection, protocol, crate boundary, or source workflow requires a breaking
change, make the clean break and update every in-repository consumer in the
same item. Do not preserve obsolete commands or types behind aliases,
facades, translation shims, or duplicate handlers.

## How to read this backlog

Each item records:

- **Status:** `Open`, `In progress`, `Complete`, `Blocked`, or `Deferred`.
- **Depends on:** hard ordering dependencies.
- **Extends:** existing owners that must be reused.
- **Work:** the implementation scope.
- **Acceptance:** observable completion conditions.
- **Evidence:** tests, artifacts, measurements, or manual records required.

An item is not complete because a mock screen exists. The native owner,
application use case, protocol, browser behavior, accessibility route, and
relevant regression tests must all agree.

## Global implementation rules

1. The browser never owns canonical musical, runtime, project, plugin,
   routing, filesystem, or realization state.
2. Extend `neume-control::LiveApplicationPort`; do not add a second web
   application service.
3. Extract TUI application logic before wiring a browser control to it. The
   TUI must migrate to the extracted use case in the same item.
4. Use existing identities from source, structure, realization, schedule,
   session, track, bus, endpoint, plugin and project owners.
5. Keep all network, file, parse, schedule, plugin discovery, serialization
   and chart preparation work off the audio callback.
6. Bound every source, request, response, subscription, queue, file, log,
   event batch and telemetry frame.
7. State-channel overflow requires an explicit resync. Telemetry-channel
   coalescing and drops must be counted and visible.
8. No CDN, cloud account, analytics, remote font, public relay or runtime
   package download is introduced.
9. Use semantic HTML and accessible controls before custom canvas or ARIA.
10. Do not use em dashes or en dashes in prose.
11. Commit each coherent item or tightly coupled pair after focused and
    regression tests pass.

## Work sequence

```mermaid
flowchart TD
    A["WEB-001 parity contract"] --> B["WEB-002 document session extraction"]
    A --> C["WEB-003 protocol generation 2"]
    B --> C
    C --> D["WEB-004 shared dispatcher and subscriptions"]
    C --> E["WEB-005 shared action catalog"]
    D --> F["WEB-006 native host"]
    F --> G["WEB-007 loopback security"]
    G --> H["WEB-008 workspace file edge"]
    C --> I["WEB-009 frontend scaffold and generated types"]
    D --> J["WEB-010 client connection and revision store"]
    G --> J
    I --> J
    J --> K["WEB-011 accessible workbench shell"]
    B --> L["WEB-012 source editor"]
    H --> L
    J --> L
    L --> M["Composition feature cluster"]
    K --> N["Performance feature cluster"]
    M --> O["Parity and release gates"]
    N --> O
```

The first vertical slice is WEB-001 through WEB-012 plus WEB-019. It must load
one source, edit it, retain last-known-good sound after an invalid edit, show a
diagnostic, play or stop, reconnect, and run from packaged local assets. That
slice proves the architecture before broad UI implementation.

## Collision clusters

These files and concepts are likely collision points during parallel work:

| Cluster | Items | Coordination rule |
| --- | --- | --- |
| Application protocol and Rust DTOs | WEB-002 through WEB-005, WEB-013 through WEB-027 | One owner changes `neume-control` command and projection enums at a time; feature agents work against an agreed protocol commit |
| TUI `App` extraction | WEB-002, WEB-005, WEB-014, WEB-017, WEB-019 through WEB-025 | Partition by use-case module, then integrate through one root agent; no broad concurrent edits to `app.rs` |
| Browser connection store | WEB-010, WEB-012 through WEB-027 | Land channel reducers and generated types before feature components; feature branches do not invent local wire shapes |
| Main workbench layout | WEB-011, WEB-028, WEB-029, WEB-032 | One layout owner; feature panels expose bounded components without changing global navigation |
| Native host security | WEB-006 through WEB-008, WEB-030, WEB-031 | Security changes are serialized and reviewed against the threat model |
| CI and release workflow | WEB-009, WEB-030 through WEB-037 | Add isolated jobs first; one final owner reconciles required gates and artifacts |
| Documentation and parity inventory | WEB-001, WEB-034, WEB-036, WEB-037 | The parity table is authoritative and updated only from merged evidence |

## Foundation and shared application boundary

### WEB-001: Freeze the TUI capability parity contract

- **Status:** Open.
- **Depends on:** none.
- **Extends:** `book/src/reference/tui.md`, `crates/neume-tui/KEYBINDINGS.md`,
  TUI command registry, widget inventory, existing accessibility ledger.
- **Work:** Generate or maintain one checked capability inventory covering
  every advertised TUI action, command, inspector, mode, persistence path,
  monitor and accessibility alternative. Classify each capability as exact
  web parity, equivalent web workflow, host-window workflow, or documented
  browser limitation. Link every row to the owning Rust use case and planned
  backlog item. Add a drift test that fails when advertised TUI commands or
  widgets are added without a parity classification.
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
  realization, plugin, MIDI, audio, recording, project and export use cases.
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

### WEB-006: Add the native `neume-web` host shell

- **Status:** Open.
- **Depends on:** WEB-004.
- **Extends:** standard application assembly, live runtime startup, explicit
  audio profiles, application port and existing shutdown behavior.
- **Work:** Add the `neume-web` binary crate. Assemble one standard composition
  root, live runtime, endpoint publication and application port. Serve a
  health endpoint, bootstrap route, immutable content-hashed assets and one
  WebSocket endpoint. Add foreground lifecycle, exact port selection, URL
  printing, optional browser launch, panic and graceful shutdown. Keep the
  server loopback-only until WEB-030.
- **Acceptance:** One command starts a deterministic local host, loads an
  optional `.neu` file and audio profile, serves no directory listing, and
  exits without orphaning audio or workers. Closing a browser does not stop
  playback unless the explicit policy requests it.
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

### WEB-010: Build the connection, revision and subscription store

- **Status:** Open.
- **Depends on:** WEB-004, WEB-007, WEB-009.
- **Extends:** protocol negotiation, application snapshots, deltas,
  subscriptions and reports.
- **Work:** Implement bootstrap, authenticated WebSocket connection,
  negotiation, request correlation, timeouts, cancellation, reconnect with
  bounded backoff, per-channel revisions, retained-delta catch-up, resync,
  optimistic intent status and writer lease. Keep reducer state normalized by
  owner identity. Do not hide stale revisions with automatic replay of
  mutations.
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
- **Depends on:** WEB-002, WEB-008, WEB-010, WEB-011.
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
- **Depends on:** WEB-003, WEB-010, WEB-011.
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
- **Depends on:** WEB-008, WEB-012, WEB-017.
- **Extends:** source history, file commands, exporters, project persistence,
  snapshot persistence and project drift.
- **Work:** Add bounded workspace browser, recent resources, new, open, save,
  save-as, reload, source history, command undo or redo, project save or load,
  improv snapshot save or load, drift status and export jobs for every
  supported output. Add safe download for exports and explicit overwrite
  confirmation.
- **Acceptance:** File and project actions preserve host authority and
  revision preconditions. Export reports support and loss truth before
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

### WEB-022: Implement instruments, effects, presets and plugins

- **Status:** Open.
- **Depends on:** WEB-017, WEB-021.
- **Extends:** native plugin discovery worker, built-in synth presets, live
  plugin owners, parameter descriptors, MIDI mappings and window manager.
- **Work:** Add bounded searchable instrument, effect and preset pickers;
  track device chain; plugin information; parameter controls; synth program
  change; parameter mapping; MIDI CC mapping; discovery progress and native
  GUI open or close. Keep plugin identifiers opaque and host-owned.
- **Acceptance:** Discovery never blocks the request loop or audio callback.
  Parameters use owner units, ranges, steps and labels. Native GUI operations
  clearly state that the window opens on the host. Missing, crashed or
  unsupported plugins yield durable requirements and diagnostics.
- **Evidence:** Fake plugin catalog E2E, existing CLAP and VST3 host tests,
  discovery cancellation test, manual native GUI record, accessible picker
  and parameter tests.

### WEB-023: Implement MIDI inputs, routes, mappings and clock

- **Status:** Open.
- **Depends on:** WEB-017, WEB-021.
- **Extends:** MIDI device catalog, route owner, mapped endpoints, MIDI
  activity, plugin mappings and `PulseClock`.
- **Work:** Add MIDI input selection, route creation and removal, channel and
  target configuration, activity facts, learn or explicit mapping, plugin CC
  mapping and MIDI clock master, slave or off controls. Batch event monitor
  updates through a bounded telemetry channel.
- **Acceptance:** Device and route identity is native and stable where the
  backend permits. Disconnect and reconnect are factual. Event floods report
  drops without starving state commands. Clock role conflicts are rejected by
  the existing owner.
- **Evidence:** Virtual MIDI integration tests, route and mapping round trips,
  flood and drop test, clock state tests, manual hardware record before real
  device support is claimed.

### WEB-024: Implement audio profiles, recovery and recording

- **Status:** Open.
- **Depends on:** WEB-008, WEB-019, WEB-021.
- **Extends:** audio device catalog, explicit profiles, exact negotiation,
  recovery coordinator, recorder, take persistence and runtime diagnostics.
- **Work:** Add factual input and output device catalog, configuration and
  channel roles, profile selection, exact reopen, recovery policy and report,
  record start or stop, take list and download. Require deliberate runtime
  restart when profile changes. Surface fallback count and prohibit silent
  device substitution.
- **Acceptance:** The app shows selected and negotiated facts separately.
  Device failure stops and silences according to existing policy and provides
  a textual recovery report. Recordings survive tab disconnect because the
  native host owns them. Unsupported browser-side audio capture is not
  implied.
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
- **Depends on:** WEB-020 through WEB-028.
- **Extends:** the same browser components and application actions.
- **Work:** Add narrow routes for editor, session, mixer, inspectors and
  monitors under a persistent transport region. Optimize the session grid,
  faders, scene launch, panic and cue controls for touch while preserving
  keyboard behavior. Add orientation and virtual keyboard handling. Do not
  create a reduced mobile command protocol.
- **Acceptance:** Essential performance operation works at 320 CSS pixels
  without two-dimensional page scrolling, except inside semantically
  two-dimensional grids or charts. Drag has button or numeric alternatives.
  Mobile disconnect or screen sleep does not stop the native host.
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

## Quality, release and documentation

### WEB-031: Complete the web threat model and security audit

- **Status:** Open.
- **Depends on:** WEB-007, WEB-008. Include WEB-030 when LAN mode is enabled.
- **Extends:** repository security policy and dependency audit workflow.
- **Work:** Review assets, bootstrap, cookies, Origin and Host checks, DNS
  rebinding, WebSocket messages, file operations, uploads, downloads, plugin
  metadata, logs, source maps, CSP, LAN pairing and denial-of-service limits.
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
- **Depends on:** WEB-011 through WEB-029.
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
- **Depends on:** WEB-010, WEB-012, WEB-020, WEB-027.
- **Extends:** existing real-time performance harness and runtime telemetry.
- **Work:** Measure local load, editor input, edit acknowledgement, compile,
  WebSocket round trip, projection serialization, transport updates, large
  session grid, charts, reconnect, memory, slow client, suspended tab and
  multi-client behavior. Set named-machine budgets from baselines. Retain
  audio callback invariants during every stress scenario.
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

### WEB-035: Package deterministic native host and browser assets

- **Status:** Open.
- **Depends on:** WEB-009, WEB-031, WEB-033, WEB-034.
- **Extends:** existing release archive, checksums, software bill of materials
  and clean-host rehearsal.
- **Work:** Add reproducible frontend build and asset manifest, bind protocol
  generation and asset digest to the native binary, package `neume-web` and
  client assets for every supported native release target, include frontend
  licenses and source notices, omit public source maps unless explicitly
  reviewed, and add offline packaged smoke.
- **Acceptance:** The binary refuses mismatched assets. A clean host launches
  with network disabled. No Node runtime or package install is needed by the
  end user. Archive checksums, notices and software bill of materials cover
  both ecosystems.
- **Evidence:** Exact-artifact matrix, offline smoke, digest mismatch test,
  reproducibility comparison, archive inventory and license report.

### WEB-036: Write complete Diataxis documentation

- **Status:** Open.
- **Depends on:** WEB-034, WEB-035.
- **Extends:** Rust book, crate README style and tested book examples.
- **Work:** Add multiple tutorials for first browser sound, composition and
  live performance; how-to guides for launch, files, language views, plugins,
  MIDI, audio profiles, recording, projects, recovery, accessibility and LAN
  pairing; reference for every action, command, protocol capability, panel,
  preference and limitation; and explanation of native ownership, revisions,
  last-known-good sound, subscriptions and browser boundaries. Add a
  professional `neume-web` crate README and web developer README.
- **Acceptance:** Each page has one Diataxis purpose. All commands and code
  snippets run in documentation tests or explicit packaged smoke. TUI and web
  docs cross-link shared concepts without copying owner truth. Prose contains
  no em dash or en dash.
- **Evidence:** mdBook build and test, link check, command inventory drift
  test, README style test, authored-prose dash check.

### WEB-037: Run final web release readiness and handoff

- **Status:** Open.
- **Depends on:** WEB-031 through WEB-036. Also depends on WEB-030 for any
  release that claims LAN access.
- **Extends:** existing release readiness gate and operational evidence
  ledger.
- **Work:** Run exact packaged artifacts on supported clean hosts and browsers.
  Exercise first source, invalid edit recovery, play or stop, session launch,
  mixer, plugin, MIDI, audio device recovery, recording, project round trip,
  export, reconnect, assistive technology and secure LAN where claimed.
  Reconcile all evidence and known limits into the release gate.
- **Acceptance:** Every mandatory web requirement has current evidence tied to
  the exact artifact. Missing real hardware, browser, screen-reader or LAN
  evidence blocks only the corresponding claim and is never replaced by a
  mock result. The release readiness command fails closed on missing evidence.
- **Evidence:** Signed or checksummed artifact matrix, clean-host records,
  browser matrix, hardware and plugin notes, accessibility records, final
  backlog and release ledger reconciliation.

## Milestones

### W0: Architectural vertical slice

WEB-001 through WEB-012 and WEB-019. One browser can securely load, edit,
diagnose, play, stop and reconnect while preserving last-known-good sound.

### W1: Composition parity

WEB-013 through WEB-018. The browser supports language-aware editing,
structural inspection, realization editing, command discovery, files, export
and project workflows.

### W2: Performance parity

WEB-020 through WEB-025. The browser supports session launch, mixer, routing,
plugins, MIDI, audio, recording, cues, macros and performance snapshots.

### W3: Monitoring and responsive operation

WEB-026 through WEB-029. Runtime health, logs, meters, charts, help, tutorial,
preferences and mobile controller layouts are complete.

### W4: Hardened and releasable web application

WEB-030 through WEB-037. Secure LAN is optional at product level but must be
complete before any non-loopback claim. Security, accessibility, performance,
parity, packaging, documentation and exact-artifact evidence pass.

## Backlog maintenance rule

When implementation reveals a missing abstraction, add the smallest item that
extends the existing owner and place it before its consumers. Do not solve a
collision by deleting a useful abstraction, duplicating a TUI handler in the
web host, or widening a protocol DTO into an untyped escape hatch. Because the
project is prerelease, prefer a clean generalization and update all consumers
in one change.
