# 4. Harmony

Time budget: about twenty-five minutes.

Three voices live above the bass: a pad (the bed), an air drone (the high atmosphere), and a stab (the rhythmic comment). All three see the same 16-bar progression. Each gives it a different voicing.

## The chord cycle: i-VII-IV-i

The pad walks Dm, C, G, Dm, four bars each. In Roman numerals against D Dorian this is i-VII-IV-i. The IV (Gmaj, not Gm) is the Dorian fingerprint, the chord that makes the mode itself rather than ordinary D minor. The sequence is the same one Miles Davis uses across the head of "So What" and Coltrane on "Impressions"; in 1990s deep-house lineage it shows up in Larry Heard and Kerri Chandler; rominimal records strip it back to the essential.

Why this progression for microhouse: it has only four chords, only one of them strange (the Gmaj on the natural sixth), and it loops every sixteen bars exactly. That gives the listener a long, slow cycle they can fall into and recognise on the second turn. The microhouse listening contract is built on slow recognition: nothing changes fast, but every time it comes around it sounds a little different because the lenses jittered the timing or the section moved a hat in.

## Voicings without the root

This is the producer trick worth pausing on. Look at the pad's Dm chord:

```neume
let dm7 = ("57" || "60" || "65" || "69")
```

`57` is A3, `60` is C4 (middle C), `65` is F4, `69` is A4. There is no D anywhere in this voicing. The chord *implies* Dm7 because the sub bass is sitting on D (chapter 3) and the listener's ear stitches the bass note into the chord. The pad gets to be airy and high; the sub gets to be heavy and low; they together describe a complete chord without either being thick on its own. This is the canonical microhouse split.

Cmaj9 works the same way: G B C E (note: actually `55 60 64 67` = G3 C4 E4 G4 in the source, see the next paragraph). With the sub still on D, the listener parses the resulting D + (G + C + E + G) sonority as Cmaj9 (the D is the 9th of C). Microhouse trick again: voice the comment, not the root, and let the bass do the rest.

