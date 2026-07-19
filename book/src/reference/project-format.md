# Project file (`.neume-project`)

A `.neume-project` is a JSON snapshot of the runtime state for a `.neu` source file: transport state, mixer settings, send levels, plugin parameters, plugin mappings, scene assignments. The format is defined in [`crates/neume-live/src/project.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/project.rs).

Conceptually: the `.neu` file is the *composition*, the `.neume-project` is the *performance state*. The same composition can be performed many ways; each performance saves a different project.

## Writing a project

```text
neume save-project FILE.neu -o PROJECT.json
```

Boots a fresh runtime against `FILE.neu`, captures the default state, writes it to `PROJECT.json`.

## Reading a project

```text
neume load-project PROJECT.json
```

Locates `PROJECT.json`'s referenced `.neu` source, boots a runtime against it, applies the project's overrides through the `Project::apply_to` method.

## Schema

```rust
pub struct Project {
    pub version: u32,
    pub source_file: PathBuf,
    pub source_sha256: String,
    pub created_at: String,                  // RFC 3339 timestamp
    pub neume_version: String,
    pub transport: TransportState,
    pub tracks: Vec<TrackState>,
    pub sends: Vec<SendState>,
    pub click: bool,
    pub count_in_bars: u32,
    pub plugin_param_overrides: Vec<PluginParamOverride>,
    pub midi_clock: Option<MidiClockSessionConfig>,
}
```

`CURRENT_VERSION` is `1`. Loading a project with `version > CURRENT_VERSION` returns an error; loading `version < CURRENT_VERSION` triggers a migration (the migration registry is empty today; format version is a forward-compat slot).

### `source_file` and `source_sha256`

`source_file` is informational; the CLI always loads the positional `<FILE>` argument. `source_sha256` is the SHA-256 of the source file's bytes at the moment of project capture; a mismatch on load is reported as an `ApplyDiagnostic::SourceShaMismatch` warning but the apply still runs.

### `TransportState`

```rust
pub struct TransportState {
    pub bpm: f64,
    pub current_bar: f64,
    pub looping: bool,
}
```

### `TrackState`

```rust
pub struct TrackState {
    pub name: String,
    pub volume_db: f32,
    pub pan: f32,
    pub muted: bool,
    pub soloed: bool,
    pub sends: Vec<SendState>,
    pub plugin_state: Option<Vec<u8>>,
}
```

The `plugin_state` field carries serialised plugin state (CLAP / VST3 preset bytes) for plugins on the track.

### `PluginParamOverride`

```rust
pub struct PluginParamOverride {
    pub track: String,
    pub param_index: u32,
    pub value: f64,
}
```

Per-parameter override on a plugin instance. Applied after the track's `plugin_state` blob is loaded, so it can selectively re-set parameters the preset would otherwise reset.

## Diffing two projects

```text
neume diff-project FROM.json TO.json
```

Prints a human-readable diff: which bus levels changed, which plugin params, which mixer settings, what scene assignments moved. The implementation is at [`crates/neume-cli/src/diff_project.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-cli/src/diff_project.rs).

Use case: at the end of a live set you save a project; at the start of the next set you save another; the diff shows what changed during the performance.

## Apply diagnostics

`Project::apply_to` returns a list of `ApplyDiagnostic` values reporting non-fatal issues:

```rust
pub enum ApplyDiagnostic {
    SourceShaMismatch { expected: String, actual: String },
    UnknownTrack { name: String },
    UnknownSend { name: String },
    PluginStateRejected { track: String, error: String },
    VersionMigrated { from: u32, to: u32 },
}
```

These are surfaced in the CLI as warnings on stderr; the load proceeds. A user who wants to fail-fast on a mismatch wraps `load-project` in a check that examines the warning output.

## SHA verification workflow

The expected workflow:

1. Save the `.neu` file.
2. `neume save-project FILE.neu -o set1.json`.
3. Perform / iterate on the `.neu` file.
4. `neume save-project FILE.neu -o set2.json`.
5. `neume diff-project set1.json set2.json` to see what changed.
6. Commit both projects + the `.neu` file together in version control.

When loading a project against a modified `.neu` source, the SHA mismatch warning prompts you to either update the project (re-save) or roll back the source.

## See also

- [Reference: CLI](./cli.md) for the `save-project`, `load-project`, `diff-project` subcommands.
- [How-to: save and load a runtime project](../how-to/save-load-project.md).
- Implementation: [`crates/neume-live/src/project.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/project.rs).
