# Module semantics

> **Status: Wired.** `import 'path' [as alias]` is resolved via
> `neume_dsl::resolver`; the imported file's top-level `export
> name1, name2` filters which decls reach the host program.
> `module name [extends ...] [exports ...] where ... body` has its
> body declarations lifted into the host scope by
> `neume_dsl::module_merge::merge_modules`. Parent-module pushouts
> are computed at schedule time by
> `neume_dsl::theory_check::check_module_pushouts` using
> `panproto_gat::colimit_by_name` with the empty theory as the
> shared object (disjoint-sum semantics). See
> [Implementation status](../implementation-status.md#dsl-surface).

A module is the unit of theory extension.  Its denotation is a
triple

$$
\llbracket \mathrm{module}\;M \rrbracket
\;=\; \big( T_M,\; \rho_M : T_M \to T_{\mathrm{tgt}},\; B_M \big)
$$

where $T_M \in \mathcal{T}$ is the module's theory, $\rho_M$ is a
checked theory morphism into the target (UPT by default), and $B_M$
is the module's *body*: a finite list of named declarations whose
values inhabit $\mathrm{Tm}(T_M, \cdot)$.

## 1. Module declaration

For

$$
\mathrm{module}\;M\;\mathrm{extends}\;T_1, \dots, T_k\;\{\;s_1\;\dots\;s_n\;\}
$$

the denotation is

$$
\begin{aligned}
T'_M     &= T_1 \sqcup_{T_{\mathrm{spine}}} \dots \sqcup_{T_{\mathrm{spine}}} T_k \\
T_M      &= T'_M \cup \mathrm{macros}(s_1, \dots, s_n) \\
B_M      &= \{\, n \mapsto \llbracket s_i \rrbracket\,
                \mid s_i \text{ binds the name } n \in \mathrm{exports}(M) \,\} \\
\rho_M   &= \mathrm{check\_morphism}(T_M, T_{\mathrm{tgt}})
\end{aligned}
$$

Three things to notice:

1. The *theory part* $T_M$ is extracted by walking the body for
   `MacroDecl`s (which add ops + directed equations to
   $T_{\mathrm{macros}}$) and `LetDecl`s with explicit sort
   ascription (which add no ops, but may pin axes).  All other
   declarations contribute only to the body $B_M$.
2. The morphism $\rho_M$ is *not* a free choice: there is exactly
   one canonical morphism into the colimit
   $T_{\mathrm{tgt}} = \mathrm{UPT} \sqcup T_{\mathrm{macros}}$
   given by the universal property of the pushout.
3. The body $B_M$ is restricted to *exported* names; private
   bindings stay in the module's local environment but are not
   exposed to importers.

## 2. The export clause

For

$$
\mathrm{exports}\;n_1, \dots, n_m
$$

inside a module body, the parser annotates the names $n_1 \dots n_m$
as *visible* through the module's outward interface.  An *unexported*
name is still usable inside the module body but is omitted from
$B_M$.  Wildcard `exports *` includes every binding declared at the
module's top level.

## 3. Imports

For

$$
\mathrm{import}\;M\;[\,\mathrm{as}\;\alpha\,]
$$

at a source position with running theory $T_{\mathrm{curr}}$, the
denotation is

$$
\begin{aligned}
S       &= T_{\mathrm{shared}}(T_{\mathrm{curr}}, T_M)
            \quad \text{(largest common sub-theory)} \\
T'_{\mathrm{curr}} &= T_{\mathrm{curr}} \sqcup_S T_M \\
\Gamma' &= \Gamma \cup
            \{ (\alpha\;?\;\alpha\,.\,n\;:\;n) \mapsto B_M(n)
                \mid n \in \mathrm{dom}(B_M) \}
\end{aligned}
$$

i.e. the running theory becomes the pushout, and the module's
exported bindings are added to $\Gamma$ (qualified by the alias if
one was supplied).

The pushout is computed by `panproto.colimit_theories`.  Conflicts
on shared sorts collapse silently (this is the *intended*
identification: two modules using the same sort name *for the same
concept* should agree); conflicts on op definitions are static
errors caught by panproto.

## 4. Lookup of qualified names

For an identifier $\alpha\,.\,n$ where $\alpha$ binds a module $M$
in $\Gamma$:

$$
\llbracket \alpha\,.\,n \rrbracket_\Gamma \;=\;
\begin{cases}
B_M(n) & \text{if } n \in \mathrm{dom}(B_M) \\
\bot   & \text{otherwise (static error)}
\end{cases}
$$

Multi-level qualification $\alpha\,.\,\beta\,.\,n$ is recursive:
$M.\beta$ must itself bind a module.

## 5. Confluence and well-formedness

A module is *well-formed* iff:

1. $\rho_M$ exists, i.e. `panproto.check_morphism` succeeds.
2. Every body declaration's interpretation is a closed term in
   $T_M$.
3. The set of macro-induced directed equations $\Pi_{T_M}$ is
   confluent modulo $E_{T_M}$ (`check_coverage` + `check_existence`).
4. No cycle exists in the import DAG.
5. No exported name shadows a UPT primitive (a sort or op name
   already in $\Sigma_{T_{\mathrm{UPT}}} \cup \Omega_{T_{\mathrm{UPT}}}$);
   shadowing is permitted only with `as` qualification on import.

## 6. Properties

**Pushout coherence.** Importing $M$ then $N$ yields the same
$T_{\mathrm{curr}}$ as importing $N$ then $M$, modulo isomorphism:
$$
T_{\mathrm{curr}} \sqcup_S T_M \sqcup_{S'} T_N
\;\cong\;
T_{\mathrm{curr}} \sqcup_{S''} T_N \sqcup_{S} T_M.
$$
This is the universal property of the colimit.

**Composition associativity.** $\,(M \sqcup N) \sqcup P \cong M \sqcup
(N \sqcup P)$.

**Export hiding.** $B_M$ is unchanged by adding or removing
*non-exported* bindings to the module body; they cannot affect any
importer's $\Gamma$.

**Macro confluence preservation.** If $T_M$ and $T_N$ are each
confluent and their *intersection* of macro signatures is empty,
then $T_M \sqcup T_N$ is confluent.

**Cyclic-import detection.** Modules form a strict partial order by
import; the parser computes a topological sort before evaluating
any module body.

## 7. Interaction with the running theory

Inside a module body, $T_{\mathrm{curr}}$ is the module's own
$T_M$; *not* the importer's.  This means:

- `theory pitch : ...` inside `module M` pins $M$'s pitch axis,
  not the importer's.
- A macro defined in $M$ uses $M$'s ambient theory at the
  *definition* site, but is *re-elaborated* at the call site
  (hygienic-macro semantics).  Free identifiers like `@scale`
  inside the macro body resolve at the call site.

This separation is what makes a module *re-usable*: its internal
theory invariants don't leak into the importer.

## 8. First-class modules

A module binding can be passed as a value of sort `Module`:

$$
\llbracket \mathrm{ModuleAsValue}(M) \rrbracket
    \;=\; (T_M, \rho_M, B_M)
$$

The `Module` sort is part of UPT.  This enables higher-order forms:
a *tradition combinator* that takes two tradition modules and
returns a third (e.g., `compose_genres(Hindustani, Gamelan)`).
Such combinators inhabit the function sort `Module \to Module`.

This is the standard ML-style *first-class module* feature; a
module value carries a full triple, so passing it is enough to
reconstitute its theory and bindings at any call site.

## 9. Staged elaboration

The parser elaborates a `.neu` file in three passes:

1. **Discover.** Collect all `module`, `import`, `macro`, and
   binding declarations; build the import DAG.  No body
   interpretation yet.
2. **Theory build.** Topologically traverse the DAG, computing
   $T_M$, $\rho_M$ for each module; verify pushouts.
3. **Body interpret.** Evaluate every binding's expression in its
   module's $T_M$ with the discovered $\Gamma$.  Failures are
   reported with $\sigma$ source positions.

The split is necessary because macros add ops to $T_{\mathrm{curr}}$;
expressions that *use* a macro must be elaborated *after* the
macro's $\omega$ is in $T_{\mathrm{curr}}$.

> #### Implementation
>
> Module elaboration happens at parse time in
> `neume_dsl::walk` (the discover + theory-build
> passes) and at body-evaluation time in the compiler module
> (TBD; blocked on panproto/panproto#79).  Pushout computation
> is direct calls to `panproto.colimit_theories`.