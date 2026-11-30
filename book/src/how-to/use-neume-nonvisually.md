# Use Neume without relying on audio or the TUI

I'll use `piece.neu` to show how you can edit a score, inspect specific
errors, and control playback from an editor or terminal. Audio playback
is optional. The parser and the voice-leading checker both have text output.

## Install the command tools and editor support

If you use VS Code, open the Command Palette after installing the extension
and run `Neume: Describe Language Server Status`. The result says whether
the server is starting, ready, stopped, or failed. For a failure, run
`Neume: Show Language Server Output` and read the startup log.
[Install Neume](install.md) · [Install the VS Code extension](install-vscode-extension.md)

## Edit and save source

Open `piece.neu` in your editor and use its usual text navigation and save
commands. Its diagnostics show the severity, code, source range, and message.
The message includes a `Help:` suggestion when one is available. VS Code's
Command Palette gives keyboard access to Neume's package help and its
language server status, restart, and output commands.

## Inspect diagnostics as JSON Lines

To read or process diagnostics outside the editor, write them to a file.

```console
neume --diagnostic-format json parse piece.neu 2> diagnostics.jsonl
```

*JSON Lines* gives you one JSON object per line. A source failure gives a
`diagnostic` record with the location, stable code, line, caret, and hints,
then an `error` record with the exit code and error kind. We can use the same
format for an error before a source file is opened. For instance, this
command writes an argument error to its own file.

```console
neume --diagnostic-format=json not-a-command 2> argument-error.jsonl
```

## Inspect voice-leading checks without color

```console
neume check piece.neu --json > check.json
```

Here we get a whole JSON document. A clean check exits 0. A check with
violations writes the report and exits 1. Look for the tick, voice
identities, rule index, and kind on each violation.

## Start and stop playback

If you want to start the synth or send MIDI, use `--verbose` to get a new
line for each status update. This avoids reading a line that keeps being
overwritten.

```console
neume --verbose play piece.neu --audio-profile studio.toml
```

At startup, look for the chosen device, sample rate, channels, format,
buffer, clock mode, fallbacks, MIDI ports, and audition mode. To finish,
press Ctrl-C and check for `stopping`.

If a stream fails, playback stops and Neume silences its notes. Use the
status to decide whether to wait for the device or choose one yourself.

| Status | Meaning |
| --- | --- |
| `status=device_absent action=wait` | Neume is waiting for the selected device. |
| `status=configuration_changed action=blocked` | The device returned with a different configuration. Approval is required to switch. |
| `status=exact_reopen_ready action=recover_exact` | Neume can reopen the same device with the same settings. |
| `status=recovered` | The report gives the silent gap, preserved state, discarded commands and inputs, and note-silencing details. |

[Recover from an audio stream fault](../reference/audio-profiles.md#recovery-after-a-stream-fault)

## Use reduced motion in the TUI when a visual terminal is suitable

```console
neume-tui piece.neu --audio-profile studio.toml --reduced-motion
```

The TUI redraws at most four times a second and turns off playback tinting in
the source. Its control loop still runs at 30 Hz. The status line names the
focused pane and reports `PLAYING` or `STOPPED`. Use F5 to switch between
those states, Alt-S to save, F3 for diagnostics, and F1 for help.
[Accessibility reference](../reference/accessibility.md)
