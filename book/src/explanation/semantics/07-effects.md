# Effect terms and handlers

The handler-based evaluator represents sequential effectful programs with a
free-monad-shaped term type and interprets them through composable handlers.
The concrete `Term` implementation has bounded observational evidence for all
three monad laws. It is not registered with the generic finite
`neume-cat` monad checker because function-valued continuations do not have a
useful structural equality; the effect tests instead compare complete
effect/response traces and final results under deterministic handlers.

## Effect signature

`EffectFamily` currently has nine variants:

```text
sched, transform, bridge, schema, kernel, recipe, bus, param, rand
```

An effect stores a family, a string operation kind, and a
`panproto_gat::ModelValue` argument payload. `effect_theory()` exposes one
generic `perform_*` operation for each family. It does not embed the monad
equations into that effect-signature theory.

## Term representation

The actual representation is:

```rust,ignore
pub enum Term<R> {
    Pure(R),
    Impure {
        effect: Effect,
        continuation: Box<dyn FnOnce(ModelValue) -> Term<R> + Send>,
    },
}
```

`Term::bind` recursively composes a continuation through the `Impure` case:

```text
bind(Pure(x), k) = k(x)

bind(Impure(e, c), k)
  = Impure(e, value -> bind(c(value), k))
```

This is the familiar shape of a sequential free effect syntax. Calling it a
certified free monad additionally requires an equality or observation
principle for continuations and checks of all three monad laws for the concrete
type.

## Current law evidence

The unit tests in
[`crates/neume-effect/src/term.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/term.rs)
cover:

- left identity for a pure term;
- right identity for a pure-only term;
- preservation of the head effect when binding an impure term; and
- construction of a reproducible random-draw term.

The property tests in
[`crates/neume-effect/tests/observational_laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/tests/observational_laws.rs)
generate bounded sequential programs and continuations spanning all nine
effect families. They check left identity, right identity, and associativity
by comparing both the ordered effect/response trace and the final result.
Separate generated tests check associativity and the two-sided
`NeverHandler` identity for left-biased handler chains, including unhandled
effects and terminal failures.

The generic checker in `neume-cat` is still valuable: it checks Kleisli left
identity, right identity, associativity, and the identity/composition
definitions on a supplied finite base, wrapped carrier, and closed
Kleisli-arrow carrier. The bundled `Option` model uses that checker. The
`Term` evidence uses a different observation method appropriate to
continuations and therefore does not claim exhaustive checking of every term,
handler, or result type.

## Handler interpretation

A handler maps an `Effect` to either:

- a `ModelValue`;
- an explicit “unhandled” result, so the next handler can try; or
- a real execution failure.

A chain tries its first handler and delegates only unhandled effects to the
second. `NeverHandler` is the fallback that handles nothing. This structure is
accurately described as a bounded, observationally tested left-biased
handler-composition algebra. The workspace does not give handlers categorical
source/target objects or implement `neume_cat::Category`, so the stronger
phrase “category of handlers” is not justified by this evidence.

## What is intentionally not inferred

- Sequential bind does not provide parallel/concurrent effect semantics.
- No equations in the effect signature relate different effect families.
- A family tag does not prove that every operation kind has a handler.
- A trait implementation or “free by construction” comment is not a
  substitute for the concrete law evidence recorded at registration.

The generalized architecture retains the useful handler separation while
moving effect requirements into typed transform and realization declarations.

## See also

- [Reference: effect families](../../reference/effect-families.md)
- [Effect terms and handlers](../effect-monad.md)
- [Categorical claims audit](https://github.com/aaronstevenwhite/neume/blob/main/plans/categorical-claims-audit.md)
- @plotkin2003algebraic
