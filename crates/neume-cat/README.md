# neume-cat

Categorical and algebraic primitives for neume. Depending on the structure,
evidence is supplied by a pure-Rust bounded checker, a `panproto_gat::Theory`,
or both:

- Rust traits define runtime domains and operations.
- Pure checkers enumerate named laws over declared finite slices.
- GAT theories encode first-order equational fragments where that encoding is
  faithful.
- Registration records whether evidence is complete finite, bounded, sampled,
  or explicitly infinite.

## Crate layout

- `traits.rs` — Rust traits: `Group`, `GroupAction`, `Gis` (the first slice;
  `Lattice`, `CyclicTower`, `Operad`, `Functor`, `Applicative`, `Monad`,
  `Comonad`, and `Coalgebra` extend the same pattern).
- `operad.rs` — one-color and colored operad domains plus bounded
  heterogeneous-substitution law checking.
- `theories/` — one module per theory; each exports a `theory() -> Theory`
  function returning the canonical panproto-gat encoding with all axioms.
- `instances/` — bundled mathematical realizations: `Zn<N>` (cyclic group of
  order N), `PitchClass12` (12-TET as a GIS over `Z12`).
- `laws.rs` — `check_group_model`, `check_group_action_model`, `check_gis_model`
  bridge Rust impls to `panproto_gat::check_model`.
- `tests/theory_check.rs` — integration tests asserting every bundled instance
  satisfies every axiom of its theory.

## Operads and typed substitution

`Operad` is the one-color interface. `ColoredOperad` exposes an ordered input
profile and output color for every operation, an identity at every color, and
partial composition that rejects arity or color mismatches.

`check_bounded_operad_laws` and `check_bounded_colored_operad_laws` enumerate
units, exact composition domains, result profiles, and full heterogeneous
substitution associativity. Existing one-color implementations use
`UncoloredOperad`; they are not duplicated or erased.

Temporal-media `seq`/`par` normalization is intentionally separate. The GAT
theory proves associativity of `seq` and associativity/commutativity of `par`,
but not operad laws. Parallel normalization can reorder indistinguishable
holes, so `TemporalMedia` retains explicit bounded substitution without
implementing the position-sensitive one-color `Operad` trait.

## Default-mediated merge

`theories::default_merge` and `instances::option_default_merge` describe a
pointed partial binary merge. The checked laws are left default, right
default, and idempotence. This is not called a pushout: no cospan, cocone, or
unique mediator is represented.

## Weighted paths

`instances::weighted_path` supplies exact, policy-ranked path weights for graph
search and realization:

- `PathWeight::Unreachable` is hard infeasibility. It is structurally distinct
  from every finite cost and absorbs sequential composition.
- `CostVector<N>` contains `N` arbitrary-size natural components. Sequential
  composition adds them componentwise without overflow or an infinity
  sentinel.
- `CostPolicy<N>` is caller supplied. The bundled lexicographic policy accepts
  a caller-selected component priority; the weighted-sum policy accepts
  nonnegative coefficients.
- Ties are resolved by an additive stable key, then by canonical vector order.
  Reversing the arguments therefore cannot change the winner.

The exact algebraic claims are intentionally layered:

1. Sequential composition and the reachable empty path form a monoid.
2. Deterministic alternative selection and unreachable form a commutative
   idempotent monoid.
3. Alternative selection induces a "no worse than" preorder (a partial order
   when equality distinguishes all observable weight values).
4. The structure is an idempotent semiring only for
   `TranslationInvariantCostPolicy`; the stronger marker and Panproto checker
   state and test that additional distributivity claim.
5. A semiring of weights can be the monoidal preorder used for enrichment, but
   arbitrary weighted graph data is not thereby an enriched category. Its
   hom-weights must separately satisfy enriched identity and triangle laws.

`laws::check_weighted_path_model` exhaustively checks the base equations for
all assignments from a bounded carrier.
`laws::check_weighted_path_semiring_model` additionally checks both
distributive laws. Structural `ModelValue` encoding allows derived exact sums
outside the input bound, so the checker does not pretend that the infinite
natural-cost carrier is finite and closed.

## Finite correspondences

