# 2. Drums

Time budget: about thirty minutes.

The drum bed is eight voices spread across two buses (`kick_bus` for the kick alone, `drums` for the kit). You will build it in three movements: define every one-bar drum atom (twelve `let` bindings); define the groove transforms that humanise and swing each atom; declare the eight drum voices with their fade arithmetic and segment plans. By the end the piece plays a complete drum bed at twenty-two minutes of every audible bar in the 128-bar form.

## Drum atoms

A *drum atom* is a one-bar mini-notation literal naming MIDI note numbers from the General MIDI percussion map (channel 10). `36` is the kick, `38` snare, `39` clap, `42` closed hi-hat, `46` open hi-hat, `51` ride, `56` cowbell, `70` shaker, `75` claves, `91` (which the file uses for the closed hat) is "Bell Tree" in the GM standard but the engine's drum dispatch is keyed only on channel 10, not on a strict GM table, so the example author has freedom to assign 91 to a hat sample of choice.

Append the twelve atom bindings from [`microhouse_d_dorian.neu:103-113`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L103-L113):

```neume
let kick_4ofloor   = "36 36 36 36"
let hat_sparse     = "~ 91 ~ 91 ~ 91 ~ 91"
let hat_16         = "91*16"
let hat_triplet    = "~ [91 91 91] ~ ~ ~ ~ ~"
let hat_open_4     = "~ ~ ~ 92 ~ ~ ~ ~"
let clap_24        = "~ ~ 39 ~ ~ ~ 39 ~"
let shaker_offgrid = "~ 70 ~ 70 ~ 70 ~ 70 ~ 70 ~ 70 ~ 70 ~ 70"
let wood_3bar      = "~ ~ ~ ~ ~ 75 ~ ~ ~ ~ ~ ~ ~ ~ ~ ~"
let rim_phrase     = "~ ~ ~ ~ ~ ~ ~ ~ ~ ~ 37 ~ ~ ~ ~ ~"
let cowbell_ph     = "~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ 56 ~"
let ride_2bar      = "51 ~ ~ ~ ~ ~ ~ ~"
```

Each atom is exactly one bar; the mini-notation evenly divides the bar by the token count. `kick_4ofloor` is four quarter notes (`36 36 36 36`, the four-on-the-floor pulse that has been the spine of house music since Frankie Knuckles at the Warehouse in 1979). `hat_sparse` is eighth notes with rests on the downbeats (the classic offbeat-hat pattern). `hat_16` uses the `*` multiplier: `91*16` means "the note 91, sixteen times across the bar", that is, straight sixteenths. `hat_triplet` puts a three-against-four triplet in the second beat using bracket grouping `[91 91 91]`. `clap_24` is the canonical claps-on-2-and-4, with eight slots so beats 2 and 4 land on positions 2 and 6. `shaker_offgrid` is sixteen slots with the shaker on every other one, the offset hi-hat pulse rominimal records use to fill in around the kit. The longer atoms (`wood_3bar`, `rim_phrase`, `cowbell_ph`) are sparse: a single hit per bar (or every other bar) to texture the main section without thickening the floor.

Parse the file:

```text
cargo run -p neume-cli -- parse examples/work/microhouse.neu
```

The summary should report twelve more transforms (each `let` becomes a binding the schedule pass sees).

## Groove transforms

A *transform* is a function `Pattern -> Pattern`. The DSL spells transform composition with the pipe `|>`: `pattern |> transform_a |> transform_b` applies `transform_a` first then `transform_b`. The placeholder `__in__` lets you author a transform by composing other transforms: `transform sh = __in__ |> swing(7, 16)` defines `sh` as "whatever you pipe in, run swing on it with arguments 7 and 16". The composition is curried; `sh` is itself a callable, usable as `pattern |> sh` or as a step inside a larger pipe.

Append the groove transforms from [`microhouse_d_dorian.neu:87-100`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L87-L100):

```neume
transform sh = __in__ |> swing(7, 16)
transform ji = __in__ |> humanize(4, 3, 17)
transform br = __in__ |> velocity_arc(0, 16, 10, 0.82)
transform gb = __in__ |> ghost([3, 11], 28, 16, 1)
transform dr = __in__ |> vinyl_drift(2, 31)
transform el_bass    = __in__ |> push_pull([(0, -3), (1, 2), (2, -2), (3, 1)], 6)
transform ji_bass    = __in__ |> humanize(7, 5, 23)
transform v_bass     = __in__ |> velocity_arc(0, 16, 8, 0.7)
transform micropocket = __in__ |> sh |> ji |> br
transform backbeat    = __in__ |> ji |> gb
transform sub_groove  = __in__ |> el_bass |> ji_bass |> v_bass
transform dubby       = __in__ |> micropocket |> dr
transform pad_breath  = __in__ |> phrase(:breathe, 16, 0.18)
transform stab_swell  = __in__ |> phrase(:swell, 8, 0.15)
```

