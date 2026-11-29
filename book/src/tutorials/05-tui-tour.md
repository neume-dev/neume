# A live-coding tour of the TUI

In the terminal editor we can change a voice, see the schedule change,
and play the same composition. We'll spend about twenty minutes opening
a piece, looking at its schedule, and using the live controls.

## Open something

I'll use the microhouse piece from the checkout so we have several
voices to inspect. Substitute your own `.neu` file if you have one.

```text
cargo run --release -p neume-tui -- examples/compositions/microhouse_d_dorian.neu \
  --audio-profile /path/to/studio.toml
```

Use the profile you created in
[Play through the built-in synth](../how-to/play-with-builtin-synth.md).
You can omit `--audio-profile` while you're editing and inspecting.

The screen splits into three regions:

- **Source pane (left)**: the parsed source with syntax highlighting.
- **Inspector panel (right)**: small per-area views (transport, mixer, scope, spectrum, LUFS, plugin params, etc.) toggled with function keys.
- **Status bar (bottom)**: BPM, current bar, active section, last message, mode indicator.

The transport starts paused. The mode indicator says `composition`.

## The two modes

**Composition mode** (the default) treats the source pane as your primary surface. You edit the `.neu` file, you save (`Alt-s`), you reparse (`Alt-r`), you play (`F5`). The TUI behaves like a text editor that happens to play music.

**Improv mode** makes room for the scene grid. Use its cursor to choose
which clip to launch or which track to mute. The regular function keys
still open the inspectors and control playback.

Switch with **F2**. Try both. Composition mode is what you use while building a track; improv mode is what you use during a live set.

## Universal keys

These work from any focus, in any mode:

| Key | Action |
| --- | --- |
| **F5** | Play / stop toggle. |
| **Ctrl-Space** | Same as F5, alternative chord. |
| **F6** | Rewind to bar 0. |
| **F1** | Help overlay (cheat-sheet of every keybind). |
| **F2** | Toggle composition / improv mode. |
| **F3** | Diagnostic pane (parse / schedule errors). |
| **F9** | Plugin parameter pane. |
| **F10** | Spectrum analyser. |
| **F11** | LUFS meter. |
| **F12** | Waveform scope. |
| **Alt-Shift-V** | Language-view picker. |
| **`:`** or **Alt-x** | Open the command bar. |
| **Esc** | Close whichever overlay is on top. |

`F1` is the most useful for orientation: it lists every keybind grouped by category, with the active mode highlighted. Most of what you do with the TUI is at the function keys; the command bar is the escape hatch for anything not on a key.

## Editing in composition mode

