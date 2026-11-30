# Add a walking bass

Now let's give the roots back to the bass and write a way to get from
one to the next. A *figuration cell* is a short rhythmic pattern that
we can fill with notes. The bass plan can use the current chord to
choose some of those notes and the following chord to choose others.

Add `walking_bass_plan` to the import. I want room for this part below
the keyboard, so I'll give it a lower range and keep the keyboard part
we just wrote.

```neume
bus bass : synth 'bass'
walking = walking_bass_plan(changes, low=36, high=57, accent=82, main=74, ghost=60, maximum_candidates=24)
voice walk on bass = walking
```

```sh
neume play examples/book/tonal-jazz-keyboard/03-add-walking-bass.neu \
  --output cadence-with-bass.wav --seconds 7
neume inspect source-provenance examples/book/tonal-jazz-keyboard/03-add-walking-bass.neu \
  --binding walking --position 1 --detail expanded
```

At position 1, the bass starts on MIDI 43 (G). Listen to the first
change with and without `walk`. In the version with bass you can hear
the change of root even though the four keyboard notes are the same.

In the longer study I put some attacks on a triplet grid. If you want
to listen for how swing differs from that grid in actual performances,
Friberg and Sundström compare the timings of performances at different
tempos. [Friberg and Sundström on swing ratios and ensemble timing](https://doi.org/10.1525/mp.2002.19.3.333)

[Previous, choose voicings](02-global-voicing.md) ·
[Next, add a melody and listen](04-render-and-listen.md)
