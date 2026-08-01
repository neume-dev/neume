# Play through the built-in synth

```text
cargo run --release -p neume-cli -- play FILE.neu --audio-profile studio.toml
```

Loads the explicit physical audio profile, verifies that its persistent device
identity and configuration are currently available, and plays the file. The
arrangement or session mode controls whether playback ends or loops. See
[Arrangement vs session](../explanation/arrangement-vs-session.md). Press
Ctrl-C to stop.

For status that does not overwrite a terminal line, add `--verbose`. Startup,
audio faults, and recovery then remain as newline-delimited text records.

## Create a profile from the device catalog

Start from the executable schema example:

```text
cp examples/audio/studio.example.toml studio.toml
```

List devices:

```text
cargo run --release -p neume-cli -- play --list-devices --json
```

Copy the backend and `backend_device_id` from an available output descriptor
into an [audio profile](../reference/audio-profiles.md). Also choose one exact
supported sample format, channel count, sample rate, and buffer size. Device
display names are not stable selectors.

To use a lock-verified project selection instead of an explicit path:

```text
cargo run --release -p neume-cli -- play FILE.neu \
  --project-specification piece.neume-spec.toml \
  --project-lock piece.neume-lock.json
```

This declarative project pair is distinct from `--project performance.neume-project`,
which applies a saved performance snapshot and does not select physical audio.

## Override selected fields for one invocation

```text
cargo run --release -p neume-cli -- play FILE.neu \
  --audio-profile studio.toml \
  --audio-rate 96000 \
  --audio-buffer 512 \
  --audio-channels 2 \
  --audio-role 0=left \
  --audio-role 1=right
```

Each flag overrides only its named field. Input has corresponding
`--audio-input-*` flags. Use `--audio-input` or `--no-audio-input` for an
explicit stream-level choice. Unsupported fields fail unless the selected
profile contains the corresponding explicit fallback policy.

## Override the tempo

```text
cargo run --release -p neume-cli -- play FILE.neu --audio-profile studio.toml --bpm 100
```

Overrides any `@bpm` directive in the file for this run.

## Force looping or one-shot

```text
cargo run --release -p neume-cli -- play FILE.neu --audio-profile studio.toml --loop
cargo run --release -p neume-cli -- play FILE.neu --audio-profile studio.toml --no-loop
```

For arrangement-mode files (with `section`s), `--loop` plays the arrangement twice. For session-mode files (with `loop`s), looping is the default; `--no-loop` plays once.

## Launch a specific scene

```text
cargo run --release -p neume-cli -- play FILE.neu --audio-profile studio.toml --scene main
```

For programs with multiple scenes, starts on the named scene.

## Render to WAV instead of audio

```text
cargo run --release -p neume-cli -- play FILE.neu --output /tmp/out.wav --seconds 60
```

Bypasses the audio device; writes 60 seconds of 16-bit stereo 48 kHz WAV to the given path. Useful for offline render, LUFS analysis, or batch processing.

## Disable the built-in synth

```text
cargo run --release -p neume-cli -- play FILE.neu --audio-profile studio.toml --no-synth
```

Routes events to external MIDI / OSC / CV / device-profile destinations only; no internal audio path. Used when an external hardware setup carries the sound.

## Respond to a device fault

If the stream fails or the device disappears, Neume stops transport and
silences retained notes. Leave the process running if the same device and
exact configuration will return. Status records distinguish these cases:

- `status=device_absent action=wait` means no replacement was selected.
- `status=configuration_changed action=blocked` means the persistent identity
  returned with different stream facts.
- `status=exact_reopen_ready action=recover_exact` means Neume can attempt the
  only automatic recovery path.
- `status=recovered` reports the gap, state preservation, discarded stale
  commands and input events, and note silencing.

Neume never chooses a fallback automatically after a fault. Stop the process
and update or explicitly select a profile when the hardware configuration
changed. See [Audio profiles](../reference/audio-profiles.md#recovery-after-a-stream-fault)
for the transaction contract.

## See also

- [Reference: CLI (`play`)](../reference/cli.md)
- [Reference: built-in synth presets](../reference/synth-presets.md)
- [Tutorial: your first sound](../tutorials/01-first-sound.md)
- [How-to: use Neume without relying on audio or the TUI](./use-neume-nonvisually.md)
