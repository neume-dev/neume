# Denotational design of the neume DSL

> **Status.** This page is the **design specification**: it
> describes the panproto reduction every surface feature is
> intended to have. The runtime implements only a subset today.
> Each row of §1's correspondence table below is annotated
> **Wired / Partial / Spec** to match the
> [Implementation status](implementation-status.md) page. Rows
> tagged **Spec** parse but do not yet execute; rows tagged
> **Partial** parse and execute a restricted form.

This page is the connective tissue between the **advanced PL feature
catalogue** and the **panproto framework** the DSL sits on (GATs,
morphisms, lenses, colimits, models).  It exists because the DSL
exposes a lot of features (modules, improv handlers, parameterised
genres, linear bus capabilities, multi-stage macros, dependent
durations, …) and every one of them must reduce *cleanly* to a
panproto construct.  No feature is allowed in the surface unless its
denotation is here.

The framing principle: **the featural approach to genre is a
colimit construction, and every interesting language feature is a
move on that colimit**.

## 1. The core correspondence

| PL feature | Mathematical structure | panproto realisation | DSL surface | Status |
|---|---|---|---|---|
| ADTs / records | initial / terminal algebras | `Theory.sorts`, `Model` | `dx.Model`, leaf nodes | Spec |
| Discriminated unions | coproduct / sum types | `dx.TaggedUnion`, sum sort | `Stmt`, `Expr` discriminators | Wired (AST only) |
| Pattern matching | case analysis on initial algebras | `match` over a `TaggedUnion` | `match e: <pat> -> <expr>` | Spec |
| Type classes / traits | Σ-objects of theories | a Theory + the family of its models | `module M extends T_iface { … }` | Spec |
| Module functors (ML) | parametric theories | `Theory.params` | `module Pelog(root: Pitch) { … }` | Spec |
| First-class modules | reified Theories | pass a `Theory` value as a parameter | `compose_genres(M1, M2, ...)` | Partial (`neume-genres::compose` at the registry level; not surfaced as DSL values) |
| Higher-kinded types | functors between theories | Theory-morphism families | `Pattern[T]` for any theory T | Spec |
| Dependent types | dependent sorts, indexed families | `Sort.params` in panproto | `Event(t: Tick, d: Duration, p: Pitch)` | Spec |
| Refinement types | axiomatic predicates on a sort | `Theory.eqs` + `panproto.check_model` | `constraint <name>(args) = <body>` | Wired (`constraint_check::check_constraints` rejects bodies with free variables outside the param list). |
| Linear types | substructural sorts | `Closure.Closed` sorts in panproto | `Bus`, `ControllerSlot` | Spec |
| GADTs | indexed inductive families | dependent constructors | sort-indexed event / pattern types | Spec |
| Algebraic effects + handlers | free monad on an effect signature | a sub-Theory as the effect signature, `panproto.free_model` for the free monad | `perform :ask`, `improv kernel handles :ask` | Wired (`kernel::interpret_kernel` reduces every kernel as a free monad; `kernel::check_kernels` validates `perform` / `commit` at schedule time). |
| Continuations | reified evaluation context | a Lens whose put-side carries the resumption | `branch / commit` in improv kernels | Wired (deterministic first-branch selection in pattern context; choice-tree walk in kernel context). |
| Comonads | contextual evaluation | a Theory whose ops produce contextualised values | `mod` modulation sources | Wired (`mod = lfo` parses into `ModulationPlan`; the audio thread samples per block and emits CC). |
| Monads | sequencing with effects | a Theory-extension functor + multiplication | `do`-blocks for improv | Wired (`do { let; yield; bare }` blocks evaluate in both pattern and kernel contexts). |
| Profunctor optics | bidirectional data accessors | the family of `Lens`, `Iso`, `DependentLens` already in panproto | `lens <name> = ...` | Wired (every public `neume-lens` function registered: `transpose`, `octave`, `delay`, `repeat`, `channel`, `humanize`, `swing`, `fade_in`, `fade_out`, `strip`, `vinyl_drift`, `accent`, `ghost`, `grace`, `approach`, `phrase`, `noise`, `push_pull`, `velocity_arc`; user-defined short-form aliases via `__in__`; long-form `lens : src -> tgt where lhs |-> rhs` validates GetPut/PutGet/PutPut and rewrites pitch atoms at runtime). |
| Multi-stage / macros | meta-programming | macros add ops + directed equations to T_curr at parse time | `macro <name>(args) = <body>` | Wired (`macros::expand_macros` substitutes calls with hygienic `let`-shadowing and bounded recursion depth). |
| Capabilities | linear handles | linear sorts + axioms | `bus`, `mapping`, `device` | Partial (`bus` declarations work; linear-typing checks are unchecked). |
| Implicit / ambient parameters | reader monad / ambient context | active theory recipes | `theory pitch : śruti.22` | Wired (`theory_check::check_theory_decls` resolves the recipe against the matching `neume-genres` registry; `section ... theory axis : recipe` overrides land on `SectionPlan.theory_override`). |
| Reactive/FRP behaviours | coalgebras over time | `ControlSignal` sub-theory | `mod x = lfo …` / `automate :exp …` | Wired (`automate` lifts to a `Clip::Automation` whose CC stream the launcher fires; `mod = lfo` runs on the audio thread). |
| Session types | linear logic + duality | linear protocols on `Bus` | `cue / on cue` | Wired (`on cue 'name': body` pre-evaluates the handler; `cue 'name' = trigger_expr` auto-fires the handler from the audio thread when the trigger pattern emits an event). |
| Lazy / infinite streams | coinductive types | unfolds over a comonad | `loop forever`, `cycle`, `pattern.iterate(...)` | Partial (bounded expansion in the schedule: `loop forever` repeats 16x, `cycle` repeats 4x; true coinductive streams are still Spec). |
| Probabilistic semantics | distribution monad | a probability sub-Theory | `probability …`, `random …`, weighted-choice combinators | Partial (`weighted_choice` evaluates with a seeded ChaCha8 RNG; `random` and `probability` are still Spec). |

