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

| Lens | Effect | Notes |
|---|---|---|
| `transpose(n)` | Shifts every pitch by `n` semitones. | `n` is signed. Span unchanged. |
| `octave(n)` | Equivalent to `transpose(n * 12)`. | |
| `delay(bars)` | `p.shift(bars * bar_ticks)`; the declared span grows by `bars`. | Inserts silence at the start. |
| `repeat(n)` | `p.repeat(n, period)` where `period = max(span, bar_ticks)`; span becomes `span * n`. | |
| `channel(n)` | `p.with_channel((n & 0x0F) as u8)`; span unchanged. | |

Unknown lens names error with
`ScheduleError::UnknownLens { name }`.

Lenses from `crates/neume-lens` (humanize, swing, accent, ghost,
fade, etc.) exist as Rust functions but are not yet registered with
the schedule evaluator; see
[Implementation status](../explanation/implementation-status.md#dsl-surface).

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
[`crates/neume-tui/examples/dsl/fugue_a_minor.neu`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-tui/examples/dsl/fugue_a_minor.neu)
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
