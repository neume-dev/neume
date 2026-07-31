# 3. Sub bass

Time budget: about fifteen minutes.

The sub is the cheapest part of the track to write and the easiest to mess up. A tiny D-centred figure rolls for 120 bars; the whole job is making it feel alive without pulling out the floor.

## The design choice: park on D

Most house and techno tracks let the bass move with the chords. Microhouse, and rominimal especially, does the opposite: the bass holds the tonic, and the chord layer comments on it from above. The source file's comment block at [lines 116-119](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L116-L119) calls this the *Romanian-school root anchor* and gives the reason in one line: with the bass parked on D, the chord progression can cycle through Dm, C, G, Dm in the pad and stab voices above without ever pulling the harmonic floor out from under the breakdowns.

You will hear the choice clearly in the first breakdown. At bar 48 the kick, clap, and upper percussion drop out, but the syncopated sub keeps rolling on D under the pad and air drone. That continuity matters here: the breakdown removes the transient shell without stopping the low-frequency clock. When the kick punches back in at bar 56, it locks onto a bass pulse that never went away, giving the return the satisfying inevitability that the rominimal aesthetic is built around.

The MIDI note doing this work is `38`. On the deep_bass preset (declared in chapter 1) note 38 is D2 (73.4 Hz) with a sine sub one octave below tracking it, putting the actual fundamental near D1 (36.7 Hz). That second octave is what your body feels on a properly tuned system; the listener mostly hears it as "the kick is heavier" without consciously parsing it as a separate note.

## Four atoms, two phrases, one cycle

The bass is built from four one-bar patterns. Three of them are pure D root; one drops a fifth (A1, MIDI 33) on the last slot, and one drops a minor third (F2, MIDI 41) on the last slot. The variety is tiny: in a 16-slot bar, the differences are confined to one or two positions out of sixteen.

Append the four atoms, two four-bar phrases, and their eight-bar cycle from [`microhouse_d_dorian.neu:120-128`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L120-L128):

```neume
let sub_a    = "~ 38 38 ~ 38 ~ 38 38 ~ 38 ~ 38 38 ~ 38 ~"
let sub_b    = "~ 38 38 ~ 38 ~ 38 38 ~ 38 ~ 38 38 ~ 38 41"
let sub_c    = "~ 38 38 ~ 41 ~ 38 38 ~ 38 ~ 38 38 ~ 38 ~"
let sub_d    = "~ 38 38 ~ 38 ~ 38 38 ~ 33 ~ 38 38 ~ 38 ~"
let sub_phr  = sub_a >> sub_a >> sub_a >> sub_b
let sub_phr2 = sub_a >> sub_c >> sub_a >> sub_d
let sub_cycle = sub_phr >> sub_phr2
```

The rhythmic shape inside one bar is the rominimal sub pattern: rest on beat 1 (the downbeat where the kick lives, so the sub gets out of the way of the transient), then a syncopated push of D notes that lock to the kick's offbeats. `sub_a` is "pure D". `sub_b` swaps the last slot for F (the minor third), `sub_c` substitutes F at slot 4, `sub_d` drops A1 (a fifth below) at slot 9. Each of these is a *colour tone*, a single momentary departure from the root that you barely register on first listen and that is doing all the lifting on the twentieth.

Each named phrase is four bars: `sub_phr` is three bars of pure D then one bar with the F drop at the end; `sub_phr2` places the alternate colours differently. `sub_cycle` composes those phrases into the eight-bar unit the arrangement repeats. The pattern of "three of one thing, one of another" is the same long-cycle repetition logic the GTTM time-span tree formalises [@lerdahl1983generative]: a 4-bar group with an asymmetric subdivision (3 + 1) lives one level up from the bar grid and one level down from the eight-bar cycle.

## The sub voice

Now the voice declaration. It has an eight-bar intro rest followed by fifteen repetitions of the eight-bar cycle:

```neume
voice sub on sub = (rest(8) >> ((sub_cycle |> repeat(15)) |> sub_groove |> fade_in(0, 2, 0) |> fade_out(112, 120, 0)))
```

The arithmetic is $8 + 15 \times 8 = 128$:

- `rest(8)`: bars 0-7 (intro), the sub is silent while the kick and shaker carry the intro.
- The 120-bar active segment spans bars 8-127. It crosses `break_1` and `break_2` without a rest, so the tonic and syncopation remain audible when the kick drops.
- `fade_in(0, 2, 0)` acts in the active segment's local coordinates. Local bars 0-2 are global bars 8-10.
- `fade_out(112, 120, 0)` is likewise local: those are global bars 120-128, the complete outro.

This local-coordinate point is load-bearing. A transform is applied before `rest(8) >> ...` shifts the resulting pattern onto the arrangement timeline. Writing `fade_in(8, 10, 0)` inside the active segment would leave its first eight local bars at full velocity; the preceding `rest(8)` does not make the transform interpret its arguments globally.

The whole bass line above runs through `sub_groove` (defined in chapter 2):

```text
sub_groove = el_bass |> ji_bass |> v_bass
```

In production terms:

- `el_bass = push_pull([(0, -3), (1, 2), (2, -2), (3, 1)], 6)` is the *push-pull* feel that dub-influenced producers reach for to make the bass swing differently from the kit. At each beat in a four-beat bar, events are shifted by the listed offsets (in ticks divided by some scaling factor): beat 1 pushes back by 3, beat 2 forward by 2, beat 3 back by 2, beat 4 forward by 1. The pattern is asymmetric on purpose; perfectly even bass timing reads as machine, and a push-pull this small reads as a player who is *behind the kick and ahead of the snare*.
- `ji_bass = humanize(7, 5, 23)` gives the bass its own seeded timing wobble (up to 7 ticks) and velocity wobble (up to 5 units). The seed 23 is different from the drums' seed 17, so the bass and the drums humanise independently.
- `v_bass = velocity_arc(0, 16, 8, 0.7)` shapes the first 16 bars of the bass's active segment, peaking eight bars after entry with a floor at 70 percent. It gives the arrival one long establishment arc; the later cycles retain the timing and humanisation without repeating that large dynamic gesture.

Parse the file:

```text
cargo run -p neume-cli -- parse examples/work/microhouse.neu
```

And listen:

```text
cargo run -p neume-cli -- play examples/work/microhouse.neu --audio-profile /path/to/studio.toml
```

The drums and sub now play together. You should hear the bass enter at bar 8 with a two-bar swell, keep rolling while the kick and upper percussion disappear at bars 48 and 96, and fade across the complete outro at bars 120-127.

### A note for musicologists

The push-pull transform is the transform-categorical witness of the *micro-timing displacement* that musicology has tried to formalise as *expressive timing* or *participatory discrepancy* (Charles Keil's term). Lewin's Generalised Interval System [@lewin1987gmit] would model push-pull as a group action of $(\mathbb{Z}, +)$ on the time axis of the pattern; the transform implementation at [`crates/neume-pattern-transform/src/timing.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-pattern-transform/src/timing.rs) is exactly that action restricted to a finite four-beat orbit. The implementation is in tens of lines of code; the resulting feel is the difference between a record that "sits" and one that "drags".

## What you have so far

The drums and the sub bass are in place. The lower half of the track is done. The next three chapters write the upper half: pad, air drone, stab.

## See also

- [Reference: transforms](../../reference/transforms.md)
- [Reference: composition operators](../../reference/composition-operators.md)
- [Previous: drums](./02-drums.md)
- [Next: harmony](./04-harmony.md)
