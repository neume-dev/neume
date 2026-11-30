# Fill in the inner voices

Suppose we find two ways to put notes between the bass and soprano
in the first chord. Which one should we use? A line that fits this
chord has to get to the next one as well. The search compares paths
through the positions, charging for pitch movement when the rules
allow a transition.

Add `satb_plan` and `satb` to the import. Use our `frames`, `domains`,
and `authorship` bindings as before and replace the two literal
voices with this plan and its realized voice. `maximum_candidates`
bounds the work at each position.

```neume
canticle = satb_plan(frames, ranges=domains, anchors=authorship, rules=:chorale, motion_weight=2, maximum_candidates=4096)
realized = realize(canticle, with=satb(), seed=3390512158)
voice ensemble on choir = realized
```

```sh
neume play examples/book/satb-counterpoint/03-realize-two-frames.neu \
  --output canticle-four-parts.wav --seconds 4
neume inspect source-provenance examples/book/satb-counterpoint/03-realize-two-frames.neu \
  --binding realized --position 1 --detail expanded
```

In the report, find the four `assignment` lines. The soprano's `74`
and the bass's `47` are the notes we gave it. The search put G in the
alto and in the tenor at different octaves (`67` and `55`). Try
following the upper G through the change to the second chord. You
can inspect position zero to see what was there in the first chord.

To see what happens when two requirements conflict, change the
soprano anchor at position 1 to `73` in a copy and run the inspection
again. C sharp has pitch class `1`, which is absent from that frame.
The error names the voice, pitch, and position so you know which
anchor or frame to reconsider.

[Previous, hold on to the outer voices](02-anchors-and-rules.md) ·
[Next, shape the longer study for listening](04-render-and-listen.md)
