# Effect monad

The DSL's evaluation context is the *free monad* on a closed signature of seven effect families.

## Surface

```text
do
  let x = perform fam.op(args)
  ...
branch :tag EXPR
commit :tag
```

## Abstract syntax

```rust
pub enum Term<R> {
    Pure(R),
    Perform(Effect),
    Bind(Box<Term<R>>, Box<dyn FnOnce(Value) -> Term<R>>),
}

pub struct Effect {
    pub family: EffectFamily,
    pub op_name: String,
    pub args: Vec<Value>,
    pub return_sort: SortRef,
}
```

`EffectFamily` is the closed enum of seven families (`sched`, `lens`, `bridge`, `schema`, `kernel`, `recipe`, `bus`).

## Semantic domain

We model the free monad in the standard way @plotkin2003algebraic. Let $\Sigma$ be the seven-family signature. The free monad $T_\Sigma$ on $\Sigma$ has:

- Objects of $\mathbf{Set}$ as carriers.
- For each set $X$, $T_\Sigma(X)$ is the set of *terms* over the signature with leaves in $X$.

The unit $\eta : X \to T_\Sigma(X)$ is $\eta(x) = \mathsf{Pure}(x)$. The multiplication $\mu : T_\Sigma(T_\Sigma(X)) \to T_\Sigma(X)$ flattens nested terms.

Equivalently: $T_\Sigma$ is the free monad on the polynomial endofunctor $\Sigma$; the monad laws hold by construction.

## Interpretation

The denotation of a term against a handler $h$ is:

$$
\llbracket t \rrbracket_h : T_\Sigma(\mathsf{Value}) \to \mathsf{Value}_\bot
$$

defined inductively:

$$
\begin{aligned}
\llbracket \mathsf{Pure}(v) \rrbracket_h &= v \\
\llbracket \mathsf{Perform}(e) \rrbracket_h &= h(e) \\
\llbracket \mathsf{Bind}(t, k) \rrbracket_h &= \llbracket k(\llbracket t \rrbracket_h) \rrbracket_h
\end{aligned}
$$

The handler $h : \mathsf{Effect} \to \mathsf{Value}_\bot$ is a function over the effect signature; in implementation it is a trait object.

## Handler composition

A *handler chain* $h_1 \oplus h_2$ tries $h_1$ first; on rejection ($h_1(e) = \mathsf{UnhandledFamily}$), $h_2$ gets the effect. The composition operator is associative:

$$
(h_1 \oplus h_2) \oplus h_3 = h_1 \oplus (h_2 \oplus h_3).
$$

The right identity is $\mathsf{NeverHandler}$ (rejects everything):

$$
h \oplus \mathsf{NeverHandler} = h.
$$

The category of handlers $\mathbf{Handler}$ has families as morphism source / target and handlers as morphisms.

## The monad laws

Inherited from the free-monad construction:

- **Left identity**: $\mathsf{Bind}(\mathsf{Pure}(x), k) = k(x)$.
- **Right identity**: $\mathsf{Bind}(t, \mathsf{Pure}) = t$.
- **Associativity**: $\mathsf{Bind}(\mathsf{Bind}(t, f), g) = \mathsf{Bind}(t, \lambda a.\,\mathsf{Bind}(f(a), g))$.

The neume-effect crate witnesses these through `panproto_gat::check_model` against `neume_cat::theories::monad::theory`.

## The seven families

| Family $f$ | Operations |
| --- | --- |
| $\mathsf{sched}$ | $\mathsf{emit\_event}$, $\mathsf{advance\_tick}$, $\mathsf{set\_voice}$ |
| $\mathsf{lens}$ | $\mathsf{apply}$, $\mathsf{compose}$ |
| $\mathsf{bridge}$ | $\mathsf{lift}$, $\mathsf{project}$, $\mathsf{pushout}$ |
| $\mathsf{schema}$ | $\mathsf{denote}$, $\mathsf{protocol}$ |
| $\mathsf{kernel}$ | $\mathsf{run}$, $\mathsf{commit}$, $\mathsf{branch}$, $\mathsf{state}$ |
| $\mathsf{recipe}$ | $\mathsf{lookup}$, $\mathsf{list}$ |
| $\mathsf{bus}$ | $\mathsf{route}$, $\mathsf{set\_param}$ |

Each family is a sort in the Effect Theory; operations are sorts' arrows.

## Soundness

The implementation in [`crates/neume-effect/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-effect) realises $T_\Sigma$ as the `Term` type and the handlers as `Handler` trait impls. The property-test harness at [`crates/neume-effect/tests/end_to_end.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-effect/tests/end_to_end.rs) verifies:

- Monad laws on randomly-generated terms.
- Chain associativity on randomly-generated handler triples.
- NeverHandler identity.

## Improv kernels

An improv kernel is a `Term` with `sched` and `kernel` effects. The kernel's state lives in the `KernelHandler`. The `branch :t` operation opens an alternative continuation; `commit :t` chooses one. The semantics is the standard one for *non-deterministic effects* @plotkin2003algebraic: $\mathsf{branch}$ adds a state slot; $\mathsf{commit}$ selects a slot and discards the others.

## What is intentionally not modelled

- **Concurrent effects**: the free monad we use is *sequential* (`Bind` threads one continuation). Concurrent effects (where two effects run in parallel and synchronise) need an applicative-style structure, which neume does not currently expose.
- **Cross-family laws**: we have not stated equations between effect families. In practice some pairs (e.g. $\mathsf{sched}.\mathsf{advance}$ commutes with $\mathsf{lens}.\mathsf{apply}$ on disjoint voices) would benefit from explicit equations; the implementation does not depend on them.
- **Continuations as first-class values**: the `branch` / `commit` mechanism captures continuations, but they are not exposed as values to the surface DSL.

## See also

- [Reference: effect families](../../reference/effect-families.md)
- [Explanation: effect monad and handlers](../effect-monad.md)
- @plotkin2003algebraic for the algebraic-effects foundation.
- Implementation: [`crates/neume-effect/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-effect).
