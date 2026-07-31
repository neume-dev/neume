# 2. Put a generator in a subordinate role

`mode_walk` is useful software machinery, but it does not know sayr. This
chapter lets you hear that limitation without asking the generator to carry
the composition.

## Play authored line and shadow

```text
cargo run -p neume-cli -- play examples/book/maqam-rast/02-directed-walk.neu --audio-profile /path/to/studio.toml
```

Follow the louder plucked line first. It establishes the lower region,
pauses, reaches `^5`, and returns through an authored cadence. On the second
pass, follow the quiet right-panned breath-like shadow.

```neume
{{#include ../../../../examples/book/maqam-rast/02-directed-walk.neu}}
```

## Separate constraint from course

The foreground uses a visible `pattern` whose repetitions, rests, and
arrivals are chosen by the author. The shadow uses:

```text
mode_walk(:rast, steps=12, step=2)
```

The root `@seed 19` makes its result reproducible, and the Rast frame keeps its
pitches on the registered carrier. Neither property supplies a narrative.
MaqamWorld describes
[sayr](https://www.maqamworld.com/en/maqam.php) as the melodic course inside
a framework that also includes habitual phrases, modulation, ornamentation,
intonation, and aesthetics. A random direction decision has no memory of an
earned arrival or qafla.

That is why `shadow.gain = 0.13`: the generator contributes a faint,
repeatable counter-presence while the authored line controls form. The
`hollow_flute` preset has a slower attack and longer release than the
`micro_pluck`, separating roles without pretending to be a nay. Pan and a
larger room send push it behind the foreground.

## Run the counterfactual

Raise `shadow.gain` to `0.65` in a scratch copy. The legal notes now compete
with the phrase and expose the walk's lack of rhetorical timing. Restore the
gain. Then change the seed: the software remains reproducible under the new
seed, but the composition's authored cadence still supplies the only
deliberate return.

You can use a walk to test a frame or propose raw material. The workflow is:
generate, listen, select, rewrite, and take responsibility for the result.
Do not rename a constrained random stream "sayr."

Next, [write question, ghammaz, and qafla](03-direction-and-sayr.md).
