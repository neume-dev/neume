# The neume DSL core

The core is the *tradition-agnostic* surface of UPT.  Every form here
maps to a UPT sort or op; no construct embeds a culturally-specific
vocabulary.  Tradition libraries (Hindustani, gamelan, common-practice,
…) are ordinary modules that *extend* this core.

This page is the normative spec for the core surface.  It is the
public contract `python.neume.notation.parse` honours; the
[module-system](module-system.md) page covers how modules build on top.

## Universe

Everything in a `.neu` file sits in a single Theory T_curr.  T_curr
starts as UPT (42 sorts, 31 ops; built as the colimit of the nine
axes over a shared spine).  Every `import` and every macro extends
T_curr by panproto pushout.

Each statement contributes a term in T_curr; the file as a whole
denotes a closed Model(T_curr) that the runtime executes.

## Statements

| Statement | UPT sort produced | Notes |
|---|---|---|
| `@directive value` | parameter on `Composition` | `@bpm`, `@meter`, `@key`, `@title`, … |
| `theory <axis> : <recipe>` | axis inhabitation | pins one of 9 axes to a named recipe |
| `bus <name> @<attrs> : <target>` | `Bus` vertex + edges into I/O | declares a routing endpoint |
| `voice <name> on <bus> = <expr>` | `Voice` vertex; `<expr> : Pattern` | attaches a pattern to a bus |
| `section <name> bars a..b voices [...]` | `Section` vertex + edges | named bar range with voice list |
| `improv kernel <kind> on <voice>` | `improv_kernel` vertex | improv layer attached to a voice |
| `lens <name> = <expr>` | `Lens` vertex | named lens by composition |
| `let <name> = <expr>` | local binding (alpha-renaming inside T_curr) | reuse fragments without macro overhead |
| `mod <name> = <source>` | `ControlSignal` vertex | LFO/envelope/CC source |
| `send <name> : <effect>` | bus with pre-applied effect chain | named return path |
| `macro <name>(args) = <body>` | extends T_curr with a new op | also adds a directed eq for normalisation |
| `module M ... end` | nested module | (typical use is a separate file) |
| `import M [as alias]` | T_curr := colimit(T_curr, T_M, T_shared) | merges theory + bindings |
| `export <names>` | declares the module's exposed names | only meaningful inside `module ... end` |
| `scene <name> = <body>` | mute/unmute + parameter snapshot | used by the live runtime |
| `mapping <controller> = ...` | live controller bindings | used by the live runtime |
| `cue <name> = <event>` `on cue <name>:` | event-driven side effects | trigger sections / scenes / macros |
| `constraint <name>(args) = <body>` | static-checkable predicate | runs at parse time, not playback |

## Expressions

| Expression | UPT denotation |
|---|---|
| `"<mini>"` | `MiniString → Pattern`, parsed by `notation.parse_mini` |
| `'<text>'` | `StringLit → string` literal |
| `<id>` | reference to a binding in T_curr |
| `<int>` / `<float>` | `Number` |
| `<int>/<int>` | `Fraction`; valid as a `Duration` or `Tempo` ratio |
| `<pitch_atom>` (e.g. `C4`, `Eb5`) | `Pitch`; the active `theory pitch` resolves accidentals |
| `:<symbol>` | discrete enumerated value (`:exp`, `:linear`) |
| `[a, b, c]` | list (chord stack, voice list, sequence of args) |
| `e1 \|> e2` | `apply_lens(e2, e1)` |
| `e1 >> e2` | `seq(e1, e2)` |
| `e1 \|\| e2` | `stack(e1, e2)` |
| `e1 + e2`, `*`, `/`, `-` | arithmetic on numeric atoms |
| `f(args, kw=v)` | application; sorts checked against f's arity |
| `obj.field` | named field access |
| `obj[i]` | indexing |

Unary `-x` and `!x` exist but are normal prefix forms; precedence
matches the table in the grammar (`grammars/neu/grammar.js`).

## Modulation, automation, and control

The `mod`, `send`, and `macro` statements give the DSL a complete
electronic-music surface:

- **Modulation sources** (`mod`); LFOs, envelopes, MIDI CCs,
  audio-rate envelope followers; are first-class: any numeric
  parameter can be assigned a `mod` source instead of a literal.
- **Sends** (`send`) declare named return buses with effect chains;
  voices route to them via `route <send> send=<dB>`.
- **Macros** (`macro`) collapse N-parameter changes into a single
  knob; the canonical "intensity" control.  Macros add ops to the
  theory (so they are *theory-level* abstractions, not text
  substitutions).
- **Sidechaining** is just a `ducked_by <voice>` lens applied to
  the receiving voice; no special syntax required.

## Constraints

Constraints are static checkers expressed in the DSL itself:

```neu
constraint voicing(S, A, T, B) =
    no_parallel intervals=[5, 8]
    max_leap 8
    voice_crossing none
```

A constraint compiles to a predicate over the Model(T_curr); the
parser runs every named constraint and reports failures with source
spans.  Tradition modules ship their own constraints
(`tonal_voice_leading`, `align_to_bell_timeline`, `gongan_close_on_gong`).

## Hooks

`@on_export`, `@on_load`, `@on_save` hook blocks attach side effects to
specific lifecycle events.  They denote callbacks in the runtime
model and are forbidden anywhere they could affect the *value* of a
DSL term; the file's denotational semantics is independent of which
hooks fire.

## Reservations

The following identifiers are reserved by the core and may not be
shadowed in user code: `theory`, `bus`, `voice`, `section`, `improv`,
`kernel`, `lens`, `let`, `module`, `import`, `export`, `as`, `on`,
`bars`, `voices`, `strategy`, `seed`, `device`, `osc`, `cv`, `macro`,
`mod`, `send`, `route`, `scene`, `mapping`, `cue`, `constraint`,
`extends`, `where`, `end`, `do`, `if`, `then`, `else`.

(Most are in the grammar already; the rest are reserved for the next
DSL revision so user code stays forward-compatible.)
