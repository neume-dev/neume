# Accessibility status

This page records the repository accessibility audit for the currently
implemented Neume interfaces. It is an evidence report, not a certification.
Neume is prerelease, so barriers should be fixed with clean changes instead of
compatibility layers.

## Severity scale

| Severity | Meaning |
| --- | --- |
| P0 | The interface is unusable for a required task and has no equivalent route. |
| P1 | Install, edit, inspect errors, play or stop, or save is blocked for an affected user. A public alpha must not ship with an unresolved P1 product barrier. |
| P2 | A substantial workflow is harder, or an interface lacks evidence from representative assistive technology or terminals. |
| P3 | A minor clarity, convenience, or consistency problem. |

## Current findings

### Fixed repository barriers

| ID | Severity | Interface | Finding and fix | Repository evidence |
| --- | --- | --- | --- | --- |
| ACC-CLI-01 | P1 | CLI | Source diagnostics and command errors were text only. Global `--diagnostic-format json` now emits versioned JSON Lines on standard error, including source location, stable code, snippet, caret, hints, error kind, and exit code. Clap argument failures use a versioned JSON record too. | `neume-cli` binary integration tests parse every emitted line as JSON. |
| ACC-CLI-02 | P1 | CLI | Constraint check failures had no complete machine-readable result. `neume check FILE --json` now emits one versioned document even when violations produce exit code 1. | Unit and binary tests verify clean fields, violation arrays, and the nonzero result. |
| ACC-LSP-01 | P1 | LSP | Parser hints and typed remediation existed only in diagnostic extension data. Standard LSP diagnostic messages now include `Help:` lines, so clients that expose only code, range, severity, and message do not hide the corrective action. | In-process and framed out-of-process LSP suites verify diagnostics and protocol behavior. |
| ACC-VSC-01 | P1 | VS Code | Language server startup used a spinning status icon and status meaning depended too much on icon interpretation. The icon is static, every state includes text, the status item has button accessibility information, and `Neume: Describe Language Server Status` reads the current state through a normal editor notification. | Node tests cover every status state and reject the `~spin` modifier. The extension bundle builds. |
| ACC-TUI-01 | P1 | TUI | Transport state used only play and stop glyphs in its primary location. It now prints `PLAYING` or `STOPPED`; the shared status line also names the focused pane and the play or stop action. | Widget and snapshot tests inspect rendered terminal cells. |
| ACC-TUI-02 | P1 | TUI and CLI | Audio device faults were not polled by either application control loop. Both now poll the existing runtime coordinator, stop and silence on a fault, display text status, wait on absent or changed hardware, and automatically reopen only the exact retained device and configuration. Completed recovery reports expose the gap, configuration decision, exact transport and session revision continuity, before-report stale command and MIDI counts, and note silencing. Repeated status is suppressed. | Pure decision and formatting tests plus TUI widget tests run without hardware. Runtime coordinator tests own the transaction laws. |
| ACC-TUI-03 | P2 | TUI | Continuous source playback tinting had no reduced-motion control. `neume-tui --reduced-motion` disables that tint and caps visual redraws at four frames per second while the control loop continues at 30 Hz. | Source widget tests verify that reduced motion leaves playback spans untinted. |

### Open evidence and limitations

| ID | Severity | Scope | Status |
| --- | --- | --- | --- |
| ACC-EXT-01 | P1 release evidence | Ableton Extension | Blocked by the unfinished Ableton Extension delivery item. No keyboard, focus, announcement, contrast, motion, or screen reader claim is made for an extension artifact that does not yet exist. |
| ACC-SR-01 | P1 release evidence | Screen readers | No VoiceOver, NVDA, JAWS, Orca, or Narrator session was run in this repository environment. VS Code and standard LSP diagnostics use the host editor's accessibility routes, but that is not a screen reader test result. The full-screen TUI is not claimed as a nonvisual editor. |
| ACC-HOST-01 | P1 release evidence | Clean hosts | Packaged VSIX installation and CLI or TUI operation have not been exercised on clean supported hosts as part of this audit. Repository tests do not replace those rehearsals. |
| ACC-TERM-01 | P2 | Physical terminals | The default theme uses ANSI 256 colors, essential state has text or shape equivalents, and F-key routes are tested in the event dispatcher. Physical keyboard forwarding, Unicode glyph width, terminal zoom, and multiplexers still require representative host tests. |
| ACC-TUI-04 | P2 | TUI nonvisual operation | Alternate-screen terminal UIs are not consistently exposed by screen readers. Use the CLI and an LSP editor for the complete install, edit, diagnose, play or stop, and save route. Interactive grid performance remains a visual TUI workflow until tested assistive access exists. |
| ACC-MOTION-01 | P2 | TUI | Reduced motion lowers redraw frequency and disables source tinting. Dynamic numeric transport and meter values still change while audio runs. Scope and spectrum overlays remain opt-in. |

These evidence gaps block a broad accessibility or release-readiness claim.
They do not justify inventing results or treating repository unit tests as
physical assistive-technology evidence.

## Interface guarantees in repository tests

### Keyboard operation

The TUI keymap is a single advertised table. Tests drive every listed chord
through `App::handle_event`, verify modal priority, cover forward and backward
focus movement, and exercise save, diagnostics, and play or stop. The Command
Palette exposes every Neume VS Code command without requiring a pointer.

### Color independence

Transport state is text. Focus is named in the status line. Session cells use
distinct shapes for empty, filled, playing, and pending states. Mute, solo,
and record use letters. Diagnostics name severity and code. Audio faults and
recovery reports are complete text, not color-only alerts.

### Machine-readable and non-audio state

Use these repository-owned routes:

```console
neume --diagnostic-format json parse piece.neu 2> diagnostics.jsonl
neume check piece.neu --json > check.json
neume play piece.neu --audio-profile studio.toml --verbose
```

JSON diagnostics remain on standard error so successful command data on
standard output is not mixed with errors. `--verbose` uses newline status
records instead of an in-place progress line. In text mode, live recovery uses
single-line `key=value` records that can be logged or read aloud. In JSON mode,
the same record carries a structured probe or the complete runtime-owned
`AudioRecoveryReport` in `details`.

Runtime and window diagnostics retain their owner identities instead of asking
an assistive client to parse prose:

| Record kind | Structured evidence |
| --- | --- |
| `runtime_endpoint_degraded` | Exact requested endpoint identity, startup stage, typed reason, and active fallback. |
| `runtime_plugin_callback` | Plugin failure class, track index, plugin generation, and affected parameter when known. |
| `runtime_gui_control` | Plugin attach or detach operation, outcome, track, generation, and stable window identity. |
| `runtime_diagnostic_overflow` | Per-drain and cumulative rejected-record counts, pending count, and fixed capacity. |
| `runtime_diagnostic_coalesced` | Per-drain and cumulative callback-coalescing counts, pending count, and fixed capacity. |
| `window_manager_outcome` | Native request kind, stable window identity, and typed manager disposition. |
| `window_manager_overflow` | Exact number of native window outcomes coalesced after the bounded FIFO filled. |
| `audio_recovery` | Structured recovery probe or complete recovery report, including both `before_report` discard horizons. |
| `audio_recovery_failed` | Exact recovery phase, next action, and error text. |

Runtime sequence values are correlation identities. Concurrent producers may
be admitted in a different numeric order, so clients must process every JSON
Line they receive and must not discard a lower sequence value. Overflow and
coalescing records are the explicit evidence that a bounded authority could
not retain every transition separately.

## Required external acceptance

Before a public accessibility claim or alpha signoff, record all of the
following with exact versions and hosts:

1. keyboard-only install, edit, diagnose, play or stop, and save on each
   supported packaged host;
2. representative screen reader runs for the VS Code Problems view, Command
   Palette, status description command, editor navigation, and save;
3. terminal runs covering minimum supported dimensions, zoom, 256-color and
   monochrome presentation, Unicode width, F keys, Alt keys, and a
   multiplexer;
4. reduced-motion review while playback, meters, diagnostics, and plugin scans
   are active;
5. Ableton Extension review only after the actual artifact exists;
6. confirmation that audio fault detection, exact reappearance, changed
   configuration refusal, and recovery gap reports are perceivable without
   hearing the output.

See [Use Neume without relying on audio or the TUI](../how-to/use-neume-nonvisually.md)
for the current equivalent workflow.
