# 3. Pair Density with a Tempo Directive

Time budget: about thirty-five minutes.

You will combine the registered cycle punctuation, fixed-cycle density, and an `irama(2)` tempo directive in one schedulable study. This chapter is also an exercise in naming a model limitation precisely.

## What documented irama involves

Sumarsam's [irama analysis](https://sumarsam.faculty.wesleyan.edu/files/2023/01/2_Theorizing_About_Music.pdf) presents multiple density levels and says that transitions are carried by gradual tempo change followed by an increase or decrease in the density of elaborating instruments. Kendhang guides and establishes irama. The consequences extend beyond note density: a piece may change length, embellishment, playing style, melodic content, and mood. The text discusses named levels such as tanggung, dadi, wilet, and rangkep, while noting that each gendhing has limitations on which irama can be applied.

Neume's current `irama(level)` does much less. It preserves the input event stream and records a hold-shaped tempo directive with the given positive integer factor. The scheduler combines compatible voice directives into the composition BPM. Thus `@bpm 72` followed by `irama(2)` schedules at 144 BPM. It does not select tanggung, dadi, wilet, or rangkep. It does not create a gradual transition. It does not coordinate instrument technique.

Use the name as a prompt to model a relationship, not as permission to claim the entire theory.

## Write the complete study

Canonical file: [`examples/book/javanese/03-cycle-and-tempo-study.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/javanese/03-cycle-and-tempo-study.neu)

```neume
{{#include ../../../../examples/book/javanese/03-cycle-and-tempo-study.neu}}
```

Run:

```text
cargo run -p neume-cli -- parse examples/book/javanese/03-cycle-and-tempo-study.neu
```

The parser summary should report two buses and two voices. Because `parse` schedules the program, it will also reject invalid lens arguments or conflicting tempo directives.

## Follow the two pipelines

The `cycle` voice starts with an empty pattern and expands the named punctuation. Its purpose is formal orientation.

The `balungan` voice starts with an explicitly artificial MIDI seed. `laya(2, 1)` increases its density within that voice's active meter cycle. `irama(2)` leaves those events intact and contributes the factor-2 tempo directive.

The order is visible and meaningful:

1. derive a denser event stream;
2. retain that stream;
3. schedule it under the paired tempo factor.

The tempo factor is global at render time. If another voice declares `irama(3)`, Neume rejects the conflicting factors instead of silently letting two voices disagree about the transport. That safety property is valuable, but it is still software coordination rather than kendhang-led ensemble coordination.

## Compare the cycle and temporal flow

The punctuation registry and the tempo directive answer different questions. `punctuate` says where named structural strokes lie in a registered 32-phase form, which the scheduler fits to the voice span. `irama` changes how quickly scheduled time passes. `laya` changes how many transformed events occupy the melodic voice's active meter cycle. The punctuation and melodic voices align because both occupy the same declared span; their lens contexts do not share one registered cycle object.

Keeping these operations separate is useful. A future performance model can coordinate them explicitly, perhaps with a transition cue that changes tempo and density at a certified boundary. If one opaque “gamelan” preset tried to do everything, users could not inspect which formal, temporal, or melodic relationship produced a result.

The [Smithsonian notes](https://asia-archive.si.edu/podcast/javanese-gamelan-music/) describe how cycles may slow down or speed up while formal organization remains intelligible. This program preserves that conceptual separation in a highly simplified way: punctuation is a pointed form, density is a lens, and tempo is a directive.

## Do not map integers to named irama levels

It is tempting to write “`irama(2)` means irama dadi” or “factor 4 means wilet.” Do not do that. The implementation stores a numeric tempo multiplier. Sumarsam's named levels involve relationships among pulse, balungan, elaborating parts, drumming, technique, and repertorial possibility. A raw multiplier lacks the information required for a responsible mapping.

The direction can also mislead. In documented practice, a transition to a denser elaborating relationship may be associated with slowing the balungan pulse while faster layers fill the expanded space. Neume's `irama(2)` directly doubles the scheduled BPM. This canonical file therefore demonstrates composition of existing mechanisms, not a transcription of that transition.

If Neume later gains named Javanese irama levels, the right implementation should preserve the existing `laya` and tempo-directive abstractions underneath, then add validated coordination and tradition-specific constraints. The tutorial's separation makes that extension possible.

## State the limitations with the work

This study omits:

- ensemble-specific tuning and acoustic beating;
- pathet and repertory-specific melodic identity;
- kendhang patterns, leadership, and transition cues;
- instrument-specific elaboration and damping;
- vocal practice, dance, theater, ceremony, and social setting;
- differences among Javanese regions, ensembles, teachers, and pieces;
- the many gongan structures beyond the registry's single 32-pulse scaffold.

These are not small rendering defects. They are much of what makes the music meaningful. The program is useful because its claim is narrow and testable: it wires three existing Neume abstractions into a deterministic timing study.

## A listening and inspection workflow

Use the program in three passes:

1. Mute the melodic voice and count the registered punctuation hierarchy.
2. Mute the punctuation voice and hear the transformed seed as a density exercise.
3. Hear both together and notice that cycle location, event density, and tempo are independent coordinates.

Then return to the [Smithsonian performance](https://asia-archive.si.edu/podcast/javanese-gamelan-music/) and listen for what the model leaves out: melodic strands, kendhang cues, changes of density and mood, instrumental color, decay, and collective timing. That comparison is the tutorial's real completion criterion.

## Where to go next

The most responsible code extension is a new authenticated study with a named source, not a larger generic pattern. The most responsible musical extension is study with practitioners. For a contrasting software abstraction from a different Indonesian tradition, continue to [Balinese Kotekan](../08-balinese-kotekan/index.md), where complementary roles rather than Javanese gongan punctuation are the central operation.