The right-hand columns are normative.  Every entry on the left has
a single canonical reduction on the right; ambiguity here would
make the DSL leak across abstractions.

## 2. The featural approach as a colimit

Recall: UPT itself is the pushout colimit of the nine per-axis
sub-theories over a shared spine.

```
            T_pitch
              \
               \
T_rhythm ---- spine ---- T_groove ---- ...   (eight more pushouts)
               /
              /
            T_motif
```

A *genre* is what you get when you select a recipe per axis and
take the colimit again, this time pinning each axis to its chosen
recipe.  A *tradition module* is a *macro genre*: it pins multiple
axes in one shot, plus a vocabulary of tradition-specific terms.

Three properties of this construction every advanced feature in §1
respects:

1. **Coherence under composition**.  Importing two tradition modules
   gives you the colimit of their theories; conflicts on shared sorts
   are auto-resolved (they collapse) and conflicts on op definitions
   are caught by panproto.

2. **Lensability**.  Any pair of tradition modules `M`, `N` extending
   UPT has at least one canonical lens
   `L_{M→N} : Model(T_M) ⇆ Model(T_N)` factoring through UPT.  A
   bespoke lens may be needed when the autogen declines.

3. **Inhabitation by Models**.  A `.neu` file inhabits the active
   colimit theory by constructing a Model.  `panproto.check_model`
   gives the parser a sound type-check at zero runtime cost.

## 3. Improv as an algebraic effect

Improvisation in the DSL is *not* a bag of ad-hoc kernels; it is an
**effect system** over the running theory.

### Signature

An improv kernel `K` declares a sub-Theory `S_K` whose sorts are the
*effect sorts* (the kinds of question a voice can ask) and whose ops
are the *effect operations* (the answers the kernel commits to).
Concretely:

```neu
improv kernel motivic
    effects S_motivic = {
        ask_motif    : (history: PatternFragment) -> Motif,
        confirm      : (Motif) -> bool,
        derive       : (Motif, Motif) -> Motif,           # combine two motifs
        guidance     : Theory.GuidanceQuery -> Real,
    }
```

