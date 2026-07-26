# Effect terms and handlers

The handler-based evaluator represents sequential effectful programs with a
free-monad-shaped term type and interprets them through composable handlers.
The data structure is useful, but the current workspace does not yet certify
that concrete `Term` implementation against the generic monad checker in
`neume-cat`.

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

The end-to-end handler tests cover selected multi-family executions and
observable identity/associativity behavior of left-biased handler chains.
They do not generate arbitrary terms or call
`neume_cat::laws::check_monad_model` for `Term`.

The generic checker in `neume-cat` is still valuable: it checks Kleisli left
identity, right identity, associativity, and the identity/composition
definitions on a supplied finite base, wrapped carrier, and closed
Kleisli-arrow carrier. The bundled `Option` model uses that checker. A future
`Term` registration needs its own finite observational model or another
appropriate proof strategy.

## Handler interpretation

A handler maps an `Effect` to either:

- a `ModelValue`;
- an explicit “unhandled” result, so the next handler can try; or
- a real execution failure.

A chain tries its first handler and delegates only unhandled effects to the
second. `NeverHandler` is the fallback that handles nothing. This structure is
accurately described as a tested left-biased handler-composition algebra. The
workspace does not currently give handlers categorical source/target objects
or implement `neume_cat::Category`, so the stronger phrase “category of
handlers” is not yet justified.

## What is intentionally not inferred

- Sequential bind does not provide parallel/concurrent effect semantics.
- No equations currently relate different effect families.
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
