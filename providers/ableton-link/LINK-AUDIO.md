# Link Audio implementation status

This document records the provider-side ABL-005 audit and separates completed
repository evidence from external Link Audio acceptance evidence.

## Current outcome

The provider now exposes a native Link Audio boundary through its audited
provider-local `rusty_link` fork. The fork adds safe Link Audio methods to the
same `AblLink` value used for ordinary Link and exposes the local sink's
persistent channel ID directly from Ableton's C++ object. It does not inspect
private Rust layout, guess foreign declarations, create a second Link session,
or recover identity from a mutable display name.

`native_link_audio_availability()` and
`RustyLinkProvider::link_audio_availability()` therefore report native support
as available. This means the provider boundary is usable. It does not mean
that every external ABL-005 topology has been accepted.

## Official contract used

The implementation follows Ableton's official
[Link documentation](https://ableton.github.io/link/),
[`abl_link.h` C API](https://github.com/Ableton/link/blob/master/extensions/abl_link/include/abl_link.h),
and bundled Link Audio C++ API. Those sources establish these requirements:

- peer and channel IDs are persistent while human names may change;
- publishing and subscribing use sinks and explicitly selected sources;
- transmitted samples are signed interleaved 16-bit integers;
- source callbacks run on Link-managed threads and their pointers expire when
  the callback returns;
- sender commit uses the same captured session state, quantum, and begin beat
  that were used to render the buffer;
- receiver begin and end beats are both mapped through a captured local
  session state and may fail for a foreign session;
- incoming block size and sample rate are selected by the sender and network,
  not by the receiver; and
- Link and Link Audio use one shared Link object.

The provider and its local fork remain GPL-2.0-or-later under Ableton's
official [Link license](https://github.com/Ableton/link/blob/master/LICENSE.md).

## Native design

`src/link_audio.rs` provides exact eight-byte `LinkAudioPeerId`,
`LinkAudioChannelId`, and `LinkAudioSessionId` values. Mutable names are
presentation metadata and never replace identity.

`NativeLinkAudioPublisher` owns one native sink. It obtains the persistent
channel ID directly, retains a preallocated sample buffer, captures one
session state at the start of a render, and commits that exact state with the
rendered buffer. A rename changes only the channel name.

`NativeLinkAudioSubscriber` selects one exact source ID. Its Link-managed
callback copies samples and metadata into a fixed pool and bounded queue. It
does not invoke user code, block, or allocate packet storage. The consumer
maps both foreign begin and end beats through a captured local session state.
Sequence gaps, out-of-order packets, disconnects, reconnects, oversize input,
and queue overflow update distinct telemetry fields.

Incoming format changes reuse `LinkAudioFormat::adaptation_config`, which
returns Neume's existing `AsyncBridgeConfig`. The provider does not contain a
second resampler or a competing clock-domain policy.

`SimulatedLinkAudioProvider` remains useful for deterministic lifecycle,
identity, queue, and telemetry tests. Its results are simulator evidence only.

## Local verification

Run all repository-safe checks from the Neume root:

```console
cargo fmt --manifest-path providers/ableton-link/Cargo.toml --all -- --check
cargo test --locked --manifest-path providers/ableton-link/Cargo.toml
cargo clippy --locked --manifest-path providers/ableton-link/Cargo.toml \
  --all-targets -- -D warnings
./scripts/ableton-link-provider.sh boundary
./scripts/ableton-link-provider.sh audio-smoke 20
```

The localhost smoke creates two independent peers, publishes sixteen exact
125-frame signed stereo buffers, discovers the persistent channel ID, selects
that exact ID, and checks sample order, dimensions, sequence, and local beat
mapping. Received 48 kHz audio feeds the bounded asynchronous bridge with a
44.1 kHz render target. It verifies the result across 64-, 96-, and 80-frame
blocks. The smoke confirms native packet delivery before it starts measuring
latency or taking stream continuity counters. A verified run reported the
following figures.

```text
PASS link_audio buffers=16 channel=7e764d2d7a2d6626 peer=75797a7d5f354c61 latency_min_us=1236 latency_max_us=2300 jitter_us=1064 dropouts=0 overflows=0 startup_packets=1
PASS link_audio_bridge input_hz=48000 output_hz=44100 input_frames=2000 output_frames=1504 blocks=19 fill_frames=429 correction_ppm=2000 underruns=0 overruns=0
```

The unit corpus also covers queue overflow and reuse, persistent identity
across renames, lifecycle, explicit selection, one-use render timestamps,
begin and end mapping, dropouts, out-of-order buffers, exact-ID reconnect,
rejected target changes, telemetry, existing clock-domain adapter reuse, and
the GPL versus MIT metadata boundary.

The [stopped-edit performance example](./README.md#play-a-stopped-structural-edit-over-link)
uses the production Neume runtime, its callback-committed reload receipt,
and the same Link channel before and after the edit. The second local peer
checks shared tempo, mapped sounding packets, and the final stop. The
example runs on an explicit stereo audio profile.

Three consecutive Apple Silicon runs using a 48 kHz BlackHole output each
committed revision 1 while stopped and then reached 137 BPM. The three
runs received 9, 8, and 10 sounding packets before observing the shared
stop. The runtime and subscriber used the same channel throughout each run.

## External tests still required

ABL-005 remains open until these results exist:

1. Two physical hosts discover persistent peer and channel IDs, propagate
   mutable names, and retain explicit selection through rename, disappearance,
   and exact-ID reconnect.
2. Long-running peers with independent clocks send changing block sizes or
   sample rates through Neume's bounded asynchronous bridge. Evidence records
   rates, fill, correction, overrun, and underrun over that longer run.
3. Sustained traffic records latency, jitter, dropouts, queue overflow, and
   recovery under packet loss and network interruption.
4. An independent Link Audio application, including Ableton Live where
   available, exchanges channels while ordinary Link tempo, phase, and start
   or stop behavior remains on the same lifecycle.
5. Ableton's official Link test plan and every supported operating-system
   network topology pass before a product claims Link Audio support.

None of these external results is inferred from localhost or simulation.
