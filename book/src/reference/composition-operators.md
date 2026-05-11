# Composition operators

Voice and `let` bodies are evaluated by `eval_pattern_expr` in
`crates/neume-dsl/src/schedule.rs`. Every form below returns a
`(Pattern, Ticks)` pair, where the `Ticks` value is the **declared
span**: how many ticks the expression occupies for sequencing
purposes, independent of whether it contains events.

## Mini-string literal

```text
"60 62 64 65"
```

Spans `@bars * 4 * @ppq` ticks. The mini parser distributes the
top-level tokens evenly across that span (4 tokens, default `@bars
1` and `@ppq 480` = each token spans one quarter note). Bracket
groups `[a b]` subdivide a slot.

Full mini-notation reference: [mini-notation](mini-notation.md).

## Identifier

```text
my_phrase
```

Looks up `my_phrase` in the let-environment (built up by prior
`let` statements). The result is the bound `(Pattern, span)` pair
unchanged.

Error: `ScheduleError::UnknownBinding { name }` when the identifier
was never bound.

## `>>` sequential composition

```text
A >> B
```

Plays `A` then `B`. The implementation computes:

```rust
let (pa, sa) = eval(A);
let (pb, sb) = eval(B);
(pa.merge(&pb.shift(sa)), sa + sb)
```

`B`'s events are shifted by `A`'s declared span before the merge.
This is why `rest(N)` matters: a 4-bar silent rest contributes
events `[]` but span `4 * BAR`, so `rest(4) >> answer` starts the
answer at bar 4.

## `||` parallel composition (stack)

```text
A || B
```

Layers `A` and `B` over the same time region:

```rust
let (pa, sa) = eval(A);
let (pb, sb) = eval(B);
(pa.merge(&pb), max(sa, sb))
```

Useful inside a single voice expression when two phrases should
sound simultaneously. The cross-voice equivalent is a separate
`voice` declaration; `||` is for nesting within one.

## `|>` lens application

```text
expr |> lens(args)
```

Evaluates `expr` to `(p, span)`, then `apply_lens(&p, span, rhs,
env)`. `rhs` must be a function call or bare identifier; arbitrary
RHS expressions produce `UnschedulableVoiceBody`.

### Built-in lenses

Core lenses (always span-preserving unless noted):

| Lens | Effect | Notes |
|---|---|---|
| `transpose(n)` | Shifts every pitch by `n` semitones. | `n` is signed. |
| `octave(n)` | Equivalent to `transpose(n * 12)`. | |
| `delay(bars)` | `p.shift(bars * bar_ticks)`; the declared span grows by `bars`. | Inserts silence at the start. |
| `repeat(n)` | `p.repeat(n, period)` where `period = max(span, bar_ticks)`; span becomes `span * n`. | |
| `channel(n)` | `p.with_channel((n & 0x0F) as u8)`. | |

neume-lens functions registered as lenses:

| Lens | Signature | Effect |
|---|---|---|
| `humanize(timing_ticks, velocity, seed?)` | u32, u32, opt u64 | Per-event random timing + velocity jitter. |
| `swing(swing_ticks, grid?)` | i32, opt i64 | Delays odd-numbered grid positions for shuffle. |
| `fade_in(start_bar, end_bar, min_velocity)` | i32, i32, u8 | Linear velocity ramp from `min_velocity` to full across the bar window. |
| `fade_out(start_bar, end_bar, min_velocity)` | i32, i32, u8 | Mirror of `fade_in`. |
| `strip(start_bar, end_bar)` | i32, i32 | Drops every event in the bar window. |
| `vinyl_drift(jitter, seed?)` | u32, opt u64 | Random timing jitter (vinyl-warp simulation). |
| `accent([offsets], grid?, strength?)` | list, opt i64, opt f64 | Per-grid-position velocity offsets. |
| `ghost([positions], velocity, grid?, duration?)` | list, u8, opt i64, opt i64 | Add low-velocity grid hits at the given positions. |
| `grace(probability, semitones, pre_ticks?, vel_drop?, direction?, seed?)` | f64, i32, opt i64, opt i32, opt symbol (`:above`/`:below`/`:either`), opt u64 | Insert grace notes before a fraction of events. |
| `approach(target_pos, offset, vel, dur, every_n_bars, direction)` | i64, i64, u8, i64, i64, i32 | Chromatic approach tone before the targeted sixteenth of every Nth bar. |
| `phrase(:contour, phrase_bars, strength)` | symbol (`:breathe`/`:swell`/`:accent_one`), u32, f64 | Phrase-contour velocity envelope. |
| `noise(:target, amplitude, seed?)` | symbol (`:onset`/`:velocity`/`:pitch`/`:duration`), f64, opt u64 | Uniform jitter on the targeted axis. |
| `push_pull([(beat_idx, offset), ...], grid?)` | list of `(i64, i64)` tuples, opt i64 | Per-beat tick offsets ("push/pull" feel). |
| `velocity_arc(start_bar, end_bar, peak_bar?, min_scale?)` | i64, i64, opt i64, opt f64 | Velocity arc that peaks at `peak_bar` and decays to `min_scale` at the edges. |

