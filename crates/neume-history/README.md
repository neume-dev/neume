# neume-history

`neume-history` presents Panproto schema version control in composition-focused
terms.

> **Status:** Neume is prerelease. Public APIs and repository formats may
> change without compatibility layers.

## Purpose

Use this crate to commit denoted compositions, create branches, compute
structural diffs, merge schemas, and trace individual schema elements.

## Highlights

- Composition revisions and branch management.
- Three-way schema merge with explicit conflicts.
- Blame, bisect, merge-base, ancestry, and schema-at queries.
- Olog projection across one revision or a revision union.

## Use

The CLI exposes the complete history surface:

```sh
cargo run -p neume-cli -- history --help
cargo test -p neume-history
```

## Boundaries

The crate delegates repository semantics to `panproto-vcs` and adds Neume
vocabulary. It does not maintain a parallel text-only history model.

## Documentation

See [Composition history](../../book/src/how-to/composition-history.md) and
[History semantics](../../book/src/explanation/semantics/10-history.md).
