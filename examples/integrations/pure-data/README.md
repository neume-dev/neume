# Pure Data vanilla reference integration

This directory contains a complete checked edge between Neume and Pure Data
vanilla. Neume schedules a pulse into Pd through its existing OSC event bus.
Pd sends transport commands and continuous controls back through Neume's
existing OSC control input. The host publishes the same owner-derived control
namespace through the existing OSCQuery server.

The reference target is Pure Data vanilla `0.56-5`. The patch uses only
objects shipped in that distribution. It has no proprietary plug-ins and no
third-party externals. The exact upstream `0.56-5` source at commit
`f009fd8d7b537e209e09898d487fdf1bf547da2b` was built and the patch was loaded
headlessly during implementation. The Cargo acceptance test
also checks every object class, connection index, mapping field, endpoint
identity, artifact digest, OSCQuery result, and outbound OSC message shape.

## Files

| File | Purpose |
| --- | --- |
| `neume-vanilla.pd` | Small editable vanilla Pd patch with controls, event routing, one oscillator, and visible edge state. |
| `score.neu` | Four-bar Neume score with one OSC event voice and one built-in synth voice. |
| `mapping.json` | Closed checked contract for versions, fixed ports, exact identities, direction, lifecycle, and unsupported dimensions. |
| `pure_data_edge.rs` | Runnable host at `crates/neume-live/examples/pure_data_edge.rs` that composes existing runtime abstractions. |

The mapping is not a new adapter registry. It is integration-local content.
The executable validates it against the real score lowering and endpoint
projection before opening any control edge.

## Signal and control paths

| Direction | Existing owner | Exact OSC path | Payload |
| --- | --- | --- | --- |
| Neume to Pd | `pd_events` OSC bus in `score.neu` | `/neume/events/pulse` | One `f` velocity gate from `0.0` to `1.0` |
| Pd to Neume | transport owner | `/transport/play` | No arguments |
| Pd to Neume | transport owner | `/transport/stop` | No arguments |
| Pd to Neume | transport owner | `/transport/bpm` | One `f` BPM value |
| Pd to Neume | `neume_voice` built-in synth owner | `/synths/neume_voice/cutoff` | One `f` frequency in Hz |
| Pd to Neume | `neume_voice` track owner | `/tracks/neume_voice/pan` | One `f` value from `-1.0` to `1.0` |

There are no aliases. The Pd `oscformat` objects spell the same canonical
paths that `EndpointPublication` exposes and `OscControlInput` admits. The
Neume-to-Pd path is the literal OSC target owned by the score's bus.

## Fixed loopback ports

| Port | Listener | Purpose |
| --- | --- | --- |
| `9000/UDP` | Neume | Pd control messages into canonical endpoints |
| `9011/UDP` | Pd | Neume event messages into the patch |
| `5678/TCP` | Neume | OSCQuery HTTP discovery for the same endpoint publication |

The reference deliberately uses fixed loopback ports so either process can
restart without generating a new mapping. Change all occurrences together if
one of these ports is already occupied. The acceptance test will reject a
partial change.

## Prerequisites

1. Install Pure Data vanilla `0.56-5`.
2. Build the Neume workspace.
3. Prepare a strict Neume audio profile for the machine. See the
   [audio-profile reference](../../../book/src/reference/audio-profiles.md).

The example audio profile at `examples/audio/studio.example.toml` shows the
schema but contains an illustrative device identity. Replace that identity
with one reported by `neume play --list-devices --json`.

## Run the integration

Open the patch in Pd:

```sh
pd examples/integrations/pure-data/neume-vanilla.pd
```

Turn Pd DSP on. Then start the checked Neume edge from the workspace root:

```sh
cargo run --release -p neume-live --example pure_data_edge -- PROFILE.toml
```

The host validates the mapping, opens the score's normal live runtime, binds
the OSC input, starts OSCQuery, and starts transport. It prints the three
addresses and waits for Enter before shutting down.

You should hear two independent outputs:

- Pd plays a short 220 Hz pulse from `/neume/events/pulse` through its own
  `dac~`.
- Neume plays `neume_voice` through the output selected by the strict audio
  profile.

The reference does not route Pd audio back into Neume or combine the two audio
devices. Select compatible device settings if both programs share hardware.

Use the Pd controls while the score runs:

- `play` and `stop` send zero-argument transport triggers;
- `bpm` is clipped to `30..300` before it reaches `/transport/bpm`;
- `cutoff_hz` is clipped to `20..20000` before it reaches the built-in synth;
- `pan` is clipped to `-1..1` before it reaches the track mixer.

The `connected` toggle reports the local `netsend` socket state. It is not a
Neume application-level acknowledgement. The `event` toggle and
`gate_velocity` box provide direct evidence that Pd is receiving scheduled
events.

## Inspect discovery

