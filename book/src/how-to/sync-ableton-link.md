# Synchronize through Ableton Link

Neume exposes one provider-neutral Link boundary. The normal MIT-licensed
`neume` and `neume-tui` artifacts deliberately contain no Link implementation.
Use the separate GPL-2.0-or-later provider only when your application's
licensing permits it.

Ableton describes Link as a local-network session that shares tempo, beat,
phase, and optional start or stop intent while allowing peers to join and
leave independently. Read the [Link overview](https://ableton.github.io/link/)
before integrating it.

Ableton introduced Link in Live 9.6. Link Audio arrived in Live 12.4, so an
earlier Live build may be able to share beat and phase over Link while you
route audio separately. For a local play or stop command from Live, see the
[Max for Live example](control-neume-from-ableton-live.md). [Link compatibility](https://help.ableton.com/hc/en-us/articles/209776125-Link-features-and-functions-FAQ) · [Link Audio compatibility](https://help.ableton.com/hc/en-us/articles/25425913328924-Link-Audio-FAQ)

## Prepare a build host

Install Rust 1.97, CMake, libclang, and a C++17 compiler. Ableton documents
the verified platform compilers in its
[Link build requirements](https://github.com/Ableton/link#build-requirements).
The pinned Rust binding requires CMake 3.14 or newer.

For Ubuntu:

```console
sudo apt-get update
sudo apt-get install build-essential cmake libclang-dev
```

Clone Neume, then verify the separate license boundary before building:

```console
git clone https://github.com/neume-dev/neume.git
cd neume
./scripts/ableton-link-provider.sh boundary
```

The first pass reports that the default MIT graph excludes `rusty_link`. The
second reports that the provider graph declares GPL-2.0-or-later. A failure is
a release blocker.

## Build the provider

Run the checked, locked workflow:

```console
./scripts/ableton-link-provider.sh check
./scripts/ableton-link-provider.sh test
./scripts/ableton-link-provider.sh clippy
```

The separate lockfile pins an audited provider-local fork of `rusty_link`
0.4.9. The fork exposes the bundled official Link Audio API and direct sink
identity without changing the root dependency graph. Its exact provenance and
changes are recorded in the provider's `vendor/rusty-link/README.md`.

## Verify two real peers

Allow local UDP multicast in the host firewall. The automated smoke launches
two processes, so it exercises discovery between two Link participants rather
than replacing the network with a mock:

```console
./scripts/ableton-link-provider.sh smoke 137 4 20
```

The arguments are target BPM, beat quantum, and timeout in seconds. Both peers
must:

1. discover one remote peer;
2. converge on the requested tempo;
3. observe shared playing intent;
4. report beat and phase that agree locally; and
5. agree on phase at a common Link host-clock time.

The smoke fails nonzero on a discovery timeout, queue failure, tempo mismatch,
beat or phase inconsistency, or cross-peer phase error greater than 0.08 beats.
It prints one `PASS` line only after all conditions hold continuously for 600
ms.

If discovery times out, confirm that both child processes can use UDP on the
same active interface and that multicast is not filtered. Do not treat a
single-peer run or a mocked provider test as network evidence.

## Wire the existing abstraction

A downstream GPL-compatible application owns the provider and supplies it to
`LinkSync`, which is already consumed by `PulseClock`:

```rust,ignore
use std::sync::Arc;

use neume_ableton_link_provider::RustyLinkProvider;
use neume_engine::Transport;
use neume_rt::{LinkProvider, LinkSync, PulseClock};

let provider: Arc<dyn LinkProvider> =
    Arc::new(RustyLinkProvider::new(128.0)?);
let link = Arc::new(LinkSync::with_provider(provider));
let pulse = PulseClock::with_link(Transport::new(), link);

pulse.set_quantum(4.0);
pulse.enable_link()?;
```

This composes the existing port. It does not introduce another clock, Link
state model, or application service. `PulseClock` remains the single selector
among internal, MIDI clock, and Link beat authority.

Controls are asynchronous and bounded. Read `PulseSource::sample` or
`LinkSync::snapshot` for accepted state. If the 64-entry provider queue is
full, the control call returns an error instead of blocking audio work.

## Understand what is and is not installed

The helper can install the acceptance executable into a separate prefix:

```console
./scripts/ableton-link-provider.sh install "$HOME/.local/neume-link-gpl"
```

That command does not modify Neume's MIT binaries. Rust traits do not provide a
stable dynamic ABI, so a shipping application must depend on and install the
provider when it is compiled. There is intentionally no runtime search path or
silent GPL fallback.

The smoke validates the basic tempo and phase contract. Product acceptance
must also follow Ableton's
[official test plan](https://github.com/Ableton/link/blob/master/TEST-PLAN.md),
including peer joining behavior, tempo changes, start and stop behavior, and
network transitions.

## Exchange audio on localhost

Link Audio is an orthogonal capability on the same provider and `AblLink`
object. Run its real localhost smoke with:

```console
./scripts/ableton-link-provider.sh audio-smoke 20
```

The publisher renders sixteen preallocated signed stereo buffers against
captured Link session states. The subscriber discovers its persistent channel
ID, selects that exact ID, copies callback data through a fixed packet pool,
and validates samples plus local begin and end beat mappings. A successful run
prints `PASS link_audio` with measured latency, jitter, dropouts, and queue
overflows. The received 48 kHz stereo feeds the existing bounded audio
bridge at 44.1 kHz over 64-, 96-, and 80-frame output blocks. The
`PASS link_audio_bridge` line shows how many frames made it through, the
rate correction, and the underrun and overrun counts.

Display names are never identity. Renaming a peer or channel does not change
the selected target. If the selected ID disappears, it stays selected and is
reported disconnected until that exact ID returns.

Incoming block sizes or sample rates must use the existing asynchronous audio
bridge. Call `LinkAudioFormat::adaptation_config` to derive its
`AsyncBridgeConfig`; do not add a Link-specific resampler.

Full Link Audio acceptance also requires two physical hosts, sustained
independent clocks, network recovery, and an independent Link Audio
application.

## Test a structural edit followed by playback

Use a strict stereo profile for an idle audio output. Run the example with
no other Link applications connected to your local network.

```console
cargo run --locked --manifest-path providers/ableton-link/Cargo.toml \
  --example stopped_link_performance -- PROFILE.toml
```

The live runtime starts stopped. It commits a session edit that adds a new
track while the other peer stays subscribed to the same master channel.
The peer then reads the new tempo, receives sounding audio with mapped beat
boundaries, and observes the transport stop. The example provides one way
to supply a Link provider and an output tap to a downstream live runtime.

## Keep the MIT boundary clean

Before publishing a normal Neume artifact, run:

```console
./scripts/ableton-link-provider.sh boundary
cargo deny check licenses sources
```

Build release binaries and SBOMs from the root workspace. Build this provider
only through `providers/ableton-link/Cargo.toml`. Never copy its binary,
lockfile, or dependency graph into the standard Neume release directory.
