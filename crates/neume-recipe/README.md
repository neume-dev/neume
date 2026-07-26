# neume-recipe

The bundle-section merge algebra over neume Genre, presented as a
`panproto_gat::Theory` and certified via `check_model`.

## Concepts

- **Genre carrier**: recipe-name metadata.
- **Bundle carrier**: resolved per-axis trait-object instances such as
  `Arc<dyn DynGis>`.
- **Lift** `Genre → Bundle`: resolves each recipe name to its registered
  categorical instance.
- **Project** `Bundle → Genre`: forgets the resolved instances and returns
  the underlying recipe-name metadata.
- **Merge** in both base and total: composition of two Genres / their
  bundles, agreeing with `lift` under `merge_preservation`.

## Axioms

```text
section_retraction : project(lift(g)) = g
merge_preservation : lift(merge_genre(g1, g2))
                   = merge_bundle(lift(g1), lift(g2))
```

Both equations live in `theories/section_merge.rs::theory()` and are evaluated
by `panproto_gat::check_model` on every assignment from the carriers a
concrete instance supplies. A complete finite carrier gives exhaustive
finite evidence. A strict subset is only a bounded check and must be described
as such by its owner.

## Bundled instances

- `IdentitySectionMerge` — `Genre = Bundle = i64`, both merges are `max`.
- `StringModulusSectionMerge` — `Genre = RecipeName`, `Bundle = (RecipeName, Modulus)`.
  Lift looks up the modulus in a small registry; the bundle merge is
  forced by `merge_preservation` to be `lift(merge_genre(...))`. The
  smallest non-trivial bundle-section merge where the equations actually constrain
  the impl.

## Adding a new bundle-section merge instance

1. Implement `laws::BundleSectionMerge` on a marker type:
   pick `Genre`/`Bundle` carriers and supply `lift`, `project`,
   `merge_genre`, `merge_bundle`.
2. Add an integration test calling `check_section_merge_model` over the full
   finite carrier. Zero violations is the contract.

The `merge_preservation` equation usually forces `merge_bundle` to be
`lift(merge_genre(...))`; alternative implementations fail `check_model`.

`NeumeGenreSectionMerge` supplies the current multi-axis carrier. Independent
`RecipeBridge` values retain the partial bidirectional translations and their
explicit complements; the merge law does not claim a universal lifting
property for those bridges.
