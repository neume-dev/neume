# Mini-notation

A compact pattern language inspired by TidalCycles. Source:
`crates/neume-dsl/src/mini.rs`.

A mini-notation string parses to a tree of `MiniNode`s and then,
via `parse_mini`, to a `neume_core::Pattern` whose events tile the
declared `duration_bars` evenly.

## Tokens

| Token | Meaning |
|---|---|
| `note` | A single note, either a pitch atom (`c4`, `a#3`, `db5`) or a bare integer interpreted as a MIDI note number (`60`). |
| `drum` | A short drum keyword (`bd`, `sd`, `hh`, `cp`, `oh`, `cb`, `ride`, `crash`, `tom`, etc.) resolves to the General MIDI drum key. |
| `~` | A rest (one slot of silence). |
| `[a b c]` | A group: divide the parent slot into `len(children)` equal sub-slots. |
| `a*N` | Repeat `a` `N` times within one slot. |
| `a/N` | Slow: stretch `a` across `N` parent slots (currently equivalent to plain `a`; multi-slot stretching is a partial spec). |

Whitespace (` `, `\t`, `\n`, `\r`) is the only token separator at
the top level.

## Pitch atoms

`crates/neume-dsl/src/mini.rs::resolve_token`:

- `letter (#|s|b)? octave` returns the MIDI note number.
  Examples: `c4 = 60`, `a#3 = 58`, `db5 = 73`, `eb-1 = -3` (clamped
  on Event creation).
- A bare integer in `0..=127` resolves to that MIDI number.
- Drum keywords (`bd`, `sd`, `hh`, `cp`, `oh`, `cb`, `ride`,
  `crash`, `tom`, `clap`, `kick`, `snare`, `hat`) resolve via the
  GM drum key map.

Unknown tokens emit no event (silently dropped).

## Span and subdivision

Top-level: the parsed `MiniNode::Group` distributes its children
evenly across `duration_bars * 4 * ppq` ticks. With the schedule's
default `@bars 1`, `@ppq 480`:

| Source | Tokens | Per-token span |
|---|---|---|
| `"bd"` | 1 | 1 bar |
| `"bd ~ bd ~"` | 4 | 1 quarter note each |
| `"bd*8"` | 1 slot, 8 repeats | each = 1 eighth note |
| `"bd ~ [bd cp] ~"` | 4 slots; one is a 2-token group | first three are quarters; the group is 2 eighths |

With `@bars 4`:

| Source | Tokens | Per-token span |
|---|---|---|
| 16-token line | 16 | 1 quarter note each (4 quarters * 4 bars) |
| 32-token line | 32 | 1 eighth note each |

## Event durations

Each non-rest token emits a single `Event` whose `duration_ticks`
equals its slot span. A quarter-note slot containing `c4` produces
a 480-tick event; a slot containing `[c4 d4]` produces two
240-tick events. The synth or downstream renderer is responsible
for envelope-driven release, so consecutive notes do not need to
overlap.

## Examples

```text
"bd ~ bd ~"             4 quarters: kick on beats 1 and 3
"hh*8"                  8 eighth-note hi-hats in one bar
"60 62 64 65"           C-D-E-F as quarters
"a4 [c5 b4] c5 d5"      A4 q, then C5-B4 eighths, then C5 q, then D5 q
"bd ~ [bd cp] ~"        Kick, rest, kick+clap as an eighth pair, rest
"60*16"                 16 sixteenth-note C4s
```

## Top-level `MiniOptions`

Set by `schedule()` from the DSL directives:

```rust
MiniOptions {
    duration_bars: bars_per_voice.max(1),  // @bars (default 1)
    ppq,                                   // @ppq (default 480)
    velocity: 100,                         // hardcoded constant
    channel: channel_for_bus(bus),         // 9 for drum-like buses, 0 otherwise
    name: voice_name,
}
```

The `parse_mini(source, &opts)` entry point is also reachable from
the DSL via `mini("...")`, which yields the same Pattern + span
pair an inline `"..."` literal would.

## Notes on what is not (yet) here

- `/N` slow currently does not stretch beyond a single parent slot;
  the `MiniNode::Slow` arm is a placeholder for the multi-slot
  behaviour. Use `>>` and `delay(N)` instead.
- No `|` bar separator: a 4-bar pattern is one whitespace-separated
  token list. Use `>>` to glue bars at the expression level.
- Polyphonic chords inside a single slot are not yet expressible
  in mini-notation. Use `||` at the expression level
  (`"60" || "64" || "67"`).
- No micro-timing annotations. Per-event timing perturbation is the
  job of a lens (`humanize`, `swing`); these are not yet registered
  with the DSL evaluator.

See [Implementation status](../explanation/implementation-status.md#dsl-surface)
for the full matrix.
