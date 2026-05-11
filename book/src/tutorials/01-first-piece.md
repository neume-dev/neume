## First piece

This tutorial walks through the end-to-end loop neume gives you today: write a tiny `.neu` source, parse it with the CLI, then export an event-shaped JSON pattern to a Standard MIDI File you can drop into any DAW.

### What you need

- A working Rust toolchain (`cargo --version` ≥ 1.85).
- This repo cloned locally.
- A DAW or MIDI file viewer for the final step (any will do; the file is plain SMF).

### 1. Build the CLI

From the workspace root:

```bash
cargo install --path crates/neume-cli
```

This builds the `neume` binary and places it on your `$PATH`. Verify with:

```bash
neume --help
```

You should see the subcommand list: `parse`, `unparse`, `export`, `genres`, `recipes`.

### 2. Read a sample piece

A small example ships in `examples/dsl/hello.neu`:

```text
@bpm 120
@key C
import 'genres/techno'
voice kick on drums = "bd ~ bd ~"
voice hat  on drums = "hh*8" |> humanize
section 'A' bars 0..16 voices [kick, hat]
```

Five statements: a tempo directive, a key directive, a module import, two voice declarations carrying mini-notation literals, and one section binding.

### 3. Parse it

```bash
neume parse examples/dsl/hello.neu
```

If the source is well-formed the CLI prints a one-line summary:

```text
examples/dsl/hello.neu: parsed 145 byte(s); 6 statement(s)
```

For the full walked AST as JSON, pass `--json`:

```bash
neume parse examples/dsl/hello.neu --json | head -30
```

You'll see each statement as a tagged JSON object (`"stmt": "voice"`, `"stmt": "section"`, `"stmt": "import"`, ...) with every expression form carrying its own `"form"` tag (`"form": "pipe"`, `"form": "mini"`, `"form": "ident"`).

### 4. Unparse it (round-trip check)

```bash
neume unparse examples/dsl/hello.neu
```

This walks the source through the AST and emits canonical `.neu` text. Compare against the original to confirm round-trip fidelity.

### 5. Export an event stream to MIDI

The DSL parser produces an AST today; the schedule-and-emit pipeline that materialises voices into MIDI events is still landing. You can already exercise the file-format writer half of the loop on a hand-rolled JSON pattern. Save the following as `kick.json`:

```json
{
  "events": [
    {"start_tick": 0,    "duration_ticks": 240, "pitch": 36, "velocity": 100, "channel": 0},
    {"start_tick": 960,  "duration_ticks": 240, "pitch": 36, "velocity": 100, "channel": 0},
    {"start_tick": 1920, "duration_ticks": 240, "pitch": 36, "velocity": 100, "channel": 0},
    {"start_tick": 2880, "duration_ticks": 240, "pitch": 36, "velocity": 100, "channel": 0}
  ],
  "name": "kick"
}
```

Then:

```bash
neume export --input kick.json --output kick.mid --format midi --bpm 120 --ppq 480
```

Open `kick.mid` in your DAW. You should hear four kicks on beats one through four of the first bar.

The same `neume export` subcommand can emit LilyPond, MusicXML 4.0, or Reaper project files; pass `--format lilypond`, `--format musicxml`, or `--format rpp`.

### 6. Explore the recipe registries

The CLI also surfaces the data registries that drive composition:

```bash
neume genres list
neume genres show western_12tet
neume recipes -a pitch list
neume recipes -a groove show vinyl_drift
neume genres compose ambient techno
```

`neume genres list` prints every named genre; `show <name>` pretty-prints one as JSON; `compose g1 g2 ...` runs the colimit-pushout operator and emits the resulting genre.

### Where to next

- The [denotational semantics](../explanation/semantics/00-overview.md) chapter explains *what every `.neu` construct means*. Read it once before writing non-trivial pieces; the meaning of `voice`, `lens`, `improv`, `zoom`, and `at` all live there.
- The [module system](../explanation/module-system.md) page explains how tradition vocabulary is brought in via `import`.
- The [device taxonomy](../explanation/devices.md) page explains how `bus`, `device`, `surface`, and `mapping` cohere.
