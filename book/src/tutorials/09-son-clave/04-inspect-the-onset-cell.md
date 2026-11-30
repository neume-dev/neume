# Bring in a response

Suppose one player starts a phrase and another finishes it. We
can write both parts in one pattern and give each player some of
its attacks. In this example the players are two synth voices.
`call_response` is the *role scheme* that assigns the attacks.
Listen to either synth first and then to the two together.

```neume
{{#include ../../../../examples/book/son-clave/lesson-04-response.neu:exchange}}
```

I'll add a bell that enters after the first two bars. We can
do this the same way we delayed the kick's return in the
[microhouse arrangement](../03-microhouse/05-arrangement.md), by
putting rests before its part. The second section starts at
bar 2 (counting from 0), just where the bell runs out of rests.

```neume
{{#include ../../../../examples/book/son-clave/lesson-04-response.neu:bell}}
```

Try following the bass through the bell's first entrance. The
texture changes while the repeating bass and clave carry on.
In the longer example I've used that kind of contrast between
the sections marked *canto* and *montuno*. For what singers do in
pregón and coro, listen to how the repeated answer relates to the
sung language and phrasing.
[Manuel 2009](https://academicworks.cuny.edu/jj_pubs/315/) ·
[Smithsonian Folkways lesson](https://slides.com/smithsonianfolkways/music-of-puerto-rico-09-notes/fullscreen)

```sh
neume play examples/book/son-clave/lesson-04-response.neu --output /tmp/lesson-04-response.wav --seconds 11
```

## Full scores

- [Eight-bar canto and montuno study](https://github.com/neume-lang/neume/blob/main/examples/book/son-clave/04-onset-map.neu)

[Compose with a cycle whose groups have unequal lengths](../10-ottoman-aksak/index.md).

[Compose with a cycle whose groups have unequal lengths](../10-ottoman-aksak/index.md).

[Compose with a cycle whose groups have unequal lengths](../10-ottoman-aksak/index.md).

[Compose with a cycle whose groups have unequal lengths](../10-ottoman-aksak/index.md).
