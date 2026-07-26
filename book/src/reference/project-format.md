# Project file (`.neume-project`)

A `.neume-project` is a JSON snapshot of the runtime state for a `.neu` source file: per-track mixer settings, send slots, plugin-parameter overrides, group (VCA / submix) mixer state, click-track state, per-channel synth-preset assignments, and transport BPM plus launch quantization. The format is defined in [`crates/neume-live/src/project.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/project.rs).

Conceptually: the `.neu` file is the *composition*, the `.neume-project` is the *performance state*. The same composition can be performed many ways; each performance saves a different project.

## What a project does and does not capture

A project captures the live-mutable knobs that sit outside the `.neu` source:

- per-track mixer state: volume (dB), pan, mute, solo, record-arm,
- per-track send slots (destination track name, amount, pre / post tap, enabled),
- per-track plugin-parameter overrides, recorded by `param_id` and `param_name` so the loader can re-resolve a parameter even if the plugin renumbers its parameters between loads,
- group (VCA / submix) mixer state, captured by group name,
- click-track state and per-channel built-in-synth preset assignments,
- transport BPM and launch quantization, and the transport time signature.

It does **not** capture the transport position (playhead / current bar), any plugin state blob (there is no CLAP / VST3 preset-byte field and no `getState` API on the plugin host), or recorded audio takes. Loading a project restores mixer, send, plugin-parameter, group, click, synth-preset, BPM, and meter state; it never seeks the playhead.

## Writing a project

```text
neume save-project FILE.neu --out PROJECT.json
```

Boots a fresh runtime against `FILE.neu`, captures the default state, writes it to `PROJECT.json`. `--out` is long-only (there is no `-o` short form); when omitted the file is written to `<source>.neume-project` next to the source.

## Reading a project

```text
neume load-project PROJECT.json
```

Locates `PROJECT.json`'s referenced `.neu` source, boots a runtime against it, and applies the project's overrides through [`Project::apply_with_source`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/project.rs). The convenience [`Project::apply`] wraps `apply_with_source` using the project's own recorded SHA.

## Schema

```rust,ignore
pub struct Project {
    pub version: u32,
    pub neume_version: String,
    pub created_at: String,          // RFC 3339 UTC timestamp
    pub updated_at: String,          // RFC 3339 UTC timestamp
    pub source_file: String,
    pub source_sha256: String,
    pub transport: TransportState,
    pub tracks: Vec<TrackState>,
    pub groups: Vec<GroupState>,
    pub click: Option<ClickState>,
    pub synth_programs: Vec<(u8, String)>,   // (midi_channel, preset_name)
    pub meter: Option<(u32, u32)>,           // (beats_per_bar, beat_unit)
}
```

`CURRENT_VERSION` is `2`. `Project::load` reads a minimal version header before the strict deserialize, so a file whose `version` exceeds this build is refused with `ProjectError::VersionTooNew` rather than an opaque serde error. A file whose `version` is older than the build loads on a best-effort basis: serde defaults fill any fields the older file omits (`groups`, `click`, `synth_programs`, `meter` are all `#[serde(default)]`), and apply records an `ApplyDiagnostic::OlderVersion` so the operator knows some fields were defaulted.

### `source_file` and `source_sha256`

`source_file` is the `.neu` path the project is bound to (relative to the project file when possible, absolute otherwise). On load the CLI resolves it beside the project file, or uses it directly when absolute. `source_sha256` is the SHA-256 hex digest of the source bytes at capture time; a mismatch on load prints a warning to stderr, is recorded as an `ApplyDiagnostic::SourceMismatch`, and the apply still runs (mixer state by track name still applies, but plugin-parameter cross-checks are skipped).

### `TransportState`

```rust,ignore
pub struct TransportState {
    pub bpm: Option<f64>,             // None keeps the source's @bpm
    pub launch_quantize: LaunchQuantize,
}
```

No transport position is captured; only the live BPM (or `None` to keep the source's `@bpm`) and the launch-quantization grid.

### `TrackState`

```rust,ignore
pub struct TrackState {
    pub name: String,
    pub volume_db: f32,
    pub pan: f32,                     // -1.0 to 1.0
    pub mute: bool,
    pub solo: bool,
    pub arm: bool,
    pub sends: Vec<SendState>,
    pub plugin_param_overrides: Vec<PluginParamOverride>,
}
```

Tracks re-bind by `name` on apply. There is no plugin-state blob field.

### `SendState`

```rust,ignore
pub struct SendState {
    pub target: String,              // destination track name
    pub amount_db: f32,
    pub mode: SendMode,              // Pre | Post
    pub enabled: bool,
}
```

Sends are captured by destination *name* rather than index, so a project saved against a session whose track ordering shifts still finds its target.

### `PluginParamOverride`

```rust
pub struct PluginParamOverride {
    pub param_id: u32,               // plugin-stable id at save time
    pub param_name: String,          // used for resolution on load
    pub value: f32,                  // plain (non-normalized) value
}
```

Captures both the plugin-stable `param_id` and the human `param_name`. Load resolves by `param_name` against the live host, falling back to the recorded `param_id` only when the source SHA matches, so a plugin that renumbers its parameters between versions still picks the right knob.

### `GroupState`

```rust
pub struct GroupState {
    pub name: String,                // re-binds on apply
    pub volume_db: f32,
    pub pan: f32,                     // -1.0 to 1.0
    pub mute: bool,
    pub solo: bool,
}
```

One VCA / submix group's live-mutable mixer state, captured by name. Group membership and the VCA / submix distinction live in the `.neu` source and are not captured here.

### `ClickState`

```rust
pub struct ClickState {
    pub enabled: bool,
    pub volume_db: f32,
    pub regular_hz: f32,             // regular-beat sine frequency
    pub accent_hz: f32,              // accent-beat sine frequency
    pub accent_beat: u32,            // 1-based accented beat in the bar
}
```

The click synth lives on the audio thread outside the session, so this is read back at capture time and re-applied with the `SetClick*` commands. `click` is `None` on files that did not capture it, and apply then leaves the live metronome untouched.

## Diffing two projects

```text
neume diff-project BEFORE.json AFTER.json
```

Prints a human-readable diff: which transport, meter, click, synth-program, group, and per-track fields changed. The implementation is at [`crates/neume-cli/src/diff_project.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-cli/src/diff_project.rs).

Use case: at the end of a live set you save a project; at the start of the next set you save another; the diff shows what changed during the performance.

## Apply diagnostics

`Project::apply_with_source` returns a list of `ApplyDiagnostic` values reporting non-fatal issues:

```rust
pub enum ApplyDiagnostic {
    OlderVersion { file_version: u32, build_version: u32 },
    SourceMismatch { expected: String, actual: String },
    UnknownTrack { track: String },
    UnknownSendTarget { track: String, target: String },
    UnknownPluginParam { track: String, param_name: String },
    UnknownGroup { name: String },
    CommandDropped { command: String },
    StreamDead,
}
```

`apply` never aborts on a partial-restore failure; it records the mismatch and continues so the operator always gets the safe parts (mixer state, transport) even when a plugin-specific override cannot be re-bound. Restore commands are must-deliver: a saturated command channel surfaces `CommandDropped` for the affected knob, and a dead audio output stream surfaces `StreamDead` and aborts before enqueueing commands nothing would drain. Each diagnostic has a `summary()` string suitable for stderr or a status bar; the CLI prints them as warnings on stderr and the load proceeds.

## SHA verification workflow

The expected workflow:

1. Save the `.neu` file.
2. `neume save-project FILE.neu --out set1.json`.
3. Perform / iterate on the `.neu` file.
4. `neume save-project FILE.neu --out set2.json`.
5. `neume diff-project set1.json set2.json` to see what changed.
6. Commit both projects and the `.neu` file together in version control.

When loading a project against a modified `.neu` source, the SHA mismatch warning prompts you to either update the project (re-save) or roll back the source.

## See also

- [Reference: CLI](./cli.md) for the `save-project`, `load-project`, `diff-project` subcommands.
- [How-to: save and load a runtime project](../how-to/save-load-project.md).
- Implementation: [`crates/neume-live/src/project.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/project.rs).
