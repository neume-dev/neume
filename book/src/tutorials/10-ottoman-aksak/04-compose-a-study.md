# 4. Compose a bounded study

Time budget: about eighteen minutes.

The final program adds a nine-slot melody to the named punctuation scaffold.
Its purpose is to practice rhythmic alignment while refusing claims the code
does not support.

## Run the study

```neume
{{#include ../../../../examples/book/ottoman-aksak/04-meter-study.neu}}
```

```text
cargo run -p neume-cli -- play examples/book/ottoman-aksak/04-meter-study.neu
```

The melody has nine tokens, so its token grid matches the nine eighth-note
units in the active bar. Rests leave space around the additive boundaries. The
punctuation runs at lower strength so the melody remains audible.

Export it for inspection:

```text
cargo run -p neume-cli -- export -i examples/book/ottoman-aksak/04-meter-study.neu -o /tmp/ottoman-aksak-study.mid -f midi --track-name melody_study
```

In a MIDI editor, confirm that the bar lasts nine eighth-note units. Then mark
the group boundaries after units 2, 4, 6, and 9.

## Why the melody is deliberately generic

The pitches are plain MIDI notes. The file declares no makam and makes no claim
to an Ottoman melodic seyir. A rhythmic tutorial should not smuggle in a
poorly sourced modal model and call the result an Ottoman composition.

For the same reason, the built-in `pluck` sound is only an audible carrier. It
is not an oud transcription. Instrument technique, tuning, makam, form, and
historical style require their own abstractions and sources.

## Three safe transformations

Make changes in a scratch copy, one at a time:

1. Change only `@bpm`. The usul identity is not determined by tempo alone,
   although slow forms can receive distinct names such as Ağır Aksak. The TDV
   article and the Journal of New Music Research source both discuss this
   naming context
   ([TDV](https://islamansiklopedisi.org.tr/aksak),
   [Karaosmanoğlu et al.](https://doi.org/10.1080/09298215.2014.924535)).
2. Replace the melody with nine different tokens while preserving the meter.
   Listen for whether phrase starts reinforce or obscure 2+2+2+3.
3. Replace the punctuation with the six-darb onset study from chapter 3.
   Compare a group-boundary scaffold with a stroke-start scaffold.

Do not rotate the mask and automatically rename it another usul. Evfer and Raks
Aksağı are named cycles with their own documented stroke organizations, not
arbitrary rotations waiting for a label.

## Final limits

You now have executable representations of three different layers:

- `@meter 9/8` for total written duration.
- `onsets("101010100", ...)` for four additive group starts.
- `punctuate(:usul_aksak_9_8)` for Neume's named teaching scaffold.

You also have a six-start analytical reconstruction from an educational
source. None is a complete performance model.

Keep these limits attached:

- The specific Aksak usul and the broad category of asymmetric *aksak* cycles
  are context-dependent meanings, not interchangeable defaults
  ([Journal of New Music Research](https://doi.org/10.1080/09298215.2014.924535)).
- 9/8 contains multiple possible organizations and multiple named usuls.
- 2+2+2+3 also appears outside Ottoman/Turkish art music. Arithmetic similarity
  does not establish historical identity.
- A MIDI onset cannot encode the embodied stroke, stress, or learning practice
  of usul.
- A rhythmic scaffold without makam, form, language, instrumentation, and
  repertoire knowledge is not an Ottoman composition.

## Continue responsibly

For deeper work, pair Neume with recordings and instruction from Turkish music
practitioners. The CompMusic material offers source recordings and annotations
for computational study
([CompMusic Aksak/Düyek dataset](https://compmusic.upf.edu/node/345)).
Use named registry data where it exists, and add new named usuls only from
source-backed stroke patterns rather than deriving names from a time signature.

For Neume mechanics, see:

- [Reference: directives](../../reference/directives.md)
- [Reference: lenses](../../reference/lenses.md)
- [Reference: mini-notation](../../reference/mini-notation.md)

Return to [Aksak: meter, grouping, and named usul](./index.md).
