# Apply lenses to a pattern

`neume_lens` ships timing, velocity, and ornament lenses that consume a `Pattern` and return a new `Pattern`. They compose by function composition.

## Lens index

| Function | Signature |
|---|---|
| `swing` | `(p, swing_ticks, grid) -> Pattern` |
| `humanize` | `(p, timing_ticks, velocity, seed) -> Pattern` |
| `apply_groove` | `(p, timing_offsets, velocity_offsets, grid) -> Result<Pattern, GrooveError>` |
| `apply_groove_template` | `(p, template, grid) -> Result<Pattern, GrooveError>` |
| `apply_accent_pattern` | `(p, accents, grid, strength) -> Pattern` |
| `ghost` | `(p, positions, velocity, grid, duration_ticks) -> Pattern` |
| `chromatic_approach` | `(p, target_position, approach_offset_ticks, velocity, duration_ticks, every_n_bars) -> Pattern` |
| `add_grace_notes` | `(p, probability, interval, pre_ticks, velocity_drop, direction) -> Pattern` |
| `fade_in` / `fade_out` | `(p, start_bar, end_bar, min_velocity) -> Pattern` |
| `velocity_arc` | `(p, start_bar, end_bar, peak_bar, min_scale) -> Pattern` |
| `apply_phrase_contour` | `(p, phrase_bars, contour, strength) -> Pattern` |
| `apply_vinyl_drift` | `(p, jitter, seed) -> Pattern` |
| `push_pull_beats` | `(p, beat_offsets, grid) -> Pattern` |
| `uniform_noise` | `(p, target, amplitude, seed) -> Pattern` |
| `strip` | `(p, start_bar, end_bar) -> Pattern` |

## Swing then humanize

```rust
use neume_core::ticks::SIXTEENTH;
use neume_lens::{humanize, swing};

let swung   = swing(&pattern, SIXTEENTH / 3, SIXTEENTH);
let final_p = humanize(&swung, 4, 3, Some(0xC0FFEE));
```

`swing` pushes every off-grid sixteenth back by a third of a sixteenth (a common shuffle feel). `humanize` then adds at most 4 ticks of timing jitter and at most 3 velocity units, deterministically under the seed.

## Groove templates from `neume_genres`

```rust
use neume_core::ticks::SIXTEENTH;
use neume_genres::groove_template;
use neume_lens::apply_groove_template;

let tpl = groove_template("deep_tech").expect("registered");
let out = apply_groove_template(&pattern, tpl, SIXTEENTH)?;
```

`neume_genres::GROOVE_TEMPLATES` ships `ambient`, `deep_tech`, and `romanian`.

## Composition order matters

`humanize` after `swing` lets the jitter ride on top of the swing offsets. Reversing the order makes `swing` quantize away the jitter on every off-grid event. Pick the order that matches the musical intent.

## From the DSL

The same lenses (and the five core ones added by the schedule:
`transpose`, `octave`, `delay`, `repeat`, `channel`) are callable
from a `.neu` file via the `|>` operator:

```text
@bpm 120

bus drums : synth

voice kick on drums = "bd ~ bd ~" |> humanize(4, 3)
voice hat  on drums = "hh*8" |> swing(20) |> accent([5, -3, 2, -3])
voice fill on drums = "sd ~ sd cp" |> ghost([2, 4], 30) |> fade_in(0, 4, 20)
```

The currently registered DSL-callable lenses are:
`transpose`, `octave`, `delay`, `repeat`, `channel`, `humanize`,
`swing`, `fade_in`, `fade_out`, `strip`, `vinyl_drift`, `accent`,
`ghost`. Arguments are constant-folded so
`transpose(5 + 2)` and `octave(-2)` work as expected. See
[Composition operators](../reference/composition-operators.md#built-in-lenses)
for the full table; the lenses whose argument types are still
richer than scalars / lists of scalars
(`grace`, `approach`, `phrase`, `noise`, `push_pull`,
`velocity_arc`) remain Rust-only for now.
