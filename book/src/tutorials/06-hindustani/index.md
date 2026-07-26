# Compose a Yaman sketch in teental

In this tutorial you will build a short electronic composition whose melodic
design is informed by Raag Yaman and whose measured section uses teental. It is
a listening and programming exercise, not a claim that a scheduler, fixed
tuning table, or synthesizer can reproduce a Hindustani performance.

That distinction shapes the tutorial. Darbar's practitioner-facing
[Yaman guide](https://darbar.org/raga/yaman/) identifies tivra Ma, Ga and Ni
as important tones and gives characteristic curved phrases including
`n R G`, `n R S`, and `P G R`. The scholarly introduction to
[*The Raga Guide*](https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf)
explains why a raga cannot be reduced to its pitch collection: hierarchy,
direction, characteristic approach, duration, intonation, and ornament all
participate in its identity. The examples therefore begin with a recurring
Ni-Re-Ga idea, leave rests around arrivals, move between tonal regions, and
return deliberately. They never run straight up and down the registered frame.

The rhythmic chapters follow Amy Bauer's
[UCI Hindustani music outline](https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf)
and Michael Bakan's
[Hindustani music chapter](https://music.arts.uci.edu/abauer/148_2018/readings/Bakan-world-music-traditions-transformations-Hindustani.pdf):
teental has sixteen matras in four vibhags; sam begins the first, khali begins
the third, and a theka realizes rather than defines the tala.

## What you will make

1. [Shape a Yaman motif](01-yaman-frame.md): make Ni-Re-Ga, Ga, and Ni
   perceptible as phrase functions rather than scale entries.
2. [Open the phrase](02-alap-space.md): create a sparse, tabla-free,
   alap-like finite opening.
3. [Hear teental as a relationship](03-teental-theka.md): align a cyclical
   melody with the registered theka and listen for sam.
4. [Compose a gat sketch](04-yaman-in-teental.md): develop, reach upward,
   and return over two teental cycles.
5. [Place oscillation inside a phrase](05-kampita-study.md): compare an
   ornamented phrase with its unornamented source.

Every score uses Neume's existing `yaman`, `sruti_22`,
`hindustani_teental`, `theka_teental`, and `kampita` abstractions. The
electronic ensemble uses `soft_lead` for a connected foreground line,
`ambient_drone` as a quiet tonal field, `micro_pluck` for a clear cyclical
landmark, and `kit :default` for named drum strokes. Those sounds identify
roles in a software mix; they do not emulate sitar, sarod, voice, tanpura, or
tabla.

## Begin by listening

Build the CLI once:

```text
cargo build -p neume-cli
```

Then start with [Shape a Yaman motif](01-yaman-frame.md). In every chapter,
play the current source before reading its explanation. Musical relationships
are easier to recognize when the code answers something you have already
heard.
