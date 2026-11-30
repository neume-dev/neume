# Distribute the same figure across four roles

We can keep the eight notes and share them among four voices.
I'll give each player two attacks by using `kotekan_empat`.
Add the two destination instruments from the example file, then
replace the two original voices with the four below.

```neume
{{#include ../../../../examples/book/balinese/lesson-02-four-parts.neu:roles}}
```

Take out `third_part` for one listen. We gave that player two
of the eight slots, so you should hear two gaps. Bring it back
and see if you can still pick out its two notes in the full
figure. This rule works by slot position. Christiana and Adi
discuss *ngempat* in relation to its pitch materials and how it
follows the core melody.
[Christiana and Adi, *Garap Kotekan Gamelan Bali*](https://jurnal.isbi.ac.id/index.php/Prosiding/article/download/3167/1787)

```sh
neume play examples/book/balinese/lesson-02-four-parts.neu --output /tmp/lesson-02-four-parts.wav --seconds 3
```

## Full scores

- [Four Threads, One Flower](https://github.com/neume-lang/neume/blob/main/examples/book/balinese/02-four-role-partition.neu)

[Put a slower line under those attacks](03-core-melody-and-limits.md).
