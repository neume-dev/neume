# Mini-notation

A *mini-notation string* is a double-quoted string where Neume expects
a `Pattern<MidiEvent>`. In `"bd ~ bd ~"`, the drum named `bd` has
two onsets and the tildes give it space. The parser turns the string
into timed events. [Mini-notation parser](https://github.com/neume-dev/neume/blob/main/crates/neume-dsl/src/mini.rs)

The surface borrows from Tidal Cycles [@mclean2010tidal] and Strudel [@roos2023strudel]. The neume implementation supports the subset shared between the two systems.

## Surface

| Form | Meaning |
| --- | --- |
| `bd`, `cp`, `sn`, ... | Drum sample name. Resolved through the drum-alias table (below). |
| `60`, `38`, `91`, ... | MIDI note number directly. |
| `c4`, `Bb-1`, `g#3`, `db5` | Pitched note. Case-insensitive letter, optional accidental (`#`, `s`, `b`), required octave (positive or negative). |
| `^1`, `^2`, `^8`, ... | Degree in the active `@scale`, relative to `@root`; degrees continue across periods. |
| `~` | Rest. Consumes a slot, emits no event. |
| `a b c` | Sequence: each top-level token gets `1/N` of the bar (`N` = top-level token count). |
| `[a b c]` | Subdivision: equally splits the parent's slot among the bracket contents. |
| `a*N` | Repeat: token plays `N` times within the parent slot. |
| `a/N` | Slowdown: token consumes `N` parent slots. |

The whole `"..."` string is one bar at the program's `@meter`. With four top-level tokens the bar splits into four quarter notes; with eight, eight; with sixteen, sixteenths. Brackets nest the subdivision further. Put multiple bar strings in a visible `pattern` block rather than concatenating them:

```neume
voice phrase with synth :pluck = pattern [
  "^1 ^2 ^3 ^5"
  "^5 ^4 ^2 ^1"
]
```

## Examples

```text
"bd ~ bd ~"             -- four-on-the-floor with rests on 2 and 4 (two kicks per bar)
"bd bd bd bd"           -- four-on-the-floor with kicks on every quarter
"hh*8"                  -- eight hi-hats per bar (eighth notes)
"hh*16"                 -- sixteen (sixteenths)
"~ [bd bd] ~ ~"         -- four-slot bar, slot 2 is two kicks (a flam)
"c4 e4 g4 c5"           -- C major arpeggio (quarter notes)
"a4*3 ~ b4"             -- three A's then a rest then a B, with the A's squeezed into one slot
"~ ~ ~ ~ ~ ~ ~ ~ ~ ~ 37 ~ ~ ~ ~ ~"  -- sixteen-slot bar, single rim hit at slot 11
```

## Drum alias table

The full table from `mini.rs`:

| Alias | MIDI pitch | Drum |
| --- | --- | --- |
| `bd`, `kick` | 36 | Bass drum |
| `sd`, `sn`, `snare` | 38 | Snare |
| `rim`, `sidestick` | 37 | Rim shot / sidestick |
| `cp`, `clap` | 39 | Clap |
| `lt`, `tom` | 41 | Low tom |
| `hh`, `hat` | 42 | Closed hi-hat |
| `ph`, `pedal` | 44 | Pedal hat |
| `mt` | 47 | Mid tom |
| `oh`, `ohh` | 46 | Open hat |
| `ht` | 50 | High tom |
| `cr`, `cymbal`, `crash` | 49 | Crash |
| `rd`, `ride` | 51 | Ride |
| `ch`, `china` | 52 | China cymbal |
| `tb`, `tambourine` | 54 | Tambourine |
| `sh`, `shaker`, `sk` | 70 | Shaker |
| `cb`, `cowbell` | 56 | Cowbell |

These aliases resolve for a `percussion` or inline `kit` target, where the
synth engine routes to the drum dispatch in
[`crates/neume-synth/src/drums.rs`](https://github.com/neume-dev/neume/blob/main/crates/neume-synth/src/drums.rs).
On pitched instruments the same names parse as identifiers, not drum aliases.

## Active-frame degrees

With `@scale :rast`, `^1` means Rast's tonic, `^3` means its third registered
degree, and `^8` means the tonic in the next period. The same mini pattern
means different pitch material under a different active frame:

```neume
@root 'C'
@scale :rast
@tuning :maqam_24edo

voice answer with synth :pluck = "^1 ^2 ^3 ^4 ^5 ^4 ^3 ^1"
```

Degree notation is semantic: it selects a frame coordinate before tuning
realization. It is not shorthand for twelve-tone semitone arithmetic.
Numeric MIDI notes and scientific pitch atoms remain available when absolute
coordinates are the point of the example.

## Pitched notes

```text
c4    -- middle C (MIDI 60)
c#4   -- C sharp 4 (MIDI 61); `cs4` is the same
db4   -- D flat 4 (MIDI 61)
c-1   -- MIDI 0
g9    -- MIDI 127 (high G)
```

The implementation at `mini.rs:resolve_token` parses head letter, optional accidental (`#`, `s`, `b`), and signed octave. The pitch is computed as $12 \times (\mathrm{octave} + 1) + \mathrm{letter\_offset} + \mathrm{accidental\_offset}$. Out-of-range pitches (negative, or above 127) are rejected.

## Subdivision rules

The bar is divided evenly among top-level tokens:

| Bar | Tokens | Each slot |
| --- | --- | --- |
| 1 | 4 | quarter (480 ticks at PPQ 480) |
| 1 | 8 | eighth (240 ticks) |
| 1 | 16 | sixteenth (120 ticks) |

A bracket subgroup `[a b]` further splits its parent slot. `"~ [a b] ~ ~"` is four slots of one bar; slot 2 splits into two equal sixteenths.

A multiplier `a*N` is "this single token, played N times in the parent slot": `"a*3"` in a four-slot bar is three A's in the slot's duration (the slot becomes a triplet). A slowdown `a/N` is "this single token, sustained for N parent slots": `"a/2"` consumes two slots, so the bar effectively has $\mathrm{tokens} - 1$ events.

## Pattern model

A parsed mini-string is a `Pattern<MidiEvent>` (a list of `MidiEvent`s, each with start tick, duration, pitch, velocity, channel). The structure is *eager*: the bar is materialised into a flat event list at parse time. This is not Tidal's lazy `Pattern a = Arc -> [Event a]` semantics; the trade-off is simpler debugging and direct schedule-pass consumption at the cost of laziness.

## See also

- [Reference: composition operators](./composition-operators.md) for `>>`, `||`, `|>`.
- [Reference: transform catalogue](./transforms.md) for transforms applied to mini-notation patterns.
- [Tutorial: your first track](../tutorials/02-first-track.md) for a worked example.
- Implementation: [`crates/neume-dsl/src/mini.rs`](https://github.com/neume-dev/neume/blob/main/crates/neume-dsl/src/mini.rs).
