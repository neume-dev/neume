# SuperCollider 3.14.1 reference integration

This directory contains a checked edge between Neume and SuperCollider
`3.14.1`. Neume schedules three independent voices into `sclang` through its
existing OSC event output. The SuperCollider support code installs three
explicit `SynthDef` and node mappings in `scsynth`. It can also send transport,
synth, and mixer controls back through Neume's existing OSC control input.

The adapter is ordinary readable SuperCollider source plus an integration-local
JSON profile. It does not create a host trait, endpoint registry, OSC worker, or
second session model. The Rust example composes `LiveRuntime`,
`OscControlInput`, `EndpointPublication`, `OscQueryServer`, score lowering, and
the existing project specification and lock.

The named target is the official SuperCollider `3.14.1` release at tag
`Version-3.14.1` and commit
`426edf6d8742e1cc3bd85b51ca0c4e595d37a903`. The Cargo tests check that pin,
the authored mapping, and the locked artifacts. The separate smoke below
runs `sclang`, `scsynth`, and the Neume live runtime.

## Files

| File | Purpose |
| --- | --- |
| `score.neu` | Eight-bar four-voice study with three external OSC voices and one built-in Neume voice. |
| `adapter/neume-supercollider.scd` | Readable support code for start and attach lifecycle modes, synth graph installation, OSC mapping, controls, latency, and reconnect behavior. |
| `adapter/profile.json` | Closed contract for release identity, ports, commands, nodes, synths, tuning, gesture policy, latency, lifecycle, and losses. |
| `project.neume-spec.toml` | Existing project-owner configuration for the score and adapter directory. |
| `project.neume-lock.json` | Deterministic content lock for the exact score and adapter bytes. |
| `supercollider_edge.rs` | Runnable application edge at `crates/neume-cli/examples/supercollider_edge.rs`. |
| `smoke.py`, `smoke.scd` | Supervised local playback, restart, and runtime control checks. |

## Architecture

```text
score.neu
  Neume LiveRuntime
    existing OSC event worker, UDP 9012
      sclang OSCdef mappings
        scheduled sendBundle, 50 ms
          scsynth group 2000
            nodes 2101, 2102, 2103

sclang helper functions
  canonical OSC paths, UDP 9000
    existing OscControlInput
      one EndpointPublication
        LiveRuntime transport, synth, and mixer owners
        existing OSCQuery metadata, TCP 5679
```

`project.neume-spec.toml` identifies the score as a module root and the whole
`adapter` directory as adapter content. The checked lock covers both files in
that directory. The Rust edge verifies the lock before opening audio or
network edges.

## Fixed loopback ports

| Port | Listener | Purpose |
| --- | --- | --- |
| `9000/UDP` | Neume | Canonical controls from `sclang` into `OscControlInput`. |
| `9012/UDP` | `sclang` | Scheduled Neume velocity gates for three SuperCollider voices. |
| `57111/UDP` | `scsynth` | Private or externally managed synthesis server. |
| `5679/TCP` | Neume | OSCQuery metadata for the same endpoint publication used by input admission. |

All addresses are fixed and loopback-only. Change all authored occurrences
together if a port is occupied. The acceptance suite rejects partial changes.

## Explicit synth and node mapping

| Neume voice | OSC path | SuperCollider synth | Group | Node | Fixed frequency | Profile gain |
| --- | --- | --- | --- | --- | --- | --- |
| `sc_bass` | `/neume/sc/bass` | `neumeBass` | `2000` | `2101` | C3, `130.812782650` Hz | `0.18` |
| `sc_bell` | `/neume/sc/bell` | `neumeBell` | `2000` | `2102` | G3, `195.997717991` Hz | `0.12` |
| `sc_air` | `/neume/sc/air` | `neumeAir` | `2000` | `2103` | E4, `329.627556913` Hz | `0.08` |

These identifiers are reserved by this single-client integration. The profile
sets `maxLogins` to one and uses client ID zero. Do not run another client that
allocates the same node range against the private server.

## Canonical controls back into Neume

The support file defines callable functions. They send only owner-derived
paths admitted by `EndpointPublication`.

| Function | Canonical path | Payload |
| --- | --- | --- |
| `~neume[\play].value` | `/transport/play` | No arguments |
| `~neume[\stop].value` | `/transport/stop` | No arguments |
| `~neume[\bpm].value(104)` | `/transport/bpm` | One OSC float |
| `~neume[\cutoff].value(2200)` | `/synths/neume_voice/cutoff` | One OSC float in Hz |
| `~neume[\pan].value(-0.3)` | `/tracks/neume_voice/pan` | One OSC float |

