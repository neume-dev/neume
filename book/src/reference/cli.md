# CLI

## `neume parse FILE.neu`

Parse and report.

- `--json`: emit walked AST as JSON.

Default output: `PATH: parsed N byte(s); M statement(s)`.

## `neume unparse FILE.neu`

Parse, then print canonical source.

## `neume export -i IN -o OUT -f FORMAT`

| Flag | Default | Notes |
|---|---|---|
| `-i`, `--input` | required | path or `-` for stdin |
| `-o`, `--output` | required | path |
| `-f`, `--format` | required | `midi`, `lilypond`, `musicxml`, `rpp` |
| `--bpm` | `120.0` | used by `midi`, `rpp` |
| `--ppq` | `480` | used by `midi`, `musicxml`, `rpp` |
| `--track-name` | empty | overrides `pattern.name` |

## `neume genres list`

Print all genre names.

## `neume genres show NAME`

Print one genre as JSON.

## `neume genres compose NAMES...`

Pushout-compose, left-to-right.

- `-n`, `--name NAME`: result name. Default `"<a> + <b> + ..."`.
- `-p`, `--policy POLICY`: `take_left`, `take_right` (default), `mean_numeric`, `min_numeric`, `max_numeric`, `error`.

## `neume recipes -a AXIS list`

Axes: `pitch`, `rhythm`, `form`, `motif`, `interaction`, `timbre`, `space`, `control`, `groove`, `groove-templates`.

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
