# Your first track

An *arrangement* tells several voices when to play on a shared
timeline. We'll keep the kick from the first example, add hats, a
snare, and a bass, and use one section to tell the scheduler when all
four voices play.
[Your first sound](01-first-sound.md)

## Give the voices targets

Create `first_track.neu` with the following beginning.

```neume
@bpm 124
@key 'A minor'
@seed 42

percussion drums = kit :default
instrument bass = synth :bass
```

The percussion target gives us named kit sounds, and the pitched
instrument chooses a bass preset. We'll use `@seed 42` when we vary the
timing. For now, you can check that the declarations parse with
`neume parse first_track.neu`.

## Fill the bar

Append these voices and their section.

```neume
voice kick  on drums = "bd ~ bd ~"
voice snare on drums = "~ sd ~ sd"
voice hat   on drums = "hh*8"

section 'main' bars 0..16 voices [kick, snare, hat]
```

The kick plays beats 1 and 3, and the snare fills beats 2 and 4. The
`*8` repeats one hat token eight times across the bar. I’ll use this
three-voice pattern as a reference when we change the timing later.

```console
neume play first_track.neu --output drums.wav --seconds 4
```

Before the section, add the bass line. Then include `bass` in the
section's voice list.

```neume
voice bass on bass = "a2 ~ a2 ~ c3 ~ a2 ~ e3 ~ a2 ~ g2 ~ a2 ~"
```

Each of the 16 slots is one sixteenth note in this bar. The line uses A
as its recurring pitch and moves through C, E, and G.

## Move a few events

A *pattern transform* takes events already in time and changes them.
We'll begin with `humanize(8, 4)` on the bass. It varies the onset by up
to eight ticks and velocity by up to four units. At 124 BPM and 480
ticks per quarter note, eight ticks are about 8 milliseconds. Its
random stream comes from the root seed and the transform's position in
the composition, so the same source produces the same variation.

For the hats, use `swing(7, 240)` first. Each eighth note is 240 ticks
here, so we use that grid to delay alternate hats before adding the
smaller timing variation.

## Render the complete track

```neume
@bpm 124
@key 'A minor'
@seed 42

percussion drums = kit :default
instrument bass = synth :bass

voice kick  on drums = "bd ~ bd ~"
voice snare on drums = "~ sd ~ sd"
voice hat   on drums = "hh*8" |> swing(7, 240) |> humanize(4, 3)
voice bass  on bass  = "a2 ~ a2 ~ c3 ~ a2 ~ e3 ~ a2 ~ g2 ~ a2 ~" |> humanize(8, 4)

section 'main' bars 0..16 voices [kick, snare, hat, bass]
```

```console
neume play first_track.neu --output first_track.wav --seconds 32
```

Render a second copy with the transform chains removed. Can you hear
which hats move relative to the snare? If the difference is hard to hear,
raise the swing amount for one comparison. The kick and snare give us a
reference throughout.

In the next study, we'll keep this idea of independent voices and give
them different roles across a longer arrangement.
[Microhouse in D Dorian](03-microhouse/index.md) · [Transform catalogue](../reference/transforms.md) · [Composition operators](../reference/composition-operators.md)
