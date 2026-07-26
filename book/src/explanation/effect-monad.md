# Effect terms and handlers

Neume's legacy evaluator separates effect syntax from effect interpretation.
`Term<R>` records a sequential computation, while `Handler` implementations
interpret individual effects. This keeps scheduling, transforms, bridges,
schema work, kernels, parameters, and random draws from becoming one monolithic
match statement.

The current term is *free-monad-shaped*. The distinction matters: its code has
the standard recursive `bind`, but the concrete type is not yet wired to
`neume_cat::laws::check_monad_model`, and its tests do not establish all monad
laws for arbitrary observable terms.

## The nine effect families

`EffectFamily` currently contains:

| Family | Responsibility |
| --- | --- |
| `sched` | Scheduling operations |
| `transform` | Legacy transform-registry dispatch |
| `bridge` | Recipe translation |
| `schema` | Schema production |
| `kernel` | Improv-kernel state and control |
| `recipe` | Recipe lookup |
| `bus` | Bus routing |
| `param` | Constant and time-varying parameters |
| `rand` | Reproducible random draws |

Each `Effect` carries one family tag, a string operation kind, and an opaque
`ModelValue` payload. The effect theory exposes one generic operation per
family; it does not contain the monad laws.

## Term and bind

The implementation in
[`crates/neume-effect/src/term.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/term.rs)
is:

```rust,ignore
pub enum Term<R> {
    Pure(R),
    Impure {
        effect: Effect,
        continuation: Box<dyn FnOnce(ModelValue) -> Term<R> + Send>,
    },
}
```

`Pure` contains a completed value. `Impure` contains the next effect and a
continuation that receives its result. `bind` either calls the supplied
continuation immediately for `Pure`, or recursively composes it after the
stored continuation for `Impure`.

## Handler chains

`run` repeatedly:

1. returns the value in `Pure`;
2. gives an `Impure` effect to the active handler;
3. feeds the resulting `ModelValue` to the continuation; and
4. continues with the resulting term.

Handlers distinguish an unhandled effect from a failed effect. A left-biased
chain delegates only the former to its fallback. This is why families can be
implemented independently and assembled for a particular evaluator.

Selected tests establish:

- multi-family terms dispatch to the expected handlers;
- an unrecognized family remains unhandled;
- `NeverHandler` behaves as an observable identity in the tested cases; and
- regrouping selected handler chains preserves their observable trace.

These tests support the handler-composition API. They do not yet define typed
objects and morphisms for a category of handlers.

## Monad-law boundary

For a concrete monad, the intended laws are:

```text
pure(x).bind(k) = k(x)

m.bind(pure) = m

m.bind(f).bind(g)
  = m.bind(x -> f(x).bind(g))
```

The existing unit tests cover the first law for a pure term and the second law
for a pure-only term. Impure bind behavior is tested structurally. Missing
evidence includes associativity over impure terms and a declared observational
equality for continuations.

`neume-cat` already contains a bounded Kleisli-model checker. The intended
migration is to preserve the current effect abstraction and register a
concrete, observable `Term` model—or replace it with the typed effect
representation in the generalized architecture—not to infer a proof from the
data type's shape.

## Trade-offs

The handler split provides replaceability and test isolation. It also carries
an untyped payload boundary and only sequential composition. Parallel effects,
cross-family equations, and typed operation results require additional
structure.

## See also

- [Reference: effect families](../reference/effect-families.md)
- [Formal effect semantics](./semantics/07-effects.md)
- [Theory-indexed musical structure](./generalized-musical-structure.md)
