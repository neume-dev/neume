# Apply transforms to a voice

The pipe operator `|>` applies a transform to its left operand. Multiple transforms chain left-to-right:

```neume
voice kick on drums = "bd ~ bd ~" |> humanize(4, 3) |> swing(7, 16)
```

`humanize(4, 3)` jitters timing up to 4 ticks and velocity up to 3 units. `swing(7, 16)` shifts odd-grid events by 7 ticks on a 16-tick grid.

## Compose into a named transform

When the same chain repeats across voices, factor it into a `transform` declaration:

```neume
transform groove = __in__ |> swing(7, 16) |> humanize(4, 3) |> velocity_arc(0, 16, 10, 0.82)

voice kick  on drums = "bd ~ bd ~"   |> groove
voice snare on drums = "~ sd ~ sd"   |> groove
voice hat   on drums = "hh*8"        |> groove
```

`__in__` is the placeholder for "whatever pattern is piped in". The composite transform is registered under the given name and usable wherever a transform is expected.

## Seeded transforms

Transforms that introduce randomness (humanize, vinyl_drift, ghost, color) accept a seed argument:

```neume
voice hat on drums = "hh*8" |> humanize(4, 3, 17)
```

Seed `17` makes the wobble identical on every render. Without a seed the wobble varies per run.

## Order matters

```neume
"bd ~ bd ~" |> humanize(4, 3) |> swing(7, 16)
"bd ~ bd ~" |> swing(7, 16) |> humanize(4, 3)
```

These produce different patterns: the first humanises the un-swung events, then shifts the odd ones; the second shifts the odd ones, then humanises the shifted events. Convention: structural shifts before timing wobble.

## Use transforms with combinators

Transforms compose with `>>` and `||`:

```neume
voice line = ((dm7 |> repeat(4)) >> (cmaj9 |> repeat(4)) >> (gmaj |> repeat(4)) >> (dm7 |> repeat(4))) |> phrase(:breathe, 16, 0.18)
```

The pipe binds tighter than `>>` and `||`, so use parentheses to disambiguate.

## See also

- [Reference: transform catalogue](../reference/transforms.md)
- [Tutorial: drums chapter](../tutorials/03-microhouse/02-drums.md) for a worked example.
- [Explanation: transforms, lenses, and round-trip evidence](../explanation/semantics/06-transforms-and-optics.md)
