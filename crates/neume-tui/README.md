# neume-tui

Use `neume-tui` to edit a score and see how its events relate to the
source while it plays. Composition mode has an editor and transport.
Improvisation mode gives you the clip and scene grid. The editor
keeps the last valid schedule while you fix a diagnostic, and
reparsing uses the same compiler and scheduler as the CLI.

You can run the TUI from the workspace. Give it an audio profile
for your output device when you want to hear the piece.

```sh
cargo run --locked -p neume-tui -- examples/book/foundations/02-first-track.neu \
  --audio-profile /path/to/studio.toml
```

Try **F5** to hear the four-bar track. Edit one pitch and press
**Alt-r** to reparse, then hear where the new note falls. You can
also launch parts in a scene, inspect the event schedule, mix
tracks, host effects and instruments, switch language views,
and save a project. The tour gives you a short score to try
those first edits.
[Edit and launch a track](../../book/src/tutorials/05-tui-tour.md) ·
[Keybindings](KEYBINDINGS.md) · [TUI reference](../../book/src/reference/tui.md)

Use `:audio-profile status` to inspect stream and recovery state.
For less visual motion, open with `--reduced-motion`. It disables
playback tint and caps redraws at four frames per second, while
input and control continue at 30 Hz. The status line still names
the focused pane, transport state, and audio fault status. See
the reference for automatic reparsing, file watching, and cut,
quantized, or crossfade swaps.
[Accessibility](../../book/src/reference/accessibility.md) ·
[Install the TUI](../../book/src/how-to/install.md)

The application is distributed as a native executable. You can
build and change it in the workspace.

[MIT license](../../LICENSE)
