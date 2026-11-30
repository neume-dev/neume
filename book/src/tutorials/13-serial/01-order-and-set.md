# Distinguish order from membership

A *pitch class* groups pitches an octave apart. I'll write C as `0`
and count up in semitones, so that E is `4` whether we play it just above
middle C or an octave higher. Let's store the same four classes twice
in `series.neu`.

```neume
use org.neume.theory.pitch_class_set_serial exposing [ordered_series, pitch_class_set, interval_class_vector]

source = ordered_series([0, 1, 4, 6])
members = pitch_class_set([0, 1, 4, 6])
```

Imagine appending another `0` to the arrays. The series would have five
positions. The set would still have four members, since the C at the end
is a member already. Keep the original four entries and count the
intervals between the members.

```neume
intervals = interval_class_vector(members)
```

To make the *interval-class vector*, we take each unordered pair and
measure the shorter distance around the twelve classes. For instance,
go from C to F sharp and you get six semitones either way. Go from E to
F sharp and the shorter distance is two. If you list all six pairs,
you'll get each distance from one to six exactly once.

Use `neume check series.neu` to check the bindings. On the next page we'll
use `source` so we can see what happens to each particular position.
[Change a series one position at a time](02-row-forms.md)
