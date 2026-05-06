# Devices, surfaces, mappings

This page formalises the device-sort taxonomy of [devices](../devices.md)
and the natural-transformation semantics of mappings.

## 1. Capability super-sorts

There is one root sort $\mathrm{Device}$.  Beneath it sit four
*super-sorts* of capabilities:

$$
\mathrm{Device} \;=\; \mathrm{In}\times\mathrm{Out}\times\mathrm{State}\times\mathrm{Net}
$$

Each super-sort is itself a record of finer-grained sorts:

$$
\begin{aligned}
\mathrm{In}    &= \mathrm{DiscreteIn} \times \mathrm{ContinuousIn} \times \mathrm{PositionalIn} \times \mathrm{TimedIn} \times \mathrm{StreamIn} \\
\mathrm{Out}   &= \mathrm{DiscreteOut} \times \mathrm{ContinuousOut} \times \mathrm{DisplayOut} \times \mathrm{AudioOut} \times \mathrm{StreamOut} \\
\mathrm{State} &= \mathrm{PatternMemory} \times \mathrm{Slots} \times \mathrm{ParamLock} \\
\mathrm{Net}   &= \mathrm{OscEndpoint} \times \mathrm{MidiPort} \times \mathrm{LinkClock} \times \mathrm{PeerRuntime}
\end{aligned}
$$

A *device sort* $D$ is an *element* of $\mathrm{Device}$; i.e. a
choice of which capability slots are present.  We write $D :
\mathrm{Device}$ when $D$'s capability record is fully specified.

Sub-sort relation: $D_1 \leq D_2$ iff $D_1$'s capability record is
a sub-record of $D_2$'s.  This induces structural subtyping;
mappings are well-typed against any super-record they fit into.

## 2. A device

A **device** is an inhabitant of $D$ for some $D : \mathrm{Device}$,
with concrete *addressing parameters*:

$$
d \;\in\; D \;=\; \prod_{c \in \mathrm{caps}(D)} c.\mathrm{addr}
$$

For instance, a Launchpad Pro Mk3 inhabits

$$
D_{\mathrm{Launch}} \;=\; \mathrm{DiscreteIn}[8 \times 8] \times \mathrm{DiscreteOut}[8 \times 8] \times \mathrm{MidiPort}
$$

and a Digitakt inhabits

$$
D_{\mathrm{Dt}} \;=\; \mathrm{DiscreteIn} \times \mathrm{ContinuousIn} \times \mathrm{DisplayOut} \times \mathrm{PatternMemory} \times \mathrm{ParamLock} \times \mathrm{MidiPort} \times \mathrm{AudioOut}.
$$

The capability record's components are *primitive sorts in
$T_{\mathrm{UPT}}$*; declaring a new device is a matter of writing
its capability tuple plus the address parameters needed to talk to
it.

## 3. Buses are projections

A `bus b = d.<projection>` declaration denotes a *capability
projection* into a sub-record:

$$
\llbracket \mathrm{bus}\;b = d.p \rrbracket\,\Gamma
    \;=\; (\Gamma[b \mapsto d \restriction p],\; \phi_{\mathrm{bus}})
$$

where $d \restriction p$ is the projection of $d$ onto the sub-
capability $p$; e.g. `dt.audio_out` projects $D_{\mathrm{Dt}}$ onto
its $\mathrm{AudioOut}$ slot.  The bus's sort is exactly $p$'s sort.

## 4. Mappings as natural transformations

Each *device sort* $D$ is also a **functor** $D : \mathrm{Time} \to
\mathbf{Set}$: at every time $t \in \mathbb{R}_{\geq 0}$ it
produces a "frame" of sensor values plus a slot for actuator
values.  The diagonal of $D$ is the time-indexed family of frames.

A **parameter sort** $P$; anything `mapping` may bind to; is
analogously a functor $P : \mathrm{Time} \to \mathbf{Set}$
(parameters evolve over time).

A **mapping** is then a *natural transformation*

$$
m \;:\; D \Rightarrow P
$$

A natural-transformation component at time $t$ is a function
$m_t : D(t) \to P(t)$ that respects the temporal succession (a
square commuting with the time arrows).

Concretely: a `knob 1 -> intensity (curve=:exp)` rule is the
natural transformation whose component at every $t$ takes the
$t$-th sample of the knob and applies the exponential curve.

## 5. Mapping rules

