# Lenses, bridges, and complements

> **Status: Wired.** Every public function in `neume-lens` is
> registered in the DSL evaluator's `apply_lens` dispatch table:
> `transpose`, `octave`, `delay`, `repeat`, `channel`, `humanize`,
> `swing`, `fade_in`, `fade_out`, `strip`, `vinyl_drift`, `accent`,
> `ghost`, `grace`, `approach`, `phrase`, `noise`, `push_pull`,
> `velocity_arc`. Symbol-typed arguments (`:above`, `:breathe`,
> `:velocity`, ...) parse into the matching `neume-lens` enum.
> User-defined short-form `lens name = body` aliases evaluate the
> stored body with `__in__` bound to the input pattern. Long-form
> `lens NAME : src -> tgt where lhs |-> rhs ...` declarations are
> validated by `neume_dsl::lens_laws::check_lens_laws` for the
> GetPut/PutGet/PutPut static preconditions, and rewrite pitches at
> runtime via the rule table (numeric pitch rules are concrete;
> identifier-keyed scale-degree rules await a recipe registry
> mapping). See
> [Implementation status](../implementation-status.md#dsl-surface).

Lenses are the DSL's *bidirectional accessor*: every transformation
that may be reversed denotes a Lens, and every cross-target hop in
the bridge layer goes through one.  This page formalises the lens
algebra, the complement type, and the laws.

## 1. Lens, formally

For two sorts $A, B$ in a theory $T$ and a *complement type* $C$, a
**lens** is a pair

$$
L \;=\; (\mathrm{get} : A \to B \times C, \;\;
         \mathrm{put} : B \times C \to A)
$$

satisfying

| law      | statement                                                                  |
|----------|----------------------------------------------------------------------------|
| GetPut   | $\forall a \in A.\;\mathrm{put}(\mathrm{get}(a)) = a$                      |
| PutGet   | $\forall (b, c) \in B \times C.\;\mathrm{get}(\mathrm{put}(b, c)) = (b, c)$ |
| PutPut   | $\forall a, b, b'.\;\mathrm{put}(b', \pi_2 \mathrm{get}(\mathrm{put}(b, \pi_2 \mathrm{get}(a)))) = \mathrm{put}(b', \pi_2 \mathrm{get}(a))$ |

A lens is *very-well-behaved* iff PutPut holds; *well-behaved* iff
only GetPut and PutGet hold.  panproto's `Lens.check_laws` checks
both well-behaved and very-well-behaved against a sample of inputs.

## 2. Identity and composition

Identity:

$$
\mathrm{id}_A \;=\; (\lambda a.\,(a, ()),\;\; \lambda (a, ()).\,a) : A \rightleftarrows A
$$

Composition: for $L_1 : A \rightleftarrows B$ and $L_2 : B
\rightleftarrows D$, the composed lens is

$$
(L_1 \circ L_2) \;=\; \big(\,\lambda a.\,
   \mathrm{let}\, (b, c_1) = L_1.\mathrm{get}(a),\,
                  (d, c_2) = L_2.\mathrm{get}(b)\,
   \mathrm{in}\, (d, (c_1, c_2)),
   \;\;\;\;
   \lambda (d, (c_1, c_2)).\,
   L_1.\mathrm{put}(L_2.\mathrm{put}(d, c_2), c_1)
\,\big)
$$

This is associative and unital, so lenses form a **category**
$\mathbf{Lens}(T)$ over $T$'s sorts.

## 3. The complement algebra

Complements are not single types: each lens picks its own.  But
they compose: two lenses with complements $C_1, C_2$ compose into a
lens with complement $C_1 \times C_2$.

A lens is **lossless** iff $C \cong 1$ (the unit type); i.e.
$\mathrm{get}$ is a bijection.  A lens is **maximally informative**
iff $C$ is the *minimum* complement carrying the source-vs-view
divergence; formally the kernel of the get-projection.

Tradition modules' bridges are designed to maximise the *target's*
expressiveness while letting the complement carry the rest.  Bach's
fugue lens to gamelan, for example, has a complement carrying tonal
voice-leading constraints (which gamelan cannot directly express);
in the reverse direction, the complement carries gamelan's pathet
choice and irama level.

## 4. Bridges

A **bridge** between two tradition modules $M, N$ is a lens

$$
\mathrm{Bridge}(M, N) \;:\; \mathrm{Mod}(T_M) \rightleftarrows \mathrm{Mod}(T_N)
$$

factoring through UPT:

$$
\mathrm{Bridge}(M, N) \;=\;
   \mathrm{Bridge}(M, \mathrm{UPT}) \circ \mathrm{Bridge}(\mathrm{UPT}, N)
$$

This is the *hub* property the design centres on.  $M \to N$ is
*always* well-defined (UPT is the apex); $M \to N$ is *bespoke*
when an autogen lens between $T_M$ and $T_N$ does not exist (most
cases).

The bridge layer in the bridge registry in `neume-bridges` registers each
bridge under its name.  The DSL surface `lens_between M N { ... }`
(when the user wants to write one) declares a bespoke bridge; the
parser registers it.

## 5. Auto-generated lenses

When the *source* and *target* protocols admit a panproto morphism,
the lens is auto-generated:

$$
L_{T_1, T_2}^{\mathrm{auto}} \;=\;
   \mathrm{auto\_generate\_lens}(\mathrm{Schema}(T_1),\;\mathrm{Schema}(T_2),\; \mathrm{Protocol}(T_1, T_2))
$$

with the panproto stringency parameter selecting the failure mode
(`strict`, `balanced`, `lenient`, `exploratory`).  Auto-generated
lenses come with a *score* in $[0, 1]$ measuring how
well-determined the morphism is; the runtime only uses an
autogen lens at score $\geq 0.5$ unless the user overrides.

## 6. Bidirectional bridges in the DSL

The user-facing form

```neu
lens hindustani_to_western :
    Hindustani -> CommonPractice
    where
        Hindustani.layā ↦ CommonPractice.tempo_curve
        Hindustani.tihai(p, sam) ↦
            CommonPractice.repeat(p, 3) >> CommonPractice.cadence_at(sam)
    complement
        Hindustani.śruti, Hindustani.gamaka, Hindustani.bol_text
end
```

denotes a lens whose

- $\mathrm{get}$ is the function determined by the explicit
  $\mapsto$ rules, applied to each source op;
- $\mathrm{put}$ is the inverse of $\mathrm{get}$ on the
  target's image, with the complement's bindings supplied as the
  carry-along data;
- $C$ is the record type built from the listed `complement`
  fields.

`panproto.check_laws` validates the result; failure is a static
error.

## 7. Modules as functors

A theory morphism $\rho : T_M \to T_N$ induces a functor
$\rho^* : \mathrm{Mod}(T_N) \to \mathrm{Mod}(T_M)$ by
*pullback*: a $T_N$-model is automatically a $T_M$-model along
$\rho$.  This is the *forgetful functor* of the morphism.

Symmetrically, the *free* construction $\rho_!$ (left adjoint to
$\rho^*$) freely lifts a $T_M$-model up the morphism.

Together they give an adjunction $\rho_! \dashv \rho^*$; in the
DSL, applying a module's morphism to a Pattern is exactly $\rho^*$.

## 8. Profunctor optics

The DSL also supports *non-lens* optics:

- **Iso**; bijective, $C \cong 1$; surfaces as `iso <name> : A
  <-> B = ...`.
- **Prism**; for sum types: `prism :variant_tag` projects a
  variant or returns nothing.
- **Traversal**; pointwise lens over a container: `traversal :each
  apply lens`.
- **Getter/Setter**; one-directional projections, used for
  read-only and write-only bindings.

All four inhabit the same profunctor-optics calculus; their
denotations are standard (van Laarhoven, Pickering-Gibbons-Wu).

## 9. Lens-of-lenses (functoriality)

The lens category $\mathbf{Lens}(T)$ is *symmetric monoidal* under
the product of sorts:

$$
(L_1 \otimes L_2) \;:\; A_1 \times A_2 \rightleftarrows B_1 \times B_2
$$

with $\mathrm{get}$ being the product of gets and $\mathrm{put}$
the product of puts.  This means a lens chain like
`humanize |> ghost |> velocity_arc` is a literal product in
$\mathbf{Lens}$, not just sugar.

## 10. Properties

**Monoidality.** $\otimes$ is associative and has unit $\mathrm{id}_1$.

**Categorical pullback.** Every importable bridge is a pullback of
the source's protocol along the morphism into the target; so
*adding a new tradition module never invalidates an existing
bridge*; the bridge merely needs the new pushout's lens
re-computed (cheap; cached).

**Monotonicity of complements.** If $L_1$ has complement $C_1$ and
$L_2 \supseteq L_1$ (subsumes the same source-target with extra
target ops), then $C_2 \subseteq C_1$; the bigger target's
complement carries less.  This makes "a richer target is a
better target" formal.

**Composability of laws.** GetPut and PutGet are preserved by
composition; PutPut is preserved iff both lenses are very-well-
behaved.  panproto's `Lens.compose` enforces this.

> #### Implementation
>
> The lens algebra is `panproto.Lens` directly; composition is
> `panproto.Lens.compose`; law-checking is `Lens.check_laws`.
> The bridge registry lives in the bridge registry in `neume-bridges`;
> bespoke bridges in the bridge implementations in `neume-bridges`.