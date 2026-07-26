# Composition operators

Three binary operators compose patterns into larger patterns. Each is implemented as a method on `Pattern<MidiEvent>` in [`crates/neume-core/src/pattern.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-core/src/pattern.rs) and surfaced in the DSL grammar at the precedence tier shown.

| Operator | Name | Tier | Type |
| --- | --- | --- | --- |
| `\|>` | Pipe (transform application) | 5 | `Pattern -> Transform -> Pattern` |
| `>>` | Sequential composition | 6 | `Pattern -> Pattern -> Pattern` |
| `\|\|` | Parallel stack | 7 | `Pattern -> Pattern -> Pattern` |

Lower tier number is lower precedence, so within an unparenthesised expression `||` binds tighter than `>>` which binds tighter than `|>`. In practice you almost always use parentheses to disambiguate.

## `|>` (pipe)

```text
PATTERN |> TRANSFORM
```

Applies `TRANSFORM` to `PATTERN`. Equivalent to a unary function call: `TRANSFORM(PATTERN)`. Chains left to right:

```neume
"bd ~ bd ~" |> humanize(4, 3) |> swing(7, 16)
```

is `swing(humanize("bd ~ bd ~", 4, 3), 7, 16)`. Mathematical reading: function composition, with the data coming first.

A transform itself can be defined via pipe with the placeholder `__in__`:

```neume
transform groove = __in__ |> humanize(4, 3) |> swing(7, 16)
```

This makes `groove` a transform equivalent to `humanize(_, 4, 3) |> swing(_, 7, 16)`, where `_` is the placeholder for the pattern being piped in.

## `>>` (sequential composition)

```text
PATTERN_A >> PATTERN_B
```

Plays `PATTERN_A` then `PATTERN_B`. The output pattern's span is the sum of the inputs' spans. The schedule pass shifts `PATTERN_B`'s start ticks by `PATTERN_A`'s span.

```neume
let intro = "bd ~ ~ ~"          -- one bar
let main  = "bd ~ bd ~"         -- one bar
voice kick = intro >> main >> main >> main >> main  -- five bars
```

`>>` is associative: `a >> (b >> c) = (a >> b) >> c`. The identity is `rest(0)` (zero-length silence).

Combined with `repeat(N)`:

```neume
"bd ~ bd ~" |> repeat(4)        -- four bars of "bd ~ bd ~" in sequence
```

`repeat(N)` is `pattern >> pattern >> ... >> pattern` (N copies).

## `||` (parallel stack)

```text
PATTERN_A || PATTERN_B
```

Plays `PATTERN_A` and `PATTERN_B` simultaneously. The output pattern's span is the maximum of the inputs' spans. Both patterns play from tick 0.

```neume
let kick_and_hat = "bd ~ bd ~" || "hh*8"
```

is one bar of four kicks and eight hats. `||` says only that two
already-meaningful patterns are simultaneous. To construct a chord, use a
theory package's structural sonority and realization components rather than
making the stack itself carry harmonic meaning.

The patterns do not have to be the same length:

```neume
"bd ~ bd ~" || "hh*8"
```

is a one-bar pattern of four kicks together with eight hats; the kicks and hats both span the bar.

A stacked pattern of unequal-length pieces is also valid; the longer piece sets the span and the shorter pieces repeat to fill (or, depending on the schedule pass version, leave silence). Read [`crates/neume-core/src/pattern.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-core/src/pattern.rs) for the exact semantics.

## Sequencing and stacking together

```neume
voice kick = ("bd bd" || "sd ~") >> ("bd ~" || "~ sd")
```

A two-bar pattern: bar 1 plays two kicks and a snare; bar 2 plays one kick and one snare. The sequencing `>>` operates on the two stacks as a unit.

## Pipe through a sequence

```neume
voice line = ("a4 b4 c5" >> "d5 c5 b4") |> humanize(4, 3) |> swing(7, 16)
```

The sequenced pattern is piped through two transforms. Parentheses around `>>` keep precedence clear.

## Comparison with Tidal Cycles

In Tidal Cycles, the operators are:

| Tidal | Neume |
| --- | --- |
| `#` (compose patterns) | `|>` (apply transform) (closest analogue) |
| `<>` (alternate in cycles) | not directly supported (use `>>` of multiple bars) |
| `cat` (concatenate within one cycle) | `>>` |
| `stack` (parallel) | `||` |
| `slow N`, `fast N` | `slow(N)`, `fast(N)` transforms |

The neume model is *eager* (`Pattern` is a flat event list), so the same composition operators that work lazily in Tidal work concretely in neume. The price is that infinite patterns and lazy cycle-rotation become explicit (use `loop forever` and `cycle` in expressions; see [Reference: expressions](./expressions.md)).

## See also

- [Reference: mini-notation](./mini-notation.md)
- [Reference: transform catalogue](./transforms.md) for the transform functions used with `|>`.
- [Reference: expressions](./expressions.md) for the precedence table.
- Implementation: [`crates/neume-core/src/pattern.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-core/src/pattern.rs).
