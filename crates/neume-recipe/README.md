# neume-recipe

The Grothendieck fibration over neume Genre, presented as a
`panproto_gat::Theory` and certified via `check_model`.

## Concepts

- **Base** of the fibration: Genre values (recipe-name metadata that the
  workspace already composes via `neume-genres::compose::pushout_genres`).
- **Total category**: bundles of resolved per-axis trait-object instances
  (e.g. `Arc<dyn DynGis>` for the pitch recipe). Each bundle is the
  "behaviour" the user's Genre composes from.
- **Lift** `Genre → Bundle`: resolves each recipe name to its registered
  categorical instance.
- **Project** `Bundle → Genre`: forgets the resolved instances and returns
  the underlying recipe-name metadata.
- **Pushout** in both base and total: composition of two Genres / their
  bundles, agreeing with `lift` under `colimit_preservation`.

## Axioms

```text
round_trip            : project(lift(g))          = g
colimit_preservation  : lift(pushout(g1, g2))     = pushout_bundle(lift(g1), lift(g2))
```

Both equations live in `theories/fibration.rs::theory()` and are evaluated
by `panproto_gat::check_model` on every assignment from the carriers a
concrete instance supplies.

## Bundled instances

- `IdentityFibration` — `Genre = Bundle = i64`, both pushouts are `max`. The
  trivial fibration; the smallest mathematically-correct witness.
- `StringModulusFibration` — `Genre = RecipeName`, `Bundle = (RecipeName, Modulus)`.
  Lift looks up the modulus in a small registry; the bundle pushout is
  forced by `colimit_preservation` to be `lift(pushout_genre(...))`. The
  smallest non-trivial fibration where the equations actually constrain
  the impl.

## Adding a new fibration instance

1. Implement `laws::FibrationValueRoundTrip` on a marker type:
   pick `Genre`/`Bundle` carriers and supply `lift`, `project`,
   `pushout_genre`, `pushout_bundle`.
2. Add an integration test calling `check_fibration_model` over the full
   finite carrier. Zero violations is the contract.

The `colimit_preservation` equation usually forces `pushout_bundle` to be
`lift(pushout_genre(...))`; alternative implementations fail `check_model`.

## Pending in subsequent slices

- The full neume Genre fibration: a model whose `Genre` is the existing
  `neume_genres::Genre` type and whose `Bundle` carries resolved instances
  of every neume-cat trait (`Arc<dyn DynGis>`, `Arc<dyn DynCyclicTower>`,
  `Arc<dyn DynOperad>`, etc.) per axis.
- Trait-object adapters (`DynGis`, `DynOperad`, ...) wrapping the generic
  neume-cat traits so the bundle's `Arc<dyn ...>` fields are object-safe.
- Deletion of the passive enums in `crates/neume-features/src/core.rs` and
  replacement of `PitchFeatures` etc. with `AxisFeatures<dyn DynTrait>`.
- Cross-recipe bridges via `Bridge::from_lens` (`crates/neume-dsl/src/bridge.rs:48`)
  registered in the panproto-vcs lens registry.
