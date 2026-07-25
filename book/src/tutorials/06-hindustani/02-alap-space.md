# Make space for alap

Now you will turn the dense pitch-frame demonstration into a slower, sparse opening. The goal is not to simulate a complete alap. It is to learn what must be absent before a measured cycle enters.

## Alap is an unfolding, not a slow beat

The performance overview in [*The Raga Guide*](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf) describes alap as a non-metrical introduction without rhythmic accompaniment. Its account of dhrupad alap emphasizes methodical exploration of distinct phrases and movements across registers. Amy Bauer's [UCI outline](https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf) places this on the unbound side of a basic distinction: unmeasured organization versus measured organization.

That does not mean "random timing." A performer still shapes duration, breath, arrival, tension, and return. It means the phrase is not yet bound to a repeating tala cycle.

Neume's finite event scheduler needs explicit positions and durations. The following example therefore uses a slow grid as a rendering scaffold while withholding tabla and leaving many slots empty. It is an alap-like coding exercise, not a literal model of non-metrical performance.

## Run the sparse opening

```neume
{{#include ../../../../examples/book/hindustani/02-alap-space.neu}}
```

Listen for the effect of the `~` tokens. They are rests in Neume's source pattern. Here they create room around isolated pitches and short connections. They do not make the scheduler genuinely free of meter.

Compare this file with the first chapter:

- the `yaman` frame is still selected;
- the `sruti_22` tuning model is still selected;
- the same explicit `quantize(:yaman)` lens is still wired;
- tempo drops from 72 to 48;
- the study spans two bars;
- density decreases sharply.

The abstractions that still serve the piece remain in place. Only the source pattern and pacing change.

## Shape a small arc

Read the pitches in three groups:

1. `59 ~ 62 ~ 64 66 ~ 67`
2. `~ 66 64 ~ 62`
3. `~ 59 ~`

The first group rises, the second turns back, and the third leaves a final space. This is not offered as canonical Yaman grammar. It is a compositional scaffold that makes direction and breath audible.

Try one controlled experiment in a temporary copy:

1. Replace the first rest after `59` with a repeated `59`.
2. Render and compare the opening.
3. Restore the rest.
4. Replace the rest before the final `59` with a repeated `62`.
5. Compare the sense of return.

The exercise shows why rests should be treated as phrase decisions, not simply missing data.

## Listen with a performance reference

When possible, compare your structural sketch with a full alap by a trained performer. Darbar's concert archive describes [Rahul Sharma's opening alap](https://player.darbar.org/full-concerts/videos/dch305-df2009-rahul-sharma-director-s-cut) as rhythmless before a subtle pulse appears in jor and accelerates in jhala. Focus on the change of rhythmic organization rather than copying surface durations.

Ask:

- Can you hear phrases gathering and releasing energy without tabla?
- Does a sustained tone feel static, or does its internal movement keep changing?
- When pulse becomes perceptible, is that the same event as tabla entering?

These questions reveal several dimensions that a row of MIDI events omits.

## What Neume models

Neume models:

- a finite, reproducible sequence with explicit silence;
- a slow temporal scaffold for listening to phrase density;
- preservation of the Yaman pitch-frame projection from chapter 1;
- clean separation between a melodic voice and the tabla voice that will be added later.

Neume simplifies:

- non-metrical time into equal scheduler slots;
- responsive, elastic duration into a fixed program;
- continuous melodic connection into discrete note events;
- the long-form development of register and raga identity into a short arc;
- the musician's relationship to drone, breath, resonance, and audience.

Do not label every slow, percussion-free loop "alap." In this tutorial, the word names a listening goal and formal position. The program approximates just two properties: no tabla accompaniment and spacious melodic unfolding.

## Checkpoint

Mute your display or look away from the source while it plays. If you can hear a sparse rise and return without hearing a repeating drum cycle, the code is doing its limited job.

Next, [enter teental through theka](03-teental-theka.md).
