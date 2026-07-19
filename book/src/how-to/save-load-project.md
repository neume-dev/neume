# Save and load a runtime project

A `.neu` file is the composition; a `.neume-project` JSON snapshot is one *performance* of that composition (transport state, mixer fader positions, plugin parameter values, send levels). Save and reload to reproduce a specific live state.

## Save the current state

```text
cargo run --release -p neume-cli -- save-project FILE.neu -o /tmp/state.json
```

Boots a fresh runtime against `FILE.neu`, captures the default state, writes it to `state.json`.

In the TUI: `:save-project /tmp/state.json` captures the *current* runtime state (including any mixer / plugin tweaks made while the TUI was running).

## Load a project

```text
cargo run --release -p neume-cli -- load-project /tmp/state.json
```

Locates the `.neu` source referenced by the project, boots a runtime against it, applies the snapshot's overrides. SHA mismatches are logged but do not abort.

In the TUI: `:load-project /tmp/state.json`. The runtime applies the snapshot and continues playing from the saved transport position.

## Diff two snapshots

```text
cargo run --release -p neume-cli -- diff-project /tmp/state_before.json /tmp/state_after.json
```

Prints a human-readable diff: which bus levels changed, which plugin parameters, which send routes. Useful for reviewing what changed during a live set.

## Schema

The full schema is documented in [Reference: project file](../reference/project-format.md). The high-level fields:

- `version`: serialisation format version (currently 1).
- `source_file`: the `.neu` path the project references.
- `source_sha256`: SHA-256 of the source bytes at capture time.
- `transport`: BPM, current bar, looping flag.
- `tracks`: per-voice volume / pan / mute / solo / send levels / plugin state.
- `sends`: per-send mixer state.
- `plugin_param_overrides`: per-track / per-parameter overrides.

## See also

- [Reference: project file](../reference/project-format.md)
- [Reference: CLI (`save-project`, `load-project`, `diff-project`)](../reference/cli.md)