This is just a panproto Theory with a morphism into UPT; the
`derive` op is in `MOTIF_THEORY`, the `guidance` op draws from the
schema layer, and so on.

### Performing

Inside a voice expression, `perform K.ask_motif(history)` is a term
of sort `Motif`.  Operationally it suspends the voice's continuation
and asks the kernel for a value.  Denotationally it is a *Free*
monad node over the effect signature; the kernel's body is the
*handler* that interprets that node into a Model term.

### Handling

A handler has the type-theoretic shape

    handler : ∀ A. S_K A → (A → Pattern) → Pattern

(read: "given a request and a continuation, produce a Pattern").
The DSL surface is:

```neu
improv kernel motivic on bassline
    handler do
        ask_motif (history) ->
            let candidates = motivic.derive_all(history, depth=3)
            let pick = guidance.weighted_choice(candidates)
            yield pick
        confirm (m) ->
            yield motif.coverage(m, history) > 0.4
        derive (m1, m2) ->
            yield m1 |> motif.fold(m2)
        guidance (q) ->
            yield motif.guidance(q, kernel_state)
    end
    state seed = pakaḍ                       # existential state, hidden
    state coverage = 0.0
```

Three properties:

- **Composable**.  Two kernels handling disjoint effect signatures
  can be stacked: `improv kernel motivic + schema on bassline`.
- **Reentrant**.  A kernel can `branch` (fork the continuation) and
  later `commit` to one branch; this is delimited control, modelled
  by a panproto Lens whose put-side carries the resumption.
- **Stateful**.  Kernel state is *existentially quantified* in the
  effect's denotation: the outside world only sees the response, not
  the implementation.  This is the standard ML-functor-encoding of
  abstract types.

### Take recording, undo, derive engine

Existing improv machinery in the `neume-improv` crate becomes a single
prelude module the DSL imports automatically:

| improv op | DSL surface |
|---|---|
| derive next motif | `perform K.ask_motif(...)` |
| record take | `record_take :name` (a binding) |
| undo last derivation | `undo` (a continuation pop) |
| read guidance signal | `perform K.guidance(:density)` |

All of these are calls into the kernel's handler, so they compose
under handler stacking.

## 4. Physical surfaces as natural transformations

(See [devices](devices.md) for the full device taxonomy and the device-sort
table.  This section gives the categorical reading; the device doc
gives the surface forms and the typing rules.)


A Launchpad / Push / Maschine / OSC controller is a stream of
events: pad presses, knob turns, sliders, X-Y-pad coordinates.  In
the categorical reading, a *surface* is a Functor `Surf : Time →
Set` and a *binding* is a natural transformation
`Surf ⇒ Param` from surface stream to parameter stream.

The DSL realises this with a single declarative form:

```neu
surface launchpad_pro_mk3
    layout 8x8 grid + 8x2 control row
    control_protocol 'launchpad-pro-mk3-programmer'

mapping launchpad =
    grid 0..7, 0..7  -> scene_grid                    # an 8x8 scene matrix
    pad  64          -> scene 'minimal'
    pad  65          -> scene 'build'
    pad  66          -> scene 'drop'
    pad  67          -> scene 'breakdn'
    knob 1           -> intensity                      # the macro
    knob 2           -> bass.macro.cutoff
    knob 3           -> hat.probability
    fader 1          -> master.volume                   # 0..1 → -inf..0 dB
    on press pad 8    : kernel.motivic.branch          # arbitrary side effect
    on release pad 8  : kernel.motivic.commit
```

Why this is uniform:

- A `pad` is a `bool` sensor; mapping it to a `scene` invokes the
  scene's `setattr` natural transformation.
- A `knob` is a `Real ∈ [0,1]` sensor; mapping it to a parameter
  composes with the parameter's range coercion.
- The 8×8 `grid` is an indexed family of pads; mapping it to a
  `scene_grid` (a Model of `Scene[i,j]`) is a natural transformation
  parameterised on `(i,j)`.
