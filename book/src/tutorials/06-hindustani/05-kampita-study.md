# Treat oscillation as a model

The last chapter adds pitch movement around sustained events. It also draws the tutorial's most important terminology boundary: Neume's `kampita` lens is a specific synthesis algorithm, not a universal definition of Hindustani gamak.

## Start with the terminology problem

In the introductory notation to [*The Raga Guide*](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf), meend, andolan, murki, kan, and gamak name different kinds of melodic linkage or embellishment. The same text stresses that what occurs between notes can be as important as the nominal notes and may help define a raga's character.

Historical terminology is not stable across treatises and present-day practice. S. N. Ratanjankar's 1960 ["Gamakas in Hindusthani Music"](https://musicacademymadras.in/catalogue/files/journals/Vol.31_1960.PDF.pdf) reports that theoretical sources used gamaka as a broad category including names such as kampita, while modern Hindustani musicians used gamak more narrowly for a forceful accent or shaken passage and used other terms for other graces. Ratanjankar identifies kampita historically as a slower shake within one classification, but also says those technical names had fallen out of ordinary Hindustani use.

S. M. McIntosh's [doctoral thesis record](https://openaccess.city.ac.uk/id/eprint/8265/) makes the broader methodological point: "ornamentation" is inadequate if it suggests decoration added to an otherwise complete melody. Melodic movement participates in forming raga expression itself.

For this reason, the example is called a `Kampita Model Study`. It does not relabel the output as a definitive Hindustani gamak.

## Run the pitch-bend study

```neume
{{#include ../../../../examples/book/hindustani/05-kampita-study.neu}}
```

The voice passes through three stages:

1. the source pattern establishes sparse host notes;
2. `quantize(:yaman)` keeps those notes in Neume's Yaman frame;
3. `ornament(:kampita, depth=1, rate=5)` generates oscillating pitch-bend events around each host note.

`depth` is interpreted through the active tuning table rather than as a hard-coded equal-tempered semitone. `rate` controls the algorithm's oscillation rate. The renderer resets pitch bend to neutral at the end of each host event.

Listen on a pitch-bend-capable instrument. If the result sounds like repeated attacks with no pitch motion, verify your synth and channel configuration before changing the Neume source.

## Compare plain and processed sound

Make a temporary copy and remove only the final ornament lens. Render the plain version, then restore the lens and render again.

Ask:

- Does the oscillation clarify the sustained event or overwhelm it?
- Does one `rate` feel equally suitable on every pitch and duration?
- Does constant depth erase distinctions that a performer would shape differently?
- Is the gesture a phrase-level decision or merely an effect applied everywhere?

The last question is crucial. A uniform post-processing lens can demonstrate a mechanism, but raga-specific melodic movement depends on tone, direction, context, register, duration, instrument, and style.

## Adjust one parameter at a time

In a temporary copy:

1. Change `rate=5` to `rate=3`.
2. Parse, schedule, and listen.
3. Restore `rate=5`.
4. Change `depth=1` to `depth=0.5`.
5. Compare again.

Do not search for one universally "correct" setting. The experiment teaches parameter sensitivity. The scholarly sources give you a reason to resist mapping one numeric preset onto an entire tradition.

## Why tuning does not solve intonation

`@tuning 'sruti_22'` lets the ornament derive unequal interval distances from a registered table. That is more expressive than assuming every degree step has the same size. It still does not transcribe an artist's intonation.

[*The Raga Guide*](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf) notes that pitch positions can vary by raga and musician. Intonation is also shaped dynamically by approach and melodic context. A static table plus sinusoidal bends captures only a small computational surface.

## What Neume models

Neume models:

- a named, reusable `kampita` lens;
- deterministic pitch-bend generation around host notes;
- depth interpreted through the selected tuning table;
- adjustable oscillation rate;
- a neutral bend reset after each gesture;
- composition with the existing Yaman frame.

Neume simplifies:

- a historically variable term into one registry name;
- complex tone-specific movement into a regular oscillation;
- performer-controlled onset, acceleration, asymmetry, and release into two parameters;
- acoustic and vocal technique into MIDI pitch bend;
- raga-specific expression into uniform event processing.

## Final listening pass

Play the five canonical examples in order:

1. the dense pitch-frame demonstration;
2. the sparse alap-like opening;
3. teental and its theka;
4. melody and tabla sharing the cycle;
5. the isolated oscillation model.

Then summarize the model in five sentences:

- Yaman is more than the registered frame.
- Alap is more than slow notes without drums.
- Teental is more than a 16-slot loop.
- Theka outlines tala but is not identical to it.
- `kampita` is a renderer abstraction, not a universal definition of gamaka.

If those distinctions remain audible and explicit in your next composition, this tutorial has done its job.
