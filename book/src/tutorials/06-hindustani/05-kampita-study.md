# Place oscillation inside a phrase

The phrase gives us Ga as a place to arrive. I want to
compare holding it steady with moving around it for the same
duration. We'll use `ornament` to add that motion to the
pitches from the last lesson.

```neume
{{#include ../../../../examples/book/hindustani/lesson-05-oscillation.neu:ornament}}
```

The registered `:kampita` model produces pitch bends. Render
once as written and once with only the ornament removed.
Ga in the opening and Sa at the beginning of the answer give
you time to hear the pitch move more than once. Then vary
`rate` while holding `depth` fixed. This changes how often
the bend recurs while the same note occupies the same slot.

Using one oscillation lets us isolate that change. Ratanjankar
discusses several uses of gamaka terminology. For a discussion
of how melodic motion can help define a tone in khayal, see
McIntosh.
[Ratanjankar, *Gamakas in Hindusthani Music*](https://musicacademymadras.in/catalogue/files/journals/Vol.31_1960.PDF.pdf) ·
[McIntosh, doctoral research](https://openaccess.city.ac.uk/id/eprint/8265/)

```sh
neume play examples/book/hindustani/lesson-05-oscillation.neu --output /tmp/lesson-05-oscillation.wav --seconds 24
```

## Full scores

- [Oscillation study with drone](https://github.com/neume-lang/neume/blob/main/examples/book/hindustani/05-kampita-study.neu)

[Build a Rast phrase around two points of emphasis](../11-maqam-rast/index.md).
