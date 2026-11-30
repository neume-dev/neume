# Enter two partials

If the reference frequency is 110 Hz, multiplying it by `3/2` gives
165 Hz. I'll give the wave at 165 Hz half the amplitude of the wave at
110 Hz. A *partial spectrum* gives each component an index and records
these two ratios, one for frequency and one for amplitude.

Save this as `two-partials.neu` or open the copy in the checkout.

```neume
{{#include ../../../../examples/book/spectral/01-two-partials.neu}}
```

```sh
neume expand examples/book/spectral/01-two-partials.neu
```

The `frequencies` binding picks out the frequency ratios in index
order. If you change the amplitude of `upper` to `ratio(1, over=3)`,
its entry in `frequencies` is still `3/2`. We've turned the wave down
and left it at 165 Hz. On the next page we need the indices to specify
which wave to move.

You may also see `3/2` written as a position in a *ratio lattice*. One
step along the factor 3 and one step back along the factor 2 gives that
ratio. Here it's enough to give the numerator and denominator directly.
[Spectral types and operations](../../reference/structural-system.md) ·
[Next, retune the upper partial](02-retuning-trajectory.md)
