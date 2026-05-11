# Denotational semantics; overview

> **Status.** This chapter is normative: every $\llbracket \cdot
> \rrbracket$ defined here is the **intended** meaning of the
> corresponding surface form. The runtime implements a subset of
> what is specified. The
> [Implementation status](../implementation-status.md) page is the
> authoritative truth table; surface forms tagged **Spec** there
> parse but do not yet execute. Each subsequent section marks the
> wired / partial / spec boundary inline.

This series gives the **full denotational semantics** of the neume
DSL.  The semantics is layered: each page defines an interpretation
function $\llbracket \cdot \rrbracket$ from a slice of the abstract
syntax into a precisely specified mathematical domain.  Composition
of these functions yields the meaning of any well-formed `.neu`
program.

## Reading order

1. [01-syntax](01-syntax.md); the abstract syntax of the DSL as a BNF.
2. [02-domains](02-domains.md); the semantic domains and their universal
   constructions (theories, models, lenses, complements,
   environments).
3. [03-expressions](03-expressions.md); $\llbracket e \rrbracket : \mathbf{Expr}
   \to \mathbf{Term}(T_{\mathrm{curr}})$.
4. [04-statements](04-statements.md); $\llbracket s \rrbracket : \mathbf{Stmt}
   \to \mathrm{Env} \to \mathrm{Env} \times \mathbf{Term}(T_{\mathrm{curr}})$.
5. [05-modules](05-modules.md); module semantics: a module is a triple
   $(T_M, \rho_M, B_M)$; import is a pushout colimit.
6. [06-effects](06-effects.md); algebraic effects + handlers as a free monad
   over the running theory; improvisation kernels are handlers.
7. [07-lenses](07-lenses.md); bridges, lens composition, complement algebra,
   the GetPut/PutGet/PutPut laws.
8. [08-devices](08-devices.md); devices as records of capabilities,
   capability projection, mappings as natural transformations.
9. [09-time](09-time.md); temporal semantics: $\mathrm{Tick}$,
   $\mathrm{Duration}$, $\mathrm{ControlSignal}$, microtiming as
   measure-preserving perturbations.
10. [10-soundness](10-soundness.md); soundness theorems: type preservation,
    lens-law conformance, axiom satisfaction, hot-swap safety.

## Notation conventions

We use the following notation throughout:

- $\mathcal{T}$; the (large) category of panproto theories; objects
  are GAT theories, morphisms are theory morphisms checked by
  `panproto.check_morphism`.
- $\mathrm{Mod}(T)$; the category of models of a theory $T$; a
  model is a sort-and-op interpretation, equivalent to a
  panproto `Schema` whose `Theory` is $T$.
- $T_{\mathrm{spine}}$; the temporal-event spine theory; UPT is
  the colimit of the nine axis sub-theories over $T_{\mathrm{spine}}$.
- $T_{\mathrm{UPT}}$; Universal Pattern Theory.
- $T_{\mathrm{curr}}$; the *running* theory in scope at a given
  source position; starts as $T_{\mathrm{UPT}}$, grows via imports
  and macros.
- $\mathrm{Tm}(T, A)$; the set of closed terms of sort $A$ in
  theory $T$.
- $\rho : T_1 \to T_2$; a theory morphism.
- $T_1 \sqcup_S T_2$; the pushout of $T_1$ and $T_2$ over a shared
  sub-theory $S$.
- $L : A \rightleftarrows B$; a lens between sorts $A$ and $B$, with
  forward $\mathrm{get} : A \to B \times C$ (where $C$ is the
  complement) and reverse $\mathrm{put} : B \times C \to A$.
- $\mathbb{R}$, $\mathbb{Z}$, $\mathbb{N}$, $\mathbb{B}$; the
  reals, integers, naturals, booleans.
- $\mathrm{Free}_T(\Sigma)$; the free model of theory $T$ extended
  by signature $\Sigma$ (the free monad over an effect signature).
- $A \to B$; total function space (we work in classical
  set-theoretic semantics; the GAT layer ensures everything is
  total by construction).
- $A \rightharpoonup B$; partial function space (used only for
  hot-swap and undefined-state cases).
- $\eta_X : X \to F(X)$ and $\mu_X : F(F(X)) \to F(X)$; the unit
  and multiplication of a monad $F$.
- Brackets $\llbracket \cdot \rrbracket$ denote the interpretation
  function being defined in the local section; subscripts
  $\llbracket \cdot \rrbracket_{\rho}$ pin the morphism, theory, or
  environment in scope.

## Layered architecture

The DSL's denotation factors through panproto:

$$
\begin{array}{c}
\textbf{neume DSL source} \\[1ex]
\downarrow \;\text{(parse + walk)} \\[1ex]
\textbf{neume DSL AST}\quad \mathbf{Stmt}^* \\[1ex]
\downarrow \;\text{interpretation }\llbracket\cdot\rrbracket \\[1ex]
\textbf{closed term in } T_{\mathrm{curr}} \\[1ex]
\downarrow \;\text{free-model + scheduler} \\[1ex]
\textbf{event stream} \quad \mathbb{R}_{\geq 0} \to \mathrm{Event}^*
\end{array}
$$

Three properties hold at every horizontal slice:

- **Type preservation.**  If a source program type-checks, its AST
  has a closed term in $T_{\mathrm{curr}}$, which in turn has a free
  model.  *Every* parse-time check the DSL performs is a panproto
  call (`check_morphism`, `check_model`, `check_coverage`,
  `check_existence`).
- **Equational soundness.**  Two source programs that differ only
  by an axiom of $T_{\mathrm{curr}}$ have equal denotations.  Since
  the DSL macros add directed equations, the source-text rewriting
  the parser performs is sound.
- **Lensability.**  Any cross-target hop is a Lens; $\mathrm{put}
  \circ \mathrm{get} = \mathrm{id}$ on the source's slice the
  target preserves, and the complement carries the rest.

Each subsequent page proves a slice of these.

## Conformance with the implementation

For every $\llbracket \cdot \rrbracket$ defined in this series, the
panproto / didactic call(s) implementing it are listed in a
"Implementation" admonition at the end of the section.  This is the
mechanical check that the spec and the code agree.