# Composing a fugue

This tutorial walks through `fugue_a_minor.neu`. The goal is not
to memorise the piece, but to see how a multi-voice form emerges
from `let`-bound theory primitives and three composition
operators: `>>`, `||`, and `|>`.

## Prerequisites

- Finished [First sound](02-first-sound.md).
- Read [Composition operators](../reference/composition-operators.md)
  if you want the reference table in your other tab.

## 1. Hear it

```bash
./target/release/neume play crates/neume-tui/examples/dsl/fugue_a_minor.neu
```

Twenty-four bars at 92 BPM. Three voices on the synth's `organ`
preset, entering at bars 0, 4, and 8.

## 2. The directives

```text
@bpm 92
@bars 4
@meter 4/4
```

`@bars 4` is the load-bearing one. It tells `parse_mini` that
every `let`-bound mini-string spans four bars. Without it, the
16-token subject below would collapse into a single bar of
sixteenth notes. See [Directives](../reference/directives.md).

## 3. The bus

```text
bus organ : synth 'organ'
```

Every voice in the file routes to this bus. The destination
string becomes `synth:organ`; the synth applies its `organ` preset
to MIDI channel 0. All three voices share the channel and the
preset.

## 4. The subject

```text
let subj = "a4 [c5 b4] c5 [d5 e5] e5 [d5 c5] b4 [a4 g4] a4 [b4 c5] d5 e5 [d5 c5] b4 a4 a4"
```

Sixteen top-level slots over four bars: each slot is a quarter
note. Slots like `[c5 b4]` divide their quarter into two eighths.
`a4` resolves to MIDI 69; `[c5 b4]` to MIDI 72 then 71 (each as an
eighth).

The result is bound to `subj`. After the `let` evaluates, the
schedule's pattern environment contains
`("subj", (Pattern, 4 * BAR))`. Anywhere downstream that refers
to `subj`, that pattern + span pair is dropped in.

## 5. The real answer

```text
let answer = subj |> transpose(7)
```

`|>` evaluates the left side (`subj`), then applies the named
lens on the right (`transpose(7)`) to the resulting pattern.
`transpose(n)` walks every event in the pattern and adds `n`
semitones to its pitch, leaving timing untouched. `+7` is a
perfect fifth: A minor on the subject becomes E (dominant) on the
answer.

The span is unchanged. `answer` is still four bars long.

## 6. The countersubjects, episode, and cadence

```text
let csub    = "..."
let csub2   = "..."
let bridge  = "..."
let cadence = "..."
```

Same shape: each is a four-bar mini-string. They are independent
phrases; nothing about their content presupposes the existence of
`subj`.

## 7. Assembling the voices

```text
voice soprano on organ = subj >> csub >> csub2 >> bridge >> subj >> cadence
voice alto    on organ = rest(4) >> answer >> csub >> csub2 >> answer >> cadence
voice bass    on organ = rest(8) >> (subj |> octave(-1)) >> csub >> bridge >> cadence
```

`>>` is the sequential operator. `A >> B` places `A`'s events
first, then `B`'s events shifted by `A`'s declared span. With
every phrase 4 bars long, six of them in a chain produces a
24-bar voice.

`rest(N)` returns an empty pattern of span `N * BAR`. It
contributes no events but adds `N` bars to the running offset, so
`rest(4) >> answer` starts the answer at bar 4 rather than bar 0.

`subj |> octave(-1)` is the bass entry: the subject one octave
below where the soprano played it.

Three voices, all 24 bars long, all sharing the bus and the
preset. The first voice spans bars 0-23, the second 4-23 (silent
0-3), the third 8-23 (silent 0-7). The result is a fugal
exposition:

```text
bar:    0  1  2  3  4  5  6  7  8  9 10 11 12 13 14 15 16 17 18 19 20 21 22 23
sop:    [---  subj  ---][---  csub  ---][---csub2  ---][--bridge--][--subj--][cad]
alto:                   [--answer--][---csub---][--csub2--][-answer-][cadence]
bass:                                          [-subj/8va-][---csub---][bridge][cadence]
```

The section binding stitches all three onto the same timeline:

```text
section 'fugue' bars 0..24 voices all
```

## 8. Loop length

`from_program` derives each track's clip loop length from the
pattern's `duration_ticks()`. The longest event-end across all
three voices is at bar 24 (the cadence ends on the downbeat of
bar 23 plus a held tonic), so each clip's `loop_ticks` is
`ceil_bar(24 * BAR) = 24 * BAR`. The launcher re-queues each
clip at `fire_at + 24 * BAR`, so the whole 24-bar piece loops
together.

## 9. Try variations

The point of the composition operators is that the fugue's
structure is mutable through the algebra rather than through
text edits. Useful experiments:

1. Change `answer = subj |> transpose(7)` to
   `answer = subj |> transpose(5)`. The answer becomes a fourth
   higher (subdominant entry instead of dominant). The piece is
   still recognisable; the modal flavour shifts.
2. Add `|> octave(1)` to the soprano's final `subj` restatement:
   `voice soprano = subj >> csub >> csub2 >> bridge >> (subj |> octave(1)) >> cadence`.
   The recap rises one octave.
3. Insert another `csub` after the bridge in the soprano line.
   The voice grows from 24 to 28 bars. To keep everyone synced,
   add a matching phrase to the other voices, or change every
   voice's loop length to 28 by extending them with `>> rest(4)`.
4. Use `||` to layer voices inside a single declaration. For
   example, replace `voice soprano = ...` with two voices that
   layer the same line one octave apart, all routed to the same
   bus:
   ```text
   voice soprano_low  on organ = subj >> csub >> ...
   voice soprano_high on organ = (subj >> csub >> ...) |> octave(1)
   ```
   This is two declarations rather than one `||` expression, but
   it makes the parallel intent obvious in the source.

## 10. What this demonstrates

A fugue is a contract between a subject and the way voices
imitate it. Encoding the contract directly (`answer = subj |>
transpose(7)`) is what makes the form a composition. Changing the
subject one place changes every voice that depends on it. The
runtime never knows that this is a fugue; it sees three patterns
totalling 24 bars and dispatches their events.

The same operators apply to any culture's multi-voice form:
gamelan interlocking parts could share a kotekan motif through
`||` and shift each voice with `delay(N)`; a Hindustani melodic
phrase could be transposed across ragas through `transpose`;
West African polymetric layers could be built with separate
voices on staggered loop lengths. The composition operators are
genre-neutral; the example happens to be European tonal.
