# 7. Performing

Time budget: about twenty minutes.

The track is finished. This chapter shows you how to play it, look at it on a proper meter, switch through the seven foreign language views, and export to MIDI, MusicXML, Lilypond, Reaper, and 16-bit stereo WAV.

## Open it in the TUI

From the workspace root:

```text
cargo run --release -p neume-tui -- examples/work/microhouse.neu
```

The release build is worth it here: the TUI's playback path runs the live runtime at 48 kHz, and the debug build can struggle with the FM stab voicings stacked over the supersaw drone.

The TUI opens with the source pane on the left and a panel of inspectors on the right. The transport is paused. The status line at the bottom shows the BPM (122), the current bar (0), the active section name (`intro`), and the loaded program.

## Transport and mode

The transport keys are designed to work from any focus, including when the cursor is in the source editor:

| Key | What it does |
| --- | --- |
| **F5** | Play / stop toggle. Universal: works with focus in the source editor. |
| **Ctrl-Space** | Same as F5, alternative chord. |
| **F6** | Rewind transport to bar 0. |
| **F2** | Switch between composition mode and improv mode. |

Press F5. The transport starts. The status line's bar counter advances. As the playhead crosses bar 8, the source pane lights up the `voice sub on sub = ...` line in a brighter colour: that is the playback highlight, computed by [`neume_tui::playback_highlight`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-tui/src/playback_highlight.rs) from the schedule and the active language view. For the mini-string atoms (the drum atoms and the bass atoms) the highlight is finer-grained still: the individual sixteenth token being played right now is highlighted, in the manner of Strudel [@roos2023strudel].

When the transport reaches bar 32 the pad enters; the `voice pad on pad = ...` line lights up. At bar 48 the kick, clap, stab, and upper-percussion lines go dim for the first breakdown while the sub line remains active. At bar 56 the removed layers return. The visual map makes the continuous root anchor easy to distinguish from an accidental dropout.

## Inspectors

The TUI carries five inspector overlays. Each is a function-key toggle:

| Key | Overlay |
| --- | --- |
| **F9** | Plugin parameter pane (VST3 / CLAP host UI bridge). |
| **F10** | Master spectrum analyser. |
| **F11** | Master LUFS / true-peak meter. |
| **F12** | Master waveform scope. |
| **F3** | Diagnostic pane (parse + schedule errors). |

The corresponding Alt-Shift chord (`Alt-Shift-S` spectrum, `Alt-Shift-L` LUFS, `Alt-Shift-W` scope, `Alt-Shift-P` preset picker, `Alt-Shift-M` MIDI monitor) is the alternate binding for terminals that intercept function keys.

Open F11 during the first breakdown (bars 48-55). The short-term LUFS reading should fall when the kick, clap, stab, and upper percussion rest, but the low-frequency meter should continue moving because the sub never stops. At bar 56 the transient layers return. Open F10 during the main section to watch the supersaw drone fill the spectrum above 2 kHz and the FM stab pop the 4-8 kHz bell tine.

## Language-view switching

Microhouse looks one way; the same composition expressed in classical notation looks completely different. Pressing **Alt-Shift-V** opens the language-view picker. (On a Kitty-protocol terminal **Ctrl-Shift-L** is an alternate chord; on most other terminals the OS or terminal emulator may intercept Ctrl-Shift-L, so Alt-Shift-V is the recommended primary chord.)

The picker shows seven entries:

- **Native (.neu)**
- **Lilypond**
- **ABC notation**
- **SuperCollider**
- **Csound**
- **Tidal mini-notation**
- **Tidal Cycles**

Pick **Lilypond**. The source pane re-renders the composition as Lilypond source. Playback continues; the new view paints the playback highlight on Lilypond tokens (the `c, 4` quarter-note that the kick voice transcribes to lights up exactly when each `36 36 36 36` mini-string event fires).

