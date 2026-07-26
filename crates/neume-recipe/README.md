# neume-recipe

`neume-recipe` resolves named recipe metadata into checked bundles of
executable musical instances.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate when genre or tradition metadata must select concrete pitch,
rhythm, groove, form, timbre, or interaction implementations.

## Highlights

- Bundle construction from per-axis recipe names.
- Checked projection-section and merge-preservation equations.
- State-based recipe lenses with complement-preserving `get` and `put`.
- Exhaustive finite GetPut, PutGet, and PutPut evidence.
- Checked bridge identity, composition, and partial-domain diagnostics.
- Explicit errors for absent or incompatible recipe components.

## Use

Most users reach recipes through `.neu` theory declarations or the CLI:

```sh
cargo run -p neume-cli -- recipes --axis pitch list
cargo test -p neume-recipe
```

## Boundaries

Recipe resolution connects metadata to implementations. A recipe lens checks
only its declared finite carriers, and an unequal inverse fiber may make
specific puts undefined. Structural package contracts, morphism-level
realization lifts, and genre composition retain their own abstractions.

## Documentation

See [Recipe registries](../../book/src/reference/recipes.md) and
[Recipe sections and realization lifts](../../book/src/explanation/recipe-section-merge.md).