Numeric arguments are constant-folded through
`eval_numeric_const`, so `transpose(5 + 2)`, `octave(-2)`, and
`accent([5, -3, 2, -3], 120, 0.8)` all parse and evaluate. Symbol
arguments (`:above`, `:breathe`, ...) parse into the matching
`neume-lens` enum variant.

Unknown lens names error with `ScheduleError::UnknownLens { name }`.

### User-defined lenses

`lens name = body` short-form registers a pattern alias. The body
can reference the reserved identifier `__in__` to mean "the
pattern being piped in". Example:

```text
lens up_a_fifth = __in__ |> transpose(7)
voice v on organ = "60 62 64 65" |> up_a_fifth
```

is equivalent to `voice v on organ = "60 62 64 65" |> transpose(7)`.

## Function calls (constructors)

```text
rest(bars)
mini("source")
```

`rest(N)` returns `(Pattern::empty(""), N * bar_ticks)`. The
result has zero events but a positive span, so sequential
composition skips ahead correctly.

`mini("src")` is an alternative to a bare mini-string literal,
mostly useful inside expressions where the parser needs a Call
form rather than a string.

Unknown function names error with `ScheduleError::UnknownFunction
{ name }`.

## Precedence and grouping

The grammar gives `|>` higher precedence than `>>` and `||`. To
apply a lens to a composed expression, parenthesise:

```text
voice v on bus = (rest(4) >> subj) |> transpose(7)
```

Without the parens, `rest(4) >> subj |> transpose(7)` parses as
`rest(4) >> (subj |> transpose(7))`.

## End-to-end example

```text
@bpm 92
@bars 4

bus organ : synth 'organ'

let subj   = "a4 [c5 b4] c5 d5 e5 [d5 c5] b4 a4 a4 [b4 c5] d5 e5 [d5 c5] b4 a4 a4"
let answer = subj |> transpose(7)
let csub   = "[c5 d5] [e5 f5] [g5 f5] [e5 d5] [c5 b4] a4 c5 d5 f5 [d5 c5] b4 a4 [g4 a4] b4 d5 f5"

voice soprano on organ = subj   >> csub   >> subj
voice alto    on organ = rest(4) >> answer >> csub
voice bass    on organ = rest(8) >> (subj |> octave(-1))
```

- `soprano` plays the subject (bars 0-3), then the countersubject
  (bars 4-7), then the subject again (bars 8-11).
- `alto` is silent for the first 4 bars, then plays `answer = subj
  |> transpose(7)` (bars 4-7), then `csub` (bars 8-11).
- `bass` is silent for 8 bars, then plays the subject one octave
  lower (bars 8-11).

This is a fugue exposition. See
[`examples/dsl/fugue_a_minor.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/dsl/fugue_a_minor.neu)
for the full 24-bar version with episode and cadence.

## Errors

`ScheduleError` variants from the evaluator:

| Variant | When |
|---|---|
| `UnschedulableVoiceBody { voice, form }` | A voice body's expression form (`if`, `match`, `do`, `automate`, etc.) is not supported by the evaluator. |
| `UnknownBinding { name }` | Identifier was not bound by a prior `let`. |
| `UnknownLens { name }` | RHS of `\|>` references a function not in the built-in table. |
| `UnknownFunction { name }` | Top-level call to an unknown constructor. |
| `BadArg { func, expected, got }` | A lens / function argument had the wrong shape. |
| `Mini { voice, source }` | The mini-notation literal inside the expression failed to parse. |
