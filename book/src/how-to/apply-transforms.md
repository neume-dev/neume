# Apply transforms to a voice

A *transform* takes one pattern and produces another. With `|>`, whatever
is to the left becomes the input on the right. I'll start with the hats
because the difference between the even and odd slots is easier to hear
there than it is in the kick.

```neume
percussion drums = kit :default
voice hat on drums = "hh*8" |> swing(7, 16)
```

Read `swing(7, 16)` as moving an odd-grid onset by seven ticks on a
16-tick grid. If you're trying a different pattern, look at `:schedule`
in the TUI to see which notes actually fall on that grid.

## Compose into a named transform

Suppose you want the same timing and velocity operations on the kick,
snare, and hats. Keep the notes in their own voices and give the common
operation a name. `__in__` occupies the place where the input pattern goes.

```neume
transform groove = __in__ |> swing(7, 16) |> humanize(4, 3) |> velocity_arc(0, 16, 10, 0.82)

voice kick  on drums = "bd ~ bd ~" |> groove
voice snare on drums = "~ sd ~ sd" |> groove
voice hat   on drums = "hh*8"      |> groove
```

## Seeded transforms

`humanize(4, 3)` can move an onset by up to four ticks and a velocity
by up to three units. To keep the random stream fixed when you move the
expression in the file, give the call a seed.

```neume
voice hat on drums = "hh*8" |> humanize(4, 3, 17)
```

With the seed omitted, Neume derives the stream from the composition
seed and the position of the transform in the expression.

## Order matters

Try swapping the operators in `groove`. In the original, swing sees the
onsets before we move them with `humanize`. With humanization first, it
sees the perturbed onsets. I put changes to the grid before the small
timing variations when I want the grid to be the basis for both.

## Use transforms with combinators

If we want to shape a phrase over several patterns, group the whole
sequence before applying the transform.

```neume
let intro = "bd ~ ~ ~"
let main_groove = "bd ~ bd hh"
let outro = "bd ~ ~ hh"
voice drums on kit = (intro >> (main_groove |> repeat(12)) >> outro) |> phrase(:breathe, 16, 0.18)
```

Here `repeat(12)` applies only to the middle pattern, and the contour
runs from the intro through the outro. The pipe binds less tightly than
`>>` (sequence) and `||` (stack).

[Transform reference](../reference/transforms.md) ·
[Drum timing example](../tutorials/03-microhouse/02-drums.md) ·
[Transform semantics](../explanation/semantics/06-transforms-and-optics.md)
