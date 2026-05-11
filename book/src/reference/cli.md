# CLI

The `neume` binary is the entry point to `neume-cli`. Source:
`crates/neume-cli/src/`.

## `neume parse FILE.neu`

Parse and report.

- `--json`: emit walked AST as JSON.

Default output: `PATH: parsed N byte(s); M statement(s)`.

## `neume unparse FILE.neu`

Parse, then print canonical source. The output round-trips: parsing
the output again gives the same AST.

## `neume export -i IN -o OUT -f FORMAT`

| Flag | Default | Notes |
|---|---|---|
| `-i`, `--input` | required | path or `-` for stdin |
| `-o`, `--output` | required | path |
| `-f`, `--format` | required | `midi`, `lilypond`, `musicxml`, `rpp` |
| `--bpm` | from `@bpm` or `120.0` | used by `midi`, `rpp` |
| `--ppq` | from `@ppq` or `480` | used by `midi`, `musicxml`, `rpp` |
| `--track-name` | empty | when the source has multiple voices, names which one to export |

For multi-voice `.neu` files, `--track-name` is mandatory; omitting
it surfaces `CliError::AmbiguousVoice { available }`.

## `neume play FILE.neu`

Open the default cpal output, start `LiveRuntime`, and block on
Ctrl-C. The CLI inspects the loaded `Session` and picks an
audition mode (see
[Arrangement vs session](../explanation/arrangement-vs-session.md)):

| File shape | Default mode |
|---|---|
| `section ...` declarations | Arrangement: every section auto-fires at `start_bar * BAR`; the piece plays through and ends. |
| `loop ...` declarations only | Scene loop: launches the first loop, which self-requeues until Ctrl-C. |
| No sections / no loops (audition) | Synthetic `'default'` loop containing every voice; loops forever. |
| Mixed | Arrangement plays; loops idle (launchable via `--scene NAME`). |

| Flag | Default | Notes |
|---|---|---|
| (positional) `FILE` | required unless `--list-devices` | the `.neu` source. |
| `--midi <SUBSTRING>` | none | repeatable; opens external MIDI ports whose names contain `<SUBSTRING>`. Auto-derived from `midi:*` bus declarations when omitted. |
| `--bpm <BPM>` | from `@bpm` | overrides the file's tempo. |
| `--scene <NAME_OR_INDEX>` | auto from mode | launches the named scene (or index) and overrides the arrangement-mode detection. |
| `--loop` | off | forces looping: for arrangement files the runtime schedules the piece a second time; for scene files (already looping) it is a no-op. |
| `--no-loop` | off | forces one-shot: the launched scene plays once and ends. Mutually exclusive with `--loop`. |
| `--no-synth` | off | disables the built-in synth (external MIDI only). |
| `--list-devices` | off | print available cpal output devices and exit. |

On launch the binary sets the launch quantize to `None` so the
auto-launched scene fires immediately rather than waiting for the
next bar boundary.

Status line, printed every 250 ms:

```text
  tick      230 | bpm 120.00 | voices  1 | peak L 0.25 R 0.24
```

`voices` is `RuntimeSnapshot::voice_count`. `peak L/R` are the
last-block peak meters of the synth.

When the requested MIDI port substring matches no system port the
runtime writes `no MIDI port matched [...]; routing midi:
destinations to the built-in synth` to stderr and falls back to
the synth for those events.

## `neume genres list`

Print all genre names.

## `neume genres show NAME`

Print one genre as JSON.

## `neume genres compose NAMES...`

Pushout-compose, left-to-right.

- `-n`, `--name NAME`: result name. Default `"<a> + <b> + ..."`.
- `-p`, `--policy POLICY`: `take_left`, `take_right` (default),
  `mean_numeric`, `min_numeric`, `max_numeric`, `error`.

## `neume recipes -a AXIS list`

Axes: `pitch`, `rhythm`, `form`, `motif`, `interaction`, `timbre`,
`space`, `control`, `groove`, `groove-templates`.

## `neume recipes -a AXIS show NAME`

Print one recipe as JSON.

## Exit codes

| | |
|---|---|
| `0` | success |
| `2` | I/O |
| `3` | input JSON parse |
| `4` | MIDI / MusicXML writer |
| `5` | `.neu` parse |
| `6` | unknown genre or recipe |
| `7` | `genres compose` argument or composition error |

`neume play` errors are mapped to exit code `2` (I/O), since cpal /
midir failures present as I/O.
