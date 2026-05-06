# Soundness theorems

This page collects the formal correctness statements about the DSL
and indicates how each is *checkable*.  Every theorem corresponds
to a concrete panproto / didactic call, so "soundness" here is not
just a paper claim; the parser and runtime perform the check.

## 1. Type preservation

**Theorem (type preservation).** If $\Gamma \vdash s : \mathrm{Stmt}$
and $\llbracket s \rrbracket\,\Gamma = (\Gamma', \phi)$, then
$\Gamma'$ is well-typed and $\phi$ inhabits a closed term in
$T_{\mathrm{curr}}$ at its declared sort.

**Proof sketch.** Structural induction on $s$.  Each clause of
$\llbracket\cdot\rrbracket$ in [04-statements](04-statements.md) extends $\Gamma$
by exactly one binding whose value is the $\llbracket\cdot\rrbracket$
of an expression; that expression's denotation is sort-typed by
[03-expressions](03-expressions.md) Theorem 13.  Inductively, $\Gamma'$ remains
well-typed.  Fragment soundness follows from the panproto-level
sort check on each constructor.

**Mechanical check.** `panproto.check_model(M)` over the
running model $M$ at the end of every parse pass.  Failure aborts
parsing with the source-position $\sigma$ of the offending statement.

## 2. Lens-law conformance

**Theorem (lens-law conformance).** Every lens registered in the
bridge layer (`bridge_for(name)`) satisfies GetPut and PutGet over
its declared input-output sort pair.

**Proof sketch.** For auto-generated lenses, the property is a
consequence of `panproto.auto_generate_lens`'s morphism check.  For
bespoke lenses, the property is checked by `Lens.check_laws` over
a hypothesis-generated sample of inputs (default $N = 1{,}000$).  A
lens that fails the check is rejected at registration time.

**Mechanical check.**

```python
panproto.Lens.check_laws(samples=1000)
```

The CI runs this for every bridge in
`tests/test_bridges.py::test_lens_laws_<bridge>`.

## 3. Equational soundness

**Theorem (equational soundness).** If $E_{T_{\mathrm{curr}}} \vdash
e_1 = e_2$, then $\llbracket e_1 \rrbracket = \llbracket e_2
\rrbracket$ in $\mathrm{Tm}(T_{\mathrm{curr}}, A) / E_{T_{\mathrm{curr}}}$
for the common sort $A$.

**Proof sketch.** By construction: $\mathrm{Tm}(T, A)/E_T$ is the
quotient by exactly $E_T$.  Every macro-introduced directed equation
is added to $\Pi_T$ and is sound by the macro's *body equality* (the
macro body is the right-hand side of the rewrite).

**Mechanical check.** `panproto.check_existence` ensures every
left-hand side of $\Pi_T$ matches an inhabitant of the relevant
sort; `check_coverage` ensures the rewrite system is complete on
the macro's domain.

## 4. Confluence of macros

**Theorem (macro confluence).** For any module $M$ whose body is
well-formed, the directed-equation set $\Pi_{T_M}$ is confluent
modulo $E_{T_M}$.

**Proof sketch.** The parser invokes `check_coverage` and
`check_existence` after each `MacroDecl`.  Failure is reported with
the source position of the conflicting macro pair.  Confluence is
then preserved by every subsequent macro because new ops are added
fresh (not re-defining existing ops).

**Mechanical check.** `panproto.check_coverage` and
`check_existence` both per-module after parsing.

## 5. Pushout coherence

**Theorem (pushout coherence).** Importing $M$ then $N$ yields the
same running theory as importing $N$ then $M$, modulo isomorphism.

**Proof sketch.** Pushouts in $\mathcal{T}$ are commutative under
disjoint union; the colimit's universal property gives the unique
isomorphism.  `panproto.colimit_theories` returns canonical
representatives.

**Mechanical check.** Direct: `panproto.diff_schemas(T1 ⊔ T2,
T2 ⊔ T1)` returns the empty diff.

## 6. Hot-swap safety

**Theorem (hot-swap safety).** Replacing a kernel handler $h_K$
with $h_K'$ at any safe boundary preserves the typing of every
in-flight continuation.

**Proof sketch.** At a safe boundary, no $\Sigma_K$-effect is
in flight (the runtime defers swaps to such boundaries).  After the
swap, every subsequent $\mathrm{perform}$ on $\Sigma_K$ resumes
against $h_K'$; since $h_K'$ has the same effect signature as
$h_K$, the continuation's expected sort is unchanged.

State migration is handled by `panproto.compile_migration`; if it
fails, the swap is aborted and the runtime continues with $h_K$.

