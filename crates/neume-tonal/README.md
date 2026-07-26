# neume-tonal

`neume-tonal` is Neume's opt-in package for spelling-aware Western tonal
structure.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate for lead-sheet sonorities, Roman-numeral context, typed
progressions, tonal transforms, global keyboard voicing, and editable tonal
notation.

## Highlights

- Letter-spelled roots, qualities, extensions, omissions, and inversions.
- Contextual tonal analyses and typed progression relations.
- PLR and other package-owned transformations.
- Global voicing policies with range, spacing, motion, and anchor constraints.
- Structural-to-MIDI and notation views with provenance.

## Use

The tonal jazz and SATB tutorials show package-level workflows:

```sh
cargo test -p neume-tonal
```

## Boundaries

This is not Neume's universal harmony layer. Its 12-EDO, tertian, and
lead-sheet assumptions remain package-owned and explicit.

## Documentation

See the [tonal jazz tutorial](../../book/src/tutorials/17-tonal-jazz-keyboard/index.md)
and [Representing traditions](../../book/src/explanation/representing-traditions.md).
