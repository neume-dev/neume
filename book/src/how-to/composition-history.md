# Diff and merge composition history

The `neume history` subcommand inspects a panproto-vcs-backed history of revisions for a composition.

## Initialise history

A history directory is created automatically the first time the TUI saves a file with history enabled. Programmatically:

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:composition_history}}
```

## Inspect revisions

```text
neume history log    --dir .neume-history/
```

Prints every revision reachable from HEAD in reverse-chronological order, with object id, author, timestamp, parent ids.

## Show the schema at a revision

```text
neume history concepts --dir .neume-history/ --rev REV
```

Prints the concept list (vertex names) of the schema at that revision. Useful for "did this revision have the `pad_air` voice?" questions.

## Diff two revisions

```text
neume history diff --dir .neume-history/ --from REV1 --to REV2
```

Prints a structural diff: added vertices, removed vertices, renamed vertices, added / removed edges, changed constraints.

A rename of a single voice is one diff entry, not dozens of touched lines.

## Blame

```text
neume history blame --dir .neume-history/ --vertex VID [--rev REV]
```

Walks the commit DAG backwards from `REV` (or HEAD) and reports every revision that touched the named vertex. Vertex ids are stable across renames, so the chain follows a voice through name changes.

For a bar-ranged section:

```text
neume history blame-bar --dir .neume-history/ --bar 16
```

This prints the revision that introduced the statement covering bar 16.

## Merge base

```text
neume history merge-base --dir .neume-history/ --a REV1 --b REV2
```

Prints the lowest common ancestor of two revisions. Empty output means the histories are disjoint.

## Is-ancestor

```text
neume history is-ancestor --dir .neume-history/ --ancestor REV1 --descendant REV2
```

Exit 0 if `REV1` is an ancestor of `REV2`, exit 1 otherwise. Shell-pipeline-friendly.

## Olog at a revision

```text
neume history olog --dir .neume-history/ --rev REV --format dot > olog.dot
dot -Tpng olog.dot -o olog.png
```

Renders the olog of the schema at the revision as Graphviz DOT, then to PNG.

Union across every revision:

```text
neume history olog --dir .neume-history/ --union --format concepts
```

## Branch and three-way merge

```text
neume history branch --dir .neume-history/ --name alternate --at REV
neume history merge --dir .neume-history/ --branch alternate --author arranger
```

The implementation lives in [`crates/neume-history/src/lib.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-history/src/lib.rs).

The merge takes two branch tips and their common merge base, performs
Panproto's three-way schema merge, and surfaces conflicts in the returned
`MergeOutcome`. Neume does not currently claim a categorical pushout
universal property for this operation.

## Bisect a structural regression

```text
neume history bisect --dir .neume-history/ --good GOOD --bad BAD --vertex stmt.4
```

This prints the first revision on the path where `stmt.4` exists.

## See also

- [Reference: CLI (`history`)](../reference/cli.md)
- [Explanation: composition history and merge](../explanation/composition-history.md)
- [Explanation: semantics: history](../explanation/semantics/10-history.md)
