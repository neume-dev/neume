# Change a series one position at a time

Recall that the second class in our series is `1`. In an *inversion*, we
change the class by subtracting it from a constant `a` and reduce the
result modulo twelve. I'm going to use `a = 3`, since the first two
calculations stay positive (`3 - 0 = 3` and `3 - 1 = 2`). Add
`series_invert` to the `exposing` list and write the new binding.

```neume
inverted = source |> series_invert(parameter=3)
```

We get `[3, 2, 11, 9]`. You can check the third class by adding twelve to
`3 - 4`. That `11` is still in the third position. If what you wanted was
to move the `6` from the end of the original series to the beginning,
you'd use a *retrograde*, which reverses the positions.

Add `series_retrograde` and `series_multiply` to the import.

```neume
backward = source |> series_retrograde()
times_five = source |> series_multiply(parameter=5)
```

Multiplication is like inversion in that we compute the result at each
position. Here we multiply by five and reduce modulo twelve. Why five?
It has an inverse modulo twelve, so distinct classes stay distinct.
Try applying the same arithmetic with two. The classes `0` and `6`
would both map to `0`, which is why the operation rejects that
parameter.

Keep `inverted` for the experiment where we play it and the source with
the same rhythm. First, let's see what the interval counts tell us about
a different set. [Compare two interval inventories](03-partitions-and-relations.md)
