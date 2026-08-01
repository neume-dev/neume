# TUI

The `neume-tui` binary is a two-mode terminal user interface for editing and
performing `.neu` programs. Invoke it as
`cargo run --release -p neume-tui -- FILE.neu --audio-profile PROFILE.toml` in
development or `neume-tui FILE.neu --audio-profile PROFILE.toml` in an
installed build. With no `FILE` argument it opens an empty buffer. Editing and
inspection work without a profile, but live playback does not start until an
explicit profile is selected.

Add `--reduced-motion` to disable animated source playback tinting and limit
visual redraws to four frames per second. Input and the 30 Hz control loop stay
responsive.

The authoritative source is [`crates/neume-tui/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-tui); this page enumerates the keybinds, the ex-command surface, and the two modes.

## Layout

Three regions:

- **Source pane (left)**: the parsed source with syntax highlighting.
- **Inspector panel (right)**: per-area widgets toggled with function keys.
- **Status bar (bottom)**: BPM, current bar, active section, focused pane,
  textual transport state, last message, and mode indicator.

A help overlay (F1) covers the screen with a cheat-sheet of every keybind grouped by category. An ex-command bar opens at the bottom on `:` or `Alt-x`.

## Modes

| Mode | What it is for |
| --- | --- |
| **Composition** | Editing the `.neu` source. The source pane has primary focus. Most function keys are inspector toggles. |
| **Improv** | Performing the file as a session. The scene-grid widget gets larger; function keys remap to launch / mute / solo. |

Toggle modes with **F2**. The active mode is shown in the status bar.

## Universal keybinds

These work in any mode and any focus:

| Key | Action |
| --- | --- |
| `F1` | Help overlay (cheat-sheet of every keybind). |
| `F2` | Toggle composition / improv. |
| `F3` | Diagnostic pane (parse / schedule errors). |
| `F5` | Play / stop toggle. Universal: works with focus in the source editor. |
| `Ctrl-Space` | Same as F5, alternative chord. |
| `F6` | Rewind to bar 0. |
| `F9` | Plugin parameter pane. |
| `F10` | Spectrum analyser overlay. |
| `F11` | LUFS / true-peak meter overlay. |
| `F12` | Waveform scope overlay. |
| `:` | Open the command bar (vim convention). |
| `Alt-x` | Open the command bar (emacs convention). |
| `Esc` | Close whichever overlay is on top. |

## Composition-mode keybinds

| Key | Action |
| --- | --- |
| `Alt-s` | Save the current buffer. |
| `Alt-r` | Reparse. |
| `Alt-o` | Reload from disk. |
| `Alt-l` | Toggle log pane. |
| `Alt-z` | Command-level undo. |
| `Alt-Shift-Z` (or `Alt-y`) | Command-level redo. |
| `Ctrl-_` | Command-level undo (emacs alias). |
| `Alt-Shift-V` | Open the language-view picker. |
| `Ctrl-Shift-L` | Open the language-view picker (Kitty-protocol terminals only). |
| `F4` (or `Alt-i`) | Instrument picker. |
| `F7` (or `Alt-e`) | Effect picker. |
| `F8` (or `Alt-Shift-P`) | Preset picker. |
| `Alt-Shift-S` | Spectrum overlay (alt to F10). |
| `Alt-Shift-L` | LUFS overlay (alt to F11). |
| `Alt-Shift-W` | Scope overlay (alt to F12). |
| `Alt-Shift-M` | MIDI / plugin event monitor. |
| `Backspace` (focus outside editor) | Rewind. |

Inside the source pane (focus on the source editor), [tui-textarea](https://github.com/rhysd/tui-textarea)'s emacs-style bindings apply: `Ctrl-a` start of line, `Ctrl-e` end of line, `Ctrl-k` kill to end of line, `Ctrl-y` yank, `Ctrl-u` / `Ctrl-r` undo / redo character edits.

## Improv-mode keybinds

| Key | Action |
| --- | --- |
| `Space` | Play / stop toggle whenever focus is not on the source editor. |
| `Enter` | Launch the clip at the cursor (track + scene) on the next quantize boundary. |
| `Shift-Enter` | Launch the whole scene under the cursor. |
| `Ctrl-Enter` | Stop the track under the cursor. |
| Arrow keys | Move the cursor through the scene grid. |
| `m` | Mute the track under the cursor. |
| `s` | Solo the track under the cursor. |
| `r` | Arm / disarm the track under the cursor. |
| `[` / `]` | Nudge BPM down / up (hold `Shift` for the coarse step). |
| `+` / `-` | Nudge the track fader up / down. |
| `,` / `.` | Nudge the track pan left / right. |
| `1`-`9` | Launch scene N by index. |
| `q` | Cycle the launch-quantize setting. |
| Function keys | Same as composition mode (inspectors). |

## Ex-command bar

`:` or `Alt-x` opens it. Tab cycles completions. Up / Down navigates history.

### Composition mode commands

| Command | Action |
| --- | --- |
| `:parse` | Re-parse and show the declaration summary. |
| `:autoreparse on [MILLISECONDS]` | Opt into debounced reparsing after source edits. The default delay is 150 ms. |
| `:autoreparse off` | Disable editor-buffer automatic reparsing. This is the default. |
| `:watch on \| off` | Enable or disable bounded polling of the bound source file. Watching is off by default. |
| `:swap-policy session` | Follow the scheduled session's launch boundary. This is the default. |
| `:swap-policy cut` | Apply eligible sparse edits at the next audio boundary. |
| `:swap-policy boundary <none \| 1/16 \| 1/4 \| 1/2 \| 1>` | Apply eligible sparse edits at an explicit musical boundary. |
| `:swap-policy crossfade TICKS` | Crossfade an eligible sparse edit over a positive tick duration. |
| `:save [PATH]` (alias `:w`) | Save the buffer. |
| `:open PATH` (alias `:e`) | Open a different file. |
| `:export <fmt> <path> [--voice NAME] [--bpm N] [--ppq N]` | Export to `midi` / `lilypond` / `musicxml` / `rpp`. |
| `:schedule` | Dump the schedule pass output. |
| `:denote` | Dump the denote-to-Schema output. |
| `:theory` | Print the active theory model with axiom-check results. |
| `:eval EXPR` | Evaluate in a persistent seeded session; music becomes a live clip. |
| `:goto BAR` | Move the composition timeline highlight to a bar number. |
| `:help` (alias `:h`) | Help overlay. |
| `:language` (aliases `:lang`, `:view`) | Open the language-view picker. |
| `:run` | Re-run the live runtime against the current buffer. |
| `:save-project PATH` | Snapshot runtime state to a `.neume-project`. |
| `:load-project PATH` | Apply a `.neume-project` to the runtime. |
| `:click on \| off` | Click track. |
| `:count-in BARS` | Arm an N-bar count-in. |
| `:quit` (alias `:q`) | Exit. |

### Automatic source revisions

Automatic reparsing is opt-in. Each source edit advances one monotonic buffer
generation and replaces any older pending generation before parsing begins.
Only the newest generation reaches the existing parse, schedule, sparse-delta,
or full-reload path. `:parse`, `Alt-r`, and saving cancel a pending automatic
revision and process the current buffer immediately.

`:watch on` polls the currently bound source file on the TUI's existing tick.
An external change replaces an unmodified editor buffer, waits for the same
debounce boundary, and enters the same reparse path. If the editor contains
unsaved changes, the TUI reports an explicit conflict and retains both the
editor text and the sounding revision. Use save to keep the editor version or
`Alt-o` to reload the disk version. Invalid automatic or watched source keeps
the last-known-good sound and publishes the normal source diagnostic.

The selected `:swap-policy` affects eligible sparse deltas only. Structural
changes still use the existing full session-replacement path. Crossfade and
quantized-boundary semantics come from `neume-live::SwapPolicy`; the TUI does
not implement a separate swap engine.

### Improv mode commands

| Command | Action |
| --- | --- |
| `:play` / `:stop` | Transport. |
| `:seek BAR` | Jump transport to bar. |
| `:bpm N` | Change tempo. |
| `:meter N/M` | Change time signature. |
| `:quantize N` | Set launch quantize to N bars. |
| `:launch SCENE` | Launch a scene by name or index. |
| `:rec [PATH]` | Begin recording to a WAV at `PATH`. |
| `:tap` | Tap-tempo a beat. |
| `:mute TRACK` / `:solo TRACK` | Mute / solo a track. |
| `:vol TRACK DB` / `:pan TRACK X` | Track fader / pan. |
| `:send TRACK SEND DB` | Set send level. |
| `:send-add TRACK SEND` / `:send-remove TRACK SEND` | Send slot management. |
| `:send-mode TRACK SEND pre \| post` | Send mode. |
| `:send-enable TRACK SEND on \| off` | Send enable. |
| `:stop-track TRACK` | Stop a track. |
| `:save-snapshot PATH` / `:load-snapshot PATH` | Improv-mode state snapshot. |
| `:audio-profile status` | Show the selected path, exact negotiated input and output facts, and fallback count. |
| `:audio-profile list` | Show the factual device catalog with persistent identities and supported configurations. |
| `:audio-profile PATH` | Select an explicit profile and intentionally restart the runtime. |
| `:audio-profile reopen` | Reload the selected profile and reopen only the exact saved configuration. |
| `:synth-program TRACK PRESET` (alias `:prog`) | Change a track's synth preset live. |
| `:cue NAME` | Fire a cue. |
| `:meta` | Show program metadata. |
| `:cues` / `:mods` / `:automation` / `:sends` / `:constraints` / `:macros` / `:tracks` | List entities. |
| `:errors` (alias `:diag`) | Toggle the diagnostic pane. |
| `:tutorial` | Start the in-TUI tutorial overlay. |
| `:scope` | Toggle the scope. |
| `:monitor` (alias `:midi-monitor`) | Toggle the MIDI / plugin event monitor. |

### Cross-mode commands

| Command | Action |
| --- | --- |
| `:plugin-list` | List installed plugins. |
| `:plugin-param TRACK PARAM_INDEX VALUE` | Set a plugin parameter live. |
| `:plugin-map ...` / `:plugin-unmap ...` | Manage MIDI parameter mappings. |
| `:plugin-midi-map TRACK CC PARAM_INDEX` | Wire a MIDI CC to a plugin parameter. |
| `:gui TRACK open \| close` | Open / close a plugin's native GUI. |
| `:genres` / `:recipes` | Genre / recipe registry lookups. |
| `:group ...` / `:groups` | Submix group management. |
| `:midi-input`, `:midi-route`, `:midi-activity` | MIDI input + routing. |
| `:midi-clock master on PORT` / `:midi-clock slave on PORT` / `:midi-clock off` | MIDI clock master / slave. |

## Inspectors

| Overlay | Toggle | What it shows |
| --- | --- | --- |
| Help | `F1` | Cheat-sheet of every keybind, grouped by category. |
| Diagnostics | `F3` | Parse / schedule errors with byte-range highlights in the source pane. |
| Plugin pane | `F9` | CLAP / VST3 parameter UI for the focused track. |
| Spectrum | `F10` / `Alt-Shift-S` | FFT spectrum analyser, log-frequency, dBFS. |
| LUFS | `F11` / `Alt-Shift-L` | Integrated LUFS, short-term LUFS, true-peak (L/R, dBTP). |
| Scope | `F12` / `Alt-Shift-W` | Stereo waveform scope. |
| MIDI monitor | `Alt-Shift-M` | Live MIDI / plugin event stream. |
| Preset picker | `Alt-Shift-P` | Selectable list of synth presets. |
| Effect picker | `Alt-e` | Selectable list of DSP effects to add to a chain. |
| Instrument picker | `Alt-i` | Selectable list of installed VST3 / CLAP / built-in instruments. |
| Tutorial overlay | `:tutorial` | In-app step-by-step tour. |
| Log pane | `Alt-l` | The log line buffer (parse messages, plugin diagnostics, etc.). |

## Playback highlighting

As the transport advances, the source pane lights up the currently-playing
voices and tokens. The mechanism is documented at [Explanation: playback
highlighting](../explanation/playback-highlighting.md). When the active
language view is non-native (Lilypond, ABC, SuperCollider, Csound, Tidal,
TidalMini), the highlighting follows whichever foreign tokens correspond to
firing events; see [`crates/neume-tui/src/playback_highlight.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-tui/src/playback_highlight.rs).

With `--reduced-motion`, the tint is disabled and redraw frequency is capped.
Transport remains explicit text as `PLAYING` or `STOPPED`, and state changes
caused by input still redraw immediately.

## Accessibility boundary

The complete advertised keymap is keyboard reachable through function keys,
Alt chords, or the command bar. Essential state has a text or shape
equivalent: the status line names focus, transport is text, diagnostics name
severity and code, session states use distinct shapes, and mute, solo, and
record use letters. Audio faults say that transport stopped and notes were
silenced. Exact recovery reports include the gap and retained-state evidence.

No repository test proves alternate-screen TUI behavior with a screen reader.
For a nonvisual workflow, use an LSP editor and the CLI as described in [Use
Neume without relying on audio or the TUI](../how-to/use-neume-nonvisually.md).
The [accessibility status](./accessibility.md) records the complete audit.

## See also

- [Reference: CLI](./cli.md)
- [Tutorial: a live-coding tour of the TUI](../tutorials/05-tui-tour.md)
- [How-to: switch language views](../how-to/switch-language-views.md)
- [Reference: accessibility status](./accessibility.md)