- `on press`, `on release`, `on hold N ms` are co-Yoneda extensions
  that fire side effects on stream events.

`mapping` is an ordinary DSL form; it lives in
[core-dsl](core-dsl.md), can be re-bound at runtime by importing a different
mapping module, and has a denotation as a natural transformation
from sensor sorts to parameter sorts.

### Surface modules

A surface declaration is itself a module: it ships a Theory of the
device's sensors and a default mapping.  Re-mappings are diff-modules
overriding selected entries:

```neu
import Surfaces.LaunchpadProMk3 as launchpad
import Surfaces.PushMk3         as push

mapping push = launchpad |> remap {
    knob 1 -> intensity (curve=:exp)
    pad  4 -> scene 'breakdn'           # override
}
```

This is just module composition; the second mapping is a colimit of
the imported one with the override block.

## 5. Linear capabilities and ambient parameters

Two PL ideas the DSL leans on heavily:

- **Linear capabilities**.  A `Bus`, a hardware `ControllerSlot`, and a
  `MIDI Channel` are all linear; using them twice in incompatible ways
  is a static error.  Encoded by sorts whose `Closure` is `Closed`
  in panproto's theory schema, with a usage-count axiom enforced by
  `check_model`.

- **Ambient theory**.  The active `theory pitch : …` directive is an
  *implicit parameter*: every voice that doesn't shadow it inherits
  it through the reader-monad pattern.  In the denotation, this is
  the Theory the file's Model is being built against.

Both surface as `theory <axis> : <recipe>` and `bus <name>`; no
extra syntax; and both are checked at parse time.

## 6. Probabilistic semantics

A `probability p` lens, a `random a..b` distribution, a
`weighted_choice [(p, x), …]` combinator: all live in a sub-Theory
`T_prob` extending UPT.  A pattern under any of these constructs is
a *Model of T_prob*; a Giry-monad-style distribution over Patterns.
The runtime samples; the optimiser can reason symbolically.

This is the same machinery our quivers neighbour exposes for
probabilistic programs (Markov kernels, Giry monad, monadic
draw/observe).  Importing `Probabilistic` gives the DSL access:

```neu
import Probabilistic

voice perc on drums =
    weighted_choice [
        (0.7, "perc ~ ~ ~"),
        (0.2, "perc ~ perc ~"),
        (0.1, "perc perc ~ perc"),
    ]
    |> probability per_step = beta(0.85, 0.05)
```

## 7. Multi-stage macros and confluence

A `macro m(args) = body` is a Theory-extension functor: at parse
time it adds a fresh op `m` to T_curr with a directed equation
`m(args) ↦ ⟦body⟧`.  Two macros are *confluent* iff their directed
equations have a Church-Rosser closure under the panproto rewriter.
The parser runs `panproto.check_coverage` and `check_existence` on
every macro family in scope; non-confluent macro sets are a
compile-time error.

Three immediate consequences:

1. **Macros normalise**.  Two distinct macro chains that reduce to
   the same UPT term are *the same DSL program*, just like
   normal-form reduction in a typed lambda calculus.
2. **Macros lens**.  A macro expanding to a UPT term lenses to any
   other tradition module's surface that has a corresponding term;
   no special bridge code is needed for macros that fully reduce.
3. **Macros stage**.  The body of a macro can reference
   not-yet-bound names (`@scale`, `@bpm`); they resolve at the
   macro-call site, not the macro-definition site.  This is the
   standard hygienic-macro semantics.

## 8. Zoom: from album-arc to microtiming, in one language

A core requirement: the DSL must let the same person write *the
five-record arc of an album* in three lines and the *200-µs swing
deviation on a single hi-hat ghost* in one line, *in the same file*,
with one consistent set of tools.  This is the **zoom property**.

The zoom is realised as a chain of seven canonical abstraction
levels, each a sub-Theory of UPT.  Every level has its own surface
form, and every form composes with the others; there is no fenced
off "macro DSL" vs "micro DSL".

