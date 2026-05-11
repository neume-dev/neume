# neume DSL module system

> **Status: Wired.** `import 'path'` is resolved via
> `neume_dsl::resolver` (relative paths, cycle detection,
> `export name1, name2` visibility filter). `module name [extends ...]
> [exports ...] where ... body` has its body declarations lifted
> into the host scope by `neume_dsl::module_merge::merge_modules`;
> the parent theories' pushout is computed via
> `panproto_gat::colimit_by_name` in
> `neume_dsl::theory_check::check_module_pushouts`. See
> [Implementation status](implementation-status.md#dsl-surface).

The neume DSL is the surface syntax of UPT (Universal Pattern Theory).
Modules are the unit of *theory extension and inhabitation*: every
module declares; explicitly; which UPT axes it touches, how it
extends the theory, and which terms it exports. The DSL has no
tradition-specific vocabulary in its core; tradition vocabularies
(Hindustani tāl, gamelan colotomy, West African bell timeline,
Western voice-leading, electronic-music macros) all live in
ordinary modules.

This page is the normative spec.  Conformance with it is enforceable
by `panproto.check_morphism`, `panproto.check_model`, and the
`Lens.check_laws` machinery.

## What a module is

A module is a triple

    module M = ( T_M, ρ_M : T_M → T_target, B_M )

where

- **T_M**; a panproto `Theory` declared in the module via
  `theory T_M extends T_a, T_b, ... where { ... }`.  By default
  ``T_a, T_b, ...`` is the singleton list ``[UPT]``.  In the absence
  of an `extends` clause, T_M = UPT.
- **ρ_M**; a *Theory morphism* from T_M into the target theory
  (UPT by default).  ρ_M is checked by `panproto.check_morphism`
  on import; rejection is a compile-time error.
- **B_M**; the *body*: a list of named declarations
  (`bus`, `voice`, `let`, `lens`, `macro`, `mod`, `theory`, `submodule`)
  whose denotational semantics is given by an interpretation
  function ⟦·⟧_M : Body → Model(T_M) (see *Denotational semantics*
  below).

The module file syntax is:

```neu
module M
    extends UPT, Hindustani.tāl                   # explicit; defaults to UPT
    exports sthāyī, antarā, tihai, layā           # what the module exposes

    # body
    let layā = ...
    macro tihai(motif, lands_on) = ...
    voice sthāyī on voice = ...
    ...
end
```

## Module imports

`import M` merges M's theory into the importing scope:

    importing T_curr  →  colimit_theories(T_curr, T_M, T_shared)

where T_shared is the largest common sub-theory of T_curr and T_M
(panproto computes this).  A name clash on a sort, op, or named
declaration is a compile-time error; explicit aliasing resolves it:

```neu
import Hindustani.tāl as h
import Gamelan.gongan  as g

# h.tihai and g.suwuk are now reachable; no clash.
```

Cyclic imports are forbidden; the import graph must be a DAG, and
the resolution order is given by topological sort.

The runtime semantics of a module is the *free model* of its theory
(`panproto.free_model(T_M)`) restricted to the named exports.

## Module exports

A module declares what it exports with an `exports` list (or
`exports *` for the body's full namespace).  An export can be:

- a **sort**       (lifts the sort into the importing theory)
- an **op**        (lifts the operation; arities must agree under ρ_M)
- a **named term** (a `let`, `voice`, `lens`, `macro`, `mod`, `bus`)
- a **submodule**  (qualified access: `M.Sub.name`)

Every named export must have a *type* in T_M; either a sort or an
op, or a Curry-Howard reading: `tihai : Pattern → Tick → Pattern`
maps to an op `tihai(p: Pattern, sam: Tick) → Pattern` in the
extended theory.

## Denotational semantics

The interpretation function ⟦·⟧_M is *defined by induction on the
abstract syntax*, with each form mapped into a panproto term in T_M:

| Form (concrete) | Denotation (term in T_M) |
|---|---|
| `let x = e` | binds x to ⟦e⟧_M (a closed term over T_M's signature) |
| `voice v on b = e` | ⟦e⟧ : Pattern, attached to bus b via the bus's morphism into the I/O theory |
| `lens l = e` | ⟦e⟧ : Lens A B for some A, B inferred from e |
| `macro m(args) = body` | a Theory-extension functor: `m` adds an op of the inferred arity to T_M, and the macro body gives a directed equation rewriting `m(args)` to ⟦body⟧ in the colimit |
| `mod x = lfo …`  | a `ControlSignal` term in T_control's sub-theory |
| `theory T_axis : recipe` | pins T_axis to the named recipe (an inhabitation, not a theory extension) |
| `bus b @ attrs : target` | a vertex of sort `Bus` plus edges into the I/O theory |
| `import M` | composes T_curr := colimit(T_curr, T_M, T_shared) |
| `e1 \|> e2` | `apply_lens(e2, e1)` in the lens algebra |
| `e1 >> e2` | `seq(e1, e2)` in the pattern algebra |
| `e1 \|\| e2` | `stack(e1, e2)` in the pattern algebra |
| `f(args, kw=v)` | application in T_M; arity and sort-checked at parse time |

Two consequences:

1. **Modules are theories**: importing a module is *exactly* a
   theory pushout, not a string substitution.
2. **Macros are theory extensions**: every macro adds an op to the
   running theory, with a directed equation that the
   panproto-rewrite engine can use to normalise terms.

## Lensing across modules

When two modules `M` and `N` both extend UPT, their bodies live in
the *colimit* T_M ⊔_UPT T_N.  Translating a term from one to the
other goes through the canonical lens

    L_{M→N} : Model(T_M) ⇆ Model(T_N)

obtained from `panproto.auto_generate_lens` against the colimit, or
from a hand-rolled `lens_between M N { … }` block when the autogen
declines (see [bridges](bridges.md)).

The complement of L_{M→N} carries everything M can express that N
cannot.  This is the same complement panproto exposes for any
schema lens; the DSL just gives it surface syntax:

```neu
lens hindustani_to_western :
    Hindustani -> CommonPractice
    where
        # explicit op-by-op mapping
        Hindustani.layā ↦ CommonPractice.tempo_curve
        Hindustani.tihai(p, sam) ↦
            CommonPractice.repeat(p, 3) >> CommonPractice.cadence_at(sam)
    complement
        # what western notation cannot express
        Hindustani.śruti, Hindustani.gamaka, Hindustani.bol_text
end
```

## What goes in a module

| Layer | Lives in | Example |
|---|---|---|
| Universal pattern algebra | UPT (built-in) | `seq`, `stack`, `fast`, `event_at` |
| Universal axes (9) | `pitch`, `rhythm`, `groove`, `motif`, `form`, `control`, `space`, `timbre`, `interaction` | `transpose`, `swing`, `gamaka`-shaped envelope |
| Tradition vocabularies | tradition modules | `tāl`, `gongan`, `bell_timeline`, `voice_leading`, `sidechain` |
| Compositions | end-user files | one or more case-study `.neu` files importing the relevant tradition modules |

Tradition vocabularies are themselves *built from* the universal axes
;they don't add primitive sorts that don't reduce to UPT sorts.
Hindustani `tāl` is `rhythm.cycle(n=16)` with named keteg
positions; gamelan `gongan` is `rhythm.cycle(n=32)` with a colotomic
schedule; West African `bell_timeline` is a fixed `rhythm.cycle(n=12)`
pattern that other voices reference.

## Conformance

A module is *well-formed* iff every one of these holds:

1. `panproto.check_morphism(ρ_M, T_M, target)` succeeds.
2. Every export's term type-checks in T_M.
3. Every macro's directed equation is confluent with the rest
   (`panproto.check_coverage` + `check_existence`).
4. No name clash with any imported module that hasn't been aliased.
5. The import graph is acyclic.

The CLI runs all five checks: `python -m neume.cli.notation check FILE.neu`.
