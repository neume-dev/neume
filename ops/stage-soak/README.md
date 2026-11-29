# Neume stage soak harness

This directory defines the reproducible evidence boundary for OPS-001. It is
an operator harness for a real, local, eight-hour session with physical audio,
MIDI, plugins, and network peers. It does not add instrumentation to Neume.
It collects the logs and health evidence already owned by the runtime and its
adapters.

The harness never sends telemetry. Its publication command writes one local,
whitelisted JSON summary. Raw evidence remains local.

## What this proves

An accepted run proves that one declared topology completed every phase in
matrix version 1 for at least 28,800 seconds. It also proves all declared
artifacts were present and unchanged, resource measurements stayed within the
operator's bounds, and every anomaly received an explanation and owner.

It does not prove that every hardware, plugin, or network combination works.
The exact versions and capabilities in the summary delimit the claim.

Hosted CI only validates this harness and its fixtures. It cannot see the
physical devices and never represents its validation as a stage run.

## Files

`run-matrix.v1.json` is the normative nine-phase schedule. Its phase durations
sum to exactly eight hours.

`manifest.schema.json` is the version 1 interchange schema. The Python
validator additionally enforces cross-field rules, elapsed time, required
topology, resource bounds, artifact integrity, and anomaly disposition.

`not-run.v1.json` is the only honest hosted-CI state. It is valid evidence that
no physical run occurred, but it is not eligible for publication.

`stage_soak.py` collects an explicit artifact list, validates a bundle, and
creates a publication-safe summary. It uses only the Python standard library.

## Prepare a real run

Choose the limits before starting. A typical declaration might allow 64 MiB
of resident-memory growth, a peak owner queue depth of 256, and no audio
dropouts. Bounds must be selected for the target project and host before the
measurements are known.

Copy `run-matrix.v1.json` into the operator notes. Record an RFC 3339 start and
end timestamp for every phase. A phase must run for at least its declared
duration. The phases should be contiguous so the final timestamps cover at
least 28,800 seconds.

Use the normal Neume interfaces throughout the run. Do not use this harness to
invent replacement probes. Capture these existing owners as files under one
input directory:

| Manifest kind | Existing owner or evidence |
| --- | --- |
| `performance_log` | `.neume-perf` event log with command and live evidence |
| `replay_report` | Headless replay result or transcript |
| `runtime_telemetry` | Runtime health snapshots, including audio recovery and bounded queue counters |
| `audio_profile` | Selected versioned audio profile |
| `audio_device_catalog` | Versioned device catalog used to resolve the profile |
| `plugin_discovery` | Existing CLAP and VST3 discovery result |
| `midi_clock_status` | MIDI controller and clock lifecycle evidence |
| `osc_status` | OSC and OSCQuery adapter lifecycle evidence |
| `link_audio_status` | Ableton Link Audio lifecycle and synchronization evidence |
| `open_engine_evidence` | Existing open-engine adapter lifecycle and result |
| `edit_evidence` | Accepted, classified, queued, rejected, and committed revision evidence |
| `reconnect_evidence` | Audio fault, reopen, gap, stale-work, and transport report |
| `save_reload_evidence` | Project save, reload, identity, and sounding-state result |

The files may use the owners' native JSON or text representation. A
performance log can remain `.neume-perf`. Do not place raw source, rendered or
recorded audio, credentials, tokens, or user-specific absolute paths in the
evidence directory.

## Write the draft manifest

Create a draft with all fields from `manifest.schema.json`. A completed draft
sets `state` to `completed`, `physical_execution` to `true`, and `hosted_ci` to
`false`. Record every required version category in `versions`:
`neume_revision`, `operating_system`, `audio_driver`,
`audio_interface_firmware`, `midi_controller_firmware`,
`midi_clock_firmware`, `clap_plugin`, `vst3_plugin`, `osc_peer`,
`link_audio_peer`, and `open_engine`. Up to 64 categories are allowed. Keys are
limited to 64 characters and values to 256 characters.

Declare at least two input and output channels, a physical MIDI controller and
clock source, one CLAP plugin, one VST3 plugin, OSC, Link Audio, and one open
engine in `topology`.

For collection only, each draft artifact contains exactly `kind` and `path`.
Paths are relative to the input directory. For example:

```json
{
  "kind": "performance_log",
  "path": "performance.neume-perf"
}
```

The collector rejects absolute paths, parent traversal, symlinks, repeated
owners, unlisted owner kinds, more than 256 files, files larger than 16 MiB,
manifests larger than 4 MiB, and bundles larger than 256 MiB. It copies only
the explicitly named files and replaces draft artifact entries with relative
bundle paths, byte sizes, and SHA-256 hashes.

## Collect and assess

Run the collector after the physical session:

```console
python3 ops/stage-soak/stage_soak.py collect \
  stage-draft.json stage-inputs stage-evidence
```

The output directory must be absent or empty. Collection succeeds only when
the resulting completed run meets the manifest and acceptance rules.

Verify the bundle at any later time:

```console
python3 ops/stage-soak/stage_soak.py validate stage-evidence
```

An accepted result has `valid: true` and `acceptance_status: accepted`.
Changing, deleting, or replacing an artifact causes size or hash verification
to fail. Phase order must exactly match matrix version 1. The first phase must
start at the manifest start, each later phase must start at the prior phase's
end, and the last phase must end at the manifest end. Gaps and overlaps are
rejected. A run with an unexplained transport stop, silence, fallback, or
dropped update is rejected. The same applies to memory growth, queue depth, or
audio dropouts above the declared limits.

An expected operation can still create an anomaly. For example, the operator
may intentionally stop transport during a project reload. Record it with
`disposition: explained`, a concrete explanation, and an accountable owner.
Never erase an observed anomaly to make a run pass.

## Publish a safe summary

Review the local raw bundle first. Then invoke the fail-closed redactor:

```console
python3 ops/stage-soak/stage_soak.py redact \
  stage-evidence stage-soak-public.json
```

The command verifies acceptance and integrity again. It then inspects the
manifest and every artifact for source extensions and syntax, audio extensions
and file signatures, credential and token patterns, forbidden structured
keys, and absolute macOS, Linux, and Windows user paths. Any match aborts the
operation. Invalid JSON claiming to be JSON also aborts it.

The output is built from a fixed allowlist. It contains versions, coarse
capabilities, phase completion, limits, measurements, anomaly categories and
dispositions, plus content hashes. It excludes device names, MIDI endpoint
names, plugin names, adapter names, artifact paths, explanations, owners, and
raw artifact content. It records `telemetry_sent: false` and performs no
network operation.

Keep the raw bundle private. Publish only the redacted summary.

## Validate the harness

Run all fixture tests with:

```console
python3 -m unittest discover -s ops/stage-soak/tests -v
```

The OSCQuery multicast fixture checks discovery and withdrawal with a
separate DNS-SD client on the same host. Run it on a multicast-capable
LAN. When the default route uses a VPN, set `NEUME_TEST_MDNS_IP` to the
LAN interface's address before running the command.

```console
cargo test --locked -p neume-live --lib stock_dns_sd_client_resolves_then_observes_removal -- --ignored
```

Record the independent LAN client and endpoint checks from the stage
run in addition to this fixture result. [OSCQuery acceptance](https://github.com/neume-dev/neume/issues/10)

The fixtures cover an accepted physical run, missing topology, unexplained
stop, silence, fallback, and dropped-update evidence, resource regressions,
source, audio, credential, token, and path leakage, integrity tampering, path
escape, and the honest not-run state.