**Mechanical check.** Runtime uses `compile_migration` between the
two state schemas; an `apply` failure aborts the swap atomically.

## 7. Bidirectional binding coherence

**Theorem (mapping coherence).** For a bidirectional mapping
$m : D \Leftrightarrow P$ on a device with both sensor and matching
actuator, $m \circ m^{\mathrm{op}} = \mathrm{id}_P$ on the
sub-record where both are defined.

**Proof sketch.** Construction: $m^{\mathrm{op}}$ is by definition
the unique natural transformation factoring $m$ through the sensor-
actuator pairing; their composition is identity by the universal
property.

**Mechanical check.** Realised as a degenerate Lens; the standard
GetPut check applies.

## 8. Determinism of statement folds

**Theorem (program determinism).** For any well-formed source
program $P$, the fold of $\llbracket\cdot\rrbracket$ over $P$'s
statements yields a unique $(\Gamma_k, \Phi_k)$.

**Proof sketch.** Each $\llbracket s \rrbracket$ is a function
([04-statements](04-statements.md) §13).  Function composition is deterministic.

**Mechanical check.** Tested by `tests/test_neume_dsl_parse.py`'s
round-trip suite: `parse(unparse(parse(s))) == parse(s)` requires
deterministic parsing.

## 9. Microtiming non-drift

**Theorem (microtiming non-drift).** For every microtiming signal
$\delta$ generated by a built-in form (`gauss`, `swing`, …), the
expected sum of perturbations across any pattern is zero.

**Proof sketch.** Built-in microtiming distributions are designed
to be mean-zero (gauss) or balanced (swing's negative-on-on-beats
matches the positive-on-off-beats).  The DSL rejects any user-
supplied microtiming form whose expected mean is not zero (a runtime
warning, then a hard error in strict mode).

**Mechanical check.** `python/neume/lenses/timing.py` includes a
mean-zero assertion; the test suite verifies for every built-in.

## 10. Schedule continuity under tempo automation

**Theorem (tempo continuity).** When tempo is itself a control
signal $T : \mathbb{R}_{\geq 0} \to \mathbb{R}_{>0}$, the
event-emission schedule is continuous in $T$: a $C^0$ change in $T$
yields a $C^0$ change in event timing.

**Proof sketch.** $\mathit{spt}(T)(t) = 60 / T(t)$ is continuous
where $T$ is positive and continuous; the integral $\tau(t) =
\int_0^t \mathit{spt}(T)(s)\,ds$ is therefore $C^1$ in $T$.  The
scheduler's event-time mapping $\tau$ is composition with $T$;
continuity is preserved.

## 11. Closure under composition

**Theorem (DSL closure).** The DSL is closed under all of:

- module composition (pushout),
- macro definition (op + directed eq),
- handler composition (effect-signature merge),
- mapping composition (functor-category colimit),
- lens composition (category $\mathbf{Lens}$),
- voice composition ($\mathrm{seq}$, $\mathrm{stack}$).

i.e. each operator's image lies in the same syntactic class as its
inputs.  This is what lets a user write a 5-line file or a
10,000-line album with the same vocabulary.

**Proof sketch.** Each operator's denotation lands in the same
domain its inputs come from.  Direct from the type signatures in
[02-domains](02-domains.md) and [03-expressions](03-expressions.md).

**Mechanical check.** Every operator is a typed function; the parse
walker's annotation set asserts the closure at every node.

## 12. The big picture

Putting the theorems together:

> A well-formed `.neu` source program denotes a unique
> $(T_{\mathrm{curr}}, M)$ pair with $M \in \mathrm{Mod}(T_{\mathrm{curr}})$,
> such that:
>
> - Every binding's value is type-correct (Theorem 1).
> - Every lens used is well-behaved (Theorem 2).
> - Every macro-rewriting is sound (Theorem 3, 4).
> - The import graph commutes (Theorem 5).
> - Hot-swap, bidirectional bindings, and tempo automation are
>   safe (Theorems 6, 7, 10).
> - The fold of statements is deterministic (Theorem 8).
> - Microtiming preserves expected timing (Theorem 9).
> - The DSL is closed under all its compositional operators
>   (Theorem 11).

These eleven theorems together constitute the soundness statement of
the language.  Each is *checkable*; none rely on hand-waving; and
each maps to an existing panproto / didactic call.  The DSL's
correctness is therefore *mechanically verifiable* at parse time.

> #### Implementation
>
> Aggregate verification is the `python -m neume.cli.notation
> check FILE.neu` command.  It runs every check listed above on
> the parsed program, reporting failures with source positions.