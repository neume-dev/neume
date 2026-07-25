# A Hindustani Yaman study

This tutorial builds one small Neume study in stages: a Yaman pitch frame, a sparse alap-like opening, a teental cycle with theka, a bound melodic section, and a restrained oscillation model. Follow the chapters in order. Each chapter adds one musical responsibility without discarding the abstractions established earlier.

The result is a computational study, not a claim to reproduce a Hindustani performance. Raga and tala are living practices learned through listening, imitation, correction, and long contact with musicians. Neume can make some structural choices explicit and repeatable. It cannot replace that training.

## What you will make

By the end, you will be able to:

- constrain a phrase with Neume's existing `yaman` modal frame;
- leave melodic space before introducing measured rhythm;
- declare the 16-matra `hindustani_teental` cycle;
- realize its skeletal tabla pattern with `theka_teental`;
- identify sam, tali, vibhag, and khali without treating khali as silence;
- use `kampita` as a named synthesis model while keeping it distinct from the broader and historically variable language of gamaka;
- explain what each Neume abstraction preserves and what it simplifies.

The tutorial uses five canonical programs. Every displayed Neume program is included from `examples/book/hindustani/`, so the text and the runnable source cannot drift apart.

## The route

| Chapter | Musical question | Neume abstraction |
| --- | --- | --- |
| [1. Establish a Yaman frame](01-yaman-frame.md) | Which pitches may enter this study? | `@scale 'yaman'`, `quantize(:yaman)` |
| [2. Make space for alap](02-alap-space.md) | How can a phrase unfold before tabla enters? | rests, a slow finite pattern |
| [3. Enter teental through theka](03-teental-theka.md) | How are cycle and drum realization kept distinct? | `@cycle hindustani_teental`, `punctuate(:theka_teental)` |
| [4. Bind melody and cycle](04-yaman-in-teental.md) | How do melody and tabla share one cyclic form? | parallel voices over existing pitch and rhythm models |
| [5. Treat oscillation as a model](05-kampita-study.md) | What does a named ornament mean in this renderer? | `ornament(:kampita, ...)` |

Allow about 15 minutes per chapter. Listen after every edit. The checkpoint questions matter more than reaching the final file quickly.

## A source and scope contract

The musical framing is anchored in academic and practitioner sources:

- The excerpt from *The Raga Guide* [hosted by the University of California, Irvine](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf) treats a raga as a dynamic tonal framework whose identity includes hierarchy, intonation, ornament, characteristic movement, and approach, not merely a scale. It also describes Yaman and the unfolding of alap.
- Amy Bauer's [UCI Hindustani music outline](https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf) distinguishes unmeasured and measured organization and gives teental's 4 + 4 + 4 + 4 grouping, clap and wave structure, and standard bol sequence.
- Michael Bakan's textbook chapter [hosted by UCI](https://music.arts.uci.edu/abauer/148_2018/readings/Bakan-world-music-traditions-transformations-Hindustani.pdf) distinguishes tala from theka and explains sam and khali through the performed hand-cycle.
- S. N. Ratanjankar's 1960 article, ["Gamakas in Hindusthani Music"](https://musicacademymadras.in/catalogue/files/journals/Vol.31_1960.PDF.pdf), documents a gap between broad theoretical gamaka classifications and modern Hindustani terminology.
- S. M. McIntosh's doctoral thesis record at [City Research Online](https://openaccess.city.ac.uk/id/eprint/8265/) explains why the English category "ornamentation" is itself inadequate for the melodic activity of khayal.

These links support the claims they accompany in the chapters. The text avoids presenting one notation, gharana, instrument, or artist's treatment as universal.

## Before you begin

You should already know how to parse, schedule, and render a `.neu` file. Use the playback setup from the earlier tutorials. A neutral synthesizer is enough for checking pitch and form, but its sound is not evidence of idiomatic raga performance. If your output device ignores pitch bend, the last chapter will not demonstrate the `kampita` model clearly.

Start with [Establish a Yaman frame](01-yaman-frame.md).
