# Compose with Aksak usul as a hierarchy

Two lines can both occupy a measure of 9/8 and give it a different shape.
We'll spend about ninety minutes writing four short pieces that bring
out the grouping and the stroke pattern of Aksak. Keep three ways of
describing the same length of time in mind.

1. the written duration of nine eighth-note units;
2. the additive organization 2+2+2+3;
3. a named Aksak usul with differentiated darb strokes.

The distinction is documented in Turkish music scholarship. The TDV İslâm
Ansiklopedisi describes usul through named strokes such as *düm*, *tek*, *te*,
and *ke*, embodied by right- and left-hand actions, and notes that strength
cannot be inferred from a simplistic low-equals-strong rule
([TDV, “Usul”](https://islamansiklopedisi.org.tr/usul--musiki)). Its Aksak
entry identifies the specific cycle as nine time units and six darb
([TDV, “Aksak”](https://islamansiklopedisi.org.tr/aksak)).

## What you will compose

The checked files form one progression:

1. `01-aksak-punctuation.neu` places a four-cycle Rast-labelled phrase over
   Neume's named Aksak punctuation.
2. `02-six-darb-onsets.neu` differentiates the six documented darb starts and
   sets a question-and-answer melody above them.
3. `03-additive-grouping.neu` lets you hear four group boundaries and six darb
   starts as different analytical layers while bass and upper melody
   counterweight the long final group.
4. `04-meter-study.neu` makes an eight-cycle question-and-return miniature with
   drone, bass path, two melodic guides, named punctuation, and explicit darb
   detail.

Play the final piece now:

```text
cargo run --release -p neume-cli -- play examples/book/ottoman-aksak/04-meter-study.neu --audio-profile /path/to/studio.toml
```

Press Ctrl-C to stop the loop.

## Why the code uses `@cycle`

Each example declares:

```text
@cycle :aksak_9_8
```

rather than merely writing `@meter 9/8`. The registered rhythm recipe carries
the 2+2+2+3 grouping into the active `CycleForm` while also deriving the 9/8
duration. The punctuation constructor then selects the repository's named
performance scaffold:

```text
punctuation(:usul_aksak_9_8)
```

These are related abstractions, not duplicates. The first establishes the
structural cycle for every voice. The second realizes named strokes on the
percussion target.

Research on Turkish music education treats usul, rhythm, *düzüm*, meter,
tempo, darb, *mertebe*, and *velvele* as related concepts that must remain
distinguishable in learning and analysis
([İnce 2019](https://dergipark.org.tr/en/pub/istem/article/558066)).

## Melodic scope

The examples add a Rast-labelled modal frame so they produce phrases rather
than pitchless counting exercises:

```text
@root 'D'
@scale :rast
@tuning :maqam_24edo
```

Degree notation preserves the existing modal and tuning abstractions. The
phrases emphasize return, resting points, register contrast, rests, and
question-and-answer shape. They are still not a certified Ottoman composition
or a full account of makam *seyir*. The separate
[Maqam Rast tutorial](../11-maqam-rast/index.md) studies that frame in more
detail.

The `maqam_24edo` table is a computational tuning model. It does not settle
historical or contemporary intonational practice, regional variation, or the
intonation of a particular performer.

## Electronic stand-ins

The built-in targets are chosen by software role:

- `ambient_drone` and `soft_lead` make structural pitch fields audible.
- `micro_pluck` gives the main guide a short, articulate envelope.
- `fm_bass` separates the lower path from the sustained field.
- `hollow_flute` gives the final answer a contrasting line.
- typed percussion buses route darb reductions through the default kit.

Executable `param` mappings keep those roles balanced and separated. These
presets do not claim to emulate tanbur, oud, ney, kudüm, or any other
historical or present-day instrument.

## Historical and pedagogical boundaries

The Turkish Ministry of Culture places usul within a much larger Ottoman and
Turkish art-music system of repertoire, form, makam, poetry, and performance
([“Ottoman Music”](https://www.ktb.gov.tr/EN-120261/ottoman-music.html)).
Therefore:

- 9/8 is not automatically Aksak.
- 2+2+2+3 is not a complete usul.
- not every regional odd-meter practice is Ottoman or Turkish.
- a MIDI onset does not encode a hand stroke, duration, touch, stress, or
  *velvele*.
- a Rast-labelled degree sequence does not by itself establish a complete
  makam performance.
- an original electronic miniature is not a historical reconstruction.

Karaosmanoğlu and colleagues note that *aksak* can name both a specific usul
and a broader asymmetric category
([*Journal of New Music Research*](https://doi.org/10.1080/09298215.2014.924535)).
This tutorial capitalizes **Aksak** when it means the specific nine-unit usul.

Continue to [hear cycle, grouping, and phrase](./01-meter-is-not-usul.md).
