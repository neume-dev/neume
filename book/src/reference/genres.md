# Genre registry

`neume_genres::GENRES`. Print one with `neume genres show NAME`.

| Name | Pinned axes |
|---|---|
| `ambient` | form, interaction, groove |
| `ambient_techno` | rhythm, form, interaction, groove |
| `balinese_kebyar` | pitch, rhythm, form, motif, interaction |
| `carnatic` | pitch, rhythm, form, motif |
| `coleman_axis` | (parameter bindings only) |
| `concrete_schaeffer` | pitch, rhythm, form, motif, timbre |
| `drone` | interaction, timbre, control |
| `free_atonal` | pitch, rhythm, form, motif |
| `generative` | control |
| `graphic_indeterminate` | pitch, rhythm, form, motif |
| `hindustani` | pitch, rhythm, form, motif |
| `javanese_gendhing` | pitch, rhythm, form, motif, interaction |
| `minimalism_processual` | interaction, control |
| `spectral` | pitch, rhythm, form, motif, timbre |
| `stochastic_xenakis` | pitch, rhythm, form, motif, control |
| `techno` | rhythm, interaction, groove |
| `voice_leading_focus` | interaction |
| `western_12tet` | pitch, rhythm, form, motif |
| `western_24edo` | pitch, rhythm, form, motif |
| `western_just` | pitch, rhythm, form, motif |

`ambient_techno` is a pre-composed pushout of `ambient` and `techno`.

## Composition

`compose_genres(names, result_name, policy)` walks the `refines` closure depth-first, deduplicates in encounter order, and folds left-to-right under right-takes-precedence. Cycles error; diamonds are fine.
