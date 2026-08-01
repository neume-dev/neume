# Use Neume without relying on audio or the TUI

This guide uses ordinary files, the CLI, and an LSP-capable editor. It avoids
the full-screen terminal interface and does not require hearing the audio to
inspect critical state.

No repository-only procedure can prove that a particular screen reader and
editor combination works. The [accessibility status](../reference/accessibility.md)
lists what has and has not been tested.

## Install the command tools and editor support

Follow [Install and set up](./install.md). For VS Code, also follow
[Install the VS Code extension](./install-vscode-extension.md).

Open the Command Palette and run `Neume: Describe Language Server Status`.
The resulting notification says whether the server is starting, ready,
stopped, or failed. `Neume: Show Language Server Output` opens the complete
startup log.

## Edit and save source

Open a `.neu` file in the editor and use its normal text navigation and save
commands. Neume does not require a custom graphical editor. Standard LSP
diagnostics include severity, stable code, source range, message, and `Help:`
remediation in the message presented by the client.

Use the Command Palette for Neume package help, server status, restart, and
output commands. This keeps every extension action keyboard reachable without
memorizing a pointer target.

## Inspect diagnostics as JSON Lines

Run:

```console
neume --diagnostic-format json parse piece.neu 2> diagnostics.jsonl
```

Each line in `diagnostics.jsonl` is one JSON object. A source failure emits a
`diagnostic` record followed by an `error` record. The first contains the
stable code, row, column, source line, caret position, and hints. The second
contains the process exit code and stable error kind.

Argument parsing can use the same form:

```console
neume --diagnostic-format=json not-a-command 2> argument-error.jsonl
```

## Inspect voice-leading checks without color

Run:

```console
neume check piece.neu --json > check.json
```

A clean result exits 0. A result with violations still writes the complete
JSON document, then exits 1. Each violation names its tick, voice identities,
rule index, and typed kind.

## Start and stop playback

Run:

```console
neume play piece.neu --audio-profile studio.toml --verbose
```

The startup records name the selected output, rate, channel count, sample
format, buffer, clock mode, fallbacks, MIDI ports, and audition mode. The
`--verbose` option uses newline status instead of an in-place terminal update.
Press Ctrl-C to stop. The process prints `stopping` before it shuts down.

If a stream fails or the exact device disappears, playback stops and notes are
silenced. Text records distinguish these cases:

- `status=device_absent action=wait` means Neume selected no replacement;
- `status=configuration_changed action=blocked` means the persistent device
  identity returned with incompatible facts;
- `status=exact_reopen_ready action=recover_exact` precedes the only automatic
  recovery path; and
- `status=recovered` includes gap duration, state preservation, discarded
  commands and input events, and note-silencing evidence.

Neume never chooses a fallback during automatic recovery. A changed device
requires an explicit application workflow and same-shape approval.

## Use reduced motion in the TUI when a visual terminal is suitable

If you do use the visual TUI, run:

```console
neume-tui piece.neu --audio-profile studio.toml --reduced-motion
```

This disables source playback tinting and caps redraws at four frames per
second without slowing the 30 Hz control loop. `F5` always toggles play or
stop. `Alt-s` saves, `F3` opens diagnostics, `F1` opens help, and the status
line names focus. The transport prints `PLAYING` or `STOPPED`.

This option is not a claim that the alternate-screen TUI works with a screen
reader. Prefer the editor and CLI route above for nonvisual operation.
