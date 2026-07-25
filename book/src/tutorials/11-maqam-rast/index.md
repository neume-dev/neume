# Build a melodic study in Maqam Rast

Time budget: about ninety minutes, split into four chapters.

You will build an eight-bar, single-line study that uses Neume's `rast`
modal frame and `maqam_24edo` tuning. The result is a study of the software
model, not a claim to generate an idiomatic taqsim automatically. That
distinction matters. An Arabic maqam is not merely an octave scale.
[MaqamWorld's overview](https://www.maqamworld.com/en/maqam.php) describes
maqam as a framework of scale material, habitual phrases, modulation,
ornamentation, intonation, and aesthetic convention. The melodic course
through that framework is the *sayr*.

Neume models three useful parts of that larger practice:

1. `@tuning 'maqam_24edo'` provides an explicit pitch grid.
2. the `rast` modal frame selects registered degrees and records structural
   roles such as tonic and ghammaz;
3. `quantize(:rast)` and `mode_walk(:rast, ...)` route material through the
   existing modal-lens abstraction.

It does not model a performer's learned phrase vocabulary, regional
intonation, interaction with an audience, or the narrative judgment of an
improvised taqsim. The 24-EDO table is a reproducible computational
approximation. Scott Marcus's study of the
[interface between theory and practice in Arab intonation](https://doi.org/10.2307/834466)
is an important warning against treating a notational division as a complete
account of performed pitch.

## What you will make

The chapters move from a diagnostic line to a shaped study:

1. **[Hear the registered frame](./01-frame-and-tuning.md).** Route a
   chromatic source through Rast and inspect the result.
2. **[Write lower and upper areas](./02-phrases-and-poles.md).** Shape phrases
   around the lower jins, the ghammaz, and return.
3. **[Compare authored contour with a directed walk](./03-direction-and-sayr.md).**
   Use a seeded walk as a compositional sketch, then keep human control over
   the phrase.
4. **[Finish and evaluate the study](./04-complete-study.md).** Render,
   listen, and revise without mistaking technical validity for stylistic
   authority.

The complete source is
`examples/book/maqam-rast/04-complete-study.neu`. Every program shown in
these chapters is included from `examples/book/` and is parsed, scheduled,
and round-tripped by `cargo test -p neume-dsl --test book_examples`.

## Before you begin

Build the CLI once:

```text
cargo build -p neume-cli
```

Use headphones or monitors on which the middle register is easy to hear.
The built-in `pluck` preset is a neutral debugging voice, not a simulation
of an oud, qanun, or nay.

## Listening before coding

Read the [Maqam Rast entry](https://www.maqamworld.com/en/maqam/rast.php)
and listen to at least two of its linked performances before chapter 1.
Notice that Rast begins with Jins Rast on the tonic and commonly moves to an
upper Rast or Nahawand area. Then listen to the examples on
[MaqamWorld's improvised forms page](https://www.maqamworld.com/en/form/improv.php).
A taqsim follows a narrative arc with sections, cadences, and pauses. Keep
that evidence in mind when the deterministic walk in chapter 3 produces
legal but unpersuasive notes.

## Vocabulary used here

- *maqam* (plural *maqamat*): a melodic framework and practice;
- *jins* (plural *ajnas*): a small melodic unit from which maqamat are built;
- *tonic*: the principal point of resolution;
- *ghammaz*: an important secondary degree and common modulation point;
- *sayr*: the customary melodic course;
- *taqsim*: an instrumental improvisation guided by that framework.

For the structural roles of tonic and ghammaz, see
[MaqamWorld's jins overview](https://www.maqamworld.com/en/jins.php).

Continue to [Hear the registered frame](./01-frame-and-tuning.md).
