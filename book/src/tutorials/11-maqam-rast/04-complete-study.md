# Keep the return audible in an arrangement

If we hear the same departure and return twice, it should
be easier to follow the changes against a recurring drum
part. Increase `@bars` to eight and apply `repeat(2)` to
the whole four-bar melody. For the drums, use the same
`punctuation` constructor from the teental exercise with
the named maqsum pattern.

```neume
{{#include ../../../../examples/book/maqam-rast/lesson-04-arrange.neu:drum}}
```

Give each of the four-bar statements a section name. Now
follow the plucked line down to `^1` twice. If the drums
cover that note, compare a pass without them and bring
their gain up from there until both parts are audible.
In the longer example I've used a breathier sound in the
answer and kept the plucked return as a point of reference.

```sh
neume play examples/book/maqam-rast/lesson-04-arrange.neu --output /tmp/lesson-04-arrange.wav --seconds 27
```

## Full scores

- [Eight-bar Rast electronic study](https://github.com/neume-lang/neume/blob/main/examples/book/maqam-rast/04-complete-study.neu)

[Work with pitch classes and their order](../13-serial/index.md).