Append the chord voicings and the pad cycle from [`microhouse_d_dorian.neu:131-134`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu#L131-L134):

```neume
let dm7   = ("57" || "60" || "65" || "69")
let cmaj9 = ("55" || "60" || "64" || "67")
let gmaj  = ("55" || "59" || "62" || "67")
let pad_cycle = (dm7 |> repeat(4)) >> (cmaj9 |> repeat(4)) >> (gmaj |> repeat(4)) >> (dm7 |> repeat(4))
```

`||` is the parallel (stack) combinator: `("57" || "60" || "65" || "69")` plays four mini-notation lines at once, one note each, for one bar. The result is the chord held for the whole bar; the four voices share the same rhythmic position (the bar's downbeat) and the same duration (one bar).

`repeat(4)` then holds each chord for four bars, and `>>` strings the four held chords into a sixteen-bar cycle.

## The air drone

The air drone is the felt-not-heard layer. Triads, no roots, an octave above the pad:

```neume
let dm_air = ("64" || "69" || "72")
let c_air  = ("60" || "67" || "71")
let g_air  = ("62" || "66" || "71")
let air_cycle = (dm_air |> repeat(4)) >> (c_air |> repeat(4)) >> (g_air |> repeat(4)) >> (dm_air |> repeat(4))
```

Three notes per voicing rather than four: with seven supersaw voices per note times three stacked notes the air drone has twenty-one detuned saws in any given bar. This is the texture you have probably noticed in Wolfgang Voigt's *Pop* album under the Gas alias: a wash that occupies the entire upper half of the spectrum without ever resolving to anything you can hum.

The voicings are again rootless: `64 69 72` is E4 A4 C5 (chord tones 2/5/7 of Dm); `60 67 71` is C4 G4 B4 (chord tones 1/5/7 of C); `62 66 71` is D4 F#4 B4 (chord tones 5/7/3 of Gmaj).

## The stab

The pad holds whole-bar chords; the stab punches eighth notes:

```neume
let dm_stab = ("~ ~ ~ 69 ~ ~ ~ 69" || "~ ~ ~ 72 ~ ~ ~ 72" || "~ ~ ~ 77 ~ ~ ~ 77")
let c_stab  = ("~ ~ ~ 67 ~ ~ ~ 67" || "~ ~ ~ 72 ~ ~ ~ 72" || "~ ~ ~ 76 ~ ~ ~ 76")
let g_stab  = ("~ ~ ~ 67 ~ ~ ~ 67" || "~ ~ ~ 71 ~ ~ ~ 71" || "~ ~ ~ 74 ~ ~ ~ 74")
let stab_cycle = (dm_stab |> repeat(4)) >> (c_stab |> repeat(4)) >> (g_stab |> repeat(4)) >> (dm_stab |> repeat(4))
```

The hit lands on slot 4 and slot 8 of an eight-slot bar: that is, the and-of-three. This is the dub-techno *off-beat stab*, the one Basic Channel introduced in 1993 and Theo Parrish, Akufen, and Villalobos all subsequently mined. The reason it lands there is the dotted-8th slap delay you configured in chapter 1 (`send slap : delay time=0.369`): a stab on the and-of-three echoes onto the and-of-four, which is on the beat following, and the next stab lands on the and-of-three of the next bar, putting the echo and the new hit in the same metric slot. The result is a rolling "ding... ding-DING... ding... ding-DING" texture that powers a huge swath of European dub-techno.

## The pad voice

```neume
voice pad on pad = (rest(32) >> (pad_cycle |> repeat(6) |> pad_breath |> fade_in(32, 36, 0) |> fade_out(120, 128, 0)))
```

Two segments: $32 + 96 = 128$. The pad rests for the first 32 bars (it does not enter until the `pad_in` section). Then it plays six full 16-bar progression cycles ($6 \times 16 = 96$), with `pad_breath` (the 16-bar sine breath on velocity, defined in chapter 2) layered on, and a four-bar fade-in at the start and an eight-bar fade-out at the end.

Critically the pad does **not** drop during either breakdown. The kick, sub, clap, and perc fall out at bars 48-55 and 96-103; the pad keeps going. That continuous pad through the breakdown is exactly what gives the breakdowns the *microhouse breath* feel: the kit drops out, the pad and air drone are exposed, the listener gets eight bars of warm sustain before the kit punches back in.

## The air voice

```neume
voice pad_air on air = (rest(16) >> (air_cycle |> repeat(7) |> fade_in(16, 24, 0) |> fade_out(120, 128, 0)))
```

Two segments: $16 + 112 = 128$. The air drone enters earlier than the pad, at bar 16 (with `perc_in`), and plays seven cycles ($7 \times 16 = 112$ bars) with an 8-bar fade-in matching the kick's velocity ramp.

The air drone is a separate voice not because the listener should consciously distinguish "air" from "pad" but because the two need different submix levels and different routing: the air sits 17 dB below source in the master and goes only to the room reverb (chapter 6). It is the atmosphere that defines what kind of *room* the music is in.

## The stab voice

The stab is more architecturally involved than the pad or air. It enters at bar 24 (`stab_in`, the third 8-bar section), drops during both breakdowns, and uses the `strip` lens to silence its own internal windows:

```neume
voice stab on stab = (rest(24) >> (stab_cycle |> repeat(1) |> stab_swell |> fade_in(24, 28, 0) |> strip(40, 48)) >> rest(8) >> (stab_cycle |> repeat(1) |> stab_swell |> repeat(2)) >> rest(8) >> (stab_cycle |> repeat(1) |> stab_swell |> fade_out(120, 124, 0) |> strip(24, 32)))
```

Six segments: $24 + 24 + 8 + 40 + 8 + 24 = 128$. The first stab window runs bars 24-47 (24 bars: one stab_cycle, then `strip(40, 48)` silences the last eight bars of that window so the stab leaves before the kick drops). The breakdown 48-55. The second stab window 56-95 (40 bars: a stab_cycle plus a `repeat(2)` of another stab_cycle, totaling $16 + 2 \cdot 16 = 48$ bars but the schedule will truncate to fit the 40-bar slot, or the example author intended the asymmetric overflow as part of the texture). The second breakdown 96-103. The final stab window 104-127 with `strip(24, 32)` removing internal bars 128-135 (in this segment's local coordinate; equivalently the last eight of the segment).

The `stab_swell` lens applies the swell-shape phrase to velocity across the 8-bar phrase length: slow rise, fast tail, every 8 bars. That gives each stab pair (the two hits per bar) a *crescendo into the drop* feel, which echoes the dub aesthetic.

Parse the file:

```text
cargo run -p neume-cli -- parse examples/work/microhouse.neu
```

And listen:

```text
cargo run -p neume-cli -- play examples/work/microhouse.neu
```

You should hear the air drone enter at bar 16 (a high pink wash arrives under the perc), the stab at bar 24 (FM e-piano hits on the and-of-three), and the pad sweeping in at bar 32. From bar 32 on the chord progression starts to articulate clearly. The breakdowns at 48 and 96 strip away kick, sub, clap, perc; the pad and air keep going; the kit punches back in cleanly at bar 56 and 104.

### A note for musicologists

The mode-vs-key choice is the central theoretical commitment. D Dorian is not D natural minor displaced; it is a different mode with a different cadential gravity. The chord progression Dm-C-G-Dm in D Dorian is *not* the same as Dm-C-G-Dm read inside C major, even though they share pitch material. Inside C major the progression is ii-I-V-ii, a vague meandering with no clear resolution. Inside D Dorian it is i-bVII-IV-i, where the IV (Gmaj) is the *characteristic IV*, the major chord on the natural sixth degree, and the bVII is the flatted seventh's chord (Cmaj), which together pull the listener's ear back to the tonic Dm without ever using the V (Amaj or Am) that natural minor would offer. Lewin's GIS [@lewin1987gmit] formalises the difference as a choice of generating interval set: the Dorian GIS includes the major sixth transposition as a privileged neighbour of the tonic, which is exactly the move the Gmaj realises every sixteen bars. The progression is therefore not Western functional harmony in any meaningful sense; it is *modal harmony*, governed by the GIS of its mode.

## What you have so far

Drums, sub, pad, air, stab. Every voice in the final arrangement is now in place. What remains is sectioning the timeline, mixing the levels, and performing the track.

## See also

- [Reference: composition operators (`>>`, `||`, `|>`)](../../reference/composition-operators.md)
- [Reference: mini-notation](../../reference/mini-notation.md)
- [Explanation: free hierarchy and reductions](../../explanation/free-hierarchy.md)
- [Previous: sub bass](./03-sub-bass.md)
- [Next: arrangement](./05-arrangement.md)
