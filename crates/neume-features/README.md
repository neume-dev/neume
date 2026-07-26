# neume-features

`neume-features` defines the shared feature-axis records used by Neume recipes
and genre data.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to describe independent choices along pitch, rhythm, groove,
motif, form, control, space, timbre, and interaction axes.

## Highlights

- One validated feature structure per axis.
- Shared algebraic-domain primitives for optional and composable values.
- Serialization for registry data and tooling.
- Tradition-agnostic records that packages can refine with named vocabulary.

## Use

Most users encounter these values through recipes and genres:

```sh
cargo test -p neume-features
```

## Boundaries

Feature records are descriptive coordinates, not complete musical theories.
Package contracts own higher-level objects, relations, and modeling limits.

## Documentation

See the [genre reference](../../book/src/reference/genres.md) and
[Recipe registries](../../book/src/reference/recipes.md).
