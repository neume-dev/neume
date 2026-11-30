# Make the transition together

We asked the upper player to stay at twice the middle player's
density in the last exercise. Now I want to hear how they get
there together. I'll start them at the same density and let
the tempo fall while the upper part fits more notes into each
bar. A *transition profile* gives the parts a common timing for
those changes.

```neume
{{#include ../../../../examples/book/javanese/lesson-03-transition.neu:boundary}}
```

The punctuation takes the `:boundary` role, which gives it an
accent change. The upper line takes `:elaboration`, which
changes its density. Here I'm letting the profile do the work
we assigned directly to `laya` before. I give a new part an
authored phrase across the span and use `:melodic_direction`
to bring it in at the transition.

```neume
{{#include ../../../../examples/book/javanese/lesson-03-transition.neu:elaboration}}
```

Finally, the cue part plays in the last slot of the third bar
and at the start of the fourth and sixth bars (counting from
1). Listen to just that part once if you have trouble picking
out the cue under the full texture.

```neume
{{#include ../../../../examples/book/javanese/lesson-03-transition.neu:cue}}
```

Now listen around the first cue. You'll hear the answering
part enter in the fourth bar. The upper line goes through
ratios of 3/2 and 2/1 as the tempo moves from 92 toward 69
BPM. We can hear when these changes happen because the
example puts their timing in one place. Sumarsam describes
how the players bring about changes in *irama* in an ensemble.
[Sumarsam, *Temporal and Density Flow*](https://sumarsam.faculty.wesleyan.edu/files/2023/01/4_Temporal_and_Density_Flow.pdf)

```sh
neume play examples/book/javanese/lesson-03-transition.neu --output /tmp/lesson-03-transition.wav --seconds 28
```

## Full scores

- [Returning Light](https://github.com/neume-lang/neume/blob/main/examples/book/javanese/03-cycle-and-tempo-study.neu)

[Use a faster figure to make complementary parts](../08-balinese-kotekan/index.md).
