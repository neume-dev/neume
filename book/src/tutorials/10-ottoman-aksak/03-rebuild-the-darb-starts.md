# 3. Rebuild the darb starts

Time budget: about fifteen minutes.

This chapter does not replace the named punctuation. It adds a second,
explicit analytical view using the existing `onsets` abstraction.

## The documented stroke starts

The Turkish Ministry of Education sequence is:

| Stroke | Duration in eighth units | Start phase |
| --- | ---: | ---: |
| DÜÜM | 2 | 0 |
| TE | 1 | 2 |
| KE | 1 | 3 |
| DÜÜM | 2 | 4 |
| TEEK | 2 | 6 |
| TEK | 1 | 8 |

The durations sum to nine. The start phases are 0, 2, 3, 4, 6, and 8. An open
research dataset for Ottoman-Turkish makam recordings independently describes
Aksak strokes on one-indexed beats 1, 3, 4, 5, 7, and 9
([CompMusic dataset](https://compmusic.upf.edu/node/345)).

## Run the six-start study

```neume
{{#include ../../../../examples/book/ottoman-aksak/02-six-darb-onsets.neu}}
```

```text
cargo run -p neume-cli -- play examples/book/ottoman-aksak/02-six-darb-onsets.neu
```

Each voice uses a nine-character Boolean ring:

- `dum_starts` marks phases 0 and 4.
- `te_start` marks phase 2.
- `ke_start` marks phase 3.
- `teek_start` marks phase 6.
- `tek_start` marks phase 8.

The voice names preserve the six labels while three generic General MIDI
pitches distinguish `dum`, `te`/`teek`, and `ke`/`tek` in this scaffold.
Those pitches are audible markers, not synthesized models of the named
Ottoman/Turkish hand strokes.

## What `onsets` preserves

`onsets` preserves the nine-phase carrier and the exact set of starts. The
active `@meter 9/8` and one-bar span make each phase one eighth note. Because
the mask is visible, you can audit a claimed stroke position without searching
through hand-authored MIDI events.

This is the same reason the codebase keeps an `OnsetSet` abstraction: set
operations, rotation, and realization should agree on one finite phase ring.

## What `onsets` discards

The lens gives every generated event one grid-step duration. Therefore this
example does **not** encode the long spellings DÜÜM and TEEK as held percussion
sounds. It also reduces hand technique, stress, timbral variation, and velvele
to simple MIDI notes and velocities.

Those omissions matter. The government source teaches strengths and stroke
spellings, not just indexes
([THM Teori ve Uygulaması](https://ogmmateryal.eba.gov.tr/kitap/guzel-sanatlar-lisesi/muzik/12/thm-teori-tsm/files/basic-html/page85.html)).
Treat this file as an onset scaffold for software verification.

## Hear the additive grouping separately

Now run:

```neume
{{#include ../../../../examples/book/ottoman-aksak/03-additive-grouping.neu}}
```

```text
cargo run -p neume-cli -- play examples/book/ottoman-aksak/03-additive-grouping.neu
```

`group_starts` marks phases 0, 2, 4, and 6. `final_three` fills phases 6, 7,
and 8 more quietly. Hear three short two-unit groups followed by one
three-unit group.

Compare the two files. The grouping study has four structural starts. The darb
study has six stroke starts. They share a nine-unit cycle, but they answer
different questions.

Continue to [Compose a bounded study](./04-compose-a-study.md).
