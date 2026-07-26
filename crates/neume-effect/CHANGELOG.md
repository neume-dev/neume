# Changelog

## Unreleased

### Added

- New crate `neume-effect`.
- `EffectFamily` enum: `Sched`, `PatternTransform`, `Bridge`, `Schema`, `Kernel`, `Recipe`, `Bus`, `Param`, `Rand`.
- `Effect { family, kind, args: ModelValue }` typed effect surface.
- `effect_theory()` returning a `panproto_gat::Theory` with one `Result` sort plus nine family sorts and one `perform_<family>` operation per family.
- `Term<R>` sequential free-term data type with `pure_value`, `request`, `perform`, and `bind`.
- `Handler` trait with object-safe `handle(&Effect) -> Result<ModelValue, HandlerError>`.
- `run(term, &mut handler)` driver loop walking the Term to a `Pure(r)` result.
- `run_with_observer` and `observe` evaluation hooks that expose ordered
  effect/response traces and final results without changing handler behavior.
- `ScriptedHandler` and `ScriptedResponse` for finite deterministic
  observational semantics, including explicit success, unhandled, and failed
  responses.
- `Chain<A, B>` handler composition. Unhandled effects fall through, while recognized interpretation failures propagate.
- `FamilyHandler<H>` isolating one effect family for fine-grained dispatch.
- `TracingHandler` fixture recording every observed effect in a `Vec` and returning `Null`.

### Mathematical content

- Left identity, right identity, and associativity are checked extensionally
  over generated bounded multi-effect terms and continuations under
  deterministic scripts. The claim is observational and scoped to that test
  model; it is not inherited from a separate category-theory certificate.
- The `Chain` handler composition is a fold over the handler list with `HandlerError::Unhandled` as the fall-through signal. `HandlerError::Failed` is absorbing, so malformed in-family effects cannot be masked by a later handler.
- Generated bounded tests compare both associations of three-handler chains,
  both `NeverHandler` identity placements, left-biased success, and the
  distinction between unhandled fallback and terminal failure.

### Current interpreter integration

The DSL schedule, transform, bridge, schema, and kernel handlers wrap their existing direct interpreters. The effect layer provides typed composition and error routing; it does not decompose those interpreters into per-event effects.
