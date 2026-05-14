# TUI

The `neume-tui` binary is a terminal interface with two modes:
**composition** (source editor + AST + timeline) and **improv**
(session grid + transport + mixer). Source:
`crates/neume-tui/src/`.

## Launching

```bash
cargo run -p neume-tui                # empty buffer
cargo run -p neume-tui -- file.neu    # loads the file and starts a runtime
```

The binary clamps to a fixed 30 Hz frame tick. Input is collected on
a dedicated `neume-tui-events` thread; rendering and command
dispatch happen on the main thread.

Loading a `.neu` file calls `App::start_runtime`, which opens
the default audio output and the built-in synth, plus any external
MIDI ports referenced by `midi:*` bus declarations. The runtime
runs from the moment the file is loaded; transport playback still
needs to be started explicitly with `Space` or `:play`.

## Modes

| Mode | Focus targets | Entered by |
|---|---|---|
| Composition | Source, Ast, Timeline | start of session, or `Tab` from improv |
| Improv | Grid, Handler, LensChain, Mixer | `Tab` from composition |

The command bar (`:`) is available in either mode.

## Key bindings

Both modes:

| Key | Action |
|---|---|
| `F1` | Toggle help overlay. |
| `Tab` | Toggle composition / improv. |
| `:` | Open command bar (ex-style prompt). |
| `Ctrl-L` | Toggle log pane. |
| `Esc` | Close overlay / command bar. |
| `Ctrl-Q` | Quit. |

Composition mode:

| Key | Action |
|---|---|
| Arrow keys, `Home`, `End`, `PgUp`/`PgDn` | Move cursor in the source editor. |
| Standard text editing | Insert / delete (delegated to `tui-textarea`). |
| `Ctrl-S` | Save (`:save`). |
| `Ctrl-R` | Re-parse the buffer. |

Improv mode:

| Key | Action |
|---|---|
| Arrow keys | Move grid cursor across tracks / scenes. |
| `Enter` | Launch the clip at the cursor. |
| `Shift-Enter` | Launch the entire scene column. |
| `Ctrl-Enter` | Stop the track at the cursor. |
| `Space` | Toggle play / stop. |
| `[` / `]` | BPM down / up; `Shift` for ±1, `Ctrl` for ±0.01. |

## Commands

All commands accept arguments after the name, separated by
whitespace. Aliases listed in parentheses.

### Composition-mode commands

| Command | Effect |
|---|---|
| `:parse` | Re-parse the buffer. |
| `:save [path]` | Write the buffer to disk. |
| `:open <path>` | Open a `.neu` file. |
| `:export <fmt> <path>` | Export to `midi`, `lilypond`, `musicxml`, or `rpp`. |
| `:schedule` | Print the scheduled voice patterns to the log pane. |
| `:denote` | Lower the AST to panproto and print the resulting `panproto_expr` term. |
| `:theory` | Print the active running theory. |
| `:eval <expr>` | Evaluate a single expression. |
| `:goto <line>` | Move the source cursor. |
| `:help` | Show the help overlay. |
| `:run` | Re-parse + re-derive the session. |
| `:quit` (`:q`) | Exit. |

### Transport commands

| Command | Effect |
|---|---|
| `:play` | `LiveRuntime::play()` |
| `:stop` | `LiveRuntime::stop()` |
| `:rewind` | `LiveRuntime::rewind()` |
| `:bpm N` | Set tempo. |
| `:meter N/M` | Set meter (e.g. `:meter 7/8`). |
| `:quantize none\|1/16\|1/4\|1/2\|1` | Set the launch quantize grid. |
| `:tap` | Tap-tempo. Averages the last 4 taps. |

### Session-grid commands

| Command | Effect |
|---|---|
| `:launch <scene>` | Launch all clips in the named scene. |
| `:stop-track <track>` | Stop launches on the named track. |
| `:mute <track>` | Toggle mute. |
| `:solo <track>` | Toggle solo. |
| `:rec <track>` | Toggle record-arm. |
| `:vol <track> <db>` | Set volume (forwards CC7). |
| `:pan <track> <pan>` | Set pan (forwards CC10). |
| `:synth-program <track> <preset>` (`:prog`) | Re-assign the synth preset on the track's MIDI channel. |

Track and scene arguments accept either the index (`0`-based) or
the name from the loaded session.

### Runtime / audio commands

| Command | Effect |
|---|---|
| `:audio-device list` (`:dev`) | Open a popup listing the cpal host, default output, and every available output device. |
| `:audio-device <name>` | Live-switch the cpal output device to the first one whose name contains `<name>` (case-insensitive); session, transport, and synth state are preserved across the swap. |

### Snapshot commands

| Command | Effect |
|---|---|
| `:save-snapshot <path>` | Serialise the current `Session` to JSON. |
| `:load-snapshot <path>` | Replace the session with the JSON contents (calls `LoadSession` on the runtime). |

### Library commands

| Command | Effect |
|---|---|
| `:genres` | Open the genre tree overlay. |
| `:recipes [-a AXIS]` | Open the recipe browser. |

## Status bar

Bottom row, left to right:

```text
 {N stmts} {M voices} {focus=...} {audio HZ Hz} {synth | synth + midi:PORT} {N voices live} {F1 help} {last message}
```

The synth chip turns into `synth + midi:PORT` when an external
MIDI sink is actually open. `N voices live` is `RuntimeSnapshot::voice_count`,
sampled every 33 ms from the audio thread.

When no runtime is attached the chip reads `runtime: off`.

## Snapshot pull

Every UI tick (~33 ms):

1. Drain the command channel into `LiveRuntime` (`pump_runtime_commands`).
2. Call `runtime.snapshot()`; merge transport tick, BPM, peak
   meters, voice count, and per-track playing bitmask into
   `App.snapshot`.

The session grid renders per-track playing state from the bitmask;
optimistic UI updates from `Enter` / `Shift-Enter` are overwritten
on the next pull by the engine's ground truth.
