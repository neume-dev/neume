# Son clave as a two-sided cycle

Time budget: about fifty minutes, divided into four short chapters.

This tutorial builds a small listening laboratory for Cuban son clave. You will
hear the named 3-2 and 2-3 orientations, mark the boundary between their two
sides, and then spell a five-onset analytical cell with Neume's Boolean onset
abstraction. The goal is not to generate a generic "Latin groove." It is to learn
one precise rhythmic relationship and to keep its cultural and technical limits
visible.

The [UNESCO description of Cuban son](https://ich.unesco.org/en/RL/the-practice-of-cuban-son-02299)
treats son as a music-and-dance practice transmitted through families,
ensembles, schools, and community life. A five-stroke program cannot stand in
for that practice. Peter Manuel's study of early sources also describes clave as
one structural principle among duet textures, syncopations, refrains, dance, and
the song-to-montuno form, not as a complete definition of son
([Manuel, *From Contradanza to Son*](https://academicworks.cuny.edu/jj_pubs/315/)).

## What you will learn

By the end you will be able to:

1. Explain why 3-2 and 2-3 name an orientation of a two-sided cycle.
2. Select Neume's existing `son_clave_3_2` and `son_clave_2_3`
   punctuations without rebuilding their registry data.
3. Use an explicit 16-phase `onsets` mask when the phases themselves are the
   object of study.
4. State what the examples do not model: ensemble alignment, dance, timbre,
   local phrasing practice, and the many distinct Cuban and Afro-diasporic
   timeline traditions.

## Prerequisites

You should have built the workspace and completed
[Your first sound](../01-first-sound.md). A MIDI or audio editor is helpful for
looking at the exported event positions, but it is not required.

All runnable files live in `examples/book/son-clave/`. The chapters include
those files directly, so the code you read is the code the test commands run.

## The route

1. **[Hear the two sides](./01-hear-the-two-sides.md)** introduces orientation
   and auditions the two named registry entries.
2. **[Use the punctuation registry](./02-use-the-registry.md)** follows the
   data from a name to the existing `CycleForm` and `punctuate` lens.
3. **[Mark orientation](./03-mark-orientation.md)** adds audible side
   boundaries without pretending they are a son accompaniment.
4. **[Inspect the onset cell](./04-inspect-the-onset-cell.md)** uses `onsets`
   for a compact analytical representation and closes with explicit limits.

## A source-aware vocabulary

This tutorial uses *son clave* for the named Cuban son pattern and *side* for
the three-onset and two-onset portions. It does not use *Afro-Cuban* as a
catch-all for every Cuban rhythm. Juan Diego Díaz argues that clave theories
are plural, localized, embodied, and revised by practitioners rather than one
universal rulebook
([Díaz, “From Clave Ethnotheory to Clave Theories”](https://doi.org/10.5406/21567417.68.2.05)).
That warning binds the examples here.

For a formal study of direction and alignment, see Mehmet Vurkaç's
[“A Cross-Cultural Grammar for Temporal Harmony in Afro-Latin Musics”](https://journals.library.columbia.edu/index.php/currentmusicology/article/view/5234).
Use that broader comparative proposal as scholarship, not as permission to
rename unlike traditions as interchangeable claves.

## The representation used here

The examples use one 4/4 bar divided into sixteen phases as a compact
analytical cycle. This is equivalent to a common cut-time presentation in which
the cycle is heard as two sides. The code's side boundary is phase 8. A
different notation can spread the same relationship across two written bars.
The important point is the orientation of the musical phrase against the
cycle, not the typography of the barline.

Continue to [Hear the two sides](./01-hear-the-two-sides.md).