`correspondence` is the Panproto-independent semantic core for identity across
changing finite structures. It uses a sparse typed relation rather than a span
or cospan. Relation degree represents continuations, splits, merges, entries,
and exits uniformly, while strict relational identity and composition avoid
quotienting span apex renamings.

Branch labels must form an idempotent semiring because correspondence
composition is sparse matrix multiplication. Two adapters make that
requirement explicit:

- `WitnessAlgebra<D, C>` derives the needed semiring from independent lawful
  sequential monoids for typed decorations and exact costs. Parallel witnesses
  remain in a deterministic finite set.
- `WeightedCorrespondenceAlgebra<A>` accepts only
  `DistributiveWeightedPathAlgebra`, not an arbitrary weighted-path algebra.
  The stronger bound prevents a non-translation-invariant choice policy from
  breaking correspondence associativity.

`check_finite_category_laws` exhaustively checks endpoints, identities,
composition, closure, and associativity on caller-supplied bounded carriers.
It returns stable pure-Rust `FiniteCategoryLaw` names for a later Panproto
adapter; the correspondence carrier itself contains no Panproto values.

## Projection functors

`projection::ProjectionFunctor` connects existing abstract and concrete
`Category` implementations with object and morphism maps. It does not create a
parallel category API. Its laws preserve source, target, identity, and every
defined composition.

`projection::check_projection_functor` is a pure-Rust exhaustive checker over
two `BoundedCategoryCarrier` values. It checks the carriers' endpoint,
identity, and composition closure as well as projection closure and functor
laws. Every `ProjectionViolation` includes:

- a stable `ProjectionLaw` name;
- separate abstract/concrete object and morphism index lists;
- both caller-supplied scope names; and
- all four carrier sizes.

An empty result is a complete proof only when both supplied finite carriers are
complete. The semantic interface and diagnostics contain no Panproto values;
a later adapter can translate stable law names and indices.

## Admissible realization lifts

`realization_lift` separates three increasingly strong claims for a projection
`p : Concrete -> Abstract`:

1. `Existence`: every eligible abstract arrow and concrete source has at least
   one hard-admissible concrete arrow above it.
2. `Chosen`: the system declares one such arrow and the checker verifies its
   carrier membership, source, projection, and admissibility.
3. `Cocartesian`: the chosen arrow additionally satisfies the bounded
   opcartesian factorization property. Every applicable competing concrete
   arrow must factor through it by exactly one mediator above the residual
   abstract arrow, and the system must return that explicit mediator witness.

Constructing a target object or concrete arrow alone is not called a cartesian
or cocartesian lift. Passing the third check supports an opfibration claim only
on complete carriers and only over the checked finite scope.

`check_admissible_lifts` first reuses the projection-functor checker, then
enumerates lift and factorization witnesses procedurally. Its stable
`LiftViolation` diagnostics reuse the named abstract/concrete carrier scope and
indices. No optimization or cost ranking occurs here; selecting among lawful
admissible lifts is a separate concern.

## Realization preservation capabilities

`realization_preservation` layers explicit structure-preservation contracts on
the existing projection and admissible-lift foundation. Every checker first
runs `check_admissible_lifts` at the `Chosen` level. It does not silently
upgrade that foundation to a cocartesian or opfibration claim.

The capabilities are separate and opt-in:

- `SequentialRealization` checks that realizing temporal-media `Seq` agrees
  with concrete sequential composition and independently compares declared
  support and order observations.
- `ParallelRealization` checks that realizing temporal-media `Par` agrees with
  independent concrete parallel combination, that the declared combination is
  commutative on the supplied carrier, and that support is preserved. It does
  not claim a sequential/parallel interchange law.
- `HierarchicalRealization` checks heterogeneous substitution using the
  existing `EnsembleOperad::compose`; it does not define a second tree or
  operad representation.
- `SignalRealization` checks zero, one, sum, product, sampling, and the
  `sample_sum`/`sample_product` equations from the existing signal theory.

Each checker returns `unsupported_capability` before calling any capability
method when the system declares that structure unavailable. There is no
event-list interpretation or other fallback.

The temporal `Support` associated type is deliberately opaque. An upper-layer
adapter can use `neume-structure`'s validated `RegionSupport` directly without
making this foundational crate depend upward or introducing another region
carrier. Tests wire the contracts through `FiniteCorrespondenceCategory`,
identity projection, and chosen realization lifts.

