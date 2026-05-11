# Algebraic effects and improvisation

> **Status: Wired (kernels) / Partial (live dispatch).**
> `neume_dsl::kernel::interpret_kernel` reduces a kernel's state
> initialisers and handler-clause bodies as a free monad over the
> kernel's effect signature: `perform op(args)` dispatches to the
> matching handler clause and recursively evaluates its body;
> `branch :tag body` and `commit :tag` walk the choice tree;
> `do { let; yield; bare }` threads state through.
> `neume_dsl::kernel::check_kernels` is the schedule-time static
> validator wired into `schedule()`. Outside an improv kernel, the
> pattern-context evaluator (`eval_pattern_expr`) also handles
> `do`, `branch`, `commit`, and `perform` (the latter two as
> silence in pure pattern context, since there is no handler scope
> to dispatch through). The remaining work is live dispatch from
> voice contexts so a running improv kernel mutates the pattern
> stream in real time. See
> [Implementation status](../implementation-status.md#dsl-surface).

Improvisation in the DSL is realised as *algebraic effects with
handlers*, in the style of Plotkin & Pretnar (2009).  This page
gives the formal denotation: what `perform`, `branch`, `commit`
mean, what an `improv kernel ... handler do ... end` block denotes,
and how kernel composition works.

## 1. Effect signatures

An **effect signature** $\Sigma$ is a panproto Theory whose
operations are *requests* a continuation can make and whose
return-sorts are *responses* a handler must produce.

For an improv kernel `K`, its signature is

$$
\Sigma_K \;=\; \big(\,\{\mathrm{op}_1, \dots, \mathrm{op}_n\},\, \{R_1, \dots, R_n\}\,\big)
$$

where each $\mathrm{op}_i$ has $\mathit{dom}(\mathrm{op}_i) =
(A_{i,1}, \dots, A_{i,k_i})$ and $\mathit{cod}(\mathrm{op}_i) = R_i$.

This is just a sub-Theory of $T_{\mathrm{curr}}$ whose ops are
labelled "effect"; nothing distinguishes effect ops from regular
UPT ops *except* that they are intended to be intercepted by a
handler.

## 2. The free monad

For a theory $T$ and signature $\Sigma$, define the functor

$$
F_T^\Sigma(X) \;=\; X \;\;+\;\; \sum_{\mathrm{op} \in \Omega_\Sigma}
   \mathit{dom}(\mathrm{op}) \times (\mathit{cod}(\mathrm{op}) \to F_T^\Sigma(X))
$$

This is the standard *signature-functor unfolding*; its initial
algebra carrier is the free monad
$\mathrm{Free}_T^\Sigma : \mathbf{Set} \to \mathbf{Set}$ with unit
$\eta$ and bind $\gg\!=$.  An expression with effects has type
$\mathrm{Free}_T^\Sigma(A)$ for its return sort $A$.

Concretely: a value of type $\mathrm{Free}_T^\Sigma(A)$ is either

- a **pure** value $\eta(a)$ with $a \in \mathrm{Tm}(T, A)$, or
- a **request node** $\mathrm{Op}(\mathrm{op}, \vec{x}, k)$ with
  $\mathrm{op} \in \Omega_\Sigma$, arguments $\vec{x}$ in
  $\mathit{dom}(\mathrm{op})$, and a continuation
  $k : \mathit{cod}(\mathrm{op}) \to \mathrm{Free}_T^\Sigma(A)$.

## 3. Performing

The `perform` form constructs a request node:

$$
\llbracket \mathrm{Perform}(\mathrm{op}, \vec{e}) \rrbracket
    \;=\; \mathrm{Op}(\mathrm{op}, \llbracket \vec{e} \rrbracket, \eta)
$$

i.e. ask the handler for a value of $\mathrm{cod}(\mathrm{op})$,
then continue with that value (the trivial continuation
$\eta$ wraps the response into the same monad).

Since the parser threads the *enclosing continuation* through
$\mathrm{Free}_T^\Sigma$ during elaboration, the actual
continuation $k$ is not the trivial $\eta$ but the rest of the
voice's body; supplied by the standard CPS transform.

## 4. Handlers

An **improv kernel** is a *handler* in the algebraic-effects
sense.  Its denotation is a function

$$
h_K \;:\; \Sigma_K \rightsquigarrow T \;=\;
   \prod_{\mathrm{op} \in \Omega_{\Sigma_K}}
     \mathit{dom}(\mathrm{op}) \times (\mathit{cod}(\mathrm{op}) \to \mathrm{Tm}(T, A))
        \to \mathrm{Tm}(T, A)
$$

i.e. for each operation, a clause taking the request's arguments and
the continuation $k$, returning a $T$-term of the *whole*
expression's return sort $A$.

Given $h_K$, the **handle** function $h_K^* : \mathrm{Free}_T^{\Sigma_K}(A)
\to \mathrm{Tm}(T, A)$ is defined by structural recursion:

$$
\begin{aligned}
h_K^*(\eta(a))                         &= a \\
h_K^*(\mathrm{Op}(\mathrm{op}, \vec{x}, k)) &= h_K(\mathrm{op})(\vec{x}, h_K^* \circ k)
\end{aligned}
$$

Note the $h_K^* \circ k$: the handler clause receives a continuation
that has already been folded by the same handler.  This is what
makes handlers *first-class with respect to themselves*; a clause
can re-call its own continuation any number of times (or zero, or
many) and the rest of the program respects each invocation.

## 5. Surface form

A kernel declaration

```neu
improv kernel K on V
    state s_1 = e_1
    ...
    state s_n = e_n
    handler do
        op_1 (x_1, ..., x_k) -> body_1
        ...
        op_m (x_1, ..., x_l) -> body_m
    end
end
```

denotes the handler $h_K$ whose clauses are

$$
h_K(\mathrm{op}_i)(\vec{x}, k) \;=\;
    \mathrm{let}\; r = \llbracket \mathit{body}_i \rrbracket_{\Gamma[\vec{x}, \mathrm{state}_K]}\;
    \mathrm{in}\; k(r)
$$

where $\mathrm{state}_K$ is the kernel's existentially-quantified
state record (initialised by the `state` lines).

## 6. Delimited control: branch and commit

The two delimited-control operations have the standard
"continuation-with-prompt" semantics.

For a `branch :tag e` expression occurring inside a handler
clause:

$$
\llbracket \mathrm{Branch}(\tau, e) \rrbracket
    \;=\; \mathrm{Op}(\mathrm{branch}_\tau, \emptyset, \lambda \mathit{val} \to k(\mathit{val}))
$$

i.e. perform a built-in `branch` request whose handler's response
$\mathit{val}$ is fed into the outer continuation $k$.  The
handler clause for `branch` is built into the kernel runtime: it
*forks* the current configuration, runs the inner $e$, and stores
the result keyed by $\tau$.

For `commit :tag`:

$$
\llbracket \mathrm{Commit}(\tau) \rrbracket
    \;=\; \mathrm{Op}(\mathrm{commit}_\tau, \emptyset, \mathrm{abort})
$$

i.e. perform a `commit` request whose handler-side action is
*selecting* the $\tau$-tagged branch and discarding the others;
the continuation is aborted (see `\mathrm{abort}` below).

The implementation of branch+commit uses panproto's
`MigrationBuilder`/`compile_migration` to materialise the
forked configurations as schema fragments and choose the
committed one atomically.

## 7. Composition of kernels

Two kernels with disjoint effect signatures stack:

$$
\Sigma_{K_1} \cap \Sigma_{K_2} = \emptyset
\implies (h_{K_1} \circ h_{K_2})^* = h_{K_1}^* \circ h_{K_2}^*
$$

i.e. the order of handlers doesn't matter when they handle
non-overlapping ops.  The DSL surface
`improv K_1 + K_2 on V` denotes this composed handler.

When signatures overlap, the leftward kernel handles first; an
op in the overlap can be re-emitted by the inner kernel and caught
by the outer one (`perform`-passthrough).  This is the
*right-handler-binds-tighter* convention.

## 8. Reified parameters

Every kernel exposes a *parameter record* $P_K$ of mod-source-able
real-valued knobs (density, surprise, coverage, attention, …).
Formally, $P_K$ is part of the kernel's existential state but with
a *projection* into UPT's `ControlSignal` sub-theory:

$$
\mathrm{params}_K : K.\mathrm{state} \to P_K \subseteq \mathrm{ControlSignal}^{n}
$$

Mappings (`mapping launch = knob 1 -> kernel.K.density`) are the
standard natural transformations from a sensor sort to $P_K$
([08-devices](08-devices.md)).

## 9. Hot-swap

The runtime supports replacing a kernel's handler at any safe
boundary.  Formally, this is *handler substitution*: given the
running configuration $(\Gamma, \sigma)$ with active handler $h_K$,
swap in a new handler $h_K'$ such that the new configuration
$(\Gamma, \sigma)$ uses $h_K'$ for all subsequent effect operations
on $K$'s signature.  Continuations already in flight resume against
$h_K'$ at their next `perform`.

The state $\sigma_K$ is migrated by `panproto.compile_migration`
between the old and new state schemas.  If migration fails (the
schemas are incompatible), the swap is aborted with a runtime
error; the playing program continues unaffected.

## 10. Properties

**Effect-handler factorisation.** Every expression with effects
factors as $\eta(a) \;\gg\!=\; \mathrm{handle}(h_K)$ (Eilenberg-
Moore decomposition).

**Substitutivity of pure terms.** A `perform`-free expression is
isomorphic to its underlying $\mathrm{Tm}(T, A)$ value;
$\mathrm{Free}_T^\emptyset \cong \mathrm{Id}$.

**Orthogonality.** Kernels with disjoint signatures commute under
composition (§7), so the user can re-order their `improv` chain
without changing the program's denotation.

**State encapsulation.** $\sigma_K$ is hidden behind $P_K$; a kernel
swap that preserves $P_K$'s schema preserves all observable behaviour
modulo the new handler's clauses.

**Continuation safety.** `branch` + `commit` form a paired delimiter
in the standard sense: every `branch` must be matched by a
`commit` of the same tag in lexical scope, otherwise the kernel is
ill-formed.  The parser enforces this by tag-matching.

> #### Implementation
>
> The free monad and handler-fold live in
> the `neume-improv` crate.  Branch/commit reduce to
> `panproto.MigrationBuilder` operations.  Kernel state is
> stored in a `dx.Model` with the kernel's parameter projection
> declared as a `dx.Embed[ControlSignal]` field.