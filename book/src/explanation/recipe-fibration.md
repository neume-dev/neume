# Recipe fibration

A *recipe* on an axis (pitch, rhythm, groove, motif, form, control, space, timbre, interaction) is a named per-axis parameterisation. The collection of all recipes across all axes forms a *Grothendieck fibration* over the category of genres. This chapter explains why that formal structure matters and what the implementation in [`crates/neume-recipe/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-recipe) provides.

## In plain terms

Recipes are bindings: pick one per axis to specialise a generic piece of music to a tradition. Genres are bundles of recipes: a "techno" genre fixes one recipe per axis to its conventional defaults. Lifting a recipe from one axis to another (or projecting from a bundle down to one axis) is structurally well-defined: the operations `lift`, `project`, and `pushout` are the fibre's structure.

The mathematical name for this structure is a *Grothendieck fibration*; the implementation enforces the round-trip axioms (`project ∘ lift = id`) and the colimit-preservation axiom (`pushout` preserves shared bindings under lift) through `panproto_gat::check_model`.

## The fibration

Formally:

- **Base category**: $\mathbf{Genre}$, the category of genres. Objects are genre values; morphisms are *refinement* arrows (a more general genre, like `house`, has a morphism into a more specific genre, like `microhouse`).
- **Total category**: $\mathbf{Bundle}$, the category of bundles. A bundle over a genre $g$ is a function from axes to recipes that respects $g$'s constraints. Morphisms are bundle homomorphisms that respect the underlying genre morphism.
- **Fibration**: a functor $p : \mathbf{Bundle} \to \mathbf{Genre}$ that sends each bundle to its base genre. The fibration is *Grothendieck* (or *cleavage-existing*) when every genre morphism $f : g \to g'$ in $\mathbf{Genre}$ lifts to a corresponding bundle morphism along $f$.

The `panproto_gat::Theory` for the fibration is at [`crates/neume-recipe/src/theories/fibration.gat`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/theories/fibration.rs); the operations are `lift`, `project`, `pushout`, and `pushout_bundle`.

## The three operations

### `lift(genre, value)`

Lift a value (defined in some genre's fibre) along a genre morphism to a more specific genre. Concretely: given a bass-cell pattern defined in `house`, lift it into `microhouse`; the result is the same bass cell but now living in the microhouse fibre.

### `project(genre, bundle) -> value`

Project a bundle down to a single axis's value. The inverse of lift.

The round-trip axiom is: `project(genre, lift(genre, value)) = value`. The check-model harness in [`crates/neume-recipe/src/laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/laws.rs) verifies this on every registered fibration instance.

### `pushout(g1, g2)`

Compose two abstract `GenreKey` values at their shared refinement. This is the recipe fibration's checked `Pushout3` algebra, distinct from the recursive concrete `Genre` feature merge documented in [Genre pushout algebra](./genre-pushout.md).

The colimit-preservation axiom is: if `b1` is a bundle over `g1` and `b2` is a bundle over `g2`, then the pushout of `b1` and `b2` (in $\mathbf{Bundle}$) projects to `pushout(g1, g2)` under the fibration.

## Why this matters

Three practical consequences flow from the fibration discipline:

### Cross-tradition lifts compose

A user can write:

```neume
theory pitch  : maqam_rast       -- Arabic-maqam
theory rhythm : aksak            -- Bulgarian 7/8 rhythm
theory groove : romanian_microhouse_pocket
```

and the fibration guarantees the bundle is well-formed: the three recipes lift coherently into a single bundled genre. Without the fibration, the burden of "does this combination make musical sense?" falls on the user; with the fibration, the check-model harness reports any incoherence.

### Bridge lenses between traditions

A `RecipeBridge` is a `panproto_lens::Lens` between two recipes on the same axis (e.g. a bridge between `western_12tet` and `sruti_22` lifts a 12-TET pitch into the 22-shruti space, with the inverse projecting back). Bridges live in [`crates/neume-recipe/src/bridge.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/bridge.rs).

Because the recipes live in the fibre over their respective genres, a bridge between two recipes is a fibred morphism: it respects the underlying genre morphism. Bridges compose; the bridge registry is a category, not just a list.

### Schedule pass uses the bundle

The schedule pass at [`crates/neume-dsl/src/schedule.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/schedule.rs) reads the program's per-axis theory declarations and resolves them into a bundle. Lens applications then consult the bundle to know how to interpret pitches, rhythms, motifs. The lens does not need to know "is this Western or Arabic?"; it asks the bundle.

## Implementation map

| Concept | Module |
| --- | --- |
| Fibration theory | [`theories/fibration.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/theories/fibration.rs) |
| Identity fibration (no specialisation) | [`instances/identity_fibration.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/instances/identity_fibration.rs) |
| String modulus fibration (cyclic groups) | `instances/string_modulus.rs` |
| Pitch axis fibration | [`instances/pitch_axis_fibration.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/instances/pitch_axis_fibration.rs) |
| neume genre fibration (the full bundle) | [`instances/neume_genre_fibration.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/instances/neume_genre_fibration.rs) |
| Bridge registry | [`bridge.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/bridge.rs) |
| Round-trip law | [`laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/laws.rs) |

## See also

- [Reference: recipes](../reference/recipes.md)
- [Reference: genres](../reference/genres.md)
- [Explanation: genre pushout algebra](./genre-pushout.md)
- [Explanation: semantics — statements](./semantics/04-statements.md) for the theory-binding semantics.
- Implementation: [`crates/neume-recipe/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-recipe).