The transforms divide into atomic and composite. The atomic five (`sh`, `ji`, `br`, `gb`, `dr`) wrap a single library call:

- **`sh = swing(7, 16)`** shifts events on odd positions of a 16-tick grid by 7 ticks. At 122 BPM and 480 PPQ a tick is roughly $1.02\,\mathrm{ms}$, so seven ticks is a 7.2 ms shuffle: subtle enough to feel as pocket rather than to read as shuffle. The transform implementation is at [`crates/neume-pattern-transform/src/swing.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-pattern-transform/src/swing.rs).
- **`ji = humanize(4, 3, 17)`** applies uniform timing noise (up to four ticks) and uniform velocity noise (up to three units), seeded with 17 so the output is identical run-to-run. The seed-as-third-argument is the human-listenable invariant: the same composition on the same hardware produces the same noise pattern every time, which means the mix is repeatable. Source at [`humanize.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-pattern-transform/src/humanize.rs).
- **`br = velocity_arc(0, 16, 10, 0.82)`** is a crescendo-decrescendo across bars 0 to 16, peaking at bar 10, with the minimum at 82 percent of the peak velocity. This is the *bar-resolution* dynamics shape that gives a 16-bar phrase its arc. Source at [`fade.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-pattern-transform/src/fade.rs).
- **`gb = ghost([3, 11], 28, 16, 1)`** inserts ghost notes at positions 3 and 11 of each 16-cell bar, at velocity 28 (about 22 percent of full), inheriting the modal pitch of each bar. Source at [`ghost.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-pattern-transform/src/ghost.rs).
- **`dr = vinyl_drift(2, 31)`** simulates the gradual pitch / timing drift of a needle on a vinyl record (the "tape wobble" that house engineers reach for to remove the digital cleanness). Two-unit amplitude, seed 31.

The composite four chain the atomic transforms. `micropocket = sh |> ji |> br` is the rominimal default: subtle swing, a bit of humanise, a bar-arc dynamic. `backbeat = ji |> gb` is the snare / clap treatment: humanise plus ghost. `sub_groove = el_bass |> ji_bass |> v_bass` is the bass treatment (push-pull, dedicated humanise, dedicated arc). `dubby = micropocket |> dr` is `micropocket` with vinyl wobble layered on, for the percussion that joins the main section.

