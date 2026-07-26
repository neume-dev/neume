# neume-ornament

`neume-ornament` realizes abstract event decorations as tuning-aware gestures.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate to map named articulations and ornaments into discrete
sub-notes, target-independent continuous pitch curves, or mixed gestures.

## Highlights

- `OrnamentRegistry` with explicit gesture implementations.
- Built-in ornaments with validated parameters.
- Tuning-aware discrete and continuous intent without output-specific bend
  ranges or channels.
- Composition over Neume's event-decoration monoid.

## Use

Registries can be extended without changing `neume-core`:

```sh
cargo test -p neume-ornament
```

## Boundaries

Core stores ornament references and output carriers; this crate supplies
realization behavior. Tradition-specific ornament meaning belongs in packages.

## Documentation

See [continuous pitch gestures](../../book/src/reference/pitch-gestures.md),
the [structural-system reference](../../book/src/reference/structural-system.md),
and the [crate map](../../book/src/reference/crate-map.md).
