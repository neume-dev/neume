# Shape a Yaman motif

Your first program is a four-bar melodic sentence. It introduces an idea,
expands its register, and cadences without traversing the frame degree by
degree.

## Play first

```text
cargo run -p neume-cli -- play examples/book/hindustani/01-yaman-frame.neu --audio-profile /path/to/studio.toml
```

Listen for two relationships:

- the opening rest gives the lower Ni-Re-Ga gesture room to sound like an
  entrance;
- the final `Pa-Ga-Re-Ni-Re-Sa`-shaped contraction answers the upper-register
  third bar.

Stop with Ctrl-C, then inspect the source:

```neume
{{#include ../../../../examples/book/hindustani/01-yaman-frame.neu}}
```

## Read degrees as phrase positions

`@scale :yaman` activates the registered modal frame and
`@tuning :sruti_22` selects its tuning recipe. The `^degree` atoms are
one-based coordinates in that frame. This sketch treats `^8` as its middle
Sa, allowing `^7 ^9 ^10` to approach from the Ni below into Re and Ga above.
Later degrees continue into the next register.

That contour responds to evidence rather than merely remaining "in scale."
Darbar's [Yaman guide](https://darbar.org/raga/yaman/) lists Ga as vadi, Ni as
samvadi, and examples such as `n R G`, `n R S`, and `P G R`. The score does
not copy a bandish or claim a universal pakad. It uses those documented
relationships to avoid a generic ascending exercise: Ga is repeated and
lengthened, Ni approaches rather than simply occupying seventh place, and the
line bends back through Ga and Re.

## Hear the drone as a reference

Mute `tonal_center` temporarily and replay. The melody still schedules, but
its arrivals lose a stable reference. Restore the voice and notice how the
quiet lower `^1`/`^5` field makes departure and return easier to hear.

The `ambient_drone` preset is deliberately filtered to 900 Hz and reduced to
`gain = 0.12`; it is an electronic reference field, not a tanpura
simulation. The `soft_lead` foreground has a short attack, moderate release,
and slight portamento. Those runtime-supported built-in parameters connect
the discrete scheduler events without pretending to model meend. A dark
chamber send places both layers in one space while keeping the foreground
clearer than the support.

## Change one phrase function

In a scratch copy, replace the final `^8/2` with `^10/2` and replay. The pitch
is still admitted by the Yaman frame, yet the sentence no longer settles on
the same tonal center. Restore `^8/2`, then replace the repeated Ga in bar one
with a new pitch. You should hear that repetition establishes hierarchy more
effectively than covering more degrees.

This is the core lesson: the modal frame constrains coordinates; authored
repetition, approach, duration, register, and cadence make a phrase.

Next, [open the phrase](02-alap-space.md).