| zoom level | sort | typical form | denotation |
|---|---|---|---|
| **Album** | `Album` | `album A = arc [piece₁, piece₂, …] curve :rising` | a `Composition`-tuple with a global trajectory |
| **Composition** | `Composition` | `@title …; section …; voice …` | a Model of T_curr |
| **Section** | `Section` | `section 'verse' bars 1..32 voices [...]` | a Section vertex with bar-range edges |
| **Voice** | `Voice` | `voice kick on drums = …` | a Pattern attached to a Bus |
| **Phrase** | `Pattern` (named) | `let mukhrā = phrase '…' [pitches] [durations]` | a sub-Pattern, hoistable / reusable |
| **Beat / mini-notation** | `Pattern` (mini) | `"bd ~ [bd cp] sn"` | tree-sitter `tidal_mini` parse |
| **Event / tick** | `Event` | `event_at(tick=12345, dur=24, pitch=60, vel=72, ch=1)` | a single `Event` vertex |
| **Microtiming / shape** | `ControlSignal` | `microtiming gauss(σ=2ms, seed=…)` | a continuous control over an Event field |

Five operators stitch the levels together:

- `\|>`; apply a lens (works at every level).
- `>>`; sequential composition (works at every level).
- `\|\|`; parallel composition (works at every level).
- `at <range>`; *focus*: scope a transformation to a sub-range
  (a section, a bar range, a tick range, an event index).
- `zoom <selector>`; *re-targeting*: lift the current scope to a
  level expressed by `selector` (a voice name, a section name, a
  phrase tag, a tick window, a microtiming target).

`at` and `zoom` together are exactly the **profunctor-optics**
focus / refocus pair (the `view` and `traverse` of a Lens family).
The denotation is the Yoneda extension of the lens stack; switching
zoom levels is **the same operation as composing a Lens**.

### One example, six zooms

```neu
import Hindustani as H
import Surfaces.LaunchpadProMk3 as launchpad

# (1) album zoom: arc across three works, one line.
album evening = arc [piece1, piece2, piece3] curve :sunset

# (2) composition zoom (the file you're reading is a Composition).
@title 'Sunset Set'
@bpm 60 -> 120

# (3) section zoom: dynamics applied to a whole 32-bar block.
section 'opening'  bars 1..32  voices all
                   |> dynamics 'pp' fade_to 'mp' over bars 1..32

# (4) voice zoom: a lens chain on one Pattern.
voice bansuri on lead = bandish.sthāyī
                       |> H.tihai(lands_on=sam)
                       |> H.gamaka(depth=20cents, rate=8 hz)

# (5) phrase zoom: refocus on a single phrase, override a parameter.
zoom phrase 'sthāyī.mukhrā' :
    velocity = 88
    articulation = legato

# (6) beat zoom: a single mini-notation literal inside a voice.
voice tabla on tabla = "Dha Dhin Dhin Dha"

# (7) event/tick zoom: a single hand-placed event.
zoom voice 'tabla' at tick 1248..1296 :
    event_at(tick=1248, pitch=:Dha, vel=72, dur=48)
        |> microtiming gauss(σ=2ms, seed=0xb1)
```

This is *one program*.  No second DSL appears for the microtiming
slot; it's the same `|>` lens-application operator that paints
dynamics across 32 bars, just at a different zoom.

### Microtiming and audio-rate control

Three forms are reserved for sub-tick / continuous-time work.  All
denote `ControlSignal` terms:

```neu
microtiming gauss(σ=2ms, seed=0xb1)        # event-time perturbation
automate :exp from 200 to 6000 over 8 bars # parameter-curve (any sort)
audio.envelope attack=2ms decay=120ms      # audio-rate envelope
```

