# First piece

End-to-end: write a `.neu` source, parse it, then export a JSON pattern to a Standard MIDI File.

## Prerequisites

- Rust toolchain, `cargo --version` >= 1.85.
- This repo, cloned.
- A DAW or MIDI viewer for the final step.

## 1. Install the CLI

```bash
cargo install --path crates/neume-cli
neume --help
```

Subcommands: `parse`, `unparse`, `export`, `genres`, `recipes`.

## 2. The example

`examples/dsl/hello.neu`:

```text
@bpm 120
@key C
import 'genres/techno'
voice kick on drums = "bd ~ bd ~"
voice hat  on drums = "hh*8" |> humanize
section 'A' bars 0..16 voices [kick, hat]
```

Five statement kinds: tempo, key, import, two voice declarations, one section binding.

## 3. Parse

```bash
neume parse examples/dsl/hello.neu
```

Output:

```text
examples/dsl/hello.neu: parsed 145 byte(s); 6 statement(s)
```

Full AST:

```bash
neume parse examples/dsl/hello.neu --json | head -30
```

Each statement is tagged (`"stmt": "voice"`, `"stmt": "section"`, ...); expressions carry their own `"form"` tag.

## 4. Round-trip

```bash
neume unparse examples/dsl/hello.neu
```

Walks the source through the AST and emits canonical `.neu` text.

## 5. Export to MIDI

The DSL parser produces an AST; the schedule-and-emit pipeline that materialises voices to MIDI is still landing. The file-format writer half works today on a hand-rolled JSON pattern. Save as `kick.json`:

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

```bash
neume export -i kick.json -o kick.mid -f midi --bpm 120 --ppq 480
```

Open `kick.mid`. Four kicks on beats one through four. `-f lilypond`, `-f musicxml`, or `-f rpp` switch the writer.

## 6. Explore the registries

```bash
neume genres list
neume genres show western_12tet
neume recipes -a pitch list
neume recipes -a groove show vinyl_drift
neume genres compose ambient techno
```

## See also

- [Denotational semantics](../explanation/semantics/00-overview.md): what every `.neu` construct means.
- [Module system](../explanation/module-system.md): how `import` brings in tradition vocabulary.
- [Device taxonomy](../explanation/devices.md): how `bus`, `device`, `surface`, and `mapping` cohere.
