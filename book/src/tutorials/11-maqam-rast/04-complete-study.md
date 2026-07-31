# 4. Arrange the complete study

The final program turns the previous material into an eight-bar,
ensemble-textured composition. Its recurrent theme and refrain-like return
are *dulab-like* formal cues only; the file is not a historical dulab or an
acoustic Arab ensemble simulation.

## Play the finished composition

```text
cargo run -p neume-cli -- play examples/book/maqam-rast/04-complete-study.neu --audio-profile /path/to/studio.toml
```

For a fixed comparison render:

```text
cargo run -p neume-cli -- play \
  examples/book/maqam-rast/04-complete-study.neu \
  --output /tmp/rast-electronic-study.wav --seconds 24
```

Listen first for form rather than individual notes: lower-jins statement,
ghammaz, upper answer, contraction, renewed ascent, and final qafla.

```neume
{{#include ../../../../examples/book/maqam-rast/04-complete-study.neu}}
```

## Read the arrangement

`rast_theme` carries the composed arc. `breath_answer` leaves space and marks
selected poles. `tonic_field` keeps the tonal region audible at low level.
The final voice realizes the registered Maqsum punctuation,
`punctuation(:iqa_maqsum)`. Its prototypal measure is
`D T - T D - T -`, with `dum` and `tak` retained as structural roles until
the selected percussion kit maps them to sounds.

MaqamWorld's [iqa‘ overview](https://maqamworld.com/en/iqaa.php) emphasizes
that an iqa‘ is a repeating rhythmic cycle whose prototypal dum/tak measure is
ornamented in practice according to genre, instrument, ensemble, and
percussionist. Its [Maqsum page](https://maqamworld.com/en/iqaa/maqsum.php)
identifies Maqsum as a widely used 4/4 iqa‘. The registry stores these sources
and states its modeling limit explicitly: it represents the prototypal
eight-slot measure, not a percussionist's instrument technique, ornamentation,
regional phrasing, or accompaniment practice.

## Audit timbre and runtime wiring

Each target has a distinct job:

- `micro_pluck`: clear attacks for the main contour, with small portamento
  and a gently moving filter;
- `hollow_flute`: slower, darker answer with modest pan separation;
- `ambient_drone`: low-passed, very quiet tonic/fifth field;
- `kit :default`: abstract low/dry rhythm markers.

Every `param TRACK.FIELD` name is a built-in `PatchField`, and every mapping
is inside its supported range. A shared reverb return receives different send
amounts so the answer sits farther back and the rhythmic skeleton stays dry
enough to orient the measure. These choices make the electronic arrangement
playable and legible; they do not make it oud, nay, or riqq.

## Evaluate with humility

Compare the study with at least two recordings linked from the
[Maqam Rast page](https://www.maqamworld.com/en/maqam/rast.php). Mark what
Neume omits: performed intonation, learned phrase vocabulary, modulation,
instrument-specific articulation, improvisational judgment, and social
interaction. Scott Marcus's
[theory/practice study](https://doi.org/10.2307/834466) is a reminder that
the fixed 24-EDO grid is not the sounding tradition.

Then verify the documentation contract:

```text
cargo test -p neume-dsl --test book_examples
```

The test proves that the examples parse, schedule, unparse, and parse again.
Only informed listening and practitioner feedback can evaluate their musical
usefulness.
