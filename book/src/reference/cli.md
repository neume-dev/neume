# CLI

The `neume` binary is a `clap`-derived subcommand tree. Every subcommand accepts `--help` for its argument list. The authoritative source is [`crates/neume-cli/src/lib.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-cli/src/lib.rs); this page enumerates each subcommand with its role.

The invocation pattern in development is `cargo run --release -p neume-cli -- <SUBCOMMAND> ...`. Installed builds reduce this to `neume <SUBCOMMAND> ...`.

## Top-level subcommands

| Subcommand | Role |
| --- | --- |
| `parse` | Parse a `.neu` file and report whether the source is well-formed. |
| `unparse` | Parse a `.neu` file and emit canonical source (round-trip test). |
| `export` | Render a `.neu` file or JSON-shaped pattern to MIDI / Lilypond / MusicXML / Reaper RPP. |
| `play` | Play a `.neu` file through the built-in synth and audio output (or render to WAV). |
| `meter` | Offline LUFS / true-peak analysis of a WAV, per-track analysis of a `.neu` file, or realtime meters streamed to stderr. |
| `meta` | Print the program's tempo automation map. |
| `genres` | List or print named genres from the registry. |
| `recipes` | List or print per-axis named recipes (pitch / rhythm / groove / ...). |
| `lenses` | Enumerate the panproto-lens-backed lens registry. |
| `history` | Inspect a panproto-vcs-backed composition history: `log`, `concepts`, `diff`, `blame`, `merge-base`, `is-ancestor`, `olog`. |
| `olog` | Inspect the workspace olog (categorical knowledge graph of schemas / theories / lenses): emit DOT or list concept names. |
| `midi` | MIDI port helpers (`list-inputs`, `list-outputs`). |
| `plugin-list` | List plugin classes inside a VST3 bundle or CLAP entry. |
| `plugin-params` | List parameters exposed by a plugin class. |
| `gui` | Open the native plugin GUI for one track of a `.neu` session. |
| `save-project` | Capture the default project state for a `.neu` file and write a `.neume-project` JSON snapshot. |
| `load-project` | Read a `.neume-project`, locate its `.neu` source, apply the snapshot's overrides through a fresh runtime. |
| `diff-project` | Print a human-readable diff between two `.neume-project` files. |

## Common subcommand surfaces

### `neume parse FILE`

Parses the file, walks it to the AST, runs the schedule pass, and prints a one-screen declaration summary. Returns non-zero on parse / schedule failure. Useful for syntax / sanity checks in an editor's lint pipeline.

### `neume play FILE [OPTIONS]`

Loads the file, builds a live runtime, opens the default audio output via cpal, and pumps audio. Supports `--bpm`, `--no-synth`, `--render-to PATH`, `--render-seconds N`, `--list-devices`, `--scene NAME`, `--loop`, `--no-loop`, `--click`, `--no-click`, `--count-in N`. Audition mode (Arrangement / Session / Audition) is auto-detected from the file.

The `--render-to` flag writes a 16-bit stereo 48 kHz WAV instead of opening a device. Combined with `--render-seconds`, this is the offline-render path used by `meter --analyze` internally.

### `neume export -i FILE -o PATH -f FORMAT [--track-name NAME]`

Format is one of `midi`, `lilypond`, `musicxml`, `rpp`. For multi-voice `.neu` inputs, `--track-name` selects a single voice to export; without it the exporter writes every voice (one staff or part or track per voice).

Inputs can also be JSON-shaped `Pattern<MidiEvent>` on stdin (`-i -`); the format selector switches to JSON automatically.

### `neume meter`

Three mutually-exclusive modes:

| Flag | What it does |
| --- | --- |
| `--master <WAV>` | Read a stereo WAV, print integrated LUFS, true-peak, EBU R128 / streaming / ATSC / podcast delivery summary. |
| `--analyze <NEU>` | Render the `.neu` file offline, print per-voice and per-bus LUFS / short-term / true-peak. |
| `--realtime` | Live session, one meter line per 100 ms to stderr. |

### `neume history <SUBACTION>`

The panproto-vcs facade. Sub-actions:

| Sub-action | What it does |
| --- | --- |
| `log --dir <DIR>` | Print every revision reachable from HEAD in reverse-chronological order. |
| `concepts --dir <DIR> [--rev REV]` | Print the olog concepts at the given revision (default HEAD). |
| `diff --dir <DIR> --from REV1 --to REV2` | Print structural diff between two revisions. |
| `blame --dir <DIR> --vertex VID [--rev REV]` | Walk the commit DAG and print attribution for a schema element. |
| `merge-base --dir <DIR> --a REV1 --b REV2` | Print the lowest common ancestor of two revisions. |
| `is-ancestor --dir <DIR> --ancestor REV1 --descendant REV2` | Exit 0 if first is an ancestor of second, else exit 1. |
| `olog --dir <DIR> [--rev REV] [--union] [--format concepts\|dot]` | Emit the olog at a revision (or the union of all revisions). |

Revisions are 64-character hex object ids.

### `neume olog <SUBACTION>`

Per-instance olog of the workspace registry (not the history):

| Sub-action | What it does |
| --- | --- |
| `dot` | Emit Graphviz DOT for the workspace olog. |
| `concepts` | List concept names, lexicographically sorted. |
| `slice ROOT` | Olog rooted at concept name `ROOT`. |
| `path FROM TO` | Shortest directed path between two concepts. |
| `lenses list` | List lenses registered in the lens registry. |

### `neume save-project FILE -o PROJECT.json`

Loads `FILE.neu`, runs a fresh session, captures the runtime state (bus levels, plugin params, scene assignments, mixer settings), writes it to `PROJECT.json`. The file is a serde-JSON `Project`.

### `neume load-project PROJECT.json`

Reads `PROJECT.json`, locates the `.neu` source it references (or fails fast if the SHA does not match), boots a runtime, applies the project's overrides. Useful for restoring a live-set state.

### `neume diff-project FROM.json TO.json`

Prints a structural diff: which bus levels changed, which plugin params, which mixer settings. Output is human-readable; for machine consumption read the two project files directly.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | I/O error (file not found, permission denied, EOF during read, ...) |
| 2 | Parse / schedule failure (the `.neu` source is malformed) |
| 3 | Plugin host error |
| 4 | Audio device error |
| 5 | Project apply diagnostic (sha mismatch, version drift) |
| Other | See `CliError` in [`crates/neume-cli/src/lib.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-cli/src/lib.rs) |

## See also

- [Reference: TUI](./tui.md) for the `neume-tui` binary.
- [How-to: install and set up](../how-to/install.md) for installation.
- [Reference: file formats](./file-formats.md) for what each `export` format writes.
- [Reference: project file](./project-format.md) for the `.neume-project` schema.
