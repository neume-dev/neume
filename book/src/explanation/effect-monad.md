# Effect monad and handlers

Neume's DSL is interpreted through an *algebraic effects* free-monad. Each effect family is a sort in an `Effect` Theory; the evaluator is a fold of `Term<R>` against a `Handler`. This chapter explains the design choice and the lawful composition it gives.

## In plain terms

A `.neu` program does several different kinds of things: it schedules events, it applies lenses, it routes through buses, it denotes to schemas, it runs improv kernels, it looks up recipes. A naive implementation has one big interpreter that knows about everything. An effect-monad implementation breaks the interpreter into per-family *handlers* and a small generic kernel that strings them together.

The advantage is composability: you can swap one handler for another (a denote handler that emits panproto Schema vs one that emits Lilypond Schema) without rewriting the kernel. The disadvantage is one layer of indirection that you would not have in a direct interpreter.

## The Effect theory

Seven families, declared as sorts in `effect_theory()` at [`crates/neume-effect/src/effect.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/effect.rs):

| Sort | What its operations do |
| --- | --- |
| `sched` | Schedule a tick advance, emit an event, switch the active voice. |
| `lens` | Look up and apply a registered lens to a pattern. |
| `bridge` | Apply a recipe bridge (lift, project, pushout). |
| `schema` | Denote a statement to a panproto Schema fragment. |
| `kernel` | Run an improv-kernel step (state read / write, branch, commit). |
| `recipe` | Look up a recipe by axis name. |
| `bus` | Route a value to a bus or read a bus parameter. |

Each operation is an `Effect` value carrying:

- A family tag.
- An operation name (string-keyed within the family).
- Arguments (a `Vec<Value>` where `Value` is the universal panproto-expr value type).
- A return-sort tag.

The Theory's signature is the disjoint union of the seven families' operation lists. The Theory's equations include the standard monad laws, inherited from `neume_cat::theories::monad::theory`.

## The free monad

```rust
pub enum Term<R> {
    Pure(R),
    Perform(Effect),
    Bind(Box<Term<R>>, Box<dyn FnOnce(Value) -> Term<R>>),
}
```

`Pure(r)` is the trivial term. `Perform(e)` runs an effect. `Bind(t, k)` sequences `t` with a continuation `k` that receives the value `t` produced.

The free-monad interpretation is the standard one: `run` reduces a `Term<R>` to an `R` by reading off the `Pure` head, or by invoking the active handler on the `Perform` head and threading the result into the continuation if a `Bind` is at the top.

```rust
pub fn run<R, H: Handler>(term: Term<R>, handler: &mut H) -> Result<R, HandlerError>;
```

The implementation at [`crates/neume-effect/src/handler.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/handler.rs) is one screen of code.

## Handlers

```rust
pub trait Handler {
    fn handle(&mut self, eff: &Effect) -> Result<Value, HandlerError>;
}
```

A handler matches on the `Effect` and produces a `Value`. The standard handlers shipped:

| Handler | What it handles | Source |
| --- | --- | --- |
| `SchedHandler` | The `sched` family | [`crates/neume-effect/src/sched_handler.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/sched_handler.rs) |
| `LensHandler` | The `lens` family | [`crates/neume-effect/src/lens_handler.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/lens_handler.rs) |
| `BridgeHandler` | The `bridge` and `recipe` families | [`crates/neume-effect/src/bridge_handler.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/bridge_handler.rs) |
| `SchemaHandler` | The `schema` family | (the `denote` pass) |
| `KernelHandler` | The `kernel` family | [`crates/neume-effect/src/kernel_handler.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/kernel_handler.rs) |
| `ParamHandler` | Parameter automation effects | [`crates/neume-effect/src/param_handler.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/param_handler.rs) |

The DSL's actual handlers live in `neume-dsl` (the `Dsl*Handler` family at [`crates/neume-dsl/src/handlers.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/handlers.rs)). They wrap the generic handlers with DSL-specific state (the program AST, the lens registry, the bus topology).

## Chain composition

Handlers compose through `Chain<A, B>`:

```rust
let h = Chain::new(SchedHandler::new(), LensHandler::new())
        .chain(BridgeHandler::new())
        .chain(KernelHandler::new())
        .chain(SchemaHandler::new())
        .chain(ParamHandler::new());
```

`Chain<A, B>` tries `A`'s `handle` first; if `A` returns `HandlerError::UnhandledFamily`, `B` gets the effect. This is the *coproduct* in the handler category.

The chain is associative: `(A . B) . C = A . (B . C)`. The `NeverHandler` (handles nothing) is the right identity; the `FullHandler` (handles every family) is the left absorber.

Tested at [`crates/neume-effect/tests/end_to_end.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/tests/end_to_end.rs).

## Why algebraic effects

The legacy implementation had four interpreters (kernel free-monad, schedule evaluator, bridge interpreter, denote-to-schema). Each was bespoke; each duplicated the monadic machinery. Refactoring meant touching four places.

The effect-monad implementation collapses them to one generic kernel + per-family handlers. New effects are new handlers, not new interpreters. Effect interactions (e.g. a kernel step that schedules an event) compose through `Chain` rather than through cross-interpreter calls.

The downside is one layer of indirection at every `Perform`: the kernel dispatches through a trait-object call. The handlers are designed to be cheap-to-dispatch (the family tag is checked first; mismatches reject fast).

## Monad laws

The free monad obeys the standard laws:

- **Left identity**: `bind(pure(a), k) = k(a)`.
- **Right identity**: `bind(t, pure) = t`.
- **Associativity**: `bind(bind(t, f), g) = bind(t, |a| bind(f(a), g))`.

These are inherited from `neume_cat::theories::monad::theory` (the categorical theory of monads) and are not re-proven; the `panproto_gat::check_model` infrastructure verifies that the implementation of `pure` and `bind` against the laws holds.

## Improv kernels

The improv-kernel layer is the most interesting client of the effect monad. An improv kernel is:

```neume
improv kernel walk on kick seed 42 where
  state s = 0
  handler step ->
    do
      let next_s = s + 1
      perform sched.emit_event(MidiEvent { pitch=60, ... })
      yield Term::Pure(())
```

The `do` block compiles to a `Term`. The `perform sched.emit_event(...)` is a `Perform(Effect::Sched(emit_event, ...))`. The kernel's state mutation (`let next_s = s + 1`) is a `Perform(Effect::Kernel(set_state, ...))`. The whole kernel runs through `run(term, handler)`; the handler chains `SchedHandler` + `KernelHandler`.

The `branch :tag` / `commit :tag` operations open alternative continuations in the kernel monad; `KernelHandler::commit_tag` chooses one of the open alternatives. This is how the kernel implements *probabilistic choice* and *backtracking* without changing the rest of the engine.

## See also

- [Reference: effect families](../reference/effect-families.md)
- [Explanation: semantics — effect monad](./semantics/07-effects.md) for the formal treatment.
- [Reference: declarations (improv kernel)](../reference/declarations.md)
- Implementation: [`crates/neume-effect/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-effect).
