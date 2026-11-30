# Add a recipe to the registry

A *recipe* gives a name to a record of the features we want to
select on one musical axis. For instance, if your score should use
`theory pitch : my_pitch_model`, put that name in the compiled pitch
registry. I'll start from the existing twelve-tone recipe because
its twelve classes make the effect of the modulus easy to see.

## Compiled-in recipe

Open `PITCH_RECIPES` in the pitch registry. Add a record to the table
initializer, using the same name for the lookup key and the record.
For your own model, describe the features you chose in `notes`.
[Pitch registry source](https://github.com/neume-lang/neume/blob/main/crates/neume-genres/src/pitch_recipes.rs)

```rust,ignore
m.insert(
    "my_pitch_model",
    PitchFeatures {
        name: "my_pitch_model".into(),
        cardinality: finite_quotient(12, Some(QuotientKind::Torus)),
        interval_group: group_abelian(&["T1"]),
        octave_equivalence: true,
        cents_per_step: Some(100.0),
        pc_modulus: Some(12),
        notes: "An author-defined feature record.".into(),
        ..PitchFeatures::new()
    },
);
```

## Verify

Run both commands from the edited checkout. The first shows the
new name in the axis registry. The second shows the resolved fields.

```console
cargo run --release --locked -p neume-cli -- recipes --axis pitch list
cargo run --release --locked -p neume-cli -- recipes --axis pitch show my_pitch_model
```

Now put `theory pitch : my_pitch_model` in a score and parse it with
the CLI you just built. Test a distinction made by the recipe, e.g.
that two pitches an octave apart have the same class. If you keep
the entry, update the registry's inventory test to include it.

## Share material in a project

For reusable patterns and declarations within one project, put them in
a source module and import that file. For new typed vocabulary or an
implementation with its own package boundary, start with the
external-package guide. [Source modules](https://github.com/neume-lang/neume/tree/main/examples/modules) ·
[Author an external musical package](author-external-package.md)

## Bridge two recipes

Suppose several source values have the same target view. When you
edit that view, you need to know which source branch to put the edit
back into. A `RecipeBridge` records that branch as a *complement*.

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:recipe_bridge}}
```

Pass the finite domains and maps to `RecipeBridge::from_translations`.
Construction groups the source values that share a target and checks
GetPut, PutGet, and PutPut over those carriers.

For an edit, call `capture` on a source value, `get` its view, then `put` a new
view into the captured state. `put` preserves the complement branch. If a
target fiber cannot represent that branch, it returns an error rather than
guessing. Use `evidence()` to inspect checked case counts and whether the put
domain is total. `identity` and `compose` construct checked bridges with the
same laws.

## See also

- [Reference: recipes](../reference/recipes.md)
- [Reference: genres](../reference/genres.md)
- [Explanation: recipe sections and merge](../explanation/recipe-section-merge.md)
- Implementation: [`crates/neume-genres/`](https://github.com/neume-lang/neume/tree/main/crates/neume-genres), [`crates/neume-recipe/`](https://github.com/neume-lang/neume/tree/main/crates/neume-recipe).
