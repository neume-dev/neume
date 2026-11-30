# Compose genres with default-mediated merge

Suppose two genre records set the same field, and we want the value
from the second record. Use `genres compose` in that order. I'll use
`techno` and `dub` so we can compare two existing descriptions.

```console
neume genres show techno
neume genres show dub
neume genres compose techno dub
```

## Choose a policy

Look at the description in the last result. The default, `take_right`,
uses the later value when the scalar values disagree. Run the command
again with `take_left` to keep the earlier one.

```console
neume genres compose techno dub --policy take_left
neume genres compose techno dub --policy error
```

The second command reports the first unequal conflict. Policies
`mean_numeric`, `min_numeric`, and `max_numeric` only handle numeric
conflicts. The two descriptions are strings, so they cause an error
under those policies.

## Inspect the result

The result is JSON on standard output. It has the name `techno + dub`
unless you pass `--name`. To make the new record available to a later
lookup, register it in your application. The CLI leaves each original
entry in the registry as it found it.

## Programmatic API

`compose_registered` uses the default. Use `merge_with_policy` when a
caller needs to select the policy or supply the name.

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:compose_genres}}
```

## In a `.neu` file

If all you want is to put a pulse and a skank in the same section,
import the source modules. Copy `examples/modules/genres` beside the
score, then choose the recipes you want on each axis.

```neume
import 'genres/techno'
import 'genres/dub'

theory pitch  : dorian
theory rhythm : four_on_floor

section 'blend' bars 0..4 voices [techno_pulse, dub_skank]
```

[Genre reference](../reference/genres.md) ·
[Recipe reference](../reference/recipes.md) ·
[Genre merge algebra](../explanation/genre-merge.md) ·
[Recipe sections and merge](../explanation/recipe-section-merge.md)
