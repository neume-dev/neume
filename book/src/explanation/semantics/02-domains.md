# Semantic domains

This page fixes the mathematical objects every interpretation
function in the rest of the series ranges over.  The domains are
all *constructive* (no choice); every existence claim corresponds
to a panproto API call.

## 1. Theories

A **GAT theory** is a four-tuple

$$
T \;=\; (\Sigma_T, \Omega_T, E_T, \Pi_T)
$$

where

- $\Sigma_T$ is a finite set of *sorts*.  Each sort $A \in
  \Sigma_T$ may carry a vector of *parameters*
  $\mathit{params}(A) \in \Sigma_T^{*}$, making $T$ a Cartmell-style
  GAT.
- $\Omega_T$ is a finite set of *operations*.  Each operation
  $\omega \in \Omega_T$ has a domain $\mathit{dom}(\omega) \in
  \Sigma_T^{*}$ and a codomain $\mathit{cod}(\omega) \in \Sigma_T$.
- $E_T$ is a finite set of *equational axioms*.  Each axiom
  $e \in E_T$ is a pair $(\ell, r)$ of $T$-terms of the same sort.
- $\Pi_T$ is a finite set of *directed equations* (rewrite rules)
  used by the parse-time normaliser; $\Pi_T$ must be confluent
  modulo $E_T$.

Theories form a (large) category $\mathcal{T}$ whose morphisms are
*theory morphisms* $\rho : T_1 \to T_2$;- a pair
$(\rho_\Sigma, \rho_\Omega)$ of functions $\Sigma_{T_1} \to
\Sigma_{T_2}$ and $\Omega_{T_1} \to \Omega_{T_2}$ that respects
arities and proves every axiom of $T_1$ in $T_2$.

$\mathcal{T}$ has all small colimits.  In particular, **pushouts**
exist:

$$
\frac{T_1 \xleftarrow{\rho_1} S \xrightarrow{\rho_2} T_2}
     {T_1 \sqcup_S T_2}
$$

The colimit identifies the two images of $S$ inside the disjoint
union of $T_1$ and $T_2$.  Conflicts on shared sorts collapse;
conflicts on shared op definitions are caught by
`panproto.colimit_theories`.

## 2. Models

Given a theory $T$, a **model** of $T$ in $\mathbf{Set}$ is a
sort-and-op interpretation:

- For each $A \in \Sigma_T$, a set $M(A) \in \mathbf{Set}$.
- For each $\omega \in \Omega_T$ with $\mathit{dom}(\omega) =
  (A_1, \dots, A_n)$ and $\mathit{cod}(\omega) = B$, a function
  $M(\omega) : M(A_1) \times \dots \times M(A_n) \to M(B)$.
- For each axiom $(\ell, r) \in E_T$, the equality $M(\ell) = M(r)$
  holds.

Models of $T$ form a category $\mathrm{Mod}(T)$.  The **free
model** $\mathrm{Free}_T$ is the initial object of $\mathrm{Mod}(T)$;
it is the term algebra modulo $E_T$.  panproto computes free models
on demand via `panproto.free_model`.

## 3. Terms

Given a theory $T$ and a sort $A \in \Sigma_T$, the set of
**closed $T$-terms of sort $A$** is denoted $\mathrm{Tm}(T, A)$.
Terms are inductively built from operations of $\Omega_T$.  Two
terms are *equal* iff $E_T$ derives their equality; the quotient
$\mathrm{Tm}(T, A) / E_T$ is the carrier of the free model at $A$.

If $\rho : T_1 \to T_2$ is a theory morphism, it lifts to a
function $\rho_* : \mathrm{Tm}(T_1, A) \to \mathrm{Tm}(T_2,
\rho(A))$ on terms.

## 4. Lenses and complements

Given two theories $T_1, T_2$ and a *protocol* $P$ relating them, a
**lens** is a pair of functions

$$
\mathrm{get} : \mathrm{Mod}(T_1) \to \mathrm{Mod}(T_2) \times C, \qquad
\mathrm{put} : \mathrm{Mod}(T_2) \times C \to \mathrm{Mod}(T_1)
$$

where $C$ is the *complement type*, satisfying:

- **GetPut.**  $\mathrm{put}(\mathrm{get}(m)) = m$ for all $m \in
  \mathrm{Mod}(T_1)$.
- **PutGet.**  $\mathrm{get}(\mathrm{put}(v, c)) = (v, c)$ for all
  $(v, c) \in \mathrm{Mod}(T_2) \times C$.
