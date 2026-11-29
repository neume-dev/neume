# Neume in an AudioWorklet

Run the browser smoke test with Node 22 or later, the Rust
`wasm32-unknown-unknown` target, and a Chromium executable. Chrome
Headless Shell runs the test without a display or an audio device.

```sh
cargo rustc --locked --release -p neume-engine --example audio_worklet \
  --target wasm32-unknown-unknown -- \
  -C link-arg=--initial-memory=16777216 -C link-arg=--max-memory=16777216
node examples/audio-worklet/run.mjs /path/to/chromium \
  target/wasm32-unknown-unknown/release/examples/audio_worklet.wasm
cargo test --locked -p neume-engine --example audio_worklet
```

The local runner opens a disposable Chromium profile and serves the
fixture on loopback. In the page, an `OfflineAudioContext` captures stereo
samples from the worklet. The check compares every sample with a second
instance of the same WASM renderer and checks for silence before the
scheduled first note at frame 64.

The worklet receives transferable scheduled batches. Admission on its
message port validates each packet against the existing Rust ABI and
queues decoded events before rendering. That handler runs on the worklet
thread, outside the audio callback. The callback passes the browser's
`currentFrame` and the output length to Rust once per block. Rust uses the
prepared frame timeline and built-in synth. The callback copies the result
from a persistent WASM view into the browser's stereo buffers. The probe
tests the 16 MiB memory limit and checks that the output view stays valid
across rendering.

The fixture covers subtractive, six-operator FM, wavetable, sample, tonal
drum and General MIDI drum at 48 kHz, plus subtractive at 44.1 kHz. It
checks oversized, corrupt, reordered and duplicate input in Chromium.
The native tests check full queue behavior, skipped and repeated frame
windows, and coverage underrun. A native counting allocator measures the
first sounding blocks of each engine after preparation.

This example uses one synth, one generation, and the transferable
transport. Production work includes shared rings, graph replacement,
additional control lanes and real-time deadline measurements. The offline
context measures sample accuracy and transport behavior. [Web Audio API](https://www.w3.org/TR/webaudio-1.1/#AudioWorklet)
