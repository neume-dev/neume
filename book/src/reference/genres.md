# Genre registry

A *genre* is a coherent multi-axis bundle of recipes plus a few axis-spanning parameters (groove templates, bass cells, position patterns). The registry lives at [`crates/neume-genres/src/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-genres).

Genres are first-class composable: two genres can be combined with a
default-mediated merge to produce a hybrid genre.

## Surface

The DSL has no top-level `genre` declaration. Genres are imported as recipes through the `import 'genres/<name>'` form or referenced directly in `theory` declarations when a genre's per-axis recipes are needed:

```neume
import 'genres/techno'

theory pitch  : western_12tet
theory rhythm : four_on_floor
theory groove : detroit_techno_pocket
```

CLI inspection:

```text
neume genres                            -- list every registered genre
neume genres list --parent house        -- list children of `house`
neume genres show techno                -- dump techno's recipe bindings
neume genres tree techno                -- inheritance / extension chain
neume genres path techno detroit_techno -- shared ancestors between two genres
neume genres compose techno dub         -- merge two genres
```

## Genre as a record

```rust,ignore
pub struct Genre {
    pub name: String,
    pub description: String,
    pub axes: HashMap<Axis, RecipeName>,
    pub parameters: serde_json::Value,
}
```

The `axes` field binds one recipe per axis. The `parameters` field carries axis-spanning data (groove templates, bass cells, position patterns) that does not fit cleanly into a single per-axis recipe.

## Bundled mathematical genres

The registry ships mathematical primitives only; specific cultural conventions live in user `.neu` files. Bundled:

| Genre | Description |
| --- | --- |
| `western_12tet` | 12-tone equal temperament with major scale defaults; the default genre when no other is selected. |
| `tonal` | Western functional harmony with i-IV-V cadential gravity. |
| `modal` | A modal context with no fixed cadential gravity; the mode is parameterised. |
| `atonal_pc_set` | Free atonal pitch-class set theory in the Forte-Lewin formalisation @forte1973structure. |
| `serial_12_tone` | Twelve-tone-row composition. |
| `microtonal_22` | 22-shruti microtonal context. |
| `microtonal_arabic` | Arabic-maqam quartertonal context. |
| `gamelan` | Indonesian gamelan with both pelog and slendro tunings registered. |
| `geometric_voice_leading` | Tymoczko-style minimal-distance voice-leading @tymoczko2011geometry. |

User-defined genres (techno, house, microhouse, jazz, fugue, raga, ...) live in `.neu` files that compose these mathematical primitives. See [How-to: add a recipe](../how-to/add-recipe.md).

## Composition by default-mediated merge

Two genres compose with a recursive, default-mediated merge:

```text
neume genres compose techno dub
```

Equal values remain unchanged, default-valued fields yield to non-default fields, objects merge recursively, and arrays concatenate with order-preserving deduplication. Scalar conflicts are resolved by a `ConflictPolicy`. The default is `take_right`, so the later genre wins scalar conflicts.

```text
neume genres compose techno dub --policy take_right
neume genres compose techno dub --policy take_left
neume genres compose techno dub --policy error
```

On a declared bounded, merge-closed, fixed-shape `PitchFeatures` carrier,
`check_monoid_model` enumerates every assignment from that carrier:
`Default::default()` is a two-sided identity and composition is associative.
Equal operands are idempotent. The operation is not commutative, and this
bounded result is neither a proof for all `PitchFeatures` nor a claim that
arbitrary JSON merging satisfies the universal property of a categorical
colimit. See [Explanation: genre merge algebra](../explanation/genre-merge.md).

## Conflict policies

Registered in [`crates/neume-genres/src/conflict_policies.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/conflict_policies.rs):

| Policy | Conflict resolution | Scalar laws |
| --- | --- | --- |
| `take_left` | Return the left value. | Associative and idempotent; not commutative. |
| `take_right` | Return the right value (default). | Associative and idempotent; not commutative. |
| `mean_numeric` | Return the arithmetic mean; reject non-numbers. | Commutative and idempotent; not associative. |
| `min_numeric` | Return the smaller number; reject non-numbers. | Associative, commutative, and idempotent. |
| `max_numeric` | Return the larger number; reject non-numbers. | Associative, commutative, and idempotent. |
| `error` | Keep equal values and reject unequal values. | Idempotent partial operation, not a total monoid. |

These laws describe the scalar resolvers. Ordered array union remains noncommutative. User-defined policies are registered through `register_policy` and carry no automatic law guarantee.

## See also

- [Reference: recipes](./recipes.md) for per-axis recipes.
- [Explanation: genre merge algebra](../explanation/genre-merge.md)
- [How-to: compose genres](../how-to/compose-genres.md)
- Implementation: [`crates/neume-genres/src/genre.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/genre.rs).