Click into the source pane or press Tab to give it focus. The cursor appears; type normally. The source pane uses [tui-textarea](https://github.com/rhysd/tui-textarea), so the keybindings inside it follow emacs conventions: `Ctrl-a` to start of line, `Ctrl-e` to end of line, `Ctrl-k` to kill to end of line, `Ctrl-y` to yank, `Ctrl-u` / `Ctrl-r` to undo / redo character edits.

Save with **Alt-s**. Reparse with **Alt-r**. By default you can edit without
reparsing, and playback continues against the last parsed schedule until you
ask for a refresh. Reload from disk with **Alt-o**.

Type `:save` (colon, then save, then Enter) in the command bar as an alternative.

For an opt-in live-coding loop, type `:autoreparse on`. The TUI waits for a
150 ms quiet period, discards superseded edit generations before compilation,
and reparses only the newest buffer. Try changing a pitch while playback is
running. A valid body-only edit uses the existing sparse live-swap path. A
syntax error leaves the current sound running and appears in the diagnostic
pane. Return to the manual workflow with `:autoreparse off`.

If another editor writes the same file, enable `:watch on`. Disk changes enter
the same debounced path. The TUI will not overwrite an unsaved local edit: it
reports a conflict and keeps both your editor text and the sounding revision.
Use `Alt-o` when you deliberately want the disk version.

Choose how eligible sparse edits become audible with `:swap-policy`:

| Command | Result |
| --- | --- |
| `:swap-policy session` | Follow the session's launch boundary. |
| `:swap-policy cut` | Commit at the next audio boundary. |
| `:swap-policy boundary 1/4` | Commit at the next beat boundary. |
| `:swap-policy crossfade 480` | Crossfade over 480 ticks. |

Structural edits still use full session replacement, regardless of the sparse
swap policy.

## The command bar

`:` opens it. Commands have short tab-completion. Useful ones:

| Command | What it does |
| --- | --- |
| `:parse` | Re-run the parser and show the declaration summary. |
| `:autoreparse on [milliseconds]` / `off` | Configure debounced buffer reparsing. |
| `:watch on` / `off` | Configure bounded external source-file polling. |
| `:swap-policy session \| cut \| boundary ... \| crossfade ticks` | Select the sparse live-swap policy. |
| `:schedule` | Print the resolved schedule (every voice's `Pattern<MidiEvent>`). |
| `:theory` | Show the active theory model with axiom-check results. |
| `:goto BAR` | Move the composition view to a bar. To move the transport, use `:seek BAR`. |
| `:export <fmt> <path>` | Export to MIDI / Lilypond / MusicXML / Reaper. |
| `:save [path]` | Save the buffer. |
| `:open <path>` | Open a different file. |
| `:save-project <path>` | Write a `.neume-project` snapshot of the runtime state. |
| `:load-project <path>` | Apply a `.neume-project` to the runtime. |
| `:quit` or `:q` | Exit the TUI. |
| `:bpm <N>` | Change tempo. |
| `:meter <N/M>` | Change time signature. |
| `:click on` / `:click off` | Click track. |
| `:count-in <N>` | Arm an N-bar count-in. |
| `:lang` or `:view` | Open the language-view picker (alias for Alt-Shift-V). |

Tab cycles completions. The command bar has its own history (Up / Down arrows).

## Improv mode

Press **F2** to switch. The session-grid widget expands. You see a matrix of *tracks* (one per voice in the loaded program) crossed with *scenes* (named launchable cell groups). Improv mode is for performing the loaded file rather than editing it.

Move the cursor into the scene grid and try these commands.

| Key | Action |
| --- | --- |
| **Space** | Toggle play or stop outside the source editor. |
| **Enter** | Launch the clip under the cursor. |
| **Shift-Enter** | Launch the whole scene under the cursor. |
| **Arrow keys** | Move the cursor through the scene grid. |
| **m** | Mute the track under the cursor. |
| **s** | Solo the track under the cursor. |

Use the command bar when you already know the scene or track name. For
instance, `:launch SCENE` launches a named scene and
`:vol TRACK DB` changes a track's fader. The full list includes
recording, tempo, and sends. [TUI commands](../reference/tui.md#ex-command-bar)

## Live launching

A *quantize boundary* gives a launch a shared point in musical time.
`:quantize 1` chooses the next bar, the initial setting in improv
mode. Choose `none` for immediate launch, `1/16` for the next
sixteenth-note boundary, `1/4` for the next beat, or `1/2` for the
next half-bar. Press `q` in the scene grid to cycle among these settings.

Each track has a row of cells; each scene is a column. The launcher fires every cell in a scene's column when you launch the scene, with the configured quantize.

## Inspectors in depth

**F10 spectrum**: the master spectrum analyser, FFT-based, log-frequency, dBFS-scaled. Watch the kick punch through under 80 Hz, the hats above 4 kHz, the supersaw drone fill the 1-8 kHz mid-band. Useful for spotting masking issues.

**F11 LUFS**: integrated LUFS, short-term LUFS, true-peak (L/R, dBTP). The integrated reading is the streaming master target; -14 LUFS is the goal for most platforms. Short-term LUFS rises and falls with the arrangement; you want it to drop several dB during breakdowns (otherwise the breakdown is not loud enough to land when the kick returns).

**F12 scope**: a stereo waveform scope. Watch the kick transient shape; watch the sub bass ride the kick; watch the slap delay echo on the and-of-three.

**F9 plugin pane**: when CLAP or VST3 plugins are loaded, this pane shows their parameters and lets you edit them with arrow keys. Save plugin states as project snapshots with `:save-project`.

**F3 diagnostics**: the parse / schedule error pane. If your file has a syntax error, the offending byte range is highlighted in the source pane and the diagnostic shows the parse error here. If the schedule pass fails (a voice references a missing transform, a section is impossible), that diagnostic shows here too.

## A typical session

1. Open a file (`cargo run --release -p neume-tui -- file.neu --audio-profile /path/to/studio.toml`).
2. F2 to switch to composition mode if you are not already there.
3. Edit, save with Alt-s, reparse with Alt-r, play with F5.
4. F11 to bring up the LUFS meter while the piece plays; watch the levels.
5. When the piece is close to right, F2 to switch to improv mode.
6. Try launching different scenes with Space; mute / solo tracks with m / s; tweak BPM with `:bpm`.
7. F2 back to composition mode when you want to make a change.
8. `:save` when the file is ready to ship.
9. `:export wav /tmp/track.wav` for the final render.

## What to read next

- [Reference: TUI](../reference/tui.md) for the exhaustive keybind list and command reference.
- [How-to: switch language views](../how-to/switch-language-views.md) for the language-view workflow in depth.
- [How-to: host CLAP and VST3 plugins](../how-to/host-plugins.md) for the plugin-pane workflow.

## See also

- [Reference: CLI](../reference/cli.md)
- [Explanation: arrangement vs session](../explanation/arrangement-vs-session.md)
