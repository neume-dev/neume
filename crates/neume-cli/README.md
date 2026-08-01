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
- Textual or JSON Lines audio-fault status, exact missing endpoint identities,
  and exact-only automatic recovery through the shared runtime coordinator.
- Typed startup degradation, plugin callback, plugin GUI, and native window
  outcomes projected from their runtime owners without a CLI-owned state model.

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
With `--diagnostic-format json`, every complete standard-error record is one
JSON object on one line. Text-only carriage-return progress animation is
disabled in that mode.

Runtime records retain a runtime-issued sequence identity and exact endpoint, track,
plugin-generation, parameter, and window identities in the JSON `details`
object. The CLI drains the runtime's bounded queue during its existing playback
poll and projects every record returned by each destructive drain. Sequence
numbers are correlation identities, not an observed-order filter. Queue
overflow and runtime-owned callback-event coalescing are visible records with
per-drain counts, cumulative totals, and capacity. The `gui` command separately
drains the window manager's FIFO outcome stream and reports its bounded
overflow count. These projections do not infer whether a backend, plugin, or
window is healthy. They render facts owned by `neume-live` and `neume-rt`.

During live playback, a stream fault stops transport and silences notes. The
CLI automatically reopens only the same persistent device identity with the
exact retained configuration. An approved same-shape configuration change is
an explicit API path, not an automatic fallback. Recovery status includes the
gap, exact transport and session-revision preservation evidence, and stale
command and input counts. It does not claim that recorder, launcher, mixer, or
plugin state was preserved.

JSON recovery records do not require parsing the human message. Probe details
contain the serialized probe, exact missing endpoint identities, and the CLI
action. Successful recovery details contain the complete runtime-owned
`AudioRecoveryReport`. Failed exact recovery records retain a stable phase,
the `wait` action, and the error text. Discard counters explicitly name their
evidence horizon as `before_report`.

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
