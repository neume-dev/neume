# Play through the built-in synth

```text
cargo run --release -p neume-cli -- play FILE.neu
```

Opens the system's default audio output and plays the file end-to-end (or loops, depending on the file's mode; see [Arrangement vs session](../explanation/arrangement-vs-session.md)). Press Ctrl-C to stop.

## Pick an output device

List devices:

```text
cargo run --release -p neume-cli -- play --list-devices
```

The CLI prints every device cpal enumerates. To play through a specific one, set the device through your OS sound preferences before running, or use the TUI's `:audio-device DEVICE_NAME` ex-command.

## Override the tempo

```text
cargo run --release -p neume-cli -- play FILE.neu --bpm 100
```

Overrides any `@bpm` directive in the file for this run.

## Force looping or one-shot

```text
cargo run --release -p neume-cli -- play FILE.neu --loop
cargo run --release -p neume-cli -- play FILE.neu --no-loop
```

For arrangement-mode files (with `section`s), `--loop` plays the arrangement twice. For session-mode files (with `loop`s), looping is the default; `--no-loop` plays once.

## Launch a specific scene

```text
cargo run --release -p neume-cli -- play FILE.neu --scene main
```

For programs with multiple scenes, starts on the named scene.

## Render to WAV instead of audio

```text
cargo run --release -p neume-cli -- play FILE.neu --render-to /tmp/out.wav --render-seconds 60
```

Bypasses the audio device; writes 60 seconds of 16-bit stereo 48 kHz WAV to the given path. Useful for offline render, LUFS analysis, or batch processing.

## Disable the built-in synth

```text
cargo run --release -p neume-cli -- play FILE.neu --no-synth
```

Routes events to external MIDI / OSC / CV / device-profile destinations only; no internal audio path. Used when an external hardware setup carries the sound.

## See also

- [Reference: CLI (`play`)](../reference/cli.md)
- [Reference: built-in synth presets](../reference/synth-presets.md)
- [Tutorial: your first sound](../tutorials/01-first-sound.md)
