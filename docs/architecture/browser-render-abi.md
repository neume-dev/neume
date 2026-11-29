# Browser render batches

The scheduled lane carries prepared absolute-frame events. The sender
resolves names to dense handles for the current epoch. A receiver checks
its own event and handle capacities, validates a batch once, and selects
events for each half-open frame range without allocating.
Packet storage stays immutable for the lifetime of the validated view.

## Wire layout

All fields are little endian. The header is 48 bytes and each event
record is 24 bytes.

| Header byte offset | Field |
| --- | --- |
| 0 | Four-byte signature `NEUB` |
| 4 | ABI version as `u16`, currently 1 |
| 6 | Reserved `u16`, zero |
| 8, 12, 16 | Epoch, schedule generation, and batch sequence as `u32` |
| 20 | Event count as `u16` |
| 22 | Reserved `u16`, zero |
| 24, 32 | Inclusive start and exclusive end frame as `u64` |
| 40 | CRC-32 over the rest of the header and records |
| 44 | Reserved `u32`, zero |

| Event byte offset | Field |
| --- | --- |
| 0 | Absolute frame as `u64` |
| 8 | Source ordinal as `u32` |
| 12 | Epoch-local target handle as `u16` |
| 14, 15 | Operation tag and channel as bytes |
| 16, 20 | Operation payload and auxiliary word as `u32` |

Operations 1 through 6 are note-off, control change, pitch bend, channel
pressure, parameter value, and note-on. MIDI values use their native
widths. Control change and note-on pack their two data bytes into the low
16 bits. Parameter values store finite IEEE 754 single-precision bits and
a 16-bit parameter ID. The decoder validates reserved bits and rejects
records outside the declared coverage. At one frame, note-off comes first,
then controls and parameters, then note-on. Source ordinals order ties.

## Epochs and generation changes

The frame timeline accepts batches in sequence, with continuous
coverage beginning at the epoch anchor. It can hold one staged successor.
The sender declares its activation frame and minimum ready-through frame.
Activation arms only once the current generation covers the old side
and the successor covers the requested horizon.

A block crossing the activation frame gets two spans. Only the new
generation supplies events at or after that frame. A block with
insufficient coverage returns an underrun and pauses new admissions.
The host starts a fresh epoch to recover without replaying late events.

## Executable checks

The scheduled audio smoke packs and decodes the same wire records,
renders two 128-frame blocks, and checks that each built-in synth path
starts at the requested offset. It exercises subtractive, six-operator FM,
wavetable, sample, tonal drum, and GM drum rendering in native Rust and
freestanding WebAssembly.

The [AudioWorklet smoke test](../../examples/audio-worklet/README.md)
exercises transferable packets in Chromium. Its single-voice, single-generation
renderer compares captured stereo samples against the same WASM renderer
outside the worklet. The worklet checks batch admission before rendering and
uses the browser's absolute frame count to select each block.

Shared rings, other lanes, graph replacement, and real-time browser
measurements have separate acceptance. [Audio worklet and render ABI issue](https://github.com/neume-dev/neume/issues/15)
