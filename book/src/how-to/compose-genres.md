# Compose genres by pushout

To combine two registered genres into a hybrid:

```text
neume genres compose techno dub
```

Output is a JSON description of the resulting `Genre` (pulled from each genre's recipe bindings, with conflicts resolved by the default `right_wins` policy).

## Choose a policy

```text
neume genres compose techno dub --policy right_wins
neume genres compose techno dub --policy left_wins
neume genres compose techno dub --policy prefer_specialised
neume genres compose techno dub --policy fail
```

`right_wins` (default): the second operand's binding takes precedence on conflicts.
`left_wins`: first operand wins.
`prefer_specialised`: if one binding refines the other, choose the refinement.
`fail`: error and refuse.

## Inspect the result

```text
neume genres show 'techno+dub'
```

Prints the per-axis bindings of the composed genre. The composition's name follows the convention `parent1+parent2` unless explicitly named.

## Programmatic API

```rust
use neume_genres::{compose_genres, ConflictPolicy};

let combined = compose_genres("techno", "dub")?;
```

Or with policy:

```rust
use neume_genres::{pushout, genre, policy};

let g1 = genre("techno")?;
let g2 = genre("dub")?;
let p  = policy("prefer_specialised")?;
let combined = pushout(g1, g2, p)?;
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

Or use a composed genre directly through `theory genre : techno+dub` (if it has been registered as a named genre under that name).

## See also

- [Reference: genres](../reference/genres.md)
- [Reference: recipes](../reference/recipes.md)
- [Explanation: genre pushout](../explanation/genre-pushout.md)
- [Explanation: recipe fibration](../explanation/recipe-fibration.md)