The bridge is a `panproto-lens::Lens` between the parsed neume AST and the parsed Lilypond AST, not a textual substitution. The lens lives in [`crates/neume-foreign/src/views/lilypond_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/lilypond_view.rs) and rides on the real Lilypond tree-sitter grammar. Switching back to **Native** runs the lens's inverse and recovers the canonical `.neu` source. If you edit the file in Lilypond view, the inverse lens parses your edit back into the schema, so the round-trip is bidirectional.

Cycle through the other five views. Tidal Cycles is the one to linger on: it shows the same drums as `p "kick" $ s "36 36 36 36" # bus "kick_bus"` lines, and the per-event highlight strudel-style paints the bd / sn / cp tokens directly. The mapping is what @roos2023strudel describes for live coding workflows; the bridge implementation is at [`crates/neume-foreign/src/views/tidal_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/tidal_view.rs). Switch back to Native to recover your `.neu`.

`GetPut`, `PutGet`, and `PutPut` specify the desired view behavior
[@foster2007combinators]. Neume records results for named corpora and does not
turn them into an unrestricted guarantee. ABC's semantic view preserves the
checked bus assignment through a complement, and its canonical grammar section
repairs Panproto's beam-boundary defect from the schema graph. The reverse
semantic projection reads that complement back into the neume `on BUS` syntax.
Full Tidal applies the same strategy to retain Haskell application functions
during canonical pretty emission.

## Ex-commands

Type `:` to open the command bar (vim convention). Type `Alt-x` to open it the emacs way. Both reach the same registry of commands defined in [`crates/neume-tui/src/commands/`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-tui/src/commands).

The export commands that matter today:

```text
:export midi      /tmp/microhouse.mid
:export lilypond  /tmp/microhouse.ly
:export musicxml  /tmp/microhouse.xml
:export rpp       /tmp/microhouse.rpp
```

Each writes the named file. MIDI exports a Type-0 Standard MIDI File (the engine writes one merged track of every voice's MIDI events with the bus assignment encoded in the channel). Lilypond exports a partwise score, one Voice block per neume voice. MusicXML exports a `score-partwise` 4.0 document. Reaper RPP exports a Reaper project file with one track per bus.

The shape is `:export <format> <path> [--voice NAME] [--bpm N] [--ppq N]`. The optional `--voice NAME` arg restricts the export to a single voice (useful when you want to render the kick alone, or the pad alone, for sound-design iteration).

A few other useful ex-commands:

- `:parse`: re-runs the parser and shows the declaration summary at the bottom of the screen.
- `:goto SECTION_NAME`: jumps the transport to the start of the named section on the next bar boundary.
- `:save` / `:open PATH`: write or read the current source.
- `:schedule`: dumps the schedule pass output (every voice's resolved `Pattern<MidiEvent>`).
- `:theory`: shows the active theory model with axiom check results.

## Exporting from the shell

The same exports run from the shell against the file directly, without opening the TUI:

```text
cargo run --release -p neume-cli -- export -i examples/work/microhouse.neu -o /tmp/microhouse.mid -f midi
cargo run --release -p neume-cli -- export -i examples/work/microhouse.neu -o /tmp/microhouse.ly  -f lilypond --track-name pad
cargo run --release -p neume-cli -- export -i examples/work/microhouse.neu -o /tmp/microhouse.xml -f musicxml
cargo run --release -p neume-cli -- export -i examples/work/microhouse.neu -o /tmp/microhouse.rpp -f rpp
```

The `--track-name pad` example selects just the pad voice for the Lilypond export. Without it, the exporter writes every voice into one document (one Voice block per neume voice for Lilypond, one part per voice for MusicXML, one track per voice for Reaper RPP).

## Rendering to WAV

The CLI `play` command can write an offline 16-bit stereo WAV instead of opening an audio device:

```text
cargo run --release -p neume-cli -- play examples/work/microhouse.neu --output /tmp/microhouse.wav --seconds 252
```

`--seconds 252` covers the full 128 bars at 122 BPM (128 × $\frac{60}{122} \cdot 4 \approx 251.8\,\mathrm{s}$, plus a one-second tail). The render runs in tight-loop mode at 48 kHz with a 512-frame block size and writes the WAV directly.

## Measuring the mix

Once you have a WAV, the meter command analyses it for LUFS and true-peak:

```text
cargo run --release -p neume-cli -- meter --master /tmp/microhouse.wav
```

This prints integrated LUFS, true-peak (L/R, dBTP), and a delivery-target summary for EBU R128 broadcast (-23 LUFS), streaming (-14 LUFS), ATSC A/85 (-24 LUFS), and podcast (-16 LUFS). A well-mixed microhouse track lands near -14 LUFS integrated with a true peak under -1 dBTP, ready for streaming delivery.

For mix balance work, the `--analyze` flavour goes further: it renders the `.neu` file offline and prints LUFS, short-term loudness, and true-peak for **every voice and bus** in the session:

```text
cargo run --release -p neume-cli -- meter --analyze examples/work/microhouse.neu
```

This is the workflow that produced the per-voice LUFS numbers in the source comment block at chapter 6 (lines 265-270). When you iterate on the mix, re-run `--analyze` after each change to see which voice is dominating.

## Versioning the composition

The piece you have written is a programme, not a recording, so it benefits from being versioned at the schema level rather than at the audio level. The `neume history` subcommand exposes a small panproto-vcs facade for this; see [How-to: composition history](../../how-to/composition-history.md) for the full workflow. The short version: each save commits a schema revision; `history log` prints the revision DAG, `history diff --from REV1 --to REV2` shows the structural diff between two revisions, `history blame --vertex VID` traces the attribution of a single schema element back through merges, and `history olog --format dot` renders the composition's ontology log as a Graphviz diagram you can paste into a notebook.

## Wrap

You built a 128-bar microhouse track from scratch, in seven chapters, in around three hours. The piece exercises the full neume surface:

- Composition-level directives (`@bpm`, `@meter`, `@key`, `@title`) and theory declarations.
- Seven typed buses on three preset families (drum, deep-bass, warm-pad, fm-epiano, supersaw drone, default GM kit).
- Four FX sends (reverb, slap delay, ping-pong delay, bus compressor).
- Twelve drum atoms and four sub-bass atoms in mini-notation.
- Fourteen groove transforms including the `__in__` pipe form, the long-form composite transforms, and the phrase contour transforms.
- Eleven voices with full segment arithmetic via the `>>` (sequential), `||` (parallel), `|>` (transform application), `repeat`, `rest`, `fade_in`, `fade_out`, `strip` combinators.
- Eleven sections naming the timeline.
- Twenty-three per-voice drum parameter assignments.
- Six submix groups with computed dB attenuations.
- Twenty send routes, including the dry-kick microhouse convention and the dotted-8th slap delay on the stab.
- Six LFO-driven parameter automations including the saw-LFO sidechain pump on sub, pad, stab, and air.
- Seven language-view exports with bidirectional round-trip via panproto lenses.

For deeper exploration of any single piece of this, jump to the reference chapters listed below. For the language-view switching feature in particular, [Tutorial 4: switching language views as you compose](../04-language-views.md) walks through each of the seven foreign views in detail.

## See also

- [Reference: CLI](../../reference/cli.md)
- [Reference: TUI](../../reference/tui.md)
- [Reference: foreign-language bridges](../../reference/foreign-languages.md)
- [Reference: file formats](../../reference/file-formats.md)
- [How-to: composition history](../../how-to/composition-history.md)
- [Explanation: playback highlighting](../../explanation/playback-highlighting.md)
- [Previous: mixing](./06-mixing.md)
