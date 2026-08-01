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

This provider pins
[`rusty_link` 0.4.9](https://docs.rs/rusty_link/0.4.9/rusty_link/), a
GPL-2.0-or-later binding around Ableton's official `abl_link` C wrapper. The
provider owns one worker thread, accepts bounded nonblocking control messages,
and publishes a coherent lock-free `LinkSnapshot` to Neume.

## Requirements

Use Rust 1.94, a C++17 compiler, CMake, and libclang. Ableton's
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

The boundary check proves that `rusty_link` is present in this workspace but
absent from the root dependency graph and lockfile.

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
use neume_rt::{LinkProvider, LinkSync, PulseClock, Transport};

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

The distinction follows the thread and real-time annotations in Ableton's
[`abl_link.h`](https://github.com/Ableton/link/blob/master/extensions/abl_link/include/abl_link.h)
and the binding's
[`AblLink` API](https://docs.rs/rusty_link/0.4.9/rusty_link/struct.AblLink.html).

## Link Audio status

The provider now contains a bounded, executable Link Audio contract, but does
not advertise native Link Audio yet. See [Link Audio implementation
status](./LINK-AUDIO.md) for the exact API audit, blocker, prepared types and
queues, and remaining external acceptance tests.

`RustyLinkProvider::link_audio_availability()` reports this boundary at
runtime. It does not create a second Link object and it never falls back to a
channel selected by display name.
