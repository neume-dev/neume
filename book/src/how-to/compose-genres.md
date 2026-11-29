# Compose genres with default-mediated merge

We'll combine two registered bundles, `techno` and `dub`. Start by
looking up each record, then see what survives the merge.

```text
neume genres show techno
neume genres show dub
neume genres compose techno dub
```

Output is a JSON description of the resulting transient `Genre`, with scalar conflicts resolved by the default `take_right` policy.

## Choose a policy

```text
neume genres compose techno dub --policy take_right
neume genres compose techno dub --policy take_left
```

At a scalar conflict, `take_right` chooses the later value and
`take_left` keeps the earlier one. Try `--policy error` to see the
first unequal conflict. The numeric policies `mean_numeric`,
`min_numeric`, and `max_numeric` require numeric values at every
conflict. They report an error for these bundles because the genre
descriptions conflict.

## Inspect the result

The compose command prints the result directly. It does not mutate the registry, so a later `genres show` command cannot retrieve it unless application code registers it separately. The default name is the input names joined with ` + `; `--name` supplies another name.

## Programmatic API

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:compose_genres}}
```

`compose_registered` uses the default `take_right` policy.
`merge_with_policy` shows explicit lookup, result naming, and policy
selection.

## In a `.neu` file

To combine reusable material in source, import the two source modules
and select registered recipe names on the axes you want. For example,
copy the checkout's `examples/modules/genres` directory next to your
piece. The two imports below supply the kick pulse and the offbeat
skank used by the section.

```neume
import 'genres/techno'
import 'genres/dub'

theory pitch  : dorian
theory rhythm : four_on_floor

section 'blend' bars 0..4 voices [techno_pulse, dub_skank]
```

Use the Rust API to serialize or register a returned `Genre` for
reuse in an embedding application.

## See also

- [Reference: genres](../reference/genres.md)
- [Reference: recipes](../reference/recipes.md)
- [Explanation: genre merge algebra](../explanation/genre-merge.md)
- [Explanation: recipe sections and merge](../explanation/recipe-section-merge.md)
