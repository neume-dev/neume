# Parse and evaluate a `.neu` file

Say you've added a transform and the piece has stopped playing. There are
two things to check. The *parser* reads the declarations in the file.
The *scheduler* works out which events those declarations produce.
`neume parse` runs both unless you ask for JSON.

## Check the source and schedule

Start with the file you're editing. I'll use `hello.neu` from the first
tutorial so we know what a successful run looks like.
[Your first sound](../tutorials/01-first-sound.md)

```console
neume parse hello.neu
```

Look for the kick voice in the summary. On failure, read the first
diagnostic and its source span. For instance, a misspelled transform
can make a valid syntax tree, then fail when the scheduler looks up the
name. To see the tree on its own, run `neume parse hello.neu --json`.

## Inspect the schedule

```console
neume-tui hello.neu
```

Enter `:schedule` to see the resolved `Pattern<MidiEvent>` for each
voice. If you've moved an offbeat with `swing`, compare the onset of
that event before and after the edit here.
[TUI commands](../reference/tui.md)

## Inspect the denoted schema

Enter `:denote` in the same buffer. This gives you a Panproto schema
of the piece. A voice and its bus are vertices, and the routing
relation between them is an edge. History and translation use this
structural view. [Architecture](../explanation/architecture.md)

## Round-trip the source through the canonical unparser

```console
neume unparse hello.neu
```

This prints the canonical spelling of the parsed declarations to standard
output. If you want to format the file you're editing, use
`neume fmt hello.neu --write`.

## Programmatic API

From Rust you can run parsing and scheduling separately and examine the
pattern returned by the scheduler.

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:parse_and_evaluate}}
```

[CLI reference](../reference/cli.md) · [Python reference](../reference/python.md)
