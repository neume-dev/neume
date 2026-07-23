# Changelog

## Unreleased

### Added

- New crate `neume-effect`.
- `EffectFamily` enum: `Sched`, `Lens`, `Bridge`, `Schema`, `Kernel`, `Recipe`, `Bus`, `Param`.
- `Effect { family, kind, args: ModelValue }` typed effect surface.
- `effect_theory()` returning a `panproto_gat::Theory` with one `Result` sort plus eight family sorts and one `perform_<family>` operation per family.
- `Term<R>` free-monad data type with `pure_value`, `perform`, and `bind`. The standard monad laws are inherited from the `neume_cat::theories::monad::theory` certification because the free monad is the initial algebra of its signature.
- `Handler` trait with object-safe `handle(&Effect) -> Result<ModelValue, HandlerError>`.
- `run(term, &mut handler)` driver loop walking the Term to a `Pure(r)` result.
- `Chain<A, B>` handler composition. Unhandled effects fall through, while recognized interpretation failures propagate.
- `FamilyHandler<H>` isolating one effect family for fine-grained dispatch.
- `TracingHandler` fixture recording every observed effect in a `Vec` and returning `Null`.

### Mathematical content

- Free-monad laws (left identity, right identity, associativity) hold by construction since `Term<R>` is the initial algebra of the Effect functor. Unit tests reproduce all three on `Term` directly.
- The `Chain` handler composition is a fold over the handler list with `HandlerError::Unhandled` as the fall-through signal. `HandlerError::Failed` is absorbing, so malformed in-family effects cannot be masked by a later handler.
- The integration test `handler_chain_drives_multi_family_term` builds a three-effect term and verifies that schedule effects and lens effects route to their respective handlers.

### Current interpreter integration

The DSL schedule, lens, bridge, schema, and kernel handlers wrap their existing direct interpreters. The effect layer provides typed composition and error routing; it does not decompose those interpreters into per-event effects.
