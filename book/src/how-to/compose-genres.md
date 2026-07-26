# Compose genres with default-mediated merge

To combine two registered genres into a hybrid:

```text
neume genres compose techno dub
```

Output is a JSON description of the resulting transient `Genre`, with scalar conflicts resolved by the default `take_right` policy.

## Choose a policy

```text
neume genres compose techno dub --policy take_right
neume genres compose techno dub --policy take_left
neume genres compose techno dub --policy mean_numeric
neume genres compose techno dub --policy min_numeric
neume genres compose techno dub --policy max_numeric
neume genres compose techno dub --policy error
```

`take_right` (default) chooses the second operand, while `take_left` chooses the first. The three numeric policies require numeric conflicting values and compute their mean, minimum, or maximum. `error` refuses unequal conflicts.

## Inspect the result

The compose command prints the result directly. It does not mutate the registry, so a later `genres show` command cannot retrieve it unless application code registers it separately. The default name is the input names joined with ` + `; `--name` supplies another name.

## Programmatic API

```rust,ignore
use neume_genres::compose_genres;

let combined = compose_genres(&["techno", "dub"], None, None)?;
```

Or with policy:

```rust,ignore
use neume_genres::{genre, merge_genres};

let g1 = genre("techno").expect("registered genre");
let g2 = genre("dub").expect("registered genre");
let combined = merge_genres(&g1, &g2, "techno + dub", Some("take_left"))?;
```

## In a `.neu` file

A program can import a composed genre by importing each component genre and selecting recipes by axis:

```neume
import 'genres/techno'
import 'genres/dub'

theory pitch  : techno.pitch         # techno's pitch recipe
theory groove : dub.groove           # dub's groove recipe
theory rhythm : techno.rhythm
```

Application code may serialize or explicitly register the returned genre if it needs to reuse that transient result later.

## See also

- [Reference: genres](../reference/genres.md)
- [Reference: recipes](../reference/recipes.md)
- [Explanation: genre merge algebra](../explanation/genre-merge.md)
- [Explanation: recipe sections and merge](../explanation/recipe-section-merge.md)
