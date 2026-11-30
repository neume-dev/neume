# Compare two interval inventories

Our set has one pair at each distance from one to six. Does that tell
us which notes it contains? We can change the last two classes from `4, 6`
to `3, 7` and still get the same counts. To check, try making the six pairs
from `[0, 1, 3, 7]` as you did for `[0, 1, 4, 6]`.

Add `set_class_relations` to the import and compare the sets.

```neume
other = pitch_class_set([0, 1, 3, 7])
relation = set_class_relations(members, other=other)
```

We call the sets *Z-related* because they share an interval-class vector
and neither transposition nor inversion carries one to the other. If you
play the classes in the order written, the first step is a semitone in
both, though the second is three semitones in the original and two in
`other`. The vector counts pairs regardless of how we order the notes.

When we play `source`, I'd like to hear two groups of two. A *partition*
of lengths `[2, 2]` puts the break between `1` and `4`. Try counting the
positions with `[1, 3]` instead. The break now comes between `0` and `1`.
We'll keep `[2, 2]` for the phrase on the next page.
[Give the series a register and rhythm](04-compose-and-verify.md)
