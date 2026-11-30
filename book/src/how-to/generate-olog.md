# Generate an olog of a registry

An *olog* gives names to concepts and to the relationships between
them. For instance, it lets us ask how an album is related to a
title. We'll start with the registry because we can ask that question
without opening a score.

## Workspace olog

```console
neume olog path --from album --to album.title
neume olog dot --root album > album.dot
dot -Tsvg album.dot -o album.svg
```

The first command lists the path. In the drawing, follow the edge
from the album to its title. Drop `--root album` to write the
workspace graph. Use `neume olog concepts` to list the names you can
look up and `neume transforms list` to inspect registered transforms.

```console
neume olog concepts --architecture
neume olog architecture-path realization-to-provenance
neume olog architecture-path registry-to-package
```

These give names and paths in the structural architecture. To ask
which source entity produced a particular part of a realization,
supply the result and its entity ID.

```console
neume olog query realizes --result realization.json --source entity1:SOURCE_ID
neume olog query introduced-by --result realization.json --entity entity1:CONCRETE_ID
neume olog query competing-analyses tonal-overlay.json set-overlay.json
neume olog query doubling --request request.json --result realization.json --source entity1:SOURCE_ID
neume olog query package --result realization.json --operation neume.tonal.keyboard.realize
```

The IDs come from the JSON artifacts. Two notes can coincide in
pitch and onset while having different source entities.
[Inspect a realization](use-structural-packages.md#inspect-why-the-result-exists)

## Query from the TUI

In the composition-mode command bar, enter `:olog concepts` or
`:olog path realization-to-provenance`. For a result query, give
the paths and identifiers in order, e.g.
`:olog realizes realization.json entity1:SOURCE_ID`. Press Esc to
close the result. [TUI command reference](../reference/tui.md)

## Program olog (via history)

```console
neume history olog --dir .neume-history/ --rev REV --format dot > prog.dot
```

Use `--rev` when you want an earlier score. Omit it for HEAD, or
pass `--union` to see concepts across revisions.
[Composition history](composition-history.md#olog-at-a-revision)

## Programmatic API

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:program_olog}}
```

## Useful queries

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:query_olog}}
```

[Olog commands](../reference/cli.md) ·
[How the projection works](../explanation/olog-projection.md)
