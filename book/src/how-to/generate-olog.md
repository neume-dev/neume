# Generate an olog of a registry

An olog is a categorical knowledge graph: concepts (vertices) and labelled relations (edges). Two ologs live in the workspace: the *workspace olog* (concepts derived from the registered theories, lenses, recipes, genres) and the *program olog* (concepts derived from a specific `.neu` file's schema).

## Workspace olog

```text
neume olog dot > workspace.dot
dot -Tsvg workspace.dot -o workspace.svg
```

The DOT output renders to SVG / PNG / PDF through Graphviz.

```text
neume olog concepts          # list every concept name (lexically sorted)
neume olog slice voice_kick  # the olog rooted at "voice kick"
neume olog path voice_kick send_room  # shortest path between two concepts
neume olog lenses list       # list every lens in the registry
```

## Program olog (via history)

The history subcommand exposes per-revision ologs:

```text
neume history olog --dir .neume-history/ --rev REV --format dot > prog.dot
```

Without `--rev`, defaults to HEAD. With `--union`, the union of every revision's olog (concepts that ever existed in the history).

## Programmatic API

```rust
use neume_olog::{Olog, to_dot};
use neume_dsl::denote;

let src    = std::fs::read_to_string("FILE.neu")?;
let prog   = neume_dsl::parse(&src)?;
let schema = denote(&prog)?;
let olog   = Olog::from_schema(&schema)?;

println!("{}", to_dot(&olog));
```

## Useful queries

```rust
// Which concepts are reachable from `voice kick`?
let slice = olog.rooted_at("voice_kick");

// Is there a path from `voice kick` to `send room`?
let reachable = olog.has_directed_path("voice_kick", "send_room");

// What is the shortest such path?
let path = olog.shortest_directed_path("voice_kick", "send_room");
```

## See also

- [Reference: CLI (`olog`)](../reference/cli.md)
- [Explanation: olog projection](../explanation/olog-projection.md)
- Implementation: [`crates/neume-olog/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-olog).
