# 7. Play and export the arrangement

At the break, what we're hearing and what we're seeing in the
source should agree. The kick, hats, and snare have reached their
rests, and the pad and bass are still active. We'll look at that
bar in the TUI, then export the parts for a tool where you can
read them separately.

## Follow the break in the editor

I'll use `studio.toml` for my audio profile. Give the TUI the path to
yours so it can use your output device. For inspecting the score
and schedule, you can open the file without the profile.
[Set up audio playback](../../how-to/play-with-builtin-synth.md)

```console
neume-tui microhouse.neu --audio-profile studio.toml
```

The *transport* controls playback and tells you the current
position. Press **F5** to start and look at the bar number at the
bottom. The source pane highlights material as it plays, an idea
also used in Strudel [@roos2023strudel]. Open the waveform scope
with **F12** and watch what changes at bar 4. The bass and pad
still make a signal while the drum transients fall away.

Use **F5** to stop and **F6** to rewind for another pass. On that pass,
you can use **F11** to compare loudness around the break, or listen
to the hats relative to the kick as they come back at bar 8.
[Transport and inspector shortcuts](../../reference/tui.md)

## Take the notes to another tool

Suppose you want to make some changes to the individual tracks in a
sequencer. Export the whole arrangement to MIDI. If you're working
on the pad's written part, you can ask LilyPond for that voice alone.

```console
neume export -i microhouse.neu -o microhouse.mid -f midi
neume export -i microhouse.neu -o pad.ly -f lilypond --track-name pad
```

Open the MIDI file and find the drum tracks. You should see the
same four-bar gap in each. The LilyPond file contains the pad part
you selected with `--track-name`.
[Export formats](../../reference/file-formats.md)

The [mix checkpoint](https://github.com/neume-lang/neume/blob/main/examples/book/foundations/microhouse-06-mix.neu)
is the twelve-bar version we've been playing. In the
[long arrangement](https://github.com/neume-lang/neume/blob/main/examples/compositions/microhouse_d_dorian.neu),
you can find the same idea at bars 48 and 96 and compare what the longer
build-up does to the break.

[Next, write a fugue one entry at a time](../12-fugue-midi-effects/index.md).
If you're here for the editor, you can also [practice editing and
launching a smaller piece](../05-tui-tour.md).
