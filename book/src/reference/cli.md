# CLI

The `neume` binary is a `clap`-derived subcommand tree. Every subcommand accepts `--help` for its argument list. The authoritative source is [`crates/neume-cli/src/lib.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-cli/src/lib.rs); this page enumerates each subcommand with its role.

The invocation pattern in development is `cargo run --release -p neume-cli -- <SUBCOMMAND> ...`. Installed builds reduce this to `neume <SUBCOMMAND> ...`.

## Top-level subcommands

| Subcommand | Role |
| --- | --- |
| `parse` | Parse a `.neu` file and report whether the source is well-formed. |
| `unparse` | Parse a `.neu` file and emit canonical source (round-trip test). |
| `export` | Render a `.neu` file or JSON-shaped pattern to MIDI / Lilypond / MusicXML / Reaper RPP. |
| `convert` | Translate source between music DSLs (neume / lilypond / abc / supercollider / csound / tidal-mini / tidal). |
| `play` | Play a `.neu` file through the built-in synth and audio output (or render to WAV). |
| `meter` | Offline LUFS / true-peak analysis of a WAV, per-track analysis of a `.neu` file, or realtime meters streamed to stderr. |
| `meta` | Print the program's tempo automation map. |
| `genres` | List or print named genres from the registry. |
| `recipes` | List or print per-axis named recipes (pitch / rhythm / groove / ...). |
| `tunings` | List/show soundable tuning tables or import a Scala `.scl` file. |
| `lenses` | Enumerate the panproto-lens-backed lens registry. |
| `history` | Inspect and edit a panproto-vcs-backed composition history: `log`, `concepts`, `diff`, `blame`, `blame-bar`, `branch`, `merge`, `bisect`, `merge-base`, `is-ancestor`, `olog`. |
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

Parses the file, walks it to the AST, runs the schedule pass, and prints a one-screen declaration summary. A parse failure exits 5; a schedule failure prints its diagnostic and exits 8. Both write the structural counts to stdout and the diagnostic to stderr. Useful for syntax / sanity checks in an editor's lint pipeline.

### `neume play FILE [OPTIONS]`

Loads the file, builds a live runtime, opens the default audio output via cpal, and pumps audio. Supports `--bpm`, `--no-synth`, `--render-to PATH`, `--render-seconds N`, `--list-devices`, `--scene NAME`, `--loop`, `--no-loop`, `--click`, `--no-click`, `--count-in N`. Audition mode (Arrangement / Session / Audition) is auto-detected from the file.

The `--render-to` flag writes a 16-bit stereo 48 kHz WAV instead of opening a device. Combined with `--render-seconds`, this is the offline-render path used by `meter --analyze` internally.

### `neume export -i FILE -o PATH -f FORMAT [--track-name NAME]`

Format is one of `midi`, `lilypond`, `musicxml`, `rpp`. Each invocation exports exactly one voice. For a multi-voice `.neu` input, `--track-name` selects which voice to export; without it, a single-voice file auto-selects its lone voice while a multi-voice file fails with an ambiguous-voice error that lists the available voices.

Inputs can also be JSON-shaped `Pattern<MidiEvent>` on stdin (`-i -`); the format selector switches to JSON automatically.

### `neume convert --from LANG --to LANG [FILE|-]`

Translates source between music DSLs through the `neume_foreign` hub (`parse_view -> ProgramView -> emit_view`). `LANG` is one of `neume`, `lilypond`, `abc`, `supercollider`, `csound`, `tidal-mini`, `tidal`. The input defaults to stdin (`-`); `--output PATH` writes to a file instead of stdout. A source that fails to parse in `--from`, or a hub program that fails to emit in `--to`, exits non-zero with a diagnostic naming both languages.

```
neume convert --from lilypond --to abc score.ly
```

### `neume meter`

Three mutually-exclusive modes:

| Flag | What it does |
| --- | --- |
| `--master <WAV>` | Read a stereo WAV, print integrated LUFS, true-peak, EBU R128 / streaming / ATSC / podcast delivery summary. |
| `--analyze <NEU>` | Render the `.neu` file offline, print per-voice and per-bus LUFS / short-term / true-peak. |
| `--realtime` | Live session, one meter line per 100 ms to stderr. |

### `neume tunings`

`neume tunings list` prints the built-in tuning registry. `neume tunings show NAME`
prints one `TuningTable` as JSON. `neume tunings import SCALE.scl [--name NAME]`
parses Scala cents and ratio entries, inserts the implicit unison, and prints
the resulting table as JSON.

### `neume history <SUBACTION>`

The panproto-vcs facade. Sub-actions:

| Sub-action | What it does |
| --- | --- |
| `log --dir <DIR>` | Print every revision reachable from HEAD in reverse-chronological order. |
| `concepts --dir <DIR> [--rev REV]` | Print the olog concepts at the given revision (default HEAD). |
| `diff --dir <DIR> --from REV1 --to REV2` | Print structural diff between two revisions. |
| `blame --dir <DIR> --vertex VID [--rev REV]` | Walk the commit DAG and print attribution for a schema element. |
| `blame-bar --dir <DIR> --bar N` | Print the revision that introduced the section covering bar N. |
| `branch --dir <DIR> --name NAME --at REV` | Create a branch at a revision. |
| `merge --dir <DIR> --branch NAME [--author AUTHOR]` | Merge a branch into the current branch. |
| `bisect --dir <DIR> --good REV --bad REV --vertex VID` | Find the first revision that contains a schema vertex. |
| `merge-base --dir <DIR> --a REV1 --b REV2` | Print the lowest common ancestor of two revisions. |
| `is-ancestor --dir <DIR> --ancestor REV1 --descendant REV2` | Exit 0 if first is an ancestor of second, else exit 1. |
| `olog --dir <DIR> [--rev REV] [--union] [--format concepts\|dot]` | Emit the olog at a revision (or the union of all revisions). |

Revisions are 64-character hex object ids.

### `neume olog <SUBACTION>`

Per-instance olog of the workspace registry (not the history):

| Sub-action | What it does |
| --- | --- |
| `dot [--theories] [--root ROOT]` | Emit Graphviz DOT for the workspace olog. `--theories` adds theory projections; `--root ROOT` restricts output to the sub-olog reachable from concept `ROOT`. |
| `concepts [--theories]` | List concept names, lexicographically sorted. `--theories` adds theory projections. |
| `path [--theories] --from FROM --to TO` | Shortest directed path between two concepts, one concept id per line (empty output if no path). `--theories` adds theory projections. |

The lens registry is a separate top-level command, `neume lenses list`, not an `olog` sub-action.

### `neume save-project FILE --out PROJECT.json`

Loads `FILE.neu`, runs a fresh session, captures the runtime state (bus levels, plugin params, scene assignments, mixer settings), writes it to `PROJECT.json`. The `--out` flag is long-only (there is no `-o` short form); it defaults to `<source>.neume-project` next to the source file. The file is a serde-JSON `Project`.

### `neume load-project PROJECT.json`

Reads `PROJECT.json`, locates the `.neu` source it references, warns on stderr if the recorded source SHA does not match the file on disk and continues, boots a runtime, and applies the project's overrides. Useful for restoring a live-set state.

### `neume diff-project FROM.json TO.json`

Prints a structural diff: which bus levels changed, which plugin params, which mixer settings. Output is human-readable; for machine consumption read the two project files directly.

## Exit codes

The mapping from `CliError` to exit status is `exit_code_for` in [`crates/neume-cli/src/main.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-cli/src/main.rs); that function is the source of truth, and this table mirrors it so the two cannot drift.

