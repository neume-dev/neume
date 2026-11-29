# Use Neume with SuperCollider

This guide runs the checked SuperCollider `3.14.1` integration. Neume sends
three scheduled velocity-gate streams to readable `sclang` support code. That
code maps them to explicit `SynthDef`, group, node, frequency, gain, and pan
identities in `scsynth`. The same language session can control Neume through
canonical OSC endpoints.

Use the official SuperCollider `3.14.1` release. The project pins tag
`Version-3.14.1` and commit
`426edf6d8742e1cc3bd85b51ca0c4e595d37a903`.

## Before you start

You need:

- a built Neume workspace;
- `sclang` and `scsynth` from SuperCollider `3.14.1`;
- a strict audio profile for Neume's built-in voice.

Confirm the external version first:

```sh
sclang -v
scsynth -v
```

Both must report `3.14.1`. Use `neume play --list-devices --json` and the
[audio-profile reference](../reference/audio-profiles.md) to prepare the Neume
profile.

## Read the complete score

```neume
{{#include ../../../examples/integrations/supercollider/score.neu}}
```

`sc_bass`, `sc_bell`, and `sc_air` use ordinary OSC buses. `neume_voice` uses
the ordinary built-in synth and gives SuperCollider audible cutoff and pan
targets on the Neume side.

The current OSC event payload contains velocity only. Each external voice
therefore repeats one pitch, and the adapter profile checks that pitch against
its fixed frequency. This is deliberate loss accounting, not hidden pitch
reconstruction.

## Verify the checked project before opening audio

```sh
cargo run -p neume-cli -- project metadata \
  examples/integrations/supercollider/project.neume-spec.toml \
  --lock examples/integrations/supercollider/project.neume-lock.json
```

The existing project owner locks `score.neu` and the complete `adapter`
directory. The runnable edge repeats this verification before it opens audio,
OSC input, or OSCQuery.

## Start Neume

From the workspace root:

```sh
cargo run --release -p neume-cli --example supercollider_edge -- PROFILE.toml
```

Replace `PROFILE.toml` with your strict audio profile. The edge parses and
lowers the score, checks all external outputs, validates all incoming controls
against a fresh owner projection, starts the normal live runtime, binds the
existing OSC input on UDP `9000`, and publishes the same endpoint revision by
OSCQuery on TCP `5679`.

## Start SuperCollider and its private server

In another terminal:

```sh
sclang examples/integrations/supercollider/adapter/neume-supercollider.scd start
```

The support file checks `Main.version`, opens UDP `9012`, boots a private
loopback `scsynth` on UDP `57111`, sends three definitions, creates group
`2000`, and installs nodes `2101`, `2102`, and `2103`.
Set `NEUME_SC_OUTPUT_DEVICE` before launching `sclang` to choose the private
server's output device.

You should hear three SuperCollider layers and the built-in Neume voice. They
are separate application audio outputs, so select compatible device settings
in both programs.

## Change Neume from the SuperCollider interpreter

Run these expressions one at a time:

```supercollider
~neume[\stop].value;
~neume[\play].value;
~neume[\bpm].value(108);
~neume[\cutoff].value(2400);
~neume[\pan].value(-0.35);
```

They write these exact canonical paths:

| Expression | Endpoint |
| --- | --- |
| `~neume[\stop].value` | `/transport/stop` |
| `~neume[\play].value` | `/transport/play` |
| `~neume[\bpm].value(108)` | `/transport/bpm` |
| `~neume[\cutoff].value(2400)` | `/synths/neume_voice/cutoff` |
| `~neume[\pan].value(-0.35)` | `/tracks/neume_voice/pan` |

There are no path aliases. `OscControlInput` admits the same endpoint
descriptors that OSCQuery reports.

## Inspect the live namespace

```sh
curl 'http://127.0.0.1:5679/?HOST_INFO'
curl 'http://127.0.0.1:5679/transport/bpm'
curl 'http://127.0.0.1:5679/synths/neume_voice/cutoff'
curl 'http://127.0.0.1:5679/tracks/neume_voice/pan'
```

The documents describe OSC type, access, range, and unit from the real owners.
The adapter profile is a checked client mapping, not a second endpoint
registry.

## Attach instead of owning the server

Start an external server:

```sh
scsynth -u 57111 -B 127.0.0.1 -i 0 -o 2 -z 64 -l 1
```

Then attach:

```sh
sclang examples/integrations/supercollider/adapter/neume-supercollider.scd attach
```

The graph and musical mapping are identical. Attach mode never quits or
automatically restarts a server it does not own.

## Observe latency and health

In `sclang`:

```supercollider
~neume[\status].value;
```

The support code forwards each incoming gate with a consistent 50 ms
`Server.sendBundle` latency and a 64-frame server block. That value is a
configured scheduling policy. It is not a measured audio round trip.

Start mode watches server boot and quit events. If its private server exits, it
prints the loss, schedules a reconnect, and reinstalls the fixed graph. Attach
mode prints the same loss but leaves server ownership outside the adapter.
After restarting the external server, reconnect explicitly:

```supercollider
~neume[\reconnect].value;
```

## Stop cleanly

Stop the SuperCollider edge:

```supercollider
~neume[\shutdown].value;
```

It frees mapped `OSCdef` objects and nodes. It quits `scsynth` only in start
mode. In the Neume terminal, type `status` for transport, peak, and OSC write
counters. Press Enter on an empty line to stop the live edge.

## Understand the mapping limits

The integration reports four losses explicitly:

1. Event pitch is absent, so the profile fixes one frequency per routed voice.
2. Source event timetags are absent, so the 50 ms server bundle cannot recover
   the original beat or an NTP timestamp.
3. Tuning identity, cents offsets, pitch bend, and MPE state are absent.
4. OSCQuery publishes endpoint metadata, not reflected live values in
   `sclang`.

Positive velocity sets gate to one and scales amplitude by the checked voice
gain. Zero releases the gate. Pitch changes and continuous articulation are
not represented. A future richer event format should extend Neume's existing
OSC event projection instead of creating a parallel host protocol.

## Run repository validation

```sh
cargo test -p neume-cli --test supercollider_reference
cargo check -p neume-cli --example supercollider_edge
cargo run -p neume-cli -- check examples/integrations/supercollider/score.neu
```

These tests are deterministic and hardware-independent. They check the release
pin, project lock, score lowering, routes, synth and node mapping, frequencies,
canonical endpoints, OSCQuery metadata, lifecycle policy, loss matrix,
artifact digests, and real packets through the existing OSC sender.

To exercise the real binaries, run the supervised smoke in both modes. It
checks playback, the control writes, a nonzero server signal, and recovery
after a private or external `scsynth` restart. You can use a silent loopback
output for this check. On the system you perform with, also listen to the
four voices through the intended output.

For the full mapping tables, operational checks, official SuperCollider source
links, and expected external evidence, read the [integration
README](https://github.com/neume-dev/neume/blob/main/examples/integrations/supercollider/README.md).