- **PutPut** *(when present).*  $\mathrm{put}(v', \mathrm{snd}\,
  \mathrm{get}(\mathrm{put}(v, c))) = \mathrm{put}(v', c)$.

The complement carries everything the source can express that the
target cannot; PutGet says the target view alone determines what is
visible, GetPut that no information is destroyed when round-tripped.

panproto computes lenses via `panproto.auto_generate_lens` against
a protocol; bespoke lenses (the bridge layer) may be hand-rolled
when the autogen declines.

## 5. Environments and stores

The **environment** $\mathrm{Env}$ at a source position is a finite
map from identifiers to *bindings*:

$$
\mathrm{Env} \;=\; \mathrm{Ident} \rightharpoonup \mathrm{Binding}
$$

A **binding** is a typed reference to a value:

$$
\mathrm{Binding} \;=\;
    \mathrm{TermBinding}(\mathit{sort}, \mathrm{Tm}(T_{\mathrm{curr}}, \mathit{sort}))
  \;\uplus\; \mathrm{ModuleBinding}(T, B)
  \;\uplus\; \mathrm{MacroBinding}(\omega \in \Omega)
  \;\uplus\; \mathrm{DeviceBinding}(\mathrm{Device})
  \;\uplus\; \mathrm{SurfaceBinding}(\mathrm{Surface})
  \;\uplus\; \mathrm{LensBinding}(\mathrm{Lens})
$$

The **store** $\mathrm{Store}$ holds runtime-only state (kernel
state, scene snapshots, mapping tables, mod-source samples, schedule
queues).  Pure DSL evaluation uses only $\mathrm{Env}$; the runtime
threads $\mathrm{Store}$ through.

We write configurations as $(\Gamma, \sigma) \in \mathrm{Env}
\times \mathrm{Store}$.

## 6. The running theory

At every source position the *running theory* $T_{\mathrm{curr}}$
is a member of $\mathcal{T}$, computed as

$$
T_{\mathrm{curr}}(p) \;=\; T_{\mathrm{UPT}} \;\sqcup_{T_{\mathrm{spine}}}\; T_{M_1} \;\sqcup\; \dots \;\sqcup\; T_{M_k} \;\sqcup\; T_{\mathrm{macros}}
$$

where $M_1, \dots, M_k$ are the modules imported above $p$ and
$T_{\mathrm{macros}}$ is the theory whose ops + directed equations
come from the macros declared above $p$.  We write $T_{\mathrm{curr}}$
without a position when context fixes it.

## 7. Effect signatures

An **effect signature** $\Sigma$ is itself a theory whose ops
represent the *requests* a continuation can make and whose return
sorts represent the *responses* a handler must produce.

For a theory $T$ and signature $\Sigma$, the **free monad over
$\Sigma$** is the functor

$$
\mathrm{Free}_T^\Sigma \;:\; \mathbf{Set} \to \mathbf{Set}
$$

defined inductively as $\mathrm{Free}_T^\Sigma(X) = X +
\bigcup_{\omega \in \Omega_\Sigma} (\mathrm{dom}(\omega) \to
\mathrm{Free}_T^\Sigma(X))$.  An expression with effects has type
$\mathrm{Free}_T^\Sigma(A)$ for its return sort $A$.  A handler
$h : \Sigma \rightsquigarrow T$ is a sort-respecting function
defining how each $\Sigma$-op is interpreted in $T$; given $h$,
the *fold* $h^* : \mathrm{Free}_T^\Sigma(A) \to \mathrm{Tm}(T, A)$
is the unique algebra morphism.

This is the standard Plotkin-Pretnar treatment.  Improvisation in
the DSL ([06-effects](06-effects.md)) is exactly this construction.

## 8. Time and control

Time is the half-line $\mathbb{R}_{\geq 0}$.  Three sorts in UPT
discretise it:

- $\mathrm{Tick} = \mathbb{N}$: integer ticks, with the
  composition's $\mathit{ppq}$ giving ticks/quarter.
- $\mathrm{Sample} = \mathbb{N}$: sample-rate ticks, audio-rate.
- $\mathrm{Duration} = \mathbb{Z}_{\geq 0}$: tick differences.

A **control signal** is a function $c : \mathbb{R}_{\geq 0} \to V$
for some value sort $V$.  $\mathrm{ControlSignal}_V$ is the set of
all such functions; the LFO and envelope ops live here
([09-time](09-time.md)).

A **microtiming signal** is a measure-preserving perturbation
$\delta : \mathrm{Event} \to \mathrm{Tick}$ assigning to each event
a $\delta$-tick offset; the perturbed event fires at
$t + \delta(t)$.

## 9. Devices and surfaces

A **device sort** $D$ is a record of capabilities

$$
D \;=\; (\mathrm{In}_D, \mathrm{Out}_D, \mathrm{State}_D, \mathrm{Net}_D)
$$

drawing on the four super-sorts of [08-devices](08-devices.md).  A
**device** is an inhabitant of a device sort with concrete
addressing parameters (port name, serial, layout).  A **surface**
is a device sort whose $\mathrm{In}$ component is non-trivial; a
**bus** is a sub-record projection of a device.

A **mapping** $m : D \rightsquigarrow \mathrm{Param}$ is a
natural transformation in the functor category $[D \to
\mathrm{Param}]$; formally a family of arrows indexed by sensor
position.  See [08-devices](08-devices.md) for the precise construction.

## 10. Programs as models

The denotation of a complete `.neu` program is a pair
$(T_{\mathrm{curr}}, M)$ where $M \in \mathrm{Mod}(T_{\mathrm{curr}})$
is the model the program inhabits.  The runtime executes $M$ by
sampling the free-model events into a scheduled stream over
$\mathbb{R}_{\geq 0}$; this is [09-time](09-time.md).

> #### Implementation
>
> Every domain on this page is a panproto / didactic primitive:
> `panproto.Theory`, `panproto.Model`, `panproto.Lens`,
> `panproto.Schema`, `dx.Embed`, `dx.TaggedUnion`,
> `panproto.colimit_theories`, `panproto.free_model`,
> `panproto.check_morphism`.  No new type is introduced by the
> DSL; every binding is a typed reference into one of these.