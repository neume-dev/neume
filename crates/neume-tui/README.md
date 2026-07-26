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
- Command bar, contextual completion, undo, and structural inspectors.
- Instrument, effect, preset, plugin, language-view, scope, spectrum, LUFS,
  and MIDI-monitor panels.
- Project save/load and live runtime control.

## Use

```sh
cargo run -p neume-tui -- \
  examples/compositions/microhouse_d_dorian.neu
cargo test -p neume-tui --all-features
```

## Boundaries

The TUI edits source and controls application state through shared DSL and
runtime bridges. It does not duplicate their parsers, registries, or musical
semantics.

## Documentation

See the [TUI tour](../../book/src/tutorials/05-tui-tour.md), the
[TUI reference](../../book/src/reference/tui.md), and [KEYBINDINGS.md](KEYBINDINGS.md).
