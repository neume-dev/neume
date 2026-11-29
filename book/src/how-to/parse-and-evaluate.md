# Parse and evaluate a `.neu` file

Parsing answers whether Neume can read the file. Scheduling answers what
it will play. We'll do both with the `hello.neu` you wrote in
[Your first sound](../tutorials/01-first-sound.md), then look inside the
results.

## Check the source and schedule

```console
neume parse hello.neu
```

The summary tells you which declarations and metadata Neume found. A
parse or schedule error reports a diagnostic and returns a nonzero exit
code. If you just want the parsed syntax tree, use
`neume parse hello.neu --json`. That form stops after parsing.

## Inspect the schedule

```console
neume-tui hello.neu
```

Press `:`, type `schedule`, and press Enter. You'll see the resolved
`Pattern<MidiEvent>` for each voice. After applying a transform, check
this view to see which onsets and notes the new expression produced.

## Inspect the denoted schema

Run `:denote` in the same buffer to see the program's Panproto schema.
Vertices identify structural elements and edges record their
relationships. The schema hands that structure to systems like history
and translation. [Architecture](../explanation/architecture.md)

## Round-trip the source through the canonical unparser

```console
neume unparse hello.neu
```

You'll get canonical source on standard output. The compiler reads the
same declarations from it. To write the ergonomic formatting back to
your file, use `neume fmt hello.neu --write`.

## Programmatic API

The same stages are available from Rust. Here we parse a source string
and inspect the corresponding schedule.

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:parse_and_evaluate}}
```

## See also

- [CLI reference](../reference/cli.md) for command arguments and exit codes.
- [TUI reference](../reference/tui.md) for schedule, schema, and other
  inspections from the command bar.
- [Python reference](../reference/python.md) for parsing and scheduling
  in Python.
