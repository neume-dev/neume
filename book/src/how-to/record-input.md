# Record audio input as a clip

`neume_rt::AudioInput` opens the default cpal input and pushes
every frame into a lock-free ring. `LoopRecorder` drains the ring
into a `Vec<f32>` and finalises into a `ClipSource`. This is a
programmatic API, not yet exposed in the CLI or TUI; see
[Implementation status](../explanation/implementation-status.md#tui).

## API usage

```rust
use neume_rt::{AudioInput, LoopRecorder};

let (input, consumer) = AudioInput::open(8192)?;       // ring of 8192 frames
let sr = input.sample_rate();
let channels = input.channels();
let mut rec = LoopRecorder::new(consumer, sr);

rec.start();
// Periodically drain the ring (e.g. from a tick thread):
std::thread::sleep(std::time::Duration::from_millis(500));
rec.pump();
rec.pump();
// ...

let source = rec.stop()?;            // ClipSource ready for ClipPlayer
let frames = source.frame_count();
let samples: &[f32] = source.samples();
```

The ring is sized at `buffer_frames * channels * 4` samples. When
the ring is full the producer drops the oldest samples rather than
blocking; this is real-time-safe behaviour.

`pump()` is a no-op when the recorder is not started. Call it
periodically (each UI tick, each audio block) from any thread; the
ring is SPSC, so there must be exactly one consumer.

`stop()` returns a `Result<ClipSource, AudioInError>`. `Err` cases:
the recorded sample count is not a multiple of the channel count
(should not happen in practice), or the channel count is not in
`{1, 2}`.

## Promoting the recording to a `Clip::Audio`

`neume_live::Track::commit_recording`:

```rust
let source = rec.stop()?;
let mut track = neume_live::Track::audio("take 1", 4);
track.commit_recording(0, "take 1", &source);
```

This wraps the `ClipSource` samples into a `Clip::Audio` slot in
the track. The recording is consumed; the resulting clip carries
the same sample rate and channel count.

## End-to-end through the live runtime

`LiveRuntime` does auto-attach a recorder when audio input is
enabled. Start the runtime with `RuntimeOptions { enable_audio_input:
true, ..default() }`; on `:rec arm TRACK` the audio thread routes
the input ring through a `LoopRecorder` for that track, and on
`:rec disarm TRACK` it finalises a `Clip::Audio` and pushes it
through a SPSC channel that the UI drains on its next tick. The
finalised clip lands in the track's first empty slot.

From a custom host:

```rust
let mut opts = neume_live::RuntimeOptions::default();
opts.enable_audio_input = true;
let runtime = neume_live::LiveRuntime::start(session, &opts)?;
// later, from the UI thread:
runtime.send(neume_live::Command::ToggleArm { track: 0 });
// ... play / record ...
runtime.send(neume_live::Command::ToggleArm { track: 0 });
// drain finished takes:
while let Some(take) = runtime.try_recv_recording() {
    // `take.track` and `take.source` carry the captured audio.
}
```

## ClipPlayer playback

Once you have a `ClipSource`, `ClipPlayer` plays it through the
audio thread:

```rust
let player = neume_rt::ClipPlayer::new(source, host_sample_rate);
player.set_looping(true);
player.set_playback_rate(1.0);
player.start_at(host_frame);

// in the audio callback:
player.render(&mut buf_l, &mut buf_r);   // mix-adds into stereo buffers
```

Resampling is 4-point Hermite, Q20 fixed-point cursor. The player
mix-adds; it does not zero the output buffers, so the caller's
mixer is responsible for the silent initial state of each block.
