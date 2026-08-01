# Link Audio implementation status

This document records the provider-side ABL-005 audit and the exact boundary
between repository evidence and external Link Audio evidence.

## Current outcome

The provider does not advertise native Link Audio with `rusty_link` 0.4.9.
The locally bundled Ableton C wrapper contains Link Audio symbols, but the
binding keeps its generated bindings and the `abl_link` handle private. The C
wrapper also provides no accessor for the persistent channel ID of a newly
created sink and no accessor for the local peer ID.

Those omissions make two tempting approaches invalid:

- creating a second raw `abl_link` object would violate Ableton's requirement
  that Link and Link Audio use one shared object;
- recovering a local channel by matching its mutable name would confuse
  presentation with identity and could silently change the publishing target.

The provider therefore makes no guessed FFI declarations, assumes no private
Rust layout, and does not match sinks by name. The existing native tempo,
phase, and start or stop provider remains unchanged.

`native_link_audio_availability()` and
`RustyLinkProvider::link_audio_availability()` return the exact blocker at
runtime.

## Official contract used

The implementation is based on Ableton's official
[Link documentation](https://ableton.github.io/link/) and the official
[`abl_link.h` C API](https://github.com/Ableton/link/blob/master/extensions/abl_link/include/abl_link.h).
Those sources establish the following requirements:

- peer and channel IDs are persistent while human names may change;
- publishing and subscribing use sinks and explicitly selected sources;
- transmitted samples are signed interleaved 16-bit integers;
- source callbacks run on Link-managed threads and their pointers expire when
  the callback returns;
- sender commit uses the same captured session state, quantum, and begin beat
  that were used to render the buffer;
- receiver begin and end beats are both mapped through a captured local
  session state and may fail for a foreign session;
- incoming block size and sample rate are determined by the sender and network
  rather than the receiver; and
- Link and Link Audio objects must not be used simultaneously.

The provider's license remains GPL-2.0-or-later under Ableton's official
[Link license](https://github.com/Ableton/link/blob/master/LICENSE.md).

## Repository-ready contract

`src/link_audio.rs` supplies safe provider-local building blocks:

- exact eight-byte `LinkAudioPeerId`, `LinkAudioChannelId`, and
  `LinkAudioSessionId` values;
- validated mutable `LinkAudioName` values that never replace identity;
- explicit publisher and subscriber selection by ID;
- signed interleaved `i16` buffer formats and metadata;
- one-use render captures that bind one session, host time, beat, tempo, and
  quantum to one commit;
- local begin and end beat mapping metadata;
- fixed-capacity, fully preallocated `ArrayQueue` packet pools for incoming
  callbacks and outgoing commits;
- separate overflow, oversize, dropout, out-of-order, disconnect, reconnect,
  selection, and rejected-target telemetry; and
- `LinkAudioFormat::adaptation_config`, which returns Neume's existing
  `AsyncBridgeConfig` instead of implementing another rate converter.

`SimulatedLinkAudioProvider` exercises this contract deterministically. Its
name is deliberate. Passing its tests is repository evidence for bounded
state and queue behavior, not evidence that two external Link Audio peers
exchanged sound.

The simulator keeps a missing selected channel selected by persistent ID.
When that exact ID reappears it records a reconnect. A different channel with
the same name is never selected automatically.

## Native unblock requirements

A production adapter needs an upstream-safe surface that meets both conditions:

1. Link Audio operations must use the exact `abl_link` object already owned by
   `RustyLinkProvider`, without inspecting private Rust layout or creating a
   parallel object.
2. A newly created local sink must expose its persistent channel ID directly,
   or the official API must define an equally strong identity association.

An updated `rusty_link` release could satisfy the first condition by exposing
safe Link Audio wrappers on `AblLink`. The second condition requires an
official C wrapper or C++ API path that returns the sink ID. Until both exist,
this provider will continue to report Link Audio as unavailable.

## Local verification

Run all repository-safe checks from the Neume root:

```console
cargo fmt --manifest-path providers/ableton-link/Cargo.toml --all -- --check
cargo test --locked --manifest-path providers/ableton-link/Cargo.toml
cargo clippy --locked --manifest-path providers/ableton-link/Cargo.toml \
  --all-targets -- -D warnings
./scripts/ableton-link-provider.sh boundary
```

The unit corpus covers fixed queue overflow and reuse, signed sample order,
persistent identity across renames, lifecycle, explicit selection, one-use
render timestamps, begin and end mapping, dropouts, out-of-order buffers,
disconnect, exact-ID reconnect, rejected target changes, telemetry, reuse of
the existing clock-domain adapter, and the GPL versus MIT metadata boundary.

## External tests still required

After the native API is unblocked, ABL-005 still requires evidence from real
network peers:

1. A localhost publisher and subscriber exchange every supported channel
   shape, verify signed interleaving, and prove no traffic is sent without a
   subscriber.
2. Two physical hosts discover persistent peer and channel IDs, propagate
   mutable names, and retain explicit selections through rename, disappearance,
   and exact-ID reconnect.
3. Sender rendering and sink commit use one captured session state, begin beat,
   and quantum. Receiver begin and end mapping agree with audible alignment.
4. Different sender block sizes and sample rates enter Neume's existing
   bounded asynchronous bridge. Evidence records negotiated rates, fill,
   correction, overrun, and underrun without adding another resampler.
5. Sustained traffic records latency, jitter, dropouts, queue overflow, and
   recovery under packet loss and network interruption.
6. An independent Link Audio application, including Ableton Live where
   available, exchanges named channels while ordinary Link tempo, phase, and
   start or stop behavior remains on the same provider lifecycle.
7. The official Ableton Link test plan and every supported operating-system
   network topology pass before a product claims Link Audio support.

None of these external results is inferred from simulation.
