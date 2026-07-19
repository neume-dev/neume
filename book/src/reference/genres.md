# Genre registry

A *genre* is a coherent multi-axis bundle of recipes plus a few axis-spanning parameters (groove templates, bass cells, position patterns). The registry lives at [`crates/neume-genres/src/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-genres).

Genres are first-class composable: two genres can be combined via pushout (a colimit) to produce a hybrid genre that retains the agreement of both.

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
neume genres compose techno dub         -- pushout of two genres
```

## Genre as a record

```rust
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

## Composition by pushout

Two genres compose via pushout (colimit):

```text
neume genres compose techno dub
```

The pushout takes the union of both genres' axis bindings; axis conflicts are resolved by a `ConflictPolicy`. Default policy is `right_wins`: the second genre's binding takes precedence on conflicts.

```text
neume genres compose techno dub --policy right_wins
neume genres compose techno dub --policy left_wins
neume genres compose techno dub --policy fail        -- error on conflict
```

The categorical claim is that the result is the colimit in the category of genres, witnessed by `check_model` of the colimit axioms (round-trip, colimit-preservation under lift). See [Explanation: genre pushout](../explanation/genre-pushout.md).

## Conflict policies

Registered in [`crates/neume-genres/src/conflict_policies.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/conflict_policies.rs):

| Policy | Conflict resolution |
| --- | --- |
| `right_wins` | Right operand's binding wins (default). |
| `left_wins` | Left operand's binding wins. |
| `fail` | Error on conflict; require explicit resolution. |
| `prefer_specialised` | If one binding subsumes the other, choose the specialised one. |

User-defined policies are registered through `register_policy(name, fn)`.

## See also

- [Reference: recipes](./recipes.md) for per-axis recipes.
- [Explanation: genre pushout](../explanation/genre-pushout.md)
- [How-to: compose genres by pushout](../how-to/compose-genres.md)
- Implementation: [`crates/neume-genres/src/genre.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/genre.rs).