The two `phrase` transforms (`pad_breath` and `stab_swell`) are pure velocity contours: a sine breath ($\mathrm{Breathe}$ shape) over 16 bars at depth 0.18 for the pad, a slow-rise / fast-tail swell ($\mathrm{Swell}$ shape) over 8 bars at depth 0.15 for the stab. The implementations in [`phrase.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-pattern-transform/src/phrase.rs) compute a per-event velocity multiplier $1 + \mathrm{strength} \cdot (f(\mathrm{progress}) - 0.5)$, so the depth scales how much the velocity moves around its nominal value.

Parse again. The summary now reports fifteen transforms (eleven new groove transforms plus the four placeholders from chapter 1 which were zero).

## Voices

A voice is a `voice NAME on BUS = EXPR` statement. The expression is a `Pattern<MidiEvent>` over time, built from atoms via the three combinators:

| Combinator | Meaning |
| --- | --- |
| `>>` | Sequential composition. `a >> b` plays `a` then `b`. |
| `\|\|` | Parallel composition. `a \|\| b` plays `a` and `b` simultaneously. |
| `\|>` | Transform application. `p \|> transform` is `transform(p)`. |

Library function calls in the expression are also transform applications: `pattern |> repeat(N)`, `pattern |> fade_in(start_bar, end_bar, min_vel)`, and so on. The two structural helpers are `rest(N)` (silence for N bars; lives at [`crates/neume-dsl/src/schedule.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/schedule.rs) as part of the schedule pass) and `strip(start_bar, end_bar)` (remove events in `[start_bar, end_bar)`, source at [`strip.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-pattern-transform/src/strip.rs)).

Transform bar coordinates are local to the pattern immediately left of `|>`.
Sequential composition shifts the already-transformed segment afterwards.
Thus the final 24-bar segment uses `fade_out(20, 24, 0)` for global bars
124-128, and a segment beginning at global bar 104 uses `fade_out(16, 20, 0)`
for global bars 120-124. This makes each segment independently reusable.

### Kick

The kick spans the entire 128 bars with two breakdowns:

```neume
voice kick on kick_bus = ((kick_4ofloor |> repeat(48) |> fade_in(0, 24, 36)) >> rest(8) >> (kick_4ofloor |> repeat(40)) >> rest(8) >> (kick_4ofloor |> repeat(24) |> fade_out(20, 24, 0)))
```

Segment arithmetic: $48 + 8 + 40 + 8 + 24 = 128$. The first 48 bars rise from a starting velocity of 36 (about 28 percent of full) to full by bar 24; bars 48-55 rest (`break_1`); 56-95 are full; 96-103 rest (`break_2`); 104-127 close out with a four-bar fade to zero. The reason for the velocity ramp on the first segment is mix discipline: the kick should not slam in at full weight while the bass is still establishing itself at bar 8 and the stab at bar 24. By the time the stab enters the kick has reached full level; by the time the breakdown lifts at bar 48 the kick is at full power so the dropout reads cleanly.

### Closed hat

```neume
voice hat_closed on drums = ((hat_sparse |> repeat(4) |> fade_in(0, 4, 40)) >> ((hat_16 || hat_triplet) |> repeat(124) |> micropocket |> fade_in(0, 20, 32) |> fade_out(120, 124, 0)))
```

Two segments: $4 + 124 = 128$. The first four bars play `hat_sparse` (offbeat eighths). Then for the remaining 124 bars the hat plays the stack `hat_16 || hat_triplet`, which is sixteenths plus the second-beat triplet on top of them. The whole tail is run through `micropocket` (swing + humanise + arc) and fades in over bars 4-24 to match the kick's ramp.

### Shaker

```neume
voice shaker on drums = ((shaker_offgrid |> repeat(48) |> micropocket |> fade_in(0, 4, 0)) >> rest(8) >> (shaker_offgrid |> repeat(40) |> micropocket) >> rest(8) >> (shaker_offgrid |> repeat(24) |> micropocket |> fade_out(16, 20, 0)))
```

Five segments: $48 + 8 + 40 + 8 + 24 = 128$. The shaker rests during both breakdowns (alongside the kick).

### Open hat, rim, clap

These three join the kit at different points in the form:

```neume
voice hat_open on drums = (rest(16) >> (hat_open_4 |> repeat(32) |> humanize(6, 5, 41)) >> rest(8) >> (hat_open_4 |> repeat(40) |> humanize(6, 5, 41)) >> rest(8) >> (hat_open_4 |> repeat(24) |> humanize(6, 5, 41) |> fade_out(16, 20, 0)))

voice perc_rim on drums = (rest(16) >> (rim_phrase |> repeat(32) |> humanize(6, 6, 67)) >> rest(8) >> (rim_phrase |> repeat(40) |> humanize(6, 6, 67)) >> rest(8) >> (rim_phrase |> repeat(24) |> humanize(6, 6, 67)))

voice clap on drums = (rest(40) >> (clap_24 |> repeat(8) |> backbeat |> fade_in(0, 2, 0)) >> rest(8) >> (clap_24 |> repeat(40) |> backbeat) >> rest(8) >> (clap_24 |> repeat(24) |> backbeat |> fade_out(16, 20, 0)))
```

The open hat and rim both enter at bar 16 (`perc_in` section) and persist through the breakdowns visually but with their own fade-out tail. The clap enters at bar 40 (`clap_in`) and rests during break_1 and break_2.

### Wood, cowbell, ride

These three enter late: the wood-block dub accent at bar 56 (start of `main`), the cowbell and ride at bar 64 (mid-main):

```neume
voice perc_wood_dub on drums = (rest(56) >> (wood_3bar |> repeat(40) |> dubby) >> rest(8) >> (wood_3bar |> repeat(24) |> dubby |> fade_out(16, 20, 0)))

voice cowbell on drums = (rest(64) >> (cowbell_ph |> repeat(32)) >> rest(8) >> (cowbell_ph |> repeat(24)))

voice ride on drums = (rest(64) >> (ride_2bar |> repeat(32) |> velocity_arc(0, 32, 16, 0.82)) >> rest(8) >> (ride_2bar |> repeat(24) |> velocity_arc(0, 24, 12, 0.78) |> fade_out(16, 20, 0)))
```

`dubby` (the `micropocket |> vinyl_drift` composite) wraps the wood block specifically because the wood block hit is the most exposed late-arrival and its onset reading benefits from the drift. The ride gets its own `velocity_arc` per segment so it crescendos through the second half of `main` and again through `rebuild`.

Parse the file:

```text
cargo run -p neume-cli -- parse examples/work/microhouse.neu
```

The summary reports eight voices and the drum bed is complete. You can audition just the drums via:

```text
cargo run -p neume-cli -- play examples/work/microhouse.neu --audio-profile /path/to/studio.toml
```

There is no harmony yet, no bass, just the eight-voice kit moving through the form. You should hear the four-on-the-floor pulse, the closed-hat sixteenths with the second-beat triplet, claps on the backbeat from bar 40 on, and the two breakdowns at bars 48-55 and 96-103.

## What you have so far

Twelve drum atoms, fourteen groove transforms, eight drum voices. The piece's percussion is complete; the four lower segments (sub, pad, air, stab) and the mix are still empty.

## See also

- [Reference: mini-notation](../../reference/mini-notation.md)
- [Reference: composition operators](../../reference/composition-operators.md)
- [Reference: transforms](../../reference/transforms.md)
- [Previous: foundations](./01-foundations.md)
- [Next: sub bass](./03-sub-bass.md)