`microtiming` and `automate` operate at sub-tick resolution (the
runtime's sample-accurate scheduler honours them).  `audio.envelope`
runs at audio rate when the bus's device exposes a control endpoint
(VST parameter, OSC address, CV pin).

### The "abstract knob, concrete event" recipe

Together with `macro` and `mod`, zoom lets you wire a single
abstract knob (`intensity`) to *both* large-scale arc parameters
*and* per-event microtiming, with a single declarative chain:

```neu
macro intensity 0..1 controls
    section 'drop'.gain         0..-3 dB
    voice  hat.density          0.5..1.0
    voice  bass.cutoff          400..6000 Hz
    microtiming.σ               4ms..0.5ms     # tighter as we intensify
    audio.envelope.attack       50ms..1ms
```

A Launchpad knob bound to `intensity` now controls *all* of those
simultaneously.  Hot-swapping the binding is one line in the surface
mapping module.

## 9. External interfaces as first-class modules

Every external interface; MIDI device, OSC endpoint, CV pin,
hardware controller, audio plug-in; is exposed to the DSL through
a *module*, with a `Theory` describing its sensors / actuators and
a default mapping into UPT's I/O sub-theory.

The runtime's the `neume-devices` crate directory becomes the
auto-loaded `Devices.<Name>` module; the `neume-output` crate
becomes `Outputs.<Name>`; the live runtime's controllers become
`Surfaces.<Name>`.

| External thing | Module | Sorts it adds | Typical use |
|---|---|---|---|
| MIDI port | `Devices.Midi` | `MidiPort, Channel` | `bus drums @ ch=10 : midi 'IAC Driver'` |
| OSC endpoint | `Devices.Osc` | `OscPath` | `bus pad : osc '/synth/cutoff'` |
| CV pin (ES-9) | `Devices.ExpertSleepers.Es9` | `CvPin` | `bus mod : cv pin1` |
| Ableton Link | `Devices.Ableton.Link` | `LinkClock` | `clock master = link` |
| Ableton OSC | `Devices.Ableton.Osc` | `LomTrack, ClipSlot` | `bus drums : ableton 'Drums'` |
| Max patcher | `Devices.Max.Patcher` | `MaxParam, MaxNamespace` | `bus pad : max 'reverb~'` |
| Launchpad Pro Mk3 | `Surfaces.LaunchpadProMk3` | 8×8 grid + 16 control buttons | `mapping launchpad = ...` |
| Push 3 | `Surfaces.Push3` | full grid + display + 8 sliders + 8 knobs | `mapping push = ...` |
| Generic MIDI controller | `Surfaces.GenericMidi` | learned-on-the-fly mapping | `mapping any =` |

A *new* device requires writing one module: declare its sorts,
write its `mapping` defaults, plug into the I/O sub-theory.  No DSL
change is required.  This is the same statement as "every supported
target language is a module"; the framework is uniform.

### Hot-swap, multi-bind, partial bind

```neu
import Surfaces.LaunchpadProMk3 as A
import Surfaces.Push3            as B

# Bind both surfaces, both control the same intensity macro.
mapping A = grid -> scene_grid; knob 1 -> intensity
mapping B = pad row 1 -> scene_grid; knob 1..8 -> [intensity,
                                                   bass.cutoff,
                                                   hat.probability, ...]

# Hot-swap: a one-line override that replaces just A's binding.
mapping A := grid -> scene_grid_alt; knob 1 -> bass.cutoff
```

`mapping M = …` (immutable bind) and `mapping M := …` (re-bind) are
the only two forms; both are values in the surface's binding
algebra.  The runtime applies the latest binding atomically.

## 10. The improvisation ergonomic gradient

Two performers, same DSL, same file, same evening.  One has never
opened the language manual; the other has been writing improv
handlers for two years.  Both must feel at home.

The design satisfies a *monotone ergonomic gradient*: every step
from "I want to play" to "I want to handcraft the kernel's
backtracking heuristic" is a single new construct, never a regime
change.

### Step 0; bare improv (1 line)

```neu
voice lead on bass = improv :motivic on bandish.sthāyī
```

`improv :<kind>` is sugar for instantiating a *named built-in*
kernel with default state.  The `<kind>` matches a registered
kernel template.  At Step 0 the user knows nothing about the
algebra; they get a sensible default.

### Step 1; knob-tweaked improv (2 lines)

```neu
voice lead on bass = improv :motivic on bandish.sthāyī
mapping launchpad = knob 1 -> kernel.lead.density
                    knob 2 -> kernel.lead.surprise
```

The Step 0 expression already exposes `density` and `surprise` as
*public parameters* of the kernel; so the user can bind them to a
physical knob without having to dive in.  This is the
**reified-parameter** convention every kernel template adheres to.

### Step 2; improv with a guidance signal (3 lines)

```neu
mod intensity_env = env.follow audio.input.level smoothing=200ms

voice lead on bass = improv :motivic on bandish.sthāyī
                            density = intensity_env
```

The user injects an external signal (audio-input envelope follower,
LFO, MIDI CC, accelerometer) as an automation source for any kernel
parameter.  No code in the kernel changes; the signal drives the
public parameter.

### Step 3; kernel composition

```neu
voice lead on bass =
    bandish.sthāyī
    |> improv :motivic   density=intensity_env
    |> improv :schema    schema=cycle_form
    |> improv :imaging   colour_palette=:warm
```

Two or three kernels stacked in a lens chain, each handling its own
disjoint slice of the effect signature.  No new syntax; the existing
`|>` does it.

### Step 4; bespoke handler

```neu
improv kernel motivic on lead
    handler do
        ask_motif (history) ->
            let cands = motif.derive_all(history, depth=4)
            yield cands |> motif.weighted_choice(by=guidance.attention)
        confirm (m) ->
            yield motif.coverage(m, history) > 0.45
        guidance (q) ->
            yield motif.guidance(q, kernel_state)
    end
    state seed = pakaḍ
    state coverage = 0.0
    state attention = 0.5
```

Now the user is writing handler clauses.  They have full access to
all of UPT, all imported tradition modules, and to other kernels'
state via the `kernel.<name>.<state>` reads.  The shape is the
standard algebraic-effect handler; the user does not learn a new
calculus, only the *operations* they want to handle.

### Step 5; handler with continuations

```neu
improv kernel motivic on lead
    handler do
        ask_motif (history) ->
            let candidates = motif.derive_all(history, depth=4)
            for c in candidates do
                branch :try_c
                    yield c
                    if perform confirm(c) then commit :try_c
                end
            end
            commit :default                  # fallback
    end
```

`branch / commit` give delimited control: the kernel tries each
candidate, runs the rest of the voice's continuation against it,
and commits to the first that satisfies `confirm`.  This is exactly
the handler-with-continuations pattern from Plotkin & Pretnar's
algebraic-effects calculus, surfaced as two DSL forms.

### Step 6; live re-handler (hot-swap during play)

```neu
# at any point during playback, the user types into the live REPL:
:rehandle motivic
    handler do
        ask_motif (history) ->
            yield motif.lookup_by_pakaḍ(history, weight=2.0)
        confirm (_) -> yield true
    end
```

The runtime swaps in the new handler at the next safe boundary
(panproto's `compose_migrations` schema migration handles the
state transfer).  The voice keeps playing without a glitch.

### What every step shares

- Every step exposes the kernel's **public parameters** under the
  same name; they're knob-bindable from any surface.
- Every step is a Lens (the kernel's `handler` is the put-side); the
  rest of the file's pattern algebra composes around it unchanged.
- Every step type-checks against the same UPT colimit; introducing
  a power-user step never introduces a new theory.
- Every step is **observable**: the runtime emits an event stream
  whose schema is the kernel's effect signature, viewable from any
  surface or written to disk.

The improv ergonomic gradient is therefore *monotone in code*; more
power costs more lines, never a different paradigm.  This is the
single design property that makes "1-line knob-tweaked improv" and
"50-line backtracking handler" the same language, not two languages
linked by FFI.

## 11. Putting it all together

A typical case-study file in `examples/dsl/world/` will:

1. Import one or more tradition modules.
2. Optionally import a `Surfaces.<Device>` module and re-map.
3. Declare voices, sections, scenes, mappings, improv kernels.
4. Type-check against the colimit of the imported theories.
5. Run as a Model of that colimit, with the runtime interpreting
   the model into events.

The DSL's *value proposition* is that every step on this list has a
formal, panproto-grounded denotational meaning.  Nothing in the
language is "just syntax"; every form is a term in a theory.