| Code | `CliError` variant(s) | Meaning |
| --- | --- | --- |
| 0 | (none) | Success |
| 1 | `SilentExit(1)` | A shell predicate reported false (for example `history is-ancestor` on a non-ancestor pair); nothing is printed |
| 2 | `Io` | File read/write error (file not found, permission denied, EOF during read, ...) |
| 3 | `Json` | Input pattern JSON parse error |
| 4 | `Midi`, `MusicXml` | MIDI or MusicXML export write error |
| 5 | `ParseFailure` | The `.neu` source did not parse |
| 6 | `UnknownGenre`, `UnknownRecipe`, `UnknownVoice` | A named genre, recipe, or voice was not found |
| 7 | `ComposeRequiresNames`, `Compose` | Genre composition failed (or was called with no names) |
| 8 | `Schedule`, `NoVoices`, `AmbiguousVoice` | Schedule pass failed, no voices declared, or an ambiguous voice selection |
| 9 | `FromProgram` | Building a live session from the program failed |
| 10 | `Output` | Foreign-DSL output write error (Lilypond emission) |
| 11 | `ImportResolution` | An `import` could not be resolved (missing module file, unparsable module, or a circular import chain) |
| 12 | `Usage` | Invalid flag combination or argument value |
| 13 | `Runtime` | Live or offline runtime error |
| 14 | `Plugin` | Plugin host or bundle load error |

Exit code `1` is produced only by `SilentExit(1)`, the false result of a shell predicate. clap's own argument-parsing failures (unknown flag, conflicting flags, missing required argument) exit with clap's conventional code `2` before any handler runs.

## See also

- [Reference: TUI](./tui.md) for the `neume-tui` binary.
- [How-to: install and set up](../how-to/install.md) for installation.
- [Reference: file formats](./file-formats.md) for what each `export` format writes.
- [Reference: project file](./project-format.md) for the `.neume-project` schema.
