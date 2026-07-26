# neume-genres

`neume-genres` contains named genre and tradition recipe data for Neume.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to select and compose reusable feature choices, groove cells,
punctuations, role schemes, and rule-set names.

## Highlights

- Registry-backed genre records over nine independent feature axes.
- Default-mediated merge with explicit conflict policies.
- Named groove, bass, position, punctuation, role-scheme, and constraint data.
- Deterministic lookup and composition.

## Use

Browse the live registry through the CLI:

```sh
cargo run -p neume-cli -- genres list
cargo run -p neume-cli -- genres show microhouse
cargo test -p neume-genres
```

## Boundaries

Genres are composable data, not class hierarchies or universal theories.
Tradition-specific structural objects and realizers belong to packages.

## Documentation

See the [genre reference](../../book/src/reference/genres.md) and
[Genre merge algebra](../../book/src/explanation/genre-merge.md).
