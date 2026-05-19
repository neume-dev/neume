# Changelog

## Unreleased — Phase 6 slice 1

### Added

- New crate `neume-effect`.
- `EffectFamily` enum: `Sched`, `Lens`, `Bridge`, `Schema`, `Kernel`, `Recipe`, `Bus`.
- `Effect { family, kind, args: ModelValue }` typed effect surface.
- `effect_theory()` returning a `panproto_gat::Theory` with one `Result` sort + 7 family sorts and one `perform_<family>` op per family (7 ops total).
- `Term<R>` free-monad data type with `pure_value`, `perform`, and `bind`. The standard monad laws are inherited from the Phase 1 `neume_cat::theories::monad::theory` certification — the free monad is the initial algebra of its signature, so the laws transport by construction.
- `Handler` trait with object-safe `handle(&Effect) -> Result<ModelValue, HandlerError>`.
- `run(term, &mut handler)` driver loop walking the Term to a `Pure(r)` result.
- `Chain<A, B>` handler composition (try first; fall through to second on rejection).
- `FamilyHandler<H>` isolating one effect family for fine-grained dispatch.
- `TracingHandler` fixture recording every observed effect in a `Vec` and returning `Null`.

### Test totals after slice 1

- 12 unit tests + 4 integration tests = **16 total** in `neume-effect`.
- Workspace total: **1,869 tests passing, 0 failed.**

### Mathematical content

- Free-monad laws (left-id, right-id, associativity) hold by construction since `Term<R>` is the initial algebra of the Effect functor; Phase 1 already certified the abstract `Monad` theory via `check_model`. The slice-1 unit tests reproduce all three on `Term` directly.
- The `Chain` handler composition is a fold over the handler list with `HandlerError::Rejected` as the empty-acceptance signal — the standard cofold for effect-handler composition.
- The integration test `unified_evaluator_drives_multi_family_term_through_chain` builds a 3-effect term (Sched.advance(10), Sched.advance(5), Lens.apply("transpose")) and verifies the SchedHandler accumulates the correct tick (15) and the LensHandler records the one application. This is the slice-1 witness that the unified evaluator can already replace the historical four-interpreter dispatch in functionality, even though the rewire of `neume-dsl/src/{kernel,schedule,bridge,denote}.rs` to use `Term`/`Handler` is deferred to slice 2.

### Pending in subsequent slices

- Migrate `neume-dsl/src/kernel.rs` to construct `Term<KernelOutput>` and run it through a `KernelHandler` instead of the current bespoke free-monad implementation. Single-interpreter migration; tractable scope.
- Migrate the `schedule`, `bridge`, `denote` interpreters one at a time, in the same fashion. Each becomes a `Handler` for its effect family.
- Add `Chain<KernelHandler, Chain<ScheduleHandler, Chain<BridgeHandler, DenoteHandler>>>` as the unified evaluator entry-point. Once all four are migrated, the historical interpreter modules collapse to thin wrappers around `run(term, &mut chain)`.
- R8 extension: Phase 6's `Effect::param` operation accepts either a single evaluator or a `list<Segment { range: Range<Tick>, evaluator: Expr }>` (Task #13).
