# Effect families

The DSL's program semantics is given by an algebraic effects monad with seven families. The `Effect` theory and the free-monad term type live in [`crates/neume-effect/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-effect); each family has a dedicated `Handler` impl.

The denotational story is in [Explanation: effect monad](../explanation/semantics/07-effects.md). This page enumerates the seven families with their operations.

## The seven families

| Family | Role | Handler |
| --- | --- | --- |
| `sched` | Schedule operations (tick advance, event emit) | `SchedHandler` |
| `lens` | Lens application | `LensHandler` |
| `bridge` | Recipe-bridge application | `BridgeHandler` |
| `schema` | Denote-to-Schema (panproto Schema emission) | `SchemaHandler` |
| `kernel` | Improv kernel evaluation (free-monad bookkeeping) | `KernelHandler` |
| `recipe` | Recipe-registry lookup | (inside `BridgeHandler`) |
| `bus` | Bus routing | (inside `SchedHandler`) |

Each family is a sort in the `Effect` theory:

```text
sort Effect[sched]
sort Effect[lens]
sort Effect[bridge]
sort Effect[schema]
sort Effect[kernel]
sort Effect[recipe]
sort Effect[bus]
```

Operations on each family are dispatched through `Term::Perform(effect)` and intercepted by the corresponding `Handler::handle(&mut self, eff: &Effect) -> Result<Value, HandlerError>`.

## The free monad

```text
Term<R> ::=
  | Pure(R)
  | Perform(Effect)
  | Bind(Box<Term<R>>, Box<dyn FnOnce(Value) -> Term<R>>)
```

`Pure(R)` is the trivial term. `Perform(Effect)` runs an effect operation. `Bind` sequences a term with a continuation: the continuation receives the value the term produced.

The monad laws (left identity, right identity, associativity) are inherited from `neume_cat::theories::monad::theory` and checked by `panproto_gat::check_model`. The free monad does not re-derive them.

## Handler composition

Handlers compose via `Chain<A, B>`:

```rust
let handler = Chain::new(SchedHandler::new(), LensHandler::new())
              .chain(BridgeHandler::new())
              .chain(KernelHandler::new())
              .chain(SchemaHandler::new())
              .chain(ParamHandler::new());
```

`Chain<A, B>` tries `A`'s `handle` first; if `A` rejects (returns `HandlerError::UnhandledFamily`), `B` gets the effect. The composition is associative; the `NeverHandler` (rejects everything) is the right identity.

## Schedule operations (`sched`)

The schedule family carries the per-voice `Pattern<MidiEvent>` materialisation:

- `sched.emit_event(event)` — append an event to the current voice's pattern.
- `sched.advance_tick(n)` — advance the cursor by `n` ticks (for `>>` composition).
- `sched.set_voice(name)` — switch which voice's pattern accumulates events.

## Lens operations (`lens`)

- `lens.apply(lens_name, pattern, args)` — run a registered lens.
- `lens.compose(a, b)` — compose two lenses into one.

## Bridge operations (`bridge`)

- `bridge.lift(genre, value)` — lift a value into a bridged genre.
- `bridge.project(genre, value)` — project a value out.
- `bridge.pushout(g1, g2, ...)` — colimit composition of genres.

## Schema operations (`schema`)

- `schema.denote(stmt)` — emit a panproto-schema Schema for a statement.
- `schema.protocol(name)` — look up a registered protocol.

## Kernel operations (`kernel`)

- `kernel.run(state, term)` — evaluate an improv kernel term.
- `kernel.commit(tag)` — choose one of the open `branch :tag` alternatives.

## Recipe operations (`recipe`)

- `recipe.lookup(axis, name)` — fetch a recipe by axis name.
- `recipe.list(axis)` — enumerate registered recipes on an axis.

## Bus operations (`bus`)

- `bus.route(source, target, params)` — route from source to target.
- `bus.set_param(host, name, value)` — set a parameter on a bus / voice.

## Parameter automation (`Effect::Param`)

A separate `Effect::Param` family supports time-range-keyed parameter automation; see [`crates/neume-effect/src/param.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/src/param.rs). The DSL surface is `param HOST.PARAM = <expr>` where `<expr>` is a constant, an `lfo` / `env` / `cc` modulator, an `arc` curve, or a list of time-ranged segments.

## See also

- [Explanation: effect monad](../explanation/semantics/07-effects.md)
- Implementation: [`crates/neume-effect/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-effect).
- [Reference: declarations](./declarations.md) for the `param` and `mod` forms that surface effects.
