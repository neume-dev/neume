# Record audio input as a clip

Capture audio from a microphone or line-in into the engine's clip pool, ready to be triggered as part of an arrangement.

## In the TUI improv mode

Switch to improv mode (F2). The session-grid has empty slots for clip recordings:

```text
:rec PATH.wav
```

Begins recording the master input to the named WAV file. The recording continues until you run `:rec` again (without arguments) to stop.

The audio thread captures input at the configured sample rate; the writer thread serialises to disk. The capture is sample-accurate to the audio block boundary.

## Loop recording

`:rec --loop BARS PATH.wav` records exactly `BARS` bars, aligned to the next quantize boundary. Useful for capturing a four-bar guitar riff to drop into a session as a launchable clip.

## Pre-arm with a count-in

`:count-in 1` arms a one-bar count-in. The next `:rec` waits for the count-in to complete before opening the WAV.

## Trigger the clip in a session

Load the WAV as a clip:

```neume
clip riff = 'recordings/four_bars.wav'
voice live on drums = clip(riff)
```

The `clip(...)` form on the right-hand side of a voice declaration triggers a recorded WAV instead of synthesising. See [Reference: bus targets](../reference/bus-targets.md) for how clips compose with mini-notation.

## See also

- [Reference: TUI (`:rec`)](../reference/tui.md)
- Implementation: [`crates/neume-rt/src/audio_in.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-rt/src/audio_in.rs).
