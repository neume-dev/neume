# Add a recipe to the registry

Suppose you want `theory pitch : my_pitch_model` to select a named pitch
record. Add that record to the compiled pitch registry. I'll use the
existing twelve-tone record as the starting point so you can see where
to change the fields for your model.

## Compiled-in recipe

Open the axis-specific source. In this case the pitch table is
`PITCH_RECIPES` inside `pitch_recipes.rs`.
[`pitch_recipes.rs`](https://github.com/neume-dev/neume/blob/main/crates/neume-genres/src/pitch_recipes.rs)

Add this entry to the existing table initializer. Use the same
identifier as the map key and the record's `name`, then describe the
properties that distinguish your actual model in `notes`.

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

Use `theory pitch : my_pitch_model` in a `.neu` file and ask
`neume parse FILE.neu` to schedule it. The pitch registry's inventory
test records the number of compiled entries. Update it if you keep the
new name and exercise the model in a source fixture.

## Share material in a project

For reusable patterns and declarations within one project, put them in
a source module and import that file. For new typed vocabulary or an
implementation with its own package boundary, start with the
external-package guide. [Source modules](https://github.com/neume-dev/neume/tree/main/examples/modules) ·
[Author an external musical package](author-external-package.md)

## Bridge two recipes

Use a `RecipeBridge` when two recipes need a checked translation
between their finite carriers.

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:recipe_bridge}}
```

Construct a custom `RecipeBridge` with
`RecipeBridge::from_translations`, supplying the finite source and target
domains plus forward and backward maps. Construction partitions each inverse
fiber and records its stable branch as explicit complement state. It then
checks GetPut, PutGet, and PutPut over the declared finite carriers.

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
- Implementation: [`crates/neume-genres/`](https://github.com/neume-dev/neume/tree/main/crates/neume-genres), [`crates/neume-recipe/`](https://github.com/neume-dev/neume/tree/main/crates/neume-recipe).
