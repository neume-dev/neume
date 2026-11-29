# Neume Ableton Link provider

This directory is the separately licensed Ableton Link implementation of
Neume's existing `neume_rt::LinkProvider` port. It is a self-contained Cargo
workspace licensed under GPL-2.0-or-later. Neume's default MIT workspace does
not depend on it, build it, package it, or include it in the default SBOM.

## Why it is separate

[Ableton Link](https://github.com/Ableton/link) synchronizes tempo, beat,
phase, and optional transport intent among peers on a local network. Ableton
publishes Link under GPLv2+ or a separate proprietary license. The
[official license](https://github.com/Ableton/link/blob/master/LICENSE.md)
directs proprietary users to Ableton for licensing.

This provider carries an audited, provider-local fork of
[`rusty_link` 0.4.9](https://docs.rs/rusty_link/0.4.9/rusty_link/), a
GPL-2.0-or-later binding around Ableton's official `abl_link` C wrapper. The
fork adds only the missing safe Link Audio surface and direct persistent sink
identity. Its provenance and narrow changes are documented in
[`vendor/rusty-link/README.md`](./vendor/rusty-link/README.md). The provider
owns one worker thread, accepts bounded nonblocking control messages, and
publishes a coherent lock-free `LinkSnapshot` to Neume.

## Requirements

Use Rust 1.97, a C++17 compiler, CMake, and libclang. Ableton's
[build documentation](https://github.com/Ableton/link#building-link) lists the
verified compiler baselines. The binding's
[build instructions](https://github.com/anzbert/rusty_link#requirements)
require CMake 3.14 or newer and explain the additional Linux packages.

On Ubuntu, a clean host can install the native prerequisites with:

```console
sudo apt-get update
sudo apt-get install build-essential cmake libclang-dev
```

On macOS, install Xcode command-line tools and CMake. On Windows, install
Visual Studio 2022 with C++ tools, CMake, and LLVM so `libclang` is available
to the binding's build script.

## Build and test

Run these commands from the Neume repository root:

```console
./scripts/ableton-link-provider.sh check
./scripts/ableton-link-provider.sh test
./scripts/ableton-link-provider.sh clippy
./scripts/ableton-link-provider.sh boundary
```

The boundary check proves that the local `rusty_link` fork is used by this
workspace but absent from the root dependency graph and lockfile.

## Run the two-peer smoke

Allow local UDP multicast for the two child processes, then run:

```console
./scripts/ableton-link-provider.sh smoke 137 4 20
```

The executable starts two operating-system processes. Both must discover one
remote peer, converge on 137 BPM, observe shared start intent, retain a quantum
of four beats, and report phase within 0.08 beats at one extrapolated Link host
time. A success ends with output shaped like:

```text
PASS peers=2 bpm=137.000 quantum=4.000 phase_error_beats=0.001234
```

This is an automated acceptance smoke, not a replacement for Ableton's
[complete Link test plan](https://github.com/Ableton/link/blob/master/TEST-PLAN.md).
Test with another Link-enabled application and on every supported network
topology before shipping a product.

## Run the Link Audio localhost smoke

Allow local UDP multicast, then run:

```console
./scripts/ableton-link-provider.sh audio-smoke 20
```

The executable creates two independent provider peers around two distinct
`AblLink` objects. One peer publishes sixteen 125-frame signed interleaved
stereo buffers. The other discovers the persistent channel ID, subscribes to
that exact ID, and validates every sample, channel shape, sequence value, and
local beat mapping. The received 48 kHz packets feed Neume's bounded audio
bridge, which renders 44.1 kHz stereo in 64-, 96-, and 80-frame blocks. The
smoke checks channel order and the rendered ramp's progression. Success
includes both lines. `startup_packets` counts the probes sent to confirm
delivery before measuring the stream.

```text
PASS link_audio buffers=16 channel=7e764d2d7a2d6626 peer=75797a7d5f354c61 latency_min_us=1236 latency_max_us=2300 jitter_us=1064 dropouts=0 overflows=0 startup_packets=1
PASS link_audio_bridge input_hz=48000 output_hz=44100 input_frames=2000 output_frames=1504 blocks=19 fill_frames=429 correction_ppm=2000 underruns=0 overruns=0
```

The remaining acceptance includes two physical hosts, sustained independent
clocks, network interruption, and an independent Link Audio application.

## Play a stopped structural edit over Link

Run this example on a local network without other active Link peers. Choose a
strict stereo Neume profile on an idle output device. A silent loopback
device works because the example verifies the samples after transmission.

```console
cargo run --locked --manifest-path providers/ableton-link/Cargo.toml \
  --example stopped_link_performance -- PROFILE.toml
```

The example starts the production live runtime, selects Link as its beat
authority, and subscribes to its master channel by persistent ID. While both
peers are stopped, Neume loads a new clip on a new track and waits for the
callback's committed session revision. It leaves the audio tap and the
peer subscription in place through that edit. The peer then verifies the
shared tempo, receives nonzero audio from the new clip with mapped begin
and end beats, and observes the shared stop.

The example captures Link time before rendering each live device callback and
commits its samples with that same capture. It uses the callback time as the
packet boundary. Measuring device presentation time requires a separate run.

## Install the smoke executable

Choose a prefix outside Neume's release directory:

```console
./scripts/ableton-link-provider.sh install "$HOME/.local/neume-link-gpl"
"$HOME/.local/neume-link-gpl/bin/neume-ableton-link-provider" two-peer
```

Installing this binary does not modify the standard `neume` or `neume-tui`
executables. A downstream GPL-compatible application installs the provider at
composition time through the existing provider port:

```rust,ignore
use std::sync::Arc;

use neume_ableton_link_provider::RustyLinkProvider;
use neume_engine::Transport;
use neume_rt::{LinkProvider, LinkSync, PulseClock};

let provider: Arc<dyn LinkProvider> =
    Arc::new(RustyLinkProvider::new(120.0)?);
let link = Arc::new(LinkSync::with_provider(provider));
let pulse = PulseClock::with_link(Transport::new(), link);
pulse.enable_link()?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

There is no dynamic provider ABI and no hidden fallback. The application that
links this crate becomes subject to the provider's license. The standard MIT
application continues to report Link as unavailable.

## Threading contract

- `AblLink` and its `SessionState` live on one provider-owned worker.
- Controls use a fixed queue of 64 commands and fail visibly when full.
- The worker polls every 4 ms and publishes through a sequence-checked atomic
  snapshot.
- `LinkProvider::snapshot` allocates nothing and takes no lock.
- Provider teardown disables Link and joins the worker outside audio code.
- Start uses Link's quantized beat request. It does not force another peer's
  beat mapping.
- Link Audio uses the same reference-counted `AblLink` object as ordinary
  Link. It never creates a hidden parallel session.
- A publisher retains one native sink, one persistent channel ID, one captured
  session state, and one preallocated audio buffer.
- A subscriber callback copies into a fixed packet pool and bounded queue. It
  invokes no application callback and performs no blocking work.
- Incoming formats reuse `AsyncBridgeConfig` for rate and block adaptation.

The distinction follows the thread and real-time annotations in Ableton's
[`abl_link.h`](https://github.com/Ableton/link/blob/master/extensions/abl_link/include/abl_link.h)
and the binding's
[`AblLink` API](https://docs.rs/rusty_link/0.4.9/rusty_link/struct.AblLink.html).

## Link Audio status

The provider advertises its audited native Link Audio boundary through
`RustyLinkProvider::link_audio_availability()`. The boundary uses direct
persistent IDs, never matches a channel by display name, and keeps Link and
Link Audio on one shared object. See [Link Audio implementation
status](./LINK-AUDIO.md) for the complete contract, local evidence, and
external acceptance work that remains open.
