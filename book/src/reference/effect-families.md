# Effect families

The DSL's program semantics is given by an algebraic effects monad with eight families. The `Effect` theory and the free-monad term type live in [`crates/neume-effect/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-effect); each family is interpreted by one or more `Handler` impls, and handlers compose by fall-through.

The denotational story is in [Explanation: effect monad](../explanation/semantics/07-effects.md). This page enumerates the eight families, the free-monad term type, the handler trait, and the production handlers that dispatch effects.

## The eight families

`EffectFamily` (`crates/neume-effect/src/effect.rs`) has eight variants:

| Family | Tag | Role |
| --- | --- | --- |
| `Sched` | `sched` | Schedule operations (advance tick, emit event, materialise a program's schedule) |
| `Lens` | `lens` | Lens application via the registry |
| `Bridge` | `bridge` | Recipe-bridge / foreign-DSL compilation via the registry |
| `Schema` | `schema` | Denote-to-schema emission (panproto Schema construction) |
| `Kernel` | `kernel` | Improv kernel evaluation (free-monad bookkeeping) |
| `Recipe` | `recipe` | Recipe-registry lookup |
| `Bus` | `bus` | Bus routing |
| `Param` | `param` | Parameter automation over tick ranges |

`EffectFamily::all()` returns these eight in canonical order (`[Self; 8]`), and each variant's `tag()` is the lowercase string above.

Each family is a sort in the `Effect` theory. `effect_theory()` builds a `Theory` with nine sorts (one `Result` sort plus one per family) and eight `perform_*` operations, one per family:

```text
sort Result
sort Sched   op perform_sched  : Sched  -> Result
sort Lens    op perform_lens   : Lens   -> Result
sort Bridge  op perform_bridge : Bridge -> Result
sort Schema  op perform_schema : Schema -> Result
sort Kernel  op perform_kernel : Kernel -> Result
sort Recipe  op perform_recipe : Recipe -> Result
sort Bus     op perform_bus    : Bus    -> Result
sort Param   op perform_param  : Param  -> Result
```

The theory carries no axioms: the effect signature is a pure data declaration. The free-monad pure/bind structure that unifies the families is the `Monad` theory from `neume_cat::theories::monad::theory`, layered on top once a concrete handler instantiates the effect functor. The monad laws (left identity, right identity, associativity) are checked there, not re-derived by `Term`.

## The `Effect` value

An `Effect` (`effect.rs`) is a three-field struct:

```rust
pub struct Effect {
    pub family: EffectFamily,
    pub kind: EffectKind,          // = String
    pub args: panproto_gat::ModelValue,
}
```

`EffectKind` is a type alias for `String`: the operation name inside a family is a free-form string, not a fixed enum. `neume-effect` does not know every kind a family supports; each handler recognises the kinds it implements and rejects the rest. `args` is an opaque `ModelValue` payload that the handler downcasts to its expected shape.

## The free monad

`Term<R>` (`crates/neume-effect/src/term.rs`) is the standard free-monad encoding with two variants:

```text
Term<R> ::=
  | Pure(R)
  | Impure { effect: Effect,
             continuation: Box<dyn FnOnce(ModelValue) -> Term<R> + Send> }
```

`Pure(R)` is a finished computation carrying its result. `Impure { effect, continuation }` holds an effect to perform plus a continuation that, given the effect's `ModelValue` result, produces the next term. There is no separate bind node: sequencing is fused into the continuation.

`Term` provides `pure_value(r)` (monadic `return`), `perform(effect, f)` (lift an effect, mapping its `ModelValue` result through `f`), and `bind(self, k)`:

```text
bind(Pure(x), k)              = k(x)
bind(Impure(e, c), k)         = Impure(e, |v| bind(c(v), k))
```

`R` is `'static + Send`, and the continuation is `Send`, so terms move across threads.

## The `Handler` trait

A handler interprets one or more families and returns a `ModelValue` that gets fed back into the term's continuation:

```rust
pub trait Handler: Send {
    fn handle(&mut self, effect: &Effect) -> Result<ModelValue, HandlerError>;
}
```

The result type is `ModelValue`. `HandlerError` has a single variant:

```rust
pub enum HandlerError {
    Rejected(String),
}
```

A handler that does not support an effect (wrong family, unknown kind, bad args) returns `HandlerError::Rejected(msg)`. There is no separate `UnhandledFamily` variant: rejection is how a handler declines an effect so a downstream handler can try it.

`run(term, handler)` (`crates/neume-effect/src/handler.rs`) drives a `Term` to completion: it loops, calling `handler.handle(&effect)` on each `Impure` node and feeding the result into the continuation, until it reaches `Pure(r)` (returned as `Ok(r)`) or the first `Rejected` error.

## Handler composition

Handlers compose by fall-through with `Chain<A, B>`, a two-field struct built by `Chain::new(first, second)`:

```rust
let handler = Chain::new(
    DslSchedHandler::new(program),
    Chain::new(DslLensHandler::new(registry), DslSchemaHandler::new(program)),
);
```

`Chain::handle` tries `first`; if `first` returns `HandlerError::Rejected`, `second` gets the effect. Nesting `Chain::new` builds larger stacks; there is no fluent `.chain()` method. `NeverHandler` (rejects every effect) is the fall-through identity, so `Chain::new(h, NeverHandler)` and `Chain::new(NeverHandler, h)` behave like `h` on observable trace.

Two more building blocks live alongside `Chain`:

- `FamilyHandler::new(family, inner)` accepts only effects from `family` and rejects the rest, so per-family handlers can be layered into a `Chain`.
- `TracingHandler` records every effect it sees in a `Vec` and returns `Null`, a fixture for testing the `run` loop and composition.

## Production handlers and their kinds

The library handlers in `crates/neume-effect/` (`SchedHandler`, `LensHandler`, `BridgeHandler`, `KernelHandler`, `ParamHandler`) are reference interpreters. The handlers the DSL actually runs a program through live in [`crates/neume-dsl/src/handlers.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/handlers.rs). Because `kind` is a free-form string, the authoritative list of operation names is the set each production handler matches:

| Handler | Family | `kind` accepted |
| --- | --- | --- |
| `DslSchedHandler` | `Sched` | `schedule_program` |
| `DslLensHandler` | `Lens` | `apply` |
| `DslBridgeHandler` | `Bridge` | `compile` |
| `DslBridgeDirectHandler` | `Bridge` | `compile_stmt` |
| `DslKernelHandler` | `Kernel` | `interpret` |
| `DslKernelDirectHandler` | `Kernel` | `interpret_direct` |
| `DslSchemaHandler` | `Schema` | `denote_program` |

Each of these rejects an effect (with `HandlerError::Rejected`) whose family or kind it does not match. The reference `SchedHandler` recognises `advance` and `emit`; `LensHandler` and `BridgeHandler` recognise `apply`; `KernelHandler` recognises `seed` and `next`.

## Parameter automation (`Param`)

The `Param` family sets a named parameter's value, either once (a whole-piece constant) or via a piecewise-constant `ParamAutomation` over tick ranges. `Effect::param_constant(name, value)` builds the constant form (wire payload `Str("const:<value>")`), and `Effect::param_automation(name, &automation)` builds the automation form (a JSON-encoded `ParamAutomation` in a `Str`). `ParamHandler` decodes whichever shape it receives via `as_param_constant` / `as_param_automation` and stores it under the effect's `kind` (the parameter name); `ParamAutomation::at(tick)` then yields the active value per audio block, holding the last value outside any segment. See [`crates/neume-effect/src/param.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/param.rs). The DSL surface is `param HOST.PARAM = <expr>` where `<expr>` is a constant, an `lfo` / `env` / `cc` modulator, an `arc` curve, or a list of time-ranged segments.

## See also

- [Explanation: effect monad](../explanation/semantics/07-effects.md)
- Implementation: [`crates/neume-effect/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-effect).
- [Reference: declarations](./declarations.md) for the `param` and `mod` forms that surface effects.
