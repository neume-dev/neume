# Save and load a runtime project

A `.neu` file is the composition; a `.neume-project` JSON snapshot is one
*performance* of that composition (transport state, mixer fader positions,
plugin parameter values, cooperative native plugin state, insert effects,
send levels, and references to persisted audio takes). Save and reload it with
its sibling WAV assets to reproduce a specific live state.

## Save the current state

```text
cargo run --release -p neume-cli -- project save FILE.neu --output /tmp/state.json
```

Builds a fresh session and its plugin hosts from `FILE.neu`, captures their
default state, and writes it to `state.json`. It does not open an audio device.
A CLAP plugin contributes opaque state only when it advertises `clap.state`.
A VST3 plugin contributes its component state and, when present, controller
state. A diagnostic explains every unsupported or failed capture while
parameter snapshots remain available.

In the TUI: `:save-project /tmp/state.json` captures the *current* runtime
state, including mixer changes, parameter tweaks, and cooperative native
plugin state. Native state callbacks briefly exclude the audio callback, so a
save can cause a short interruption.

## Load a project

```text
cargo run --release -p neume-cli -- project load /tmp/state.json
```

Locates the `.neu` source referenced by the project, boots a runtime against
it, restores identity-matched native plugin state, then applies parameter and
other snapshot overrides. SHA mismatches are logged but do not abort.

In the TUI: `:load-project /tmp/state.json`. The runtime applies native plugin
state plus mixer, transport, and plugin-parameter overrides. The transport
position is not part of the snapshot, so `apply` issues no seek and the
transport is left where it stands.

## Diff two snapshots

```text
cargo run --release -p neume-cli -- project diff /tmp/state_before.json /tmp/state_after.json
```

Prints a human-readable diff: which bus levels changed, which plugin parameters, which send routes. Useful for reviewing what changed during a live set.

## Schema

The full schema is documented in [Reference: project file](../reference/project-format.md). The high-level fields:

- `created_at` and `updated_at`: RFC 3339 timestamps.
- `source_file`: the `.neu` path the project references.
- `source_sha256`: SHA-256 of the source bytes at capture time.
- `transport`: BPM and launch quantize. No transport position is captured.
- `tracks`: per-track mixer state (volume / pan / mute / solo / arm), the
  track's `sends`, `plugin_param_overrides`, optional `plugin_state`, insert
  `effects`, and persisted audio `takes`. There is no top-level `sends` field;
  send slots live inside each track.
- `groups`: VCA / submix group mixer state, by name.
- `click`: click-track / metronome state, when captured.
- `synth_programs`: built-in synth preset assignments by MIDI channel.
- `meter`: the transport time signature, when captured.

The workspace is prerelease, so project JSON is a strict snapshot rather than
a compatibility envelope: missing and unknown fields fail to load. Regenerate
project files after an architectural format change instead of relying on an
implicit migration.

One opaque plugin payload is limited to 16 MiB and the complete project file
is limited to 64 MiB. Neume verifies schema version, lowercase hexadecimal
encoding, SHA-256 digest, exact authored plugin fingerprint, native format,
and native plugin ID. It never interprets the payload. A missing, changed, or
incompatible plugin produces a visible diagnostic and parameter-only restore
remains available.

## See also

- [Reference: project file](../reference/project-format.md)
- [Reference: CLI (`project save`, `project load`, `project diff`)](../reference/cli.md)
