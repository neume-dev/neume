# Neume in an AudioWorklet

If we put the first note at frame 64, the first 64 samples should be
silent. Then the worklet should produce the same samples as a second
instance of the renderer given the same batches. This example compares
those two signals in an `OfflineAudioContext`, so you can run it without
audio hardware or a display.

Use Node 22 or later, the Rust `wasm32-unknown-unknown` target, and a
Chromium executable such as Chrome Headless Shell. The runner starts
a local server and disposable profile.

```sh
cargo rustc --locked --release -p neume-engine --example audio_worklet \
  --target wasm32-unknown-unknown -- \
  -C link-arg=--initial-memory=16777216 -C link-arg=--max-memory=16777216
node examples/audio-worklet/run.mjs /path/to/chromium \
  target/wasm32-unknown-unknown/release/examples/audio_worklet.wasm
cargo test --locked -p neume-engine --example audio_worklet
```

The worklet's message handler receives a transferable batch, checks
it with the Rust decoder, and admits its events before the next
callback. The callback passes `currentFrame` and the output length to
Rust once per block, then copies the result from a persistent WASM
view into the two browser buffers. The fixture checks that the view
stays valid at the 16 MiB limit.

At 48 kHz the test covers subtractive, six-operator FM, wavetable,
sample, tonal drum, and General MIDI drum voices. It also runs the
subtractive voice at 44.1 kHz. Chromium checks malformed, oversized,
reordered, and duplicate batches. The native tests exercise a full
queue, repeated or skipped frame windows, and coverage underrun.
A counting allocator checks the first sounding blocks after setup.

The fixture gives one synth one prepared generation. If you're
measuring deadlines for your audio device, use a realtime context
and capture the callback timing there.
[Web Audio AudioWorklet](https://www.w3.org/TR/webaudio-1.1/#AudioWorklet)
