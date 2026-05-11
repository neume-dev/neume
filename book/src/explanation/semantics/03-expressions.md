# Expression semantics

> **Status: Mixed.** Atoms (`PitchAtom`, `Number`, `Fraction`,
> `Symbol`, `StringLit`, `MiniString`), `Identifier`, `Compose`
> (`>>`), `Stack` (`||`), `Pipe` (`|>` over the five built-in
> lenses), and `Call` (over `rest` / `mini`) are evaluated by
> `neume_dsl::schedule::eval_pattern_expr` in voice and `let`
> bodies. Arithmetic / numeric `BinOp`s lower to `panproto_expr`
> via `to_panproto.rs`. Higher-order forms (`If`, `Match`,
> `Let in`, `Do`, `Quote`, `Perform`, `Branch`, `Commit`,
> `Automate`, `LoopForever`, `Cycle`, `WeightedChoice`, `Arc`,
> `At`, `Record`) are walked into the AST but produce
> `UnschedulableVoiceBody` when they appear in a position the
> evaluator does not cover. See
> [Composition operators](../../reference/composition-operators.md)
> and [Implementation status](../implementation-status.md#dsl-surface).

The interpretation function for expressions has type

$$
\llbracket \cdot \rrbracket_{\Gamma}
\;:\; \mathbf{Expr} \to \mathrm{Tm}(T_{\mathrm{curr}}, \mathit{sort})
$$

where $\Gamma \in \mathrm{Env}$ is the environment in scope and the
output sort is determined by the input expression's structure.  We
make $\Gamma$ implicit when it is unchanged.

A failure of a clause to apply is a *type error*; we annotate
clauses with the well-formedness preconditions they require.

## 1. Atoms

$$
\begin{aligned}
\llbracket \mathrm{PitchAtom}(m, s) \rrbracket
    &= \mathrm{pitch\_of\_midi}(m) \quad (\,\mathrm{Pitch}\,) \\
\llbracket \mathrm{Number}(v, \mathit{is\_float}) \rrbracket
    &= \mathit{coerce}_v(v) \quad (\,\mathrm{Number}\,) \\
\llbracket \mathrm{Fraction}(n, d) \rrbracket
    &= \mathit{ratio}(n, d) \quad (\,\mathrm{Duration} \uplus \mathrm{Real}\,) \\
\llbracket \mathrm{Symbol}(n) \rrbracket
    &= \mathrm{tag}(n) \quad (\,\mathrm{Symbol}\,) \\
\llbracket \mathrm{StringLit}(v) \rrbracket
    &= v \quad (\,\mathrm{String}\,) \\
\llbracket \mathrm{MiniString}(\mathit{src}) \rrbracket
    &= \mathrm{parseMini}(\mathit{src}) \quad (\,\mathrm{Pattern}\,)
\end{aligned}
$$

The $\mathrm{parseMini}$ is the function denoted by
`neume.notation.parse_mini`; its own semantics is given by the
panproto `tidal_mini` grammar walker.

The fraction's output sort is context-dependent: as a meter
component or duration it lives in $\mathrm{Duration}$; as a tempo
ratio it lives in $\mathbb{R}$.  The parser's elaborator picks
the sort from the surrounding expression's expected sort.

## 2. Identifiers

Resolution is environment lookup:

$$
\llbracket \mathrm{Identifier}(n) \rrbracket_\Gamma \;=\;
\begin{cases}
v       & \text{if } \Gamma(n) = \mathrm{TermBinding}(A, v) \\
\bot    & \text{if } n \notin \mathrm{dom}(\Gamma) \quad (\text{static error})
\end{cases}
$$

For a $\mathrm{ModuleBinding}$, the identifier is *not* a value;
it must be projected (`M.x`) before evaluation.

## 3. Algebraic combinators

The three pattern combinators are sugar for ops in the spine
sub-theory of $T_{\mathrm{curr}}$:

$$
\begin{aligned}
\llbracket \mathrm{Pipe}(e_1, e_2) \rrbracket
    &= \mathrm{apply\_lens}(\llbracket e_2 \rrbracket, \llbracket e_1 \rrbracket) \\
\llbracket \mathrm{Compose}(e_1, e_2) \rrbracket
    &= \mathrm{seq}(\llbracket e_1 \rrbracket, \llbracket e_2 \rrbracket) \\
\llbracket \mathrm{Stack}(e_1, e_2) \rrbracket
    &= \mathrm{stack}(\llbracket e_1 \rrbracket, \llbracket e_2 \rrbracket)
\end{aligned}
$$

For $\mathrm{Pipe}$, $\llbracket e_2 \rrbracket$ must have sort
$\mathrm{Lens}(A, B)$ for some $A, B$ where $\llbracket e_1 \rrbracket
\;:\; A$; the resulting term has sort $B$.

For $\mathrm{Compose}$ and $\mathrm{Stack}$, both arguments must
have sort $\mathrm{Pattern}$.

The $\mathrm{seq}$ and $\mathrm{stack}$ ops are unitary
($\mathrm{seq}(\mathrm{empty}, p) = p$) and associative; the parser
flattens chains $a >> b >> c$ into $\mathrm{seq}(a, \mathrm{seq}(b, c))$
on the right (this is forced by the grammar's left-associativity of
`>>` plus the algebraic associativity).

## 4. Arithmetic and unary

$$
\begin{aligned}
\llbracket \mathrm{BinOp}(\oplus, e_1, e_2) \rrbracket
    &= \mathrm{op}_\oplus(\llbracket e_1 \rrbracket, \llbracket e_2 \rrbracket) \\
\llbracket \mathrm{Unary}(-, e) \rrbracket
    &= \mathrm{op}_-(\llbracket e \rrbracket) \\
\llbracket \mathrm{Unary}(!, e) \rrbracket
    &= \neg \llbracket e \rrbracket
\end{aligned}
$$

Sort inference unifies the two operands of $\mathrm{BinOp}$; mixed
$\mathbb{Z}$/$\mathbb{R}$ promotes to $\mathbb{R}$.  Unary
$-$ requires a numeric sort; $!$ requires $\mathbb{B}$.

## 5. Calls and macros

The call form has two regimes; built-in op and user macro:

$$
\llbracket \mathrm{Call}(f, \vec{e}, \vec{k}) \rrbracket \;=\;
\begin{cases}
\omega(\llbracket \vec{e} \rrbracket, \llbracket \vec{k} \rrbracket)
    & \text{if } f \in \Omega_{T_{\mathrm{curr}}} \\
\Pi_T(\omega_f)(\llbracket \vec{e} \rrbracket, \llbracket \vec{k} \rrbracket)
    & \text{if } f \in \mathrm{dom}(\Gamma)
        \text{ and } \Gamma(f) = \mathrm{MacroBinding}(\omega_f) \\
\bot   & \text{otherwise}
\end{cases}
$$

The first clause is direct application of an op in
$T_{\mathrm{curr}}$.  The second clause: a macro is an op
$\omega_f \in \Omega_{T_{\mathrm{macros}}}$ with a directed equation
$\omega_f(\vec{x}) \mapsto t$ in $\Pi_T$; we compute $\omega_f(\vec{e})$
and rewrite to its normal form using $\Pi_T$.  Confluence of $\Pi_T$
makes this canonical.

Keyword arguments $\vec{k}$ are unified with the named parameters of
$\omega$'s signature; positional arguments fill the unnamed slots in
declaration order.

## 6. Field access and indexing

$$
\begin{aligned}
\llbracket \mathrm{FieldAccess}(e, f) \rrbracket
    &= \pi_f(\llbracket e \rrbracket) \\
\llbracket \mathrm{Index}(e, i) \rrbracket
    &= \llbracket e \rrbracket[\llbracket i \rrbracket]
\end{aligned}
$$

For $\mathrm{FieldAccess}$, $\llbracket e \rrbracket$ must inhabit a
$\mathrm{Record}$ sort (a `dx.Model`) carrying field $f$, *or* a
module binding whose body exports $f$.

For $\mathrm{Index}$, the indexed value must have an indexable sort
(list, tuple, indexed family); the index sort must match.

## 7. Lists

$$
\llbracket \mathrm{ListExpr}(\vec{e}) \rrbracket
    \;=\; [\,\llbracket e_1 \rrbracket, \dots, \llbracket e_n \rrbracket\,]
$$

A list's element sort is unified across $\vec{e}$; if all elements
have sort $\mathrm{Pitch}$ the list inhabits $\mathrm{Chord}$, etc.
A heterogeneous list is sort-erased to $\mathrm{List}(\mathrm{Any})$
*only* via an explicit `as :any` annotation; otherwise it is a
type error.

## 8. Quotation

$$
\llbracket \mathrm{Quote}(r, e) \rrbracket
    \;=\; \mathrm{quote}_r(\llbracket e \rrbracket)
$$

Quotation captures a sub-term *by reference*: the runtime reads the
named voice/section/cell at $r$ and pipes it through the
transformation $e$.  Used for cross-section reuse and
sample-quoting.

## 9. At-focus

$$
\llbracket \mathrm{At}(e, R) \rrbracket
    \;=\; \mathrm{focus}_R(\llbracket e \rrbracket)
$$

The $\mathrm{focus}$ op restricts a Pattern's effective domain to
the range $R$ (a bar range, a tick window, or a cycle range; see
[02-domains](02-domains.md)).  It is the standard *zoom-in* lens-focus.

## 10. Match

$$
\llbracket \mathrm{Match}(e, [\,(p_1, e_1), \dots, (p_k, e_k)\,]) \rrbracket
    \;=\; \mathrm{match}(\llbracket e \rrbracket, [\,(p_i, \llbracket e_i \rrbracket)\,])
$$

Pattern matching dispatches on the discriminator of a
$\mathrm{TaggedUnion}$ value, or on a literal/wildcard.  Coverage
checking is performed by `panproto.check_coverage`; non-exhaustive
matches are rejected at parse time.

## 11. If, Let, Do

$$
\begin{aligned}
\llbracket \mathrm{If}(c, t, e) \rrbracket
    &= \mathrm{if}(\llbracket c \rrbracket, \llbracket t \rrbracket,
                   \llbracket e \rrbracket) \\
\llbracket \mathrm{Let}(n, e_1, e_2) \rrbracket
    &= \llbracket e_2 \rrbracket_{\Gamma[n \mapsto \llbracket e_1 \rrbracket]} \\
\llbracket \mathrm{Do}(\mathit{body}) \rrbracket
    &= \text{(see [06-effects](06-effects.md))}
\end{aligned}
$$

`Let` is local lexical extension of $\Gamma$.  `Do` is the
*algebraic-effects* form; its denotation lives in [06-effects](06-effects.md).

## 12. Effect operations

The four effect-related forms have their meaning in
$\mathrm{Free}_T^\Sigma(A)$:

$$
\begin{aligned}
\llbracket \mathrm{Perform}(\omega, \vec{e}) \rrbracket
    &= \eta_\Sigma(\omega, \llbracket \vec{e} \rrbracket) \\
\llbracket \mathrm{Branch}(\tau, e) \rrbracket
    &= \mathrm{branch}_\tau(\llbracket e \rrbracket) \\
\llbracket \mathrm{Commit}(\tau) \rrbracket
    &= \mathrm{commit}_\tau
\end{aligned}
$$

These are formally the unit and the two delimited-control
operations of the algebra.  Their handler-side meaning is in
[06-effects](06-effects.md).

## 13. Properties

**Sort soundness.** For every $e$, if $\llbracket e \rrbracket$ is
defined, then it is a closed term in $T_{\mathrm{curr}}$ at a sort
the sort-inference algorithm computes from $e$.

**Substitution.** For every $e$, $n \notin \mathrm{fv}(e)$:
$$\llbracket e \rrbracket_{\Gamma[n \mapsto v]} = \llbracket e \rrbracket_\Gamma.$$

**Equational soundness.** If $e_1$ and $e_2$ are interchangeable by
an axiom of $T_{\mathrm{curr}}$, then
$\llbracket e_1 \rrbracket = \llbracket e_2 \rrbracket$ in
$\mathrm{Tm}(T, A) / E_T$.

> #### Implementation
>
> The expression walker
> `neume_dsl::walk::walk_expr` is the runtime
> equivalent.  Sort inference is performed by
> `panproto.check_model`; macro rewriting by
> `panproto.compile_migration` over the macro's directed equation.