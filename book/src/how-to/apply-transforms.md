# Apply transforms to a voice

Start with two kick hits. To change their timing, put a transform to
the right of the pipe operator. A second pipe operates on the pattern
produced by the first.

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

For example, humanization accepts an explicit seed.

```neume
voice hat on drums = "hh*8" |> humanize(4, 3, 17)
```

Seed 17 fixes the random stream for this call. Without an explicit
seed, scheduling derives that stream from the composition's seed and
the transform occurrence.

## Order matters

```neume
voice before on drums = "bd ~ bd ~" |> humanize(4, 3) |> swing(7, 16)
voice after on drums = "bd ~ bd ~" |> swing(7, 16) |> humanize(4, 3)
```

These produce different patterns: the first humanises the un-swung events, then shifts the odd ones; the second shifts the odd ones, then humanises the shifted events. Convention: structural shifts before timing wobble.

## Use transforms with combinators

Transforms compose with `>>` and `||`:

```neume
let intro = "bd ~ ~ ~"
let main_groove = "bd ~ bd hh"
let outro = "bd ~ ~ hh"
voice drums on kit = (intro >> (main_groove |> repeat(12)) >> outro) |> phrase(:breathe, 16, 0.18)
```

The pipe binds more loosely than sequencing and stacking. The inner
parentheses apply the repetition to the middle pattern. The outer
pair applies the phrase contour to the whole sequence.

## See also

- [Reference: transform catalogue](../reference/transforms.md)
- [Tutorial: drums chapter](../tutorials/03-microhouse/02-drums.md) for a worked example.
- [Explanation: transforms, lenses, and round-trip evidence](../explanation/semantics/06-transforms-and-optics.md)
