# `.neume-project` file format

A `.neume-project` file is a versioned JSON document holding every
mutable runtime knob that lives outside the `.neu` source: mixer
faders, sends, mute / solo / arm bits, plugin parameter overrides,
and transport overrides.

## Top-level shape

```jsonc
{
  "version": 1,
  "neume_version": "0.1.0",
  "created_at": "2026-05-14T12:34:56Z",
  "updated_at": "2026-05-14T12:34:57Z",
  "source_file": "piece.neu",
  "source_sha256": "ba7816bf...",
  "transport": {
    "bpm": 120.0,
    "launch_quantize": "bar"
  },
  "tracks": [
    {
      "name": "lead",
      "volume_db": -3.0,
      "pan": 0.25,
      "mute": false,
      "solo": false,
      "arm": false,
      "sends": [
        { "target": "reverb_bus", "amount_db": -12.0, "mode": "post", "enabled": true }
      ],
      "plugin_param_overrides": [
        { "param_id": 42, "param_name": "Cutoff", "value": 0.65 }
      ]
    }
  ]
}
```

## Field reference

### Header

- `version` (`u32`): schema version. The loader refuses files whose
  version is newer than [`neume_live::project::CURRENT_VERSION`].
- `neume_version` (`String`): build version that wrote the file
  (informational).
- `created_at`, `updated_at` (`String`): RFC3339 UTC timestamps. The
  `content_hash` deliberately excludes these so two captures of the
  same live state compare equal.
- `source_file` (`String`): path to the `.neu` source. Absolute
  paths pass through; relative paths are resolved next to the
  project file.
- `source_sha256` (`String`): SHA-256 hex digest of the source bytes
  at save time. Drives the drift warning on load.

### `transport`

- `bpm` (`Option<f64>`): live BPM override. `null` keeps the
  source's `@bpm`.
- `launch_quantize` (`String`): one of `none`, `bar`, `half_bar`,
  `beat`, `sixteenth`.

### `tracks[]`

One entry per source track. Tracks are matched by `name` on load
(not by index), so a project saved against a session whose track
ordering shifts still finds its target.

- `name` (`String`)
- `volume_db` (`f32`)
- `pan` (`f32`, range `-1.0..=1.0`)
- `mute`, `solo`, `arm` (`bool`)
- `sends[]`: array of send slots:
  - `target` (`String`): destination track name (must be a `send`
    return track).
  - `amount_db` (`f32`)
  - `mode` (`"pre"` | `"post"`)
  - `enabled` (`bool`)
- `plugin_param_overrides[]`: array of plugin parameter overrides:
  - `param_id` (`u32`): plugin-stable parameter id at save time.
  - `param_name` (`String`): human-readable parameter name; preferred
    on load so a plugin that renumbers parameters between versions
    still picks the right knob.
  - `value` (`f32`): plain (non-normalized) parameter value.

## Determinism

The format is byte-stable on a fixed input: fields are written in
declaration order, send slots are kept in their declaration order,
and plugin parameter overrides are sorted by `param_id` ascending.

## Partial restores

On apply (see [`neume_live::Project::apply_with_source`]):

- the loader-side source SHA is compared against the saved value;
  a mismatch downgrades the apply path to the safe subset (mixer
  state and by-name plugin overrides only),
- unknown track names become `ApplyDiagnostic::UnknownTrack`,
- unknown send targets become
  `ApplyDiagnostic::UnknownSendTarget`,
- plugin parameters that can't be re-resolved become
  `ApplyDiagnostic::UnknownPluginParam`,
- everything else applies cleanly.