The Pd patch loads the checked mapping because vanilla Pd has no built-in HTTP
and JSON client for consuming OSCQuery. Other clients can inspect the exact
live namespace:

```sh
curl 'http://127.0.0.1:5678/?HOST_INFO'
curl 'http://127.0.0.1:5678/transport/bpm'
curl 'http://127.0.0.1:5678/synths/neume_voice/cutoff'
```

`HOST_INFO` advertises UDP port `9000`. The endpoint documents report OSC type
tags, access, range, and units from the same immutable publication used by the
OSC input worker. OSCQuery does not publish a second control registry.

## Restart behavior

### Restart Pd

Close and reopen `neume-vanilla.pd`. `netreceive` rebinds UDP port `9011` and
the patch's `loadbang` reconnects `netsend` to UDP port `9000`. Neume's UDP
event sender does not require a session handshake, so the event lamp resumes
when the next score event arrives.

### Restart Neume

Stop the edge host with Enter and run the same command again. It rebinds UDP
port `9000` and HTTP port `5678`, then opens the score's OSC event output to Pd
port `9011`. Pd's UDP destination remains the same. Press `reconnect` only if
you changed an address or explicitly pressed `disconnect`.

### Observe health

The patch intentionally does not invent a heartbeat protocol. Use three
existing sources of evidence:

1. the Pd `connected` toggle for its local UDP sender;
2. the Pd event lamp and velocity box for Neume-to-Pd traffic;
3. OSCQuery `HOST_INFO` plus Neume's OSC input and OSCQuery snapshots for the
   Neume edges.

## Explicit limits

This mapping is useful, but it is not a lossless musical event protocol.

### Event pitch is not represented

The current Neume OSC bus sends note-on velocity as one normalized float and
note-off as `0.0`. It does not send the note key. The Pd patch therefore uses a
fixed `osc~ 220` carrier. Changing the source notes in `pd_pulse` changes its
schedule but not the pitch heard in Pd.

### Event timing is not represented

Neume sends each OSC bus event as an immediate message. The message does not
carry a beat position or OSC bundle timetag. The Pd patch reacts when UDP
delivery reaches `netreceive`.

Neume's OSC control input can translate incoming OSC bundle timetags into its
existing pulse clock. This particular vanilla patch does not construct OSC
bundles, so its Pd-to-Neume controls are immediate.

### Tuning is not represented

The event payload has no tuning identity, frequency, cents offset, MPE state,
or pitch bend. Neume's tuning remains meaningful for `neume_voice`, but the Pd
event oscillator has no evidence from which to reproduce it.

### Live values are not reflected into Pd

The current OSCQuery surface publishes metadata and revision evidence, not the
`VALUE` or `LISTEN` extensions. Pd sends cutoff and pan writes but does not
receive current values back. Reopening the patch resets its visible number
boxes even though Neume owns the live state.

These losses are present in `mapping.json` and asserted by tests. A future
richer event projection should extend the existing OSC event output and
endpoint publication rather than creating a universal host interface beside
them.

## Validate the artifacts

Run the deterministic integration acceptance suite:

```sh
cargo test -p neume-live --test pure_data_reference
cargo check -p neume-live --example pure_data_edge
cargo run -p neume-cli -- check examples/integrations/pure-data/score.neu
```

If Pd `0.56-5` is installed, reproduce the headless patch-load check:

```sh
pd -nogui -noaudio -nomidi -stderr \
  -open examples/integrations/pure-data/neume-vanilla.pd
```

Stop that process with Ctrl-C. A clean load has no unknown-object, bad
connection, or patch parse diagnostics. A bind error only means another
process already owns UDP port `9011`.

Whenever the patch or score changes, update its SHA-256 in `mapping.json` and
run the acceptance test. This keeps authored paths, hard-coded Pd objects, and
the executable host from drifting apart.

## Acceptance evidence

The HOST-003 test is deterministic and hardware independent. It verifies the
closed mapping schema, score lowering, event output destination, owner-derived
endpoint paths, OSCQuery metadata, one real outbound `OscSink` datagram, patch
object classes, graph indices, and artifact digests. The edge host is also a
compiled Cargo example.

The inbound Pd-to-Neume runtime path is exercised by the existing CTRL-003
assembled acceptance test:

```sh
cargo test -p neume-live --test osc_control_input
```

That test binds the real `OscControlInput` and OSCQuery server around one
`LiveRuntime`, sends UDP writes, and observes runtime state. It runs the
physical path when a persistent stereo audio output is available and reports a
skip when the machine cannot open one.

The HOST-003 test does not open a physical audio runtime or synthesize Pd GUI
clicks. A complete audible bidirectional acceptance still consists of running
the edge host with a machine-valid audio profile and operating the installed Pd
patch as described above. The headless Pd evidence proves that the exact
`0.56-5` binary accepts every patch object and connection, not that a human GUI
session or shared audio hardware was exercised in Cargo CI.
