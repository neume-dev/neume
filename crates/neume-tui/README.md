# neume-tui

`neume-tui` ships Neume's interactive terminal composition and live-performance
environment.

> **Status:** Neume is prerelease. Commands and interface behavior may change
> without compatibility layers.

## Purpose

Use the TUI to edit `.neu` source, inspect diagnostics and structure, control
playback, launch clips and scenes, mix tracks, host plugins, and switch
language views.

## Highlights

- Composition and improvisation modes.
- Source editor with live event highlighting, retained foreign parse state,
  and last-known-good recovery.
- Opt-in debounced buffer reparsing and bounded source-file watching with
  explicit modified-buffer conflict reporting.
- Selectable cut, quantized-boundary, and crossfade policies for sparse live
  schedule swaps.
- Command bar, contextual completion, undo, and structural inspectors.
- Instrument, effect, preset, plugin, language-view, scope, spectrum, LUFS,
  and MIDI-monitor panels.
- Project save/load and live runtime control.
- Textual transport and audio-fault state, plus exact-only automatic audio
  recovery through the shared runtime coordinator.
- Optional reduced-motion rendering that disables playback tint and lowers
  visual redraw frequency without slowing control input.

## Use

```sh
cargo run -p neume-tui -- \
  examples/compositions/microhouse_d_dorian.neu \
  --audio-profile /path/to/studio.toml \
  --reduced-motion
cargo test -p neume-tui --all-features
```

The application loads and validates the explicit profile before handing its
semantic value to the live runtime. Use `:audio-profile status`, `list`,
`reopen`, or `PATH` to inspect and control this boundary.

`--reduced-motion` disables source playback tint and caps visual redraws at
four frames per second. The input and control loop remains at 30 Hz. The
transport prints `PLAYING` or `STOPPED`, and the status line names the focused
pane and audio recovery state.

## Boundaries

The TUI edits source and controls application state through shared DSL and
runtime bridges. It does not duplicate their parsers, registries, or musical
semantics. Automatic edits enter the same `App::reparse`, schedule-delta, and
live swap path as manual parsing. File watching uses the existing bounded UI
tick and does not add a watcher thread or reload service.

## Documentation

See the [TUI tour](../../book/src/tutorials/05-tui-tour.md), the
[TUI reference](../../book/src/reference/tui.md),
[accessibility status](../../book/src/reference/accessibility.md), and
[KEYBINDINGS.md](KEYBINDINGS.md).
