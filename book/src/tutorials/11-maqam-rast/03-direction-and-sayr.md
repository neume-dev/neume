# 3. Compare contour with a directed walk

In this chapter you will use `mode_walk` as a reproducible sketch generator,
then decide what it cannot decide for you.

## Run the seeded walk

Open `examples/book/maqam-rast/02-directed-walk.neu`:

```neume
{{#include ../../../../examples/book/maqam-rast/02-directed-walk.neu}}
```

Render twice:

```text
cargo run -p neume-cli -- export \
  -i examples/book/maqam-rast/02-directed-walk.neu \
  -o /tmp/rast-walk-a.mid -f midi
cargo run -p neume-cli -- export \
  -i examples/book/maqam-rast/02-directed-walk.neu \
  -o /tmp/rast-walk-b.mid -f midi
```

The two files should be identical. The explicit seed `19` gives the lens a
stable random stream. `mode_walk(:rast, 1, 19)` chooses a direction and moves
one admissible frame degree at a time.

## What the walk demonstrates

The walk demonstrates a software property: every emitted pitch remains in
the registered frame, and the same seed reproduces the same path. It is useful
for testing a tuning, generating raw material, or confirming seeded traversal.
The current Rast frame uses identical ascent and descent carriers, so the
chosen direction changes the motion but not the available set of degrees.

It does not implement *sayr*. MaqamWorld describes sayr as the maqam's melodic
course within a larger framework of phrases, modulation, ornamentation, and
aesthetic convention. A random direction bit has no memory of a performed
cadence, no narrative plan, and no audience.

The distinction is even sharper for taqsim. The
[improvised-forms overview](https://www.maqamworld.com/en/form/improv.php)
describes taqsim as following a narrative arc with sections separated by
mini-cadences and pauses. Neume's walk produces neither sections nor artistic
judgment.

## Turn generated material into authored material

Listen to the walk and write down one short fragment you want to keep. Copy
those pitches into a new complete program under `examples/work/`, replace
`mode_walk` with `quantize`, and shape:

1. a clear starting area;
2. one arrival away from the tonic;
3. a pause or repeated note;
4. a deliberate return.

The transformation changes the role of the generator. It becomes a source of
questions rather than an authority. That is the intended workflow for the
existing abstraction: `mode_walk` explores a carrier; the composer supplies
form.

## Change one variable at a time

Try these controlled experiments in the scratch copy:

- change the seed but keep `step=1`;
- restore seed `19` and change the step to `2`;
- keep seed and step, but double the number of source events;
- replace the source's constant pitches with a contour before the walk.

After each experiment, run:

```text
cargo run -p neume-cli -- parse examples/work/rast-walk.neu
```

Large steps traverse the registered frame more quickly, but they do not make
the result more characteristic. The exercise should make the gap between
constraint and style audible.

Continue to [Finish and evaluate the study](./04-complete-study.md).
