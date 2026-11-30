# 2. Delay the offbeat hats

Suppose there's a hat halfway between every pair of kicks. If we
move the hats a little later, the gap after each kick gets longer
and the gap before the next kick gets shorter. We'll use `swing` to
make that change. It's a *pattern transform*, an operation that takes
a pattern and returns another pattern. [The kick alone](https://github.com/neume-lang/neume/blob/main/examples/book/foundations/microhouse-01-kick.neu)

## Put the hats between the kicks

Put the kit declaration next to `kick_bus`. Give the unmodified hat
pattern a name above the voices and use it in a new voice.

```neume
percussion drums = kit :default
let hats_bar = "~ hh ~ hh ~ hh ~ hh"
voice hats on drums = hats_bar |> repeat(4)
```

With eight slots in a bar, the hat plays in the second half of each
beat. Save a copy of how that sounds so you can compare it with the
delayed version.

```console
neume play microhouse.neu --output straight-hats.wav --seconds 8
```

## Move only the hats

Put the transform above the voices and replace the hats voice so it
passes the bar through `late_hats` before repeating it.

```neume
transform late_hats = __in__ |> swing(7, 240)
voice hats on drums = hats_bar |> late_hats |> repeat(4)
```

I've used `__in__` for whichever pattern we give `late_hats`. To see
which events move, count eighth notes starting from 0. The defaults
give us 480 ticks per quarter note, so 240 ticks makes an eighth.
`swing(7, 240)` delays the events at 1, 3, 5, and 7 by seven ticks.
Those are our four hats.

```console
neume play microhouse.neu --output late-hats.wav --seconds 8
```

Seven ticks may be difficult to hear on a first pass. Try 40. If
you count the kick as “one” and the hat as “and,” you'll hear the
“and” move toward the next beat. Restore 7 and add the backbeat from
our first track. Put its binding above the voices.

```neume
let snare_bar = "~ sd ~ sd"
voice snare on drums = snare_bar |> repeat(4)
```

[Drums checkpoint on GitHub](https://github.com/neume-lang/neume/blob/main/examples/book/foundations/microhouse-02-drums.neu) ·
[Next, write a four-bar bass phrase](03-sub-bass.md) ·
[Pattern transforms](../../reference/transforms.md)
