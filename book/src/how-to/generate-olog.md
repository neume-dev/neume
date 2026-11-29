# Generate an olog of a registry

An *olog* gives concepts and names the relations between them. For
example, we can read a path from an album to its title. We'll start
with the workspace olog, which describes registered concepts. A program
olog describes a saved revision of one composition.

## Workspace olog

```text
neume olog dot > workspace.dot
dot -Tsvg workspace.dot -o workspace.svg
```

The DOT output renders to SVG / PNG / PDF through Graphviz.

```text
neume olog concepts
neume olog dot --root album
neume olog path --from album --to album.title
neume transforms list
```

Select the generalized structural architecture and execute one of its named
relationships:

```text
neume olog concepts --architecture
neume olog architecture-path realization-to-provenance
neume olog architecture-path registry-to-package
```

Concrete queries consume canonical JSON carriers; they never reconstruct
structure from coincident MIDI notes or display strings:

```text
neume olog query realizes \
  --result realization.json \
  --source entity1:SOURCE_ID

neume olog query introduced-by \
  --result realization.json \
  --entity entity1:CONCRETE_ID

neume olog query competing-analyses tonal-overlay.json set-overlay.json

neume olog query doubling \
  --request request.json \
  --result realization.json \
  --source entity1:SOURCE_ID

neume olog query package \
  --result realization.json \
  --operation neume.tonal.keyboard.realize
```

## Query from the TUI

The composition-mode command bar opens the same generalized projection and
identity queries in a scrollable popup:

```text
:olog concepts
:olog path realization-to-provenance
:olog realizes realization.json entity1:SOURCE_ID
:olog introduced-by realization.json entity1:CONCRETE_ID
:olog competing-analyses tonal-overlay.json set-overlay.json
:olog doubling request.json realization.json entity1:SOURCE_ID
:olog package realization.json neume.tonal.keyboard.realize
```

Press `Esc` to close the popup. The TUI and CLI both delegate traversal to
`neume-olog`; they do not maintain separate musical-query implementations.

## Program olog (via history)

The history subcommand exposes per-revision ologs:

```text
neume history olog --dir .neume-history/ --rev REV --format dot > prog.dot
```

Without `--rev`, defaults to HEAD. With `--union`, the union of every revision's olog (concepts that ever existed in the history).

## Programmatic API

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:program_olog}}
```

## Useful queries

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:query_olog}}
```

## See also

- [Reference: CLI (`olog`)](../reference/cli.md)
- [Explanation: olog projection](../explanation/olog-projection.md)
- Implementation: [`crates/neume-olog/`](https://github.com/neume-dev/neume/tree/main/crates/neume-olog).
