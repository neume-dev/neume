# Add a recipe to the registry

To add a new recipe on an existing axis (pitch, rhythm, groove, motif, form, control, space, timbre, interaction), add it to the corresponding `*_recipes.rs` module in [`crates/neume-genres/src/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-genres) (for compiled-in recipes) or expose it via a user-authored `.neu` module (for project-scoped recipes).

## Compiled-in recipe

For a recipe that should ship as part of the workspace:

1. Open the relevant axis's recipe module, for instance [`crates/neume-genres/src/pitch_recipes.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/pitch_recipes.rs).
2. Add an entry to the recipe table:
   ```rust
   ("my_new_mode", PitchRecipe {
       tuning: Tuning::TwelveTet,
       mode: Mode { intervals: vec![0, 2, 3, 5, 7, 8, 10], tonic: 0 },
       parameters: Parameters::new(),
   }),
   ```
3. Add the name to the registered-names list returned by `registered_names()`.
4. Add a brief description in the doc comment above the recipe.
5. (Optional) add a property test in `crates/neume-genres/tests/` that exercises the recipe.

Recompile; the recipe is now resolvable as `theory pitch : my_new_mode` from any `.neu` file.

## Project-scoped recipe (no recompile)

For a recipe that belongs to a specific composition or set:

```neume
# in genres/my_module.neu
module my_genre where
  pitch_recipes:
    my_new_mode = PitchRecipe {
      tuning = TwelveTet,
      mode = Mode { intervals = [0, 2, 3, 5, 7, 8, 10], tonic = 0 },
    }
```

Then in your `.neu` source:

```neume
import 'genres/my_module'

theory pitch : my_genre.my_new_mode
```

## Verify

```text
cargo run --release -p neume-cli -- recipes pitch
```

Lists every registered pitch recipe; the new name should appear.

```text
cargo run --release -p neume-cli -- recipes pitch my_new_mode
```

Prints the recipe's parameters. The check-model harness (run on registration in compiled-in form) verifies the recipe satisfies the pitch-axis Theory's axioms.

## Bridge two recipes

To declare a cross-recipe bridge (e.g. between `western_12tet` and `my_new_mode`):

```rust
let bridge = RecipeBridge::new("western_to_my_new_mode", |value| {
    // forward map: 12-TET pitches -> my_new_mode pitches
});
default_registry().register(bridge);
```

The bridge is then a registered lens in the cross-recipe registry, usable via `lift` / `project` in the recipe fibration.

## See also

- [Reference: recipes](../reference/recipes.md)
- [Reference: genres](../reference/genres.md)
- [Explanation: recipe fibration](../explanation/recipe-fibration.md)
- Implementation: [`crates/neume-genres/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-genres), [`crates/neume-recipe/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-recipe).
