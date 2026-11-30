# Retune one partial

Let's hold the lower wave at 110 Hz and move the upper one from 165 Hz
to 176 Hz. A *retuning point* gives the whole list of ratios at a
particular tick. Note that we write `1/1` in both lists. That specifies
where the lower partial is while the other one is moving.

Add `retuning_point`, `retuning_trajectory`, `realization_plan`, and
`with_retuning` to the `exposing` list. Then attach the two points to the
plan.

```neume
origin = retuning_point([ratio(1, over=1), ratio(3, over=2)], tick=0)
turn = retuning_point([ratio(1, over=1), ratio(8, over=5)], tick=960)
breath = retuning_trajectory([origin, turn])

base = realization_plan(spectrum, reference_midi=45)
shaped = base |> with_retuning(trajectory=breath)
```

```sh
neume expand examples/book/spectral/02-retune-one-partial.neu
```

At 480 ticks per quarter note and 60 BPM, the second point is two seconds
in. The calculation for the upper partial is `110 × 8/5 = 176`. You
can read the list for `turn` in index order because we made `root` index
1 and `upper` index 2. A third ratio would require a third partial.

So far we've written values at two points in time. What you hear between
those points depends on what can play the plan. Let's try a target that
has only fixed note numbers. [Next, choose a playback target](03-target-realization.md)
