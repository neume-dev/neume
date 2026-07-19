# Parse and evaluate a `.neu` file

## Quick check: does it parse?

```text
cargo run --release -p neume-cli -- parse FILE.neu
```

Output: a one-screen summary of declarations, theory annotations, and metadata. Non-zero exit on parse failure.

## Inspect the schedule

```text
cargo run --release -p neume-tui -- FILE.neu
```

Open the TUI; press `:` and type `schedule` to dump the resolved `Pattern<MidiEvent>` per voice. Useful for confirming that lens chains and combinators produced what you expect.

## Inspect the denoted schema

In the TUI: `:denote` prints the panproto Schema the denote pass emits. Each vertex and edge corresponds to one structural element of the program.

## Round-trip the source through the canonical unparser

```text
cargo run --release -p neume-cli -- unparse FILE.neu
```

Reads `FILE.neu`, walks it to an AST, prints the canonical re-emission to stdout. The output should match the input modulo whitespace; if it does not, the source uses non-canonical formatting (which is fine, but `unparse` normalises it).

## Programmatic API

In Rust:

```rust
use neume_dsl::{parse, schedule};

let src = std::fs::read_to_string("FILE.neu")?;
let prog = parse(&src)?;
let sched = schedule(&prog)?;
for (voice_name, pattern) in &sched.voices {
    println!("{voice_name}: {} events", pattern.len());
}
```

## See also

- [Reference: CLI (`parse`)](../reference/cli.md)
- [Reference: TUI (ex-commands)](../reference/tui.md)
- [Explanation: architecture](../explanation/architecture.md)
