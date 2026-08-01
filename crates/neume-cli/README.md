# neume-cli

`neume-cli` ships the `neume` command-line application and its reusable command
implementation library.

> **Status:** Neume is prerelease. Commands, flags, and output formats may
> change without compatibility layers.

## Purpose

Use the CLI to format, expand, check, inspect, play, convert, export, version,
and manage Neume compositions from scripts or a terminal.

## Highlights

- Source parsing, canonical formatting, expansion, and linting.
- Constraint checking and structural/provenance inspection.
- Live playback, offline WAV rendering, metering, MIDI, and plugin tools.
- Foreign-language conversion and MIDI, MPE, MusicXML, Lilypond, and Reaper
  export.
- Packages, recipes, tunings, ologs, history, projects, replay, completions,
  and generated manual pages.
- Metadata-only project specification inspection and deterministic local lock
  generation.
- Versioned JSON Lines diagnostics on standard error through global
  `--diagnostic-format json`, plus complete `check --json` results.
- Textual audio-fault status and exact-only automatic recovery through the
  shared runtime coordinator.

## Use

```sh
cargo run -p neume-cli -- --help
cargo run -p neume-cli -- parse examples/modal_dorian.neu
cargo run -p neume-cli -- --diagnostic-format json parse broken.neu
cargo run -p neume-cli -- check counterpoint.neu --json
cargo run -p neume-cli -- project metadata piece.neume-spec.toml
cargo test -p neume-cli
```

Machine-readable diagnostics remain on standard error so successful command
data on standard output is not mixed with errors. A failing constraint check
still writes its complete JSON document before it exits one.

During live playback, a stream fault stops transport and silences notes. The
CLI automatically reopens only the same persistent device identity with the
exact retained configuration. An approved same-shape configuration change is
an explicit API path, not an automatic fallback. Recovery status includes the
gap, state preservation, and stale command and input counts.

## Boundaries

The CLI orchestrates library APIs; it does not maintain separate musical
registries, parsers, or runtime semantics.

Declarative project metadata and locks come from `neume-project`. The
`.neume-project` performance snapshot remains a separate `neume-live` schema.

## Documentation

See the [CLI reference](../../book/src/reference/cli.md) and the
[how-to guides](../../book/src/how-to/index.md). The
[accessibility status](../../book/src/reference/accessibility.md) records the
tested non-audio and machine-readable routes and their evidence limits.
