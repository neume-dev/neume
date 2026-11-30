# Expressions

An *expression* produces a value. In a voice body the value is usually a
pattern. In a `let` binding it might be a number, a record, or a typed
structural value. Read `EXPR` in other pages as a placeholder for the
forms here. The precedence table tells you how they group.

## Precedence table

In order from highest to lowest, matching the `PREC` constants in [`crates/neume-grammar/grammar.js`](https://github.com/neume-lang/neume/blob/main/crates/neume-grammar/grammar.js):

| Tier | Operators / forms | Associativity |
| --- | --- | --- |
| 14 | Named argument `key=value` inside a call | Binding |
| 13 | Function call `f(a, kw=v)` | Call |
| 12 | Field `a.b`, index `a[i]` | Left |
| 11 | Unary `-`, `!` | Prefix |
| 10 | `*`, `/` | Left |
| 9 | `+`, `-` | Left |
| 8 | `<`, `<=`, `>`, `>=` | Left |
| 7 | `==`, `!=` | Left |
| 6 | `&&` | Left |
| 4 | `..` in range forms | Range |
| 3 | `\|\|` (parallel stack) | Left |
| 2 | `>>` (sequential composition) | Left |
| 1 | `\|>` (transform application) | Left |

Parentheses override precedence. Mini-notation strings (`"..."`) are atomic; the inner mini grammar has its own precedence.

## Atomic expressions

| Form | Example | Type |
| --- | --- | --- |
| Integer literal | `120`, `-3` | `i64` |
| Float literal | `0.5`, `-2.2` | `f64` |
| Fraction | `4/4`, `6/8` | `Fraction` |
| Number with unit | `120bpm`, `4ms`, `0.5s` | numeric with unit suffix |
| String | `'D minor'`, `"text"` | `String` |
| Mini-notation string | `"bd ~ bd ~"` | `Pattern<MidiEvent>` (parsed by the mini grammar; see [Mini-notation](./mini-notation.md)) |
| Pattern block | `pattern` followed by indented mini strings | multi-bar `Pattern<MidiEvent>` |
| Pitch atom | `c5`, `Bb-1`, `g#3` | `Pitch` |
| Identifier | `kick`, `__in__` | bound name lookup |
| Qualified identifier | `genres.techno.kick`, `Dsp.reverb` | namespaced lookup |
| Symbol | `:breathe`, `:swell`, `:ramp` | tagged identifier |
| List | `[1, 2, 3]`, `[(0, -3), (1, 2)]` | `Vec<T>` |
| Tuple | `(a, b)`, `(0, -3)` | `(A, B, ...)` |
| Paren | `(expr)` | grouping |
| Record literal | `Note { pitch=60, vel=100 }` | `Record` |
| Ident list | `[kick, snare, hat]` | `Vec<Ident>` |
| Bar range | `0..8`, `40..47` | `Range` |
| Kwarg | `key=value` | argument-position only |
| Option block | `[k=v, k=v]` | argument-position only |

## Compound expressions

### Visible multi-bar patterns

```neume
voice bass with synth :deep_bass = pattern [
  "a2 ~ a2 ~"
  "c3 ~ a2 e3"
]
```

Every mini string inside the visible block is one complete bar. This keeps bar arithmetic
visible in source, avoids one long opaque string, and lets diagnostics point
at the bar that failed. Use a standalone mini string for one bar and a
`pattern` block for two or more.

The source constructors `punctuation`, `hits`, and `mode_walk` build patterns
without a dummy input:

```neume
let clave = punctuation(:son_clave_3_2)
let kick_hits = hits([1, 5, 9, 13], pitch=:bd, velocity=96, steps=16)
let walk = mode_walk(:rast, steps=16, step=1)
```

Named arguments are preferred whenever a numeric argument is not
self-explanatory.

### Pipe and combinators

```text
PATTERN |> TRANSFORM                    -- apply TRANSFORM to PATTERN
PATTERN |> TRANSFORM |> TRANSFORM       -- chain
PATTERN_A >> PATTERN_B             -- play A then B
PATTERN_A || PATTERN_B             -- play A and B together
```

See [Reference: composition operators](./composition-operators.md).

### Conditionals

```text
if COND then EXPR else EXPR
```

`COND` is any boolean-valued expression. The `else` arm is required.

### Local binding

```text
let NAME = EXPR in BODY
```

`BODY` may use `NAME`. The whole form is an expression, not a top-level statement. (Top-level `let NAME = EXPR` is the declaration form; see [Reference: declarations](./declarations.md).)

### Pattern match

```text
match EXPR with
  pattern1 -> body1
  pattern2 -> body2
  _        -> default
```

Indented block. Patterns include literals, identifiers (which bind), tuples, lists, record constructors, and wildcards (`_`).

### Do block

```text
do
  let A = EXPR
  yield EXPR
  EXPR        -- side-effect expression
```

Sequences side-effecting expressions and `let` bindings. `yield EXPR` adds an item to the do-block's output sequence. Used for improv-kernel handlers and for building up lists of events.

### Quote into

```text
quote QID into TRANSFORM
```

Treats an unresolved qualified identifier as a value, then pipes it through a transform. Used for theory-level references that the transform treats as opaque.

### At selector

```text
EXPR at <zoom-selector>
```

Restricts an expression to a sub-program (a voice, a section, a bar range). The zoom selector forms are:

```text
voice NAME
section NAME
bars LO..HI
voice NAME bars LO..HI
```

```neume
let focused = phrase at section 'main'
let loosen = humanize(4, 3) at voice kick
```

### Effects

```text
perform op(args)
branch :tag EXPR
commit :tag
```

`perform` runs an algebraic effect operation against the surrounding effect handler. `branch :tag EXPR` opens a named alternative; `commit :tag` chooses one of the open alternatives. Used in improv kernels and structural transformations.

### Arc / automation

```text
arc [VALUE1, VALUE2, ...] curve :SYM
automate :CURVE from VALUE to VALUE over N UNIT
```

Both produce a parameter value stream over time. `arc` interpolates between explicit values with a named curve shape; `automate` ramps between two endpoints with a curve over a duration.

```neume
param bus.cutoff = arc [0.0, 0.5, 1.0] curve :ease
param send.feedback = automate :ramp from 0.1 to 0.8 over 8 bars
```

### Streams

```text
loop forever EXPR
cycle EXPR
weighted_choice [EXPR, EXPR, ...]
```

The finite scheduler expands `loop forever EXPR` to sixteen copies
and `cycle EXPR` to four. Each repetition uses the longer of the
body's span and one bar as its period. A top-level
[`loop` declaration](declarations.md#loop) makes a clip that can
repeat while a live session plays.

`weighted_choice [...]` chooses from weighted alternatives using
the current seed context. An optional label gives the choice a
named seed path.

### Modulation sources

```text
lfo rate=R [depth=D] [center=C] [shape=SHAPE]
env attack=A decay=D sustain=S release=R [trigger EXPR]
env.follow EXPR [smoothing=S]
cc N
```

Each evaluates to a stream of parameter values over time. Used as the RHS of `param HOST.PARAM = MOD_SOURCE`.

For `lfo`, `center` and `depth` are normalized coordinates in the target
parameter's declared range, not plain parameter units. If a synth parameter
has range `MIN..MAX`, the runtime evaluates
`MIN + (center + waveform * depth) * (MAX - MIN)` and clamps the normalized
coordinate to `0..1`. For example, synth gain spans `0.0..1.5`; a direct gain
range of `0.45..0.65` therefore uses `center=0.366667, depth=0.066667`.
Numeric constants and `ramp(from=..., to=...)` use plain parameter units.

## Sort expressions

In `record` declarations and transform type signatures, the RHS of `:` is a *sort expression*:

```text
SORT  := IDENT                           -- bare identifier
      | a.b.c                            -- qualified
      | IDENT [ SORT, SORT, ... ]        -- parametric
```

Example: `Pattern[MidiEvent]` is a parametric sort. `Carnatic.Raga` is qualified.

## See also

- [Reference: grammar](./grammar.md)
- [Reference: composition operators](./composition-operators.md)
- [Reference: mini-notation](./mini-notation.md)
- [Reference: transform catalogue](./transforms.md)
