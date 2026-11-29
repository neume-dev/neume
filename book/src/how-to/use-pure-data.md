# Use Neume with Pure Data vanilla

This guide runs the checked Pure Data reference integration. Neume sends a
scheduled velocity gate to an ordinary Pd patch. The same patch sends
transport, synth, and mixer controls back to canonical Neume endpoints.

Use Pure Data vanilla `0.56-5`. The reference patch uses only built-in objects
from that version.

## Before you start

You need:

- a built Neume workspace;
- Pure Data vanilla `0.56-5`;
- a strict audio profile for Neume's own output device.

Use `neume play --list-devices --json` to inspect persistent device identities,
then author a profile using the [audio-profile
reference](../reference/audio-profiles.md). The checked edge requires a real
profile because it starts the live runtime, not an offline renderer.

## Read the score

The complete source is the executable integration artifact:

```neume
{{#include ../../../examples/integrations/pure-data/score.neu}}
```

`pd_events` is a normal OSC bus. The live runtime sends each note-on to
`/neume/events/pulse` as normalized velocity and each note-off as `0.0`.
`neume_voice` is a normal built-in synth track. Its owner projection supplies
the cutoff and pan paths used by Pd.

## Open the Pd patch

From the workspace root, run:

```sh
pd examples/integrations/pure-data/neume-vanilla.pd
```

Turn DSP on in Pd. The patch listens for events on UDP port `9011`. Its
`loadbang` also points its outbound UDP sender at Neume port `9000`.

The patch is intentionally ordinary. Double-click objects, inspect every
connection, change the oscillator, or replace the small synthesis section.
There are no hidden abstractions or third-party externals.

## Start the checked Neume edge

In another terminal, run:

```sh
cargo run --release -p neume-live --example pure_data_edge -- PROFILE.toml
```

Replace `PROFILE.toml` with the strict profile for your machine. The host does
the following before it starts transport:

1. parses `mapping.json` and checks the named Pd contract;
2. parses and lowers `score.neu` through the normal live-session path;
3. checks the mapped event address against the lowered OSC track output;
4. projects endpoints from the score's real session and synth owners;
5. rejects any mapped Pd control absent from that projection;
6. starts the existing `LiveRuntime` with the selected audio profile;
7. binds the existing `OscControlInput` to UDP port `9000`; and
8. publishes the same `EndpointPublication` with the existing OSCQuery server
   on HTTP port `5678`.

No Pure Data host trait, adapter registry, or second OSC transport is involved.

## Play and change the sound

The host starts transport automatically. Pd's event lamp should blink and its
velocity box should alternate between note velocity and zero. The patch emits
a short 220 Hz pulse through Pd's own `dac~`.

Use the Pd controls:

- `stop` stops Neume transport;
- `play` starts it again;
- entering a BPM value between `30` and `300` changes Neume's pulse clock;
- entering a cutoff between `20` and `20000` changes `neume_voice` in Hz;
- entering pan between `-1` and `1` changes the Neume track mixer.

Pd audio and Neume audio remain separate. Pd uses its configured `dac~` device.
Neume uses the device in `PROFILE.toml`. This guide does not silently capture
or mix one application into the other.

## Inspect the live namespace

Open the OSCQuery metadata from a shell:

```sh
curl 'http://127.0.0.1:5678/?HOST_INFO'
curl 'http://127.0.0.1:5678/transport/play'
curl 'http://127.0.0.1:5678/transport/bpm'
curl 'http://127.0.0.1:5678/synths/neume_voice/cutoff'
curl 'http://127.0.0.1:5678/tracks/neume_voice/pan'
```

The response metadata comes from the same immutable endpoint revision accepted
by the OSC control worker. Paths are owner-derived and percent-encoded when an
owner identity requires it. Address aliases and OSC patterns are not accepted.

Vanilla Pd does not include an HTTP and JSON client for reading OSCQuery, so
the patch uses the checked mapping strategy. `mapping.json` records the exact
same paths, and the integration test compares them to a fresh owner projection
and OSCQuery response.

## Restart one side

To restart Pd, close and reopen the patch. Its fixed listener returns on port
`9011`, and `loadbang` reconnects the sender to port `9000`. Scheduled events
resume without restarting Neume.

To restart Neume, press Enter in the edge host and run the same command again.
The host reuses ports `9000` and `5678`, while the score reopens its event
output to Pd port `9011`. Pd's UDP sender needs no session negotiation.

The `connected` toggle only reports Pd's local `netsend` state. Use the event
lamp to observe incoming Neume traffic and OSCQuery `HOST_INFO` to observe the
Neume discovery edge. The reference does not add an integration-specific
heartbeat.

## Know what this event mapping loses

The reference reports three unsupported musical dimensions explicitly:

1. Event pitch is absent. The OSC bus carries velocity gate only, so the Pd
   oscillator stays at 220 Hz even when the Neume source note changes.
2. Event timing evidence is absent. Neume-to-Pd messages carry no beat position
   or bundle timetag, and this patch sends immediate controls back to Neume.
3. Tuning is absent. There is no tuning identity, frequency, cents offset,
   pitch bend, or MPE payload in the event message.

Neume's OSC input can schedule incoming bundles against its pulse clock, but
this vanilla patch does not construct bundles. The limitation belongs to this
mapping, not to all OSC control input.

OSCQuery currently reports endpoint metadata, not live value feedback. Pd can
write cutoff and pan, but reopening the patch does not repopulate its number
boxes from Neume.

## Verify the integration

Run:

```sh
cargo test -p neume-live --test pure_data_reference
cargo check -p neume-live --example pure_data_edge
cargo run -p neume-cli -- check examples/integrations/pure-data/score.neu
```

The acceptance test enforces the mapping's closed schema, fixed loopback
addresses, artifact SHA-256 values, canonical endpoint paths, access and OSC
types, OSCQuery documents, outbound message shape, vanilla object allow list,
and valid Pd connection indices.

This HOST-specific test does not start a physical audio runtime or click the Pd
GUI. The existing `osc_control_input` assembled acceptance test covers real
UDP control admission into `LiveRuntime` when the machine has a persistent
stereo output. The exact Pd `0.56-5` source at commit
`f009fd8d7b537e209e09898d487fdf1bf547da2b` was also built and used to load the
patch headlessly without object, graph, or parse diagnostics. Run the manual
workflow above for complete audible bidirectional acceptance on your hardware.

For operational details and the complete limitation matrix, see the
[integration README](https://github.com/neume-dev/neume/blob/main/examples/integrations/pure-data/README.md).
