# Recipe sections, projections, and realization lifts

A *recipe* on an axis (pitch, rhythm, groove, motif, form, control, space,
timbre, interaction) is a named parameterization. The legacy
`neume-recipe` API resolves recipe names into bundles and projects bundles
back to their names. Older code and prose call this structure a “recipe
fibration.” That name is stronger than the equations the legacy implementation
actually supplies.

This chapter states the current boundary and shows how it connects to the
morphism-level realization abstraction in `neume-cat`.

## What the legacy checker proves

The legacy theory has two sorts, `Genre` and `Bundle`, and four operations:

```text
lift            : Genre -> Bundle
project         : Bundle -> Genre
merge_genre     : Genre × Genre -> Genre
merge_bundle    : Bundle × Bundle -> Bundle
```

The source code retains the historical operation names `pushout` and
`pushout_bundle`; “merge” is the accurate mathematical description of their
current contract.

The checker enumerates two equations:

```text
project(lift(g)) = g

lift(merge_genre(g1, g2))
  = merge_bundle(lift(g1), lift(g2))
```

The first makes `lift` a section of `project` on the checked values. The second
makes `lift` a homomorphism for the two declared merge operations. The
implementation and finite-carrier checker are in:

- [`crates/neume-recipe/src/theories/fibration.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/theories/fibration.rs)
- [`crates/neume-recipe/src/laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/laws.rs)

A passing check proves these two equations for every assignment drawn from the
supplied finite carriers. It does not by itself construct categories of genres
and bundles.

## What a Grothendieck fibration additionally requires

A categorical fibration starts with a functor

$$
p : \mathbf{E} \to \mathbf{B}.
$$

That requires objects and morphisms in both categories, identity and
composition laws, and maps on both objects and morphisms. For each suitable
base morphism and object over its endpoint, a cartesian lift must also satisfy
a universal factorization property. An object-building function
`Genre -> Bundle` is not enough.

The reusable pieces for making that stronger claim now live in `neume-cat`:

- `Category` represents the base and total categories.
- `ProjectionFunctor` maps their objects and morphisms and checks preservation
  of source, target, identity, and composition.
- `AdmissibleLiftSystem` distinguishes lift existence, a deterministic chosen
  lift, and a cocartesian lift with a checked universal factorization
  property.

The current realization checker uses the opcartesian orientation. A
`Cocartesian` result supports an opfibration claim only over complete carriers;
on bounded or sampled carriers it is a bounded cocartesian witness.

## Why the weaker recipe algebra is still useful

The legacy equations are useful without the fibration name:

- `project(lift(g)) = g` prevents recipe resolution from silently changing
  the requested recipe metadata.
- Merge homomorphism says resolving after genre combination agrees with
  combining already resolved bundles.
- Explicit finite carriers make failures reproducible and diagnostic.

The migration should therefore wire this algebra into the stronger category
and lift interfaces, not delete it.

## Recipe bridges

A `RecipeBridge` stores:

- a forward translation;
- a backward translation;
- a finite source carrier; and
- an explicit exceptional source set called the complement.

Its checker verifies

```text
backward(forward(x)) = x
```

for every non-exceptional source value. It also verifies the reverse round
trip on the image of those values. This is a checked partial bidirectional
translation. It is not yet a state-based lens with
`put : Source × View -> Source`, and the bridge registry does not yet expose
identity/composition as a checked category.

The implementation is
[`crates/neume-recipe/src/bridge.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/bridge.rs).

## Practical flow

Today the schedule path:

1. reads the program's recipe declarations;
2. resolves their names into a bundle;
3. validates the declared section and merge behavior on registered fixtures;
4. gives transforms and realizers the resolved domain objects they require.

The generalized architecture extends this with explicit abstract and concrete
categories, projection on morphisms, and admissible realization lifts. That is
the point where the stronger categorical language becomes justified.

## Implementation map

| Concept | Module | Current claim |
| --- | --- | --- |
| Recipe section/merge theory | [`theories/fibration.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/theories/fibration.rs) | Two equations over two carriers |
| Finite checker | [`laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/laws.rs) | Exhaustive assignments from supplied slices |
| Multi-axis recipe implementation | [`instances/neume_genre_fibration.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/instances/neume_genre_fibration.rs) | Componentwise merge and resolution |
| Projection functor | [`neume-cat/src/projection.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-cat/src/projection.rs) | Bounded functor laws |
| Admissible/cocartesian lifts | [`neume-cat/src/realization_lift.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-cat/src/realization_lift.rs) | Three explicitly separated strengths |
| Recipe translations | [`bridge.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/bridge.rs) | Round trips outside a declared exceptional set |

## See also

- [Reference: recipes](../reference/recipes.md)
- [Reference: genres](../reference/genres.md)
- [Explanation: genre merge algebra](./genre-pushout.md)
- [Theory-indexed musical structure](./generalized-musical-structure.md)