Use OSCQuery to inspect the same canonical namespace:

```sh
curl 'http://127.0.0.1:5679/?HOST_INFO'
curl 'http://127.0.0.1:5679/transport/bpm'
curl 'http://127.0.0.1:5679/synths/neume_voice/cutoff'
curl 'http://127.0.0.1:5679/tracks/neume_voice/pan'
```

## Prerequisites

1. Install SuperCollider `3.14.1` from the official
   [download page](https://supercollider.github.io/downloads).
2. Build the Neume workspace.
3. Prepare a strict Neume audio profile for the built-in `neume_voice` output.

Use `neume play --list-devices --json` to obtain a persistent device identity.
The illustrative file at `examples/audio/studio.example.toml` is not a valid
profile for every machine.

## Start a private server

In one terminal from the workspace root, start the checked Neume edge:

```sh
cargo run --release -p neume-cli --example supercollider_edge -- PROFILE.toml
```

In another terminal, ask the readable support code to own a private `scsynth`:

```sh
sclang examples/integrations/supercollider/adapter/neume-supercollider.scd start
```

The script rejects any `sclang` version other than `3.14.1`, opens UDP port
`9012`, boots `scsynth` on loopback UDP port `57111`, sends all three
`SynthDef` objects, creates group `2000`, and creates the three fixed nodes.
Neume starts transport and the three external voices feed the mapped nodes.
Set `NEUME_SC_OUTPUT_DEVICE` to choose the private server's output device.
Without this variable, SuperCollider chooses its default output.

## Attach to an existing server

Start `scsynth` yourself:

```sh
scsynth -u 57111 -B 127.0.0.1 -i 0 -o 2 -z 64 -l 1
```

Then attach the language edge without giving it ownership of that process:

```sh
sclang examples/integrations/supercollider/adapter/neume-supercollider.scd attach
```

Attach mode registers client zero, checks server status, loads the same graph,
and leaves the external server running during `~neume[\shutdown].value`.

## Timing and latency

The Neume OSC event worker currently emits immediate messages with one
normalized velocity value. `sclang` forwards each admitted gate to `scsynth`
with a consistent `Server.sendBundle` latency of `0.050` seconds. The server
uses a 64-frame block size. This policy supplies ordering headroom within the
SuperCollider edge, but it does not restore a source beat or NTP timetag that
was never present in the Neume event message.

The profile reports the configured 50 ms scheduler latency and server health.
It does not claim an unmeasured network or audio round-trip result. Measure the
full device path on the target machine if that value matters to a performance.

## Tuning and gesture policy

The profile uses 12-EDO with A4 at 440 Hz. Because the existing event payload
does not include pitch, each routed Neume voice must contain only its one
profile pitch. The Cargo test checks the score, frequency formula, OSC path,
synth name, group, and node together.

A positive velocity value sets gate to one and amplitude to velocity times the
profile gain. Zero sets gate to zero. `neumeBell` converts a positive gate into
a short strike, while the bass and air synths use attack and release envelopes.
Pitch bends, continuous articulation, MPE state, and per-event tuning are not
represented.

## Lifecycle and restart behavior

In start mode, `sclang` owns the private server. `ServerQuit` prints the lost
server and port, then schedules a reconnect through the same `Server` object.
Boot completion reinstalls the definitions, group, and fixed nodes.

In attach mode, the integration never starts or quits the external server. A
server that stops responding is reported as lost. After restarting external
`scsynth`, run this in the language interpreter:

```supercollider
~neume[\reconnect].value;
```

Restarting Neume does not change the mapping. Its edge rebinds UDP port `9000`
and HTTP port `5679`, while `sclang` continues listening on `9012`.

Inspect local state at any time:

```supercollider
~neume[\status].value;
```

Stop the adapter cleanly:

```supercollider
~neume[\shutdown].value;
```

That frees the mapped `OSCdef` objects, nodes, and group. It quits `scsynth`
only in start mode.

## Run the live smoke

Prepare a strict Neume output profile and choose an idle device. A silent
loopback output works because the smoke measures the server's output signal
internally. Run both modes sequentially, since they use the same ports.

```console
cargo build --locked -p neume-cli --example supercollider_edge
python3 examples/integrations/supercollider/smoke.py start \
  --neume target/debug/examples/supercollider_edge \
  --profile PROFILE.toml --device 'OUTPUT DEVICE'
python3 examples/integrations/supercollider/smoke.py attach \
  --neume target/debug/examples/supercollider_edge \
  --profile PROFILE.toml --device 'OUTPUT DEVICE'
```

Pass `--sclang` and `--scsynth` if the binaries are outside `PATH`. For an
unpacked macOS app bundle, you can also point `--plugins` to the official
plug-in directory used by the external server.

The smoke checks one nonzero server signal and three distinct voice-gate
streams before and after deliberately stopping `scsynth`. Neume's runtime
reports play and stop state, the observed tempo and pan, a nonzero built-in
voice, and eight accepted OSC writes including cutoff. Start mode restarts
its server. Attach mode waits for the externally launched process and asks
the adapter to reconnect. The smoke checks the external process is still
running after the adapter shuts down. Logs stay in the printed local directory.

On November 29, 2026, both modes passed with the official SuperCollider
3.14.1 binaries on Apple Silicon using BlackHole 2ch. The server meter read
0.132 before and 0.134 after the private restart, and 0.154 before and
0.150 after the external restart. The Neume runtime observed 114 BPM and
pan −0.35 in both modes.

## Explicit limits

This is a useful live integration, not a complete musical event protocol.

- Event pitch is absent from Neume's current OSC event payload. The profile
  fixes one frequency per external voice.
- Source event timetags are absent. The SuperCollider bundle latency is local
  scheduling policy, not recovered score time.
- Tuning identity, cents offsets, pitch bends, and MPE state are absent.
- OSCQuery publishes metadata, not a second registry of current server values.
  The support code can write canonical Neume controls but does not reflect
  their current values into `sclang`.
- Neume and SuperCollider open their own audio outputs. This example does not
  silently capture or mix one process into the other.

These losses are fields in `profile.json` and assertions in the acceptance
test. A richer protocol should extend the existing event projection and
endpoint publication instead of adding a universal host interface beside
them.

## Repository validation

Run the deterministic, hardware-independent checks:

```sh
cargo test -p neume-cli --test supercollider_reference
cargo check -p neume-cli --example supercollider_edge
cargo run -p neume-cli -- check examples/integrations/supercollider/score.neu
cargo run -p neume-cli -- project metadata \
  examples/integrations/supercollider/project.neume-spec.toml \
  --lock examples/integrations/supercollider/project.neume-lock.json
```

They verify the closed profile, release pin, project lock, score lowering,
every OSC destination, synth and node identity, 12-EDO frequencies, owner
projection, OSCQuery documents, lifecycle policy, loss matrix, artifact
digests, and real datagrams through the existing `OscSink`.

## External validation on SuperCollider 3.14.1

First prove the installed versions:

```sh
sclang -v
scsynth -v
```

Both commands must report `3.14.1`. Run the private-server workflow. After
the graph is installed, evaluate `~neume[\status].value` in `sclang` and
confirm these messages.

```text
Neume SuperCollider edge observed scsynth boot
Neume SuperCollider graph installed on UDP 57111 with 0.05 second latency
Neume mode start, sclang UDP 9012, scsynth UDP 57111, running true, latency 0.05 seconds
```

While the score runs, call all five control functions and observe the Neume
snapshot or audio result. Then terminate the private `scsynth` process. Start
mode must print the loss and reconnect messages, boot a replacement, and
reinstall the three nodes. Repeat with the external-server and attach commands.
Attach mode must print the loss and must not spawn or quit the server. Restart
the external server and call `~neume[\reconnect].value`.

Record these external results separately from Cargo output. They are the
evidence that the exact SuperCollider interpreter and server accept the
support code and produce audible multi-voice output.

## Official behavior used by this edge

The implementation follows the official SuperCollider documentation:

- [Server architecture](https://doc.sccode.org/Reference/Server-Architecture.html)
  defines the separate language and synthesis processes, node identities, and
  OSC bundle timing.
- [Server command reference](https://doc.sccode.org/Reference/Server-Command-Reference.html)
  defines notification, status, failure, group, synth, and node messages.
- [Server timing](https://doc.sccode.org/Guides/ServerTiming.html) explains
  consistent client latency and timestamped bundles.
- [`Server`](https://doc.sccode.org/Classes/Server.html) documents local boot,
  remote attachment, status watching, and server-running evidence.
- [`ServerOptions`](https://doc.sccode.org/Classes/ServerOptions.html) documents
  UDP, bind address, block size, channels, and login policy.
- [`SynthDef`](https://doc.sccode.org/Classes/SynthDef.html) and
  [`Synth`](https://doc.sccode.org/Classes/Synth.html) define named controls,
  server definitions, synth nodes, targets, and add actions.
- [`OSCdef`](https://doc.sccode.org/Classes/OSCdef.html) documents explicit
  receive ports and OSC address matching.

The official [download page](https://supercollider.github.io/downloads) and
[release repository](https://github.com/supercollider/supercollider/releases)
identify `3.14.1` as the supported stable release used here.