A `MappingDecl(s, [r_1, ..., r_k], =)` denotes the
*pointwise sum* of the rule transformations:

$$
\llbracket m \rrbracket \;=\; \sum_{i=1}^{k} \llbracket r_i \rrbracket
$$

Each rule's denotation is built compositionally from the
sensor-pattern's projection on $D$ and the parameter-target's
embedding into $P$:

$$
\llbracket \mathrm{pad}\;n \to \mathit{tgt} \rrbracket
    \;=\; \pi_{\mathrm{pad}_n} \circ \mathit{tgt} \circ \mathrm{event\_to\_param}
$$

The `on press`, `on release`, `on hold N ms` event modifiers are
*time-discrete* projections: they pick out a $\delta$-function-like
sub-stream of the sensor's frames.

## 6. Bidirectionality

When the device's sort signature includes both a sensor and a
matching actuator (e.g. a motor fader), the mapping is implicitly
*bidirectional*: the parameter's value drives the actuator on the
device.  Formally, this is the *opposite functor*

$$
m^{\mathrm{op}} \;:\; P \Rightarrow D^{\mathrm{out}}
$$

obtained as the unique natural transformation factoring $m$ through
the sensor-to-actuator pairing.  When $D$ has no matching actuator,
$m^{\mathrm{op}}$ silently degrades to the constant void.

## 7. Hot-swap

`mapping M := <new>` discards the previous binding for surface $M$
and installs `<new>`:

$$
\llbracket M := r \rrbracket\,\Gamma\,\sigma \;=\;
   (\Gamma[M \mapsto \llbracket r \rrbracket],\; \sigma[\mathrm{mapping}_M \mapsto \llbracket r \rrbracket])
$$

The runtime applies the new mapping atomically at the next
sensor-frame boundary.

## 8. Composition of mappings

`mapping push = launch |> remap { ... }` denotes the colimit of
the imported `launch` mapping with the override block:

$$
\llbracket \mathrm{remap}(M, R) \rrbracket
    \;=\; (\llbracket M \rrbracket \setminus \mathrm{dom}(R)) \cup R
$$

i.e. for each rule key in $R$, replace the corresponding rule in $M$;
keep the rest unchanged.  This is *colimit-of-natural-transformations*
in the functor category $[D \to P]$.

## 9. Capability typing

The mapping rule

$$
\mathrm{rule}\,r \;:\; \mathit{sens\_kind}(\vec{i}) \to \mathit{tgt}
$$

is well-typed against device sort $D$ iff $\mathit{sens\_kind} \in
\mathrm{caps}(D)$ and $\mathit{tgt}$'s sort matches $\mathit{sens\_kind}$'s
output range (modulo a `range`/`curve` modifier).  This is checked
at parse time; a mismatch is a static error pinpointed to the
specific rule.

## 10. Inferred surfaces

For unknown / generic devices, the runtime can *learn* a sort
signature by listening to a controller's output:

```neu
import Surfaces.GenericMidi
mapping any = learn 30s
              -> { knob 1 -> intensity, ... }
```

denotes a *partial* sort inference: the runtime observes the device
for 30 seconds, identifies the sensor sub-record, then commits
$D_{\mathrm{learnt}}$ as the inferred sort.  Subsequent mapping
rules type-check against $D_{\mathrm{learnt}}$.

## 11. Properties

**Composition correctness.** The mapping algebra is a sub-functor of
$[D \to P]$; composition is associative and has identity (the empty
mapping).

**Capability monotonicity.** If $D_1 \leq D_2$ then every mapping
type-checking against $D_1$ also type-checks against $D_2$;
upgrading hardware never breaks code.

**Hot-swap safety.** Re-binding `mapping M := r` cannot leave the
runtime in an inconsistent state: the swap is atomic at the next
frame.  Continuations performing effect operations on the *old*
binding's parameters resume against the new binding's natural-
transformation component.

**Bidirectional coherence.** When both directions are defined,
$m \circ m^{\mathrm{op}} = \mathrm{id}_P$ on the sub-record where
both sensor and actuator exist.  This is the *agreement law* for
bidirectional bindings.

> #### Implementation
>
> Device sorts and capability projections live in
> `python/neume/devices/`; the mapping interpreter is in
> `python/neume/live/`.  The natural-transformation algebra is
> realised by panproto's `Schema` + `auto_generate_lens` (a
> mapping is a degenerate lens between sensor and parameter
> schemas).