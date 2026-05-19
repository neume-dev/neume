# neume-cat

Categorical primitives for neume. Provides every categorical structure two ways:

1. As a `panproto_gat::Theory` (sorts, operations, equations).
2. As a Rust trait surface.

The bridge between them is `panproto_gat::check_model`, called from `crate::laws`.
Every bundled mathematical instance is verified against its theory by enumerating
the full finite carrier (or a representative sample for infinite carriers).

## Crate layout

- `traits.rs` — Rust traits: `Group`, `GroupAction`, `Gis` (the first slice;
  `Lattice`, `CyclicTower`, `Operad`, `Functor`, `Applicative`, `Monad`,
  `Comonad`, `Coalgebra`, `Colimit` extend the same pattern).
- `theories/` — one module per theory; each exports a `theory() -> Theory`
  function returning the canonical panproto-gat encoding with all axioms.
- `instances/` — bundled mathematical realizations: `Zn<N>` (cyclic group of
  order N), `PitchClass12` (12-TET as a GIS over `Z12`).
- `laws.rs` — `check_group_model`, `check_group_action_model`, `check_gis_model`
  bridge Rust impls to `panproto_gat::check_model`.
- `tests/theory_check.rs` — integration tests asserting every bundled instance
  satisfies every axiom of its theory.

## Adding a new instance

Two-step process per the no-stubs constraint:

1. Implement the Rust trait (`Group` / `GroupAction` / `Gis`) on your type.
2. Add an integration test in `tests/theory_check.rs` that calls
   `check_*_model` over the carrier. The test must pass before the instance
   is shipped.

For finite carriers this gives mathematical certainty: `check_model` enumerates
every assignment and any axiom violation is caught. For infinite carriers it
gives sound but incomplete certification.

## Adding a new theory

1. Add a module under `theories/` with a `theory() -> Theory` builder that
   emits sorts, operations, and equations.
2. Add a corresponding Rust trait in `traits.rs`.
3. Add a `check_*_model` function in `laws.rs` that bridges trait impls to
   panproto-gat models.
4. Add integration tests confirming a bundled instance passes `check_model`.

The Rust trait and the panproto-gat theory must mirror each other one-for-one:
operations correspond to trait methods, equations correspond to laws verified
by `check_model`. Drift is prevented by the integration tests.
