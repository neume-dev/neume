# Statement semantics

> **Status: Wired.** Every statement kind has an executed
> denotation in the current schedule pipeline:
> directives populate `Schedule` fields; `bus` (target + projection)
> resolves to a `Track.output`; `let` binds patterns; `voice`
> evaluates to a track + clip; `section` and `loop` populate
> arrangement / scenes; `lens` (short and long form) is registered
> with the lens dispatcher; `on cue` pre-evaluates a handler; `cue`
> pre-evaluates a trigger pattern that auto-fires its handler;
> `import` and `export` flow through the resolver with visibility
> filtering; `theory` resolves the recipe against `neume-genres`;
> `improv kernel` is interpreted by `kernel::interpret_kernel`;
> `constraint` is validated by `constraint_check`; `macro`
> expansions are substituted by `macros::expand_macros`; `module`
> bodies are lifted into the host scope by
> `module_merge::merge_modules`. The semantics on this page is the
> formal design specification; the runtime implements every kind.
> See [Implementation status](../implementation-status.md#dsl-surface).

A statement transforms the running environment $\Gamma$ and
contributes a *fragment* to the program's denotation.  Its
interpretation function has type

$$
\llbracket \cdot \rrbracket
\;:\; \mathbf{Stmt} \to \mathrm{Env} \to \mathrm{Env} \times \mathrm{Frag}
$$

where $\mathrm{Frag}$ is the disjoint union of every kind of
fragment statements can contribute (a directive value, a Voice
attached to a Bus, a Section, a registered hook, a binding, …).
The full program denotation is the *fold* of statement-by-statement
$\Gamma$ updates and fragment accumulation; this is given in
[05-modules](05-modules.md).

We write the type compactly as
$\llbracket s \rrbracket\,\Gamma = (\Gamma', \phi)$.

## 1. Directives

$$
\llbracket \mathrm{Directive}(n, e) \rrbracket\,\Gamma
    \;=\; (\Gamma,\, \phi_{\mathrm{dir}}(n, \llbracket e \rrbracket_\Gamma))
$$

Directives don't extend $\Gamma$; they emit a fragment carrying a
parameter on the enclosing $\mathrm{Composition}$.

## 2. Theory inhabitation

$$
\llbracket \mathrm{TheoryDecl}(a, e) \rrbracket\,\Gamma
    \;=\; (\Gamma[\,@a \mapsto \llbracket e \rrbracket_\Gamma\,],\, \phi_\emptyset)
$$

`theory <axis> : <recipe>` pins the active recipe for axis $a$.
The `@a` slot in $\Gamma$ is consulted by every expression that
elaborates a sort under that axis.  No fragment is emitted (the
axis pin is reader-monad-style ambient).

## 3. Bus declarations

$$
\llbracket \mathrm{BusDecl}(n, t, \vec{a}) \rrbracket\,\Gamma
    \;=\; (\Gamma[\,n \mapsto \mathrm{TermBinding}(\mathrm{Bus}, b)\,],\,
           \phi_{\mathrm{bus}}(b))
$$

where $b$ is the $\mathrm{Bus}$-vertex constructed from the target
$t$ and attribute list $\vec{a}$.  $b$'s sort is inferred from the
target form (`device`, `osc`, `cv`, or a capability-projection
expression; see [08-devices](08-devices.md)).

## 4. Voice declarations

$$
\llbracket \mathrm{VoiceDecl}(n, b, e) \rrbracket\,\Gamma \;=\;
\begin{cases}
(\Gamma[\,n \mapsto \mathrm{TermBinding}(\mathrm{Voice}, v)\,],\,
       \phi_{\mathrm{voice}}(v)) &
       \text{if } \Gamma(b) = \mathrm{TermBinding}(\mathrm{Bus}, b') \\
\bot & \text{otherwise}
\end{cases}
$$

where $v$ is the $\mathrm{Voice}$-vertex with $\mathrm{pattern}_v
= \llbracket e \rrbracket_\Gamma$ and $\mathrm{bus}_v = b'$.

## 5. Sections, improv, lens, let, mod, send, scene, cue

These follow the same pattern: extend $\Gamma$ with the new binding,
emit a fragment carrying the constructed vertex/edge family.  We
list them compactly:

$$
\begin{aligned}
\llbracket \mathrm{SectionDecl}(n, R, V, s) \rrbracket\,\Gamma
    &= (\Gamma[n \mapsto \mathrm{TermBinding}(\mathrm{Section}, \mathrm{sect}(n, R, V, s))],\,\phi_{\mathrm{section}}) \\
\llbracket \mathrm{ImprovDecl}(k, v, \vec{a}, e^?) \rrbracket\,\Gamma
    &= (\Gamma,\,\phi_{\mathrm{improv}}(\mathrm{kernel}_k(\vec{a}, e^?))) \\
\llbracket \mathrm{LensDecl}(n, e) \rrbracket\,\Gamma
    &= (\Gamma[n \mapsto \mathrm{LensBinding}(\llbracket e \rrbracket)],\,\phi_\emptyset) \\
\llbracket \mathrm{LetDecl}(n, e) \rrbracket\,\Gamma
    &= (\Gamma[n \mapsto \mathrm{TermBinding}(\mathit{sort}_e, \llbracket e \rrbracket)],\,\phi_\emptyset) \\
\llbracket \mathrm{ModDecl}(n, s) \rrbracket\,\Gamma
    &= (\Gamma[n \mapsto \mathrm{TermBinding}(\mathrm{ControlSignal}, \llbracket s \rrbracket)],\,\phi_{\mathrm{mod}}) \\
\llbracket \mathrm{SendDecl}(n, c) \rrbracket\,\Gamma
    &= (\Gamma[n \mapsto \mathrm{TermBinding}(\mathrm{Bus}, \mathrm{send\_bus}(c))],\,\phi_{\mathrm{send}}) \\
\llbracket \mathrm{SceneDecl}(n, b) \rrbracket\,\Gamma
    &= (\Gamma[n \mapsto \mathrm{TermBinding}(\mathrm{Scene}, \mathrm{scene}(b))],\,\phi_{\mathrm{scene}}) \\
\llbracket \mathrm{CueDecl}(n, t) \rrbracket\,\Gamma
    &= (\Gamma[n \mapsto \mathrm{TermBinding}(\mathrm{Cue}, \mathrm{cue}(t))],\,\phi_{\mathrm{cue}})
\end{aligned}
$$

## 6. On-cue and hooks

$$
\llbracket \mathrm{OnCue}(n, \vec{s}) \rrbracket\,\Gamma \;=\;
\begin{cases}
(\Gamma,\,\phi_{\mathrm{handler}}(n, \overline{\llbracket\vec{s}\rrbracket_\Gamma})) &
   \text{if } \Gamma(n) = \mathrm{TermBinding}(\mathrm{Cue}, \_) \\
\bot & \text{otherwise}
\end{cases}
$$

$\overline{\llbracket\vec{s}\rrbracket_\Gamma}$ is the *closed
sequential statement block* obtained by folding the inner
statements through their own $\llbracket\cdot\rrbracket$.

Hooks (`@on_export`, `@on_load`, `@on_save`) are denotationally
*independent of the program value*: they emit
$\phi_{\mathrm{hook}}$ fragments that the runtime fires at the
specified lifecycle event but the program's mathematical denotation
is unchanged.  This is enforced by the type system: hook bodies
have unit return type and may not bind names visible to other
statements.

## 7. Macros

$$
\llbracket \mathrm{MacroDecl}(n, \vec{p}, e) \rrbracket\,\Gamma
    \;=\; (\Gamma[n \mapsto \mathrm{MacroBinding}(\omega_n)],\,\phi_\emptyset)
$$

The new operation $\omega_n$ is added to $\Omega_{T_{\mathrm{macros}}}$,
with $\mathit{dom}(\omega_n)$ derived from $\vec{p}$ and
$\mathit{cod}(\omega_n)$ derived from $e$ by sort inference.  A
*directed equation* $\omega_n(\vec{x}) \mapsto \llbracket e \rrbracket$
is added to $\Pi_{T_{\mathrm{macros}}}$ at the same time.

After the macro is added, the parser invokes
$\mathrm{check\_coverage}$ and $\mathrm{check\_existence}$ on
$\Pi_T$ to ensure confluence; failure is reported with $\sigma$.

## 8. Constraints

$$
\llbracket \mathrm{ConstraintDecl}(n, \vec{p}, e) \rrbracket\,\Gamma
    \;=\; (\Gamma,\,\phi_{\mathrm{check}}(\Pi(\vec{p}) : \llbracket e \rrbracket))
$$

The constraint is a *predicate* over $\mathrm{Mod}(T_{\mathrm{curr}})$;
its emission triggers a parse-time call to a panproto checker that
evaluates the predicate against the program's accumulated model
fragment.  Failure is a static error.

## 9. Mappings, devices, surfaces

$$
\begin{aligned}
\llbracket \mathrm{DeviceDecl}(n, p, \vec{a}) \rrbracket\,\Gamma
    &= (\Gamma[n \mapsto \mathrm{DeviceBinding}(\mathrm{device}_p(\vec{a}))],\,\phi_{\mathrm{device}}) \\
\llbracket \mathrm{SurfaceDecl}(n, b) \rrbracket\,\Gamma
    &= (\Gamma[n \mapsto \mathrm{SurfaceBinding}(\mathrm{surface}(b))],\,\phi_{\mathrm{surface}}) \\
\llbracket \mathrm{MappingDecl}(s, \vec{r}, k) \rrbracket\,\Gamma
    &= (\Gamma[\![s, k \mapsto \overline{\llbracket\vec{r}\rrbracket_\Gamma}]\!],\,\phi_{\mathrm{mapping}})
\end{aligned}
$$

Mapping rules denote into the natural-transformation algebra defined
in [08-devices](08-devices.md).  The bind kind $k \in \{=, :=\}$ distinguishes
declare from override; $\Gamma$ records the latest binding for the
named surface.

## 10. Zoom blocks

$$
\llbracket \mathrm{ZoomBlock}(\zeta, \vec{s}) \rrbracket\,\Gamma
    \;=\; (\Gamma,\,\phi_{\mathrm{zoom}}(\zeta, \overline{\llbracket\vec{s}\rrbracket_{\Gamma\downarrow\zeta}}))
$$

where $\Gamma \downarrow \zeta$ is the environment narrowed to the
zoom selector $\zeta$; i.e. inside the block, references to
voice/section/phrase names resolve in the narrower scope, and any
`event_at`/`microtiming`/`automate` form is implicitly localised to
the selector's range.

## 11. Imports / exports / modules

$$
\begin{aligned}
\llbracket \mathrm{ImportDecl}(s, \alpha^?) \rrbracket\,\Gamma
    &= \text{(see [05-modules](05-modules.md))} \\
\llbracket \mathrm{ExportDecl}(\vec{n}) \rrbracket\,\Gamma
    &= \text{(see [05-modules](05-modules.md))} \\
\llbracket \mathrm{ModuleDecl}(n, \vec{e}, \vec{s}) \rrbracket\,\Gamma
    &= \text{(see [05-modules](05-modules.md))}
\end{aligned}
$$

## 12. Album declaration

$$
\llbracket \mathrm{AlbumDecl}(n, e) \rrbracket\,\Gamma
    \;=\; (\Gamma[n \mapsto \mathrm{TermBinding}(\mathrm{Album}, \llbracket e \rrbracket)],\,\phi_{\mathrm{album}})
$$

Album is the outermost zoom level ([02-domains](02-domains.md) §10); $e$
must reduce to an $\mathrm{Album}$ term.

## 13. The fold

For a sequence $s_1 \dots s_k$ of top-level statements, the
program denotation is

$$
\Gamma_0, \Phi_0 \;=\; (\Gamma_{\mathrm{init}}, \emptyset)
\qquad
(\Gamma_i, \phi_i) = \llbracket s_i \rrbracket\,\Gamma_{i-1}
\qquad
\Phi_i = \Phi_{i-1} \cup \phi_i
$$

with the program value $(\Gamma_k, \Phi_k)$ where $\Phi_k$ is the
accumulated fragment set.  The runtime's job is to interpret
$\Phi_k$ as a closed Model in $T_{\mathrm{curr}}$, then sample the
free model into a scheduled event stream ([09-time](09-time.md)).

## 14. Properties

**Determinism.** $\llbracket s \rrbracket$ is a function (not a
relation): $\Gamma$ in, $(\Gamma', \phi)$ out.

**Sort preservation.** Every binding added to $\Gamma$ has a sort
inferable from its statement.

**Acyclic dependence.** No statement may reference a name added
strictly later in the source order.  This makes the fold above
well-typed at every step.

> #### Implementation
>
> Each statement's interpretation lives in
> `neume_dsl::walk` (one `_walk_*` function per
> statement form).  Fragment accumulation lives in the runtime
> compiler at the DSL compile pass (TBD;
> blocked on panproto/panproto#79; see [index](../../introduction.md)).