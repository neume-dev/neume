# 4. Compose an eight-cycle Rast/Aksak software miniature

Time budget: about thirty minutes.

The final example turns the previous analyses into an eight-cycle
question-and-return form. It uses recurring motives, rests, register change,
two melodic timbres, a bass trajectory, a sustained pitch field, named
punctuation, and quieter six-start darb detail.

## Play the complete piece

```neume
{{#include ../../../../examples/book/ottoman-aksak/04-meter-study.neu}}
```

```text
cargo run --release -p neume-cli -- play examples/book/ottoman-aksak/04-meter-study.neu --audio-profile /path/to/studio.toml
```

Listen for:

- cycles 1-4 asking and partially closing;
- cycle 5 reopening in a higher register;
- cycles 6-7 extending the answer;
- cycle 8 descending into a clear return;
- the long final group continuing to turn each cycle underneath the melodic
  changes.

The section names are deliberately modest:

```text
section 'question' bars 0..4 voices all
section 'return' bars 4..8 voices all
```

They describe this original miniature's phrase function. They do not attach a
historical Ottoman form name that the program has not earned.

## Structural layers

The piece retains every important seam:

```text
@cycle :aksak_9_8
voice aksak_scaffold = punctuation(:usul_aksak_9_8) |> repeat(8)
voice low_darb = hits([1, 5], ..., steps=9) |> repeat(8)
voice light_darb = hits([3, 4, 7, 9], ..., steps=9) |> repeat(8)
```

Together the two explicit darb voices cover positions 1, 3, 4, 5, 7, and 9,
while the registry voice preserves the shared named punctuation. The
composition wires both views rather than deleting the registry because an
explicit list is more detailed.

The cycle directive gives all voices one grouped 9/8 temporal frame. Melodic
pattern blocks then remain aligned across eight traversals.

## Phrase design

The main line is not a generated scale walk:

- a small lower-register motive recurs with altered endings;
- rests expose darb boundaries without duplicating them;
- a higher-register answer begins at cycle 5;
- the line approaches the frame's upper tonic and ninth degree, then descends;
- the last cycle makes a staged return rather than stopping at the end of a
  list.

The answering `hollow_flute` guide occupies selected gaps. It often responds
late in the nine-unit cycle, making the long group part of the dialogue.
The bass path moves more slowly and repeatedly returns to the tonic/fifth
region. The drone supplies the longest temporal layer.

These are compositional strategies under a Rast-labelled frame. They do not
constitute a complete makam seyir analysis. Consult the
[Maqam Rast tutorial](../11-maqam-rast/index.md) and source recordings before
making stronger modal claims.

## Phrase and timing transforms

`long_phrase` composes:

```text
humanize(2, 3) |> phrase(:breathe, 8, 0.20)
```

The inherited root seed keeps the tiny perturbations deterministic. The transform
gives the electronic main line a long dynamic direction without obscuring its
notated degrees.

As in the son tutorial, `humanize` does not confer authenticity. Usul is
embodied, learned practice. The TDV account describes striking the knees with
right and left hands while vocalizing darb syllables
([TDV](https://islamansiklopedisi.org.tr/usul--musiki)). Randomly moving MIDI
events cannot reproduce that education.

## Built-in sound design

The target choices expose musical function:

- `ambient_drone` is darkened and held at very low gain.
- `fm_bass` keeps the lower trajectory audible without masking the drone.
- `micro_pluck` articulates the main phrase.
- `hollow_flute` answers with a softer sustained color.
- two typed kit buses separate the named scaffold from explicit darb detail.

Pan and `reverb_send` values provide modest depth and separation. The
parameters are part of the runnable program and are resolved by the built-in
synth host.

They remain electronic stand-ins. No preset is named for an acoustic Turkish
or Ottoman instrument, and the tutorial does not claim sampled or physically
modeled technique.

## Validate and inspect

```text
cargo run -p neume-cli -- parse examples/book/ottoman-aksak/04-meter-study.neu
cargo run -p neume-cli -- lint examples/book/ottoman-aksak/04-meter-study.neu
cargo run -p neume-cli -- export -i examples/book/ottoman-aksak/04-meter-study.neu -o /tmp/aksak-miniature.mid -f mpe --track-name melodic_line
```

MPE export preserves the tuning realization more faithfully than plain MIDI
for the modal line. It still does not preserve instrumental technique or
historical intonation.

## Productive revisions

Make one controlled change at a time:

1. Mute `darb_detail`. Can the named punctuation still support the melody?
2. Mute the named punctuation instead. Can the six starts still communicate
   the cycle?
3. Remove the drone. Does the upper return remain clear?
4. Change the final melodic cycle while preserving its tonic arrival. Does the
   loop still close?
5. Lower `answer_guide.reverb_send`. Does greater dryness make the response
   clearer or merely smaller?

Do not rename the result after another usul merely because you changed a phase
list. Named cycles require source-backed stroke organization.

## Final limits

This piece demonstrates that a software example can be musical without
pretending to be authoritative. It still omits:

- meşk transmission and embodied darb practice;
- acoustic timbre, articulation, and ensemble interaction;
- a historically analyzed Ottoman form;
- poetry or vocal prosody;
- a complete makam seyir and performance-specific intonation;
- velvele and tempo-dependent realization.

The CompMusic dataset provides annotated Ottoman-Turkish makam recordings for
computational study
([CompMusic](https://compmusic.upf.edu/node/345)). Pair those resources with
instruction from practitioners. Use Neume to keep analytical commitments
explicit, not to replace listening.

Return to [Compose with Aksak usul as a hierarchy](./index.md).
