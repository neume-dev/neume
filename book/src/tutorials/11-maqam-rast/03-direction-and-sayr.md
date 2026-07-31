# 3. Write question, ghammaz, and qafla

You will now hear six bars organized as a dialogue. One voice carries the
continuous phrase; the second marks structural answers.

## Play the dialogue

```text
cargo run -p neume-cli -- play examples/book/maqam-rast/03-phrases.neu --audio-profile /path/to/studio.toml
```

Listen for:

1. the first approach to `^5`;
2. the third bar's move into the upper region;
3. the held `^5` that suspends the return;
4. the final contraction and cadence on `^1`.

```neume
{{#include ../../../../examples/book/maqam-rast/03-phrases.neu}}
```

## Follow the poles

The [Rast entry](https://www.maqamworld.com/en/maqam/rast.php) describes the
lower Jins Rast and upper Rast or Nahawand alternatives beginning from the
fifth-degree region. This score does not implement a full modulation. It
makes the registered ghammaz audible as a secondary point, briefly stabilizes
the upper octave, and then returns to the lower jins.

The final bar is a composed *qafla*, a cadence: `^4 ^3`, a small turn through
`^2-^3`, and a sustained `^1`. Calling it qafla identifies its formal job,
not a claim that this one formula exhausts cadence practice.

AMAR's [taqsim discussion](https://www.amar-foundation.org/107-the-taqsim-1/)
notes that a phrase can possess internal rhythm without a cyclic meter and
that many melodic rules are understood through practice and listening. Our
equal-bar scaffold remains a simplification. Asymmetrical event density,
pauses, and answer placement at least prevent the grid from dictating eight
identical note values.

## Hear the two electronic bodies

The plucked voice provides temporal definition. The breath-like answer uses a
slower envelope, darker cutoff, lower gain, and right pan. Its sparse notes
highlight `^5`, `^8`, and the lower cadence instead of doubling every pitch.
A shared room joins the two timbres. The foreground cutoff moves with a
small, normalized LFO mapping; this is subtle spectral animation, not melodic
ornament.

Mute `answering_tone`, play once, then restore it. Ask whether the upper
arrival and final return become easier to locate. Next, change its bar-three
`^8` to `^6`. The answer remains in frame but no longer confirms the same
upper pole.

Next, [arrange the complete study](04-complete-study.md).
