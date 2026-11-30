# Check the movement

In the previous file we heard four fixed MIDI notes. But we wrote two
movements, one with a single position and one with three. The last three
lines of that file connect the two descriptions. I use `base_midi=60` to
hold onto our reference pitch, and `step_ticks=360` gives every position
the same duration.

```neume
plan = opening |> target_fixed_midi(framework=framework, base_midi=60, step_ticks=360, velocity=82, gesture_policy=:discrete_positions)
notes = realize(plan, with=fixed_midi(), seed=1506)
voice yaman on melody = notes
```

```sh
neume inspect source-provenance examples/book/directional-yaman/02-dwell-on-ga.neu \
  --binding notes --detail expanded
```

Find `dwell.Ga` and `discrete_positions` in the report. The first is the
label we chose for the turn. The second tells us how this target plays a
movement, as a sequence of fixed pitches.

Now copy the file and change `[ga, ma, ga]` to `[ga, ma]`. Run the same
inspection on the copy. The first error should include
`modal.pole.not_reached`. We still have a line you could play by hand,
but it leaves Ga and ends at Ma, failing the condition we gave for a
dwell about Ga. If you want to use that line, you'd have to describe
what it does differently.

[Previous, dwell on Ga](02-route-and-gesture.md) ·
[Next, extend and render the phrase](04-render-and-listen.md)
