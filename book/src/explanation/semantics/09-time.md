# Temporal semantics

> **Status: Wired.** The tick / frame domain, `Pattern` events,
> `Transport`, and `Scheduler` are wired and described
> operationally in
> [Explanation > Scheduling](../scheduling.md). Microtiming
> perturbations (`humanize`, `swing`, `vinyl_drift`, `push_pull`,
> `accent`, `ghost`, `grace`, `fade_in`, `fade_out`, `strip`,
> `phrase`, `velocity_arc`, `noise`, `approach`) are all
> registered with the DSL evaluator in `apply_lens`. Control
> signals: `mod x = lfo freq=F shape=S depth=D cc=C channel=K`
> parses into a `ModulationPlan` and the live-runtime audio thread
> samples the LFO once per block, emitting `SchedEvent::Cc`.
> Automation curves: `automate :curve from F to T over N UNIT` at
> the top of a voice body lifts to a `Clip::Automation`, whose CC
> stream the launcher fires at clip-launch time. See
> [Implementation status](../implementation-status.md).

This page formalises how the DSL talks about time: ticks, durations,
microtiming, control signals, automation curves, and the scheduler
that turns a Model into an event stream.

## 1. Time domain

Wall-clock time is the half-line $\mathbb{R}_{\geq 0}$.  We
discretise it three ways:

- $\mathrm{Tick} = \mathbb{N}$; symbolic ticks at the
  composition's $\mathit{ppq}$ (default 480 ticks per quarter).
- $\mathrm{Sample} = \mathbb{N}$; audio-rate samples (typically
  $\mathit{sr} = 48{,}000$).
- $\mathrm{Duration} = \mathbb{Z}_{\geq 0}$; non-negative
  differences in either of the above.

The conversion functions

$$
\begin{aligned}
\tau : \mathrm{Tick} &\to \mathbb{R}_{\geq 0} \\
\sigma : \mathrm{Sample} &\to \mathbb{R}_{\geq 0}
\end{aligned}
$$

are linear, with $\tau(t) = t \cdot \mathit{spt}(\mathrm{tempo})$
where $\mathit{spt}$ ("seconds per tick") depends on the active
tempo.  Tempo itself is a *control signal* (see §3).

## 2. Events and patterns

An $\mathrm{Event}$ is the spine sort

$$
\mathrm{Event} \;=\; \mathrm{Tick} \times \mathrm{Duration} \times \mathrm{Pitch} \times \mathrm{Velocity} \times \mathrm{Channel}
$$

and a $\mathrm{Pattern}$ is a finite multiset of events (carried as
the `events` tuple field on the `dx.Model`).  The pattern algebra
ops $\mathrm{seq}$, $\mathrm{stack}$, $\mathrm{rev}$,
$\mathrm{fast}$, $\mathrm{slow}$ are *transformations* on this
multiset:

$$
\begin{aligned}
\mathrm{seq}(p, q)        &= p \cup \mathrm{shift}(q, |p|_t) \\
\mathrm{stack}(p, q)      &= p \cup q \\
\mathrm{rev}(p)           &= \{(|\!p|_t - e.t - e.d, e.d, e.\mathit{rest}) : e \in p\} \\
\mathrm{fast}(p, k)       &= \{(\lfloor e.t/k \rfloor, \lceil e.d/k \rceil, e.\mathit{rest}) : e \in p\} \\
\mathrm{slow}(p, k)       &= \mathrm{fast}(p, 1/k)
\end{aligned}
$$

where $|p|_t$ is the maximum end-tick across $p$.

These satisfy the equational laws of $E_{T_{\mathrm{spine}}}$:
$\mathrm{seq}$ is associative with $\mathrm{empty}$ as left and right
unit; $\mathrm{stack}$ is associative and commutative;
$\mathrm{rev} \circ \mathrm{rev} = \mathrm{id}$.

## 3. Control signals

A **control signal** of value sort $V$ is a function

$$
c \;:\; \mathbb{R}_{\geq 0} \to V
$$

The $\mathrm{ControlSignal}_V$ sort in UPT is the function space.
A `mod` declaration constructs a $\mathrm{ControlSignal}$:

$$
\begin{aligned}
\llbracket \mathrm{Lfo}(\mathit{shape}, \mathit{rate}, \mathit{depth}) \rrbracket
    &= \lambda t.\,\mathit{shape}(2\pi \mathit{rate}\,t) \cdot \mathit{depth} \\
\llbracket \mathrm{Env}(\mathit{a}, \mathit{d}, \mathit{s}, \mathit{r}, \mathit{trig}) \rrbracket
    &= \mathrm{adsr}(a, d, s, r, \mathit{trig}) \\
\llbracket \mathrm{Follow}(\mathit{src}, \mathit{smoothing}) \rrbracket
    &= \mathrm{lpf}_\mathit{smoothing}(|\mathit{src}|) \\
\llbracket \mathrm{Cc}(n) \rrbracket
    &= \lambda t.\,\mathrm{midi\_cc}_n(t)
\end{aligned}
$$

The $\mathrm{adsr}$ function is the standard four-segment envelope
triggered by $\mathit{trig}$ (a $\mathbb{B}$-valued control
signal); $\mathrm{lpf}$ is a one-pole low-pass filter.

Control signals can be *bound* anywhere a numeric parameter is
expected.  A binding `cutoff = lfo_slow * 800 + 400` denotes the
pointwise sum and product:

