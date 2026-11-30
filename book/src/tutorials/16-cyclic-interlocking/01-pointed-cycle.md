# Mark four pulses

Imagine playing A, B, B-flat, C-sharp again and again. I'll count from
A and group the pattern in twos, so you can count a second group from
B-flat. A *pointed cycle* has a designated origin. Ours also records
these two groups.

```neume
use org.neume.structure.cyclic_interlocking exposing [pointed_cycle, source_event]

pointed = pointed_cycle([2, 2], anchor=0, labels=[:anchor, :stressed], pulse_ticks=480)
a = source_event(69, channel=0, duration_ticks=360, phase=0, pulse_ticks=480, velocity=96)
```

The *phase* is the position within a cycle. `a` is at phase zero,
and the other three notes in the file take phases 1 through 3. Since
we've given each pulse 480 ticks, the second group begins at tick 960.
The next cycle begins at tick 1920, where the phase is zero again.

```sh
neume play examples/book/cyclic-interlocking/01-four-pulses.neu \
  --output four-pulses.wav --seconds 3
```

The file plays the four notes with a literal pattern. Try counting
`one two, one two` against it. On the next page we'll give the cycle
two passes, the first with some of the attacks left out.
[Next, place two densities in a form](02-hierarchy-and-density.md)