Passing a checker proves the named equations only for all assignments drawn
from the supplied finite semantic carriers and category scopes. It is a global
claim only when those carriers are complete.

## Categorical model registration

`registration` defines the control-side declaration and certification boundary
for models. It deliberately does not own a global registry, package discovery,
or model-selection policy. Model crates implement
`CategoricalModelRegistration` directly, so externally defined and test-local
models need no central enum or match arm.

Every `ModelDeclaration` owns:

- stable theory and model keys;
- a `CompleteFinite`, `Bounded`, `Sampled`, or `Infinite` carrier strategy;
- a stable ordinary-Rust value-codec declaration and its exact check scope;
- extensible operation and supported/unsupported capability declarations;
- the exact algebraic, projection, lift, and preservation claims it makes; and
- an exact validation plan pairing each claim with a checker target and scope.

`certify_model` runs the model's control-side checks and rejects inconsistent
claims, duplicate declarations, missing or extra results, scope mismatches, and
every failed underlying checker with stable `CertificationLaw` diagnostics.
Lift claims require projection; preservation claims require a supported
capability and at least chosen lifts. A passing result cannot promote a
capability declared unsupported.

Every implementation supplies a typed `RegistrationValueCodec` with associated
in-memory and wire carriers, strict `encode`/`decode` methods, valid round-trip
values, and malformed wires that decoding must reject. Certification executes
those fixtures itself, verifies the codec key and declared assignment count,
and caches `CodecCertification`. Transport-specific representations remain an
integration-layer concern.

Success produces `CertifiedModelDeclaration`, whose constructor and fields are
private. It is the only implementation of the sealed `RegistryReadyModel`
contract intended for a later registry. The certificate caches the immutable
declaration and passing scoped results. `CertificationReadiness` distinguishes
`ControlCertifiedExhaustive` from `ControlCertifiedNonExhaustive`; bounded,
sampled, and infinite carriers can certify but never masquerade as exhaustive.

Certification belongs in control-side preparation. A host caches the
thread-safe certified value before entering a real-time path; reading the
certificate performs no validation, allocation, scheduling, or audio work.

## Package-author law-test harness

`law_test` standardizes how package and external model authors run the existing
mathematical checkers and feed their results into model certification. It does
not reimplement any law. `LawTestPlan` delegates to:

- `check_finite_category_laws` for ordinary categories and correspondence
  categories;
- `check_projection_functor` for projections;
- `check_admissible_lifts` for existence, chosen, or cocartesian lift claims;
- the capability-specific realization-preservation checkers; and
- existing algebra checkers through `check_algebraic` or
  `check_algebraic_fallible`.

Native violations implement `LawTestViolation`. The harness retains each
checker’s stable law name and named witness components in `NamedLawViolation`,
then derives CAT-007 `CheckerFailure`, `CheckRequirement`, and
`ScopedCheckerResult` values mechanically. The existing algebra-law bridge has
an adapter for its equation violations, while a package-defined checker can
implement the same public trait without adding a central match arm.

Every check declares one `LawTestScope`:

- `complete_finite` is exhaustive over the declared complete carrier;
- `bounded` is explicitly non-exhaustive beyond its named bound;
- `deterministic_sampled` records both its fixture description and seed; and
- `infinite` states that finitely checked assignments come from an infinite
  carrier.

`LawTestReport::coverage` is exhaustive only when every entry is complete
finite. The other three strategies remain `NonExhaustive` after conversion to
CAT-007 scopes.

Positive models use `ExpectedOutcome::Pass`. Deliberately broken models use
`ExpectedOutcome::Violation`, which requires at least one actual violation and
keeps the resulting CAT-007 check failed for inspection. A positive model that
fails, a negative model that unexpectedly passes, a zero-size or
zero-assignment scope, and an empty plan all return stable harness failures.
This prevents vacuous test suites from becoming registration evidence.

A package author can therefore build a report once, use
`report.requirements()` in `ModelDeclaration`, and return `report.results()`
from `CategoricalModelRegistration::run_control_checks` without hand-building
scope or result records.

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