$$
\llbracket c_1 \cdot c_2 \rrbracket(t) = c_1(t) \cdot c_2(t),\quad
\llbracket c_1 + c_2 \rrbracket(t) = c_1(t) + c_2(t)
$$

so $\mathrm{ControlSignal}_V$ for $V \in \{\mathbb{R}, \mathbb{Z}\}$
is a *commutative algebra* under the field's operations.  This is
the standard FRP-behaviour treatment.

## 4. Automation curves

`automate(:shape, from, to, over)` constructs a control signal that
ramps from `from` to `to` over the given range:

$$
\llbracket \mathrm{automate}(\mathit{shape}, a, b, [t_0, t_1]) \rrbracket(t)
    \;=\;
\begin{cases}
   a & t < t_0 \\
   b & t > t_1 \\
   a + (b - a) \cdot \mathit{shape}\!\left(\frac{t - t_0}{t_1 - t_0}\right)
     & t \in [t_0, t_1]
\end{cases}
$$

with $\mathit{shape}$ a unit-interval-to-unit-interval function:
linear, exp, log, sine, cubic, etc.

## 5. Microtiming

A **microtiming signal** $\delta$ is a measure-preserving
perturbation of an event's tick:

$$
\delta \;:\; \mathrm{Event} \to \mathrm{Tick}
$$

with the property $\sum_{e \in p} \delta(e) = 0$ in expectation
(the perturbation does not drift the cumulative timing).

The DSL forms `microtiming gauss(σ=2ms, seed=...)` and
`microtiming swing(amount=0.62)` denote the two canonical families:

$$
\begin{aligned}
\delta_{\mathrm{gauss}, \sigma}(e)
    &= \mathit{round}\!\left(\frac{\mathcal{N}(0, \sigma^2)}{\mathit{spt}(\mathit{tempo})}\right) \\
\delta_{\mathrm{swing}, \alpha}(e)
    &=
\begin{cases}
+\lfloor \alpha \cdot d_{\mathrm{beat}}/2 \rfloor & e.t \text{ on an off-beat} \\
0 & \text{otherwise}
\end{cases}
\end{aligned}
$$

A $\mathrm{microtiming}$ lens applied to a Pattern $p$ is the
pointwise sum

$$
\mathrm{microtiming}(\delta)(p)
    \;=\; \{(e.t + \delta(e), e.d, e.\mathit{rest}) : e \in p\}
$$

with the well-formedness condition that no event is shifted before
$\mathrm{Tick}\,0$.  A perturbation that would violate the bound is
clamped to $0$ and a warning is recorded.

## 6. Scheduling

The runtime *scheduler* turns a Pattern into an event stream over
$\mathbb{R}_{\geq 0}$.  Its denotation is a function

$$
\mathit{schedule} \;:\; \mathrm{Pattern} \times \mathit{tempo}
                          \to (\mathbb{R}_{\geq 0} \to \mathrm{Event}^{*})
$$

defined as

$$
\mathit{schedule}(p, \mathit{tempo}) \;=\;
   \lambda t.\,\{e \in p : \tau(e.t) \leq t < \tau(e.t + e.d)\}
$$

i.e. the event multiset active at wall-clock $t$.  The runtime
implementation honours $\mathit{spt}(\mathit{tempo})(t)$
*pointwise*, so tempo automation curves are picked up.

## 7. Composition and album time

A $\mathrm{Composition}$ runs from tick $0$ to $\mathrm{end}_C$;
each $\mathrm{Section}$ within it occupies a tick range
$[\mathrm{start}_S, \mathrm{end}_S]$.  The section's voices'
patterns are scheduled relative to $\mathrm{start}_S$.

An $\mathrm{Album}$ runs as a sequential composition of its
component compositions, with optional cross-fade transitions
declared in the `arc` clause.

## 8. Properties

**Schedule monotonicity.** $\mathit{schedule}(p, \mathit{tempo})$
is well-defined and total when $p$'s ticks are non-negative and
$\mathit{tempo}$ is positive.

**Microtiming non-drift.** For a microtiming signal $\delta$ in
expectation 0, $\mathbb{E}\!\left[\sum_e (e.t + \delta(e))\right] =
\mathbb{E}\!\left[\sum_e e.t\right]$.

**Tempo-substitutivity.** Multiplying $\mathit{tempo}$ by a constant
$k$ multiplies wall-clock-event arrival times by $1/k$; exactly
the $\mathrm{fast}/\mathrm{slow}$ algebra.

**Control-signal continuity.** Control signals derived from `Lfo`,
`Env`, `Follow`, and `Cc` are *piecewise continuous*: between
discontinuity points (e.g. envelope segment boundaries) they are
$C^0$ at minimum, and most are $C^\infty$.  This is what lets the
audio runtime smoothly interpolate.

**Sample-accurate scheduling.** The scheduler's events fire at
sample boundaries: $\sigma(s)$ is the wall-clock instant of sample
$s$ at the active sample rate, and an event with $\tau(t) \in
[\sigma(s), \sigma(s+1))$ fires *at* sample $s$.

> #### Implementation
>
> Tempo handling, scheduling, and the control-signal algebra all
> live in the Rust runtime crate `crates/neume-rt`.  Microtiming
> is applied as the last lens in the lens chain before scheduling.