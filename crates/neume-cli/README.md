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

## Use

```sh
cargo run -p neume-cli -- --help
cargo run -p neume-cli -- parse examples/modal_dorian.neu
cargo run -p neume-cli -- project metadata piece.neume-spec.toml
cargo test -p neume-cli
```

## Boundaries

The CLI orchestrates library APIs; it does not maintain separate musical
registries, parsers, or runtime semantics.

Declarative project metadata and locks come from `neume-project`. The
`.neume-project` performance snapshot remains a separate `neume-live` schema.

## Documentation

See the [CLI reference](../../book/src/reference/cli.md) and the
[how-to guides](../../book/src/how-to/index.md).
