# 3. Counterweight the long group

Time budget: about twenty minutes.

The third composition sounds four additive group starts, the named punctuation,
a bass cadence, and a melody that crosses rather than simply doubles every
boundary. This makes the distinction between arithmetic grouping and musical
phrasing audible.

## Play the composition

```neume
{{#include ../../../../examples/book/ottoman-aksak/03-additive-grouping.neu}}
```

```text
cargo run --release -p neume-cli -- play examples/book/ottoman-aksak/03-additive-grouping.neu --audio-profile /path/to/studio.toml
```

Listen for the final three-unit group. It should feel like an expanded unit
that turns the cycle forward, not like an accidental extra eighth note.

## Compare two onset maps

The additive guide uses:

```text
hits([1, 3, 5, 7], pitch=:rim, velocity=50, steps=9)
```

These are the four group starts of 2+2+2+3.

The named punctuation uses:

```text
punctuation(:usul_aksak_9_8, strength=0.66)
```

and the previous chapter's six-darb reconstruction uses starts at 1, 3, 4, 5,
7, and 9. All three representations occupy nine units, but they answer
different questions:

| Representation | Question |
| --- | --- |
| `@cycle :aksak_9_8` | How is active cyclic time grouped? |
| four `hits` starts | Where do additive units begin? |
| six darb starts | Where do documented stroke syllables begin? |
| named punctuation | What does the current Neume registry realize? |

The literature on Turkish usul pedagogy stresses that meter, subdivision,
tempo, darb, and performance concepts must be distinguished rather than
collapsed
([İnce 2019](https://dergipark.org.tr/en/pub/istem/article/558066)).

## Make the long group audible without shouting it

`long_group_motion` places three low-velocity shaker events at positions
7, 8, and 9. This is another analytical guide, not a traditional instrumental
pattern. Its purpose is to let beginners hear the duration of the final group
while the rim marks only its beginning.

The gain and pan settings keep this guide behind the named punctuation and
melody. Remove it in a scratch copy once you can retain the 2+2+2+3 shape
without assistance.

## Hear melody against the boundary

The bass line tends to support the opening of groups, but its final cycle
compresses into a descending return. The upper line frequently leaves rests
at boundaries or carries activity across them. That counterweight prevents the
piece from sounding like a scale played on every eighth note.

`four_cycle_arc` shapes the upper melody over the entire four-cycle span:

```text
velocity_arc(0, 4, 3, 0.70)
```

The dynamic high point arrives late, then releases into the return. Because the
arc is a transform, pitch and rhythm remain readable in the `pattern` block.

## Hear the electronic orchestration

`fm_bass` gives the lower path a compact spectrum distinct from the
`micro_pluck` upper guide. The upper voice sits slightly right with a modest
reverb send; the bass sits slightly left. The analytical group guide is
quieter still.

These choices help a default synth reveal hierarchy. They do not imitate an
Ottoman percussion or melodic ensemble.

## Verify the nine-unit grid

Export the guide and main melody:

```text
cargo run -p neume-cli -- export -i examples/book/ottoman-aksak/03-additive-grouping.neu -o /tmp/aksak-groups.mid -f midi --track-name group_starts
cargo run -p neume-cli -- export -i examples/book/ottoman-aksak/03-additive-grouping.neu -o /tmp/aksak-melody.mid -f midi --track-name melodic_counterweight
```

In an editor, mark positions after 2, 4, 6, and 9 eighths. Notice which melody
events coincide, which anticipate, and which leave space.

Do not rotate the phase lists and assign another usul name. The Ministry of
Education source contrasts multiple named nine-unit usuls with distinct stroke
organizations
([teaching source](https://ogmmateryal.eba.gov.tr/kitap/guzel-sanatlar-lisesi/muzik/12/thm-teori-tsm/files/basic-html/page85.html)).

Next, [compose the eight-cycle miniature](./04-compose-a-study.md).
