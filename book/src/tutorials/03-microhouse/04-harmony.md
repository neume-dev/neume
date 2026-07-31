# 4. Realize one progression three ways

Time budget: about twenty-five minutes.

The bass from the previous chapter stays anchored around D. Above it, the pad
supplies the harmonic bed, the air voice supplies a high haze, and the Rhodes
stab supplies rhythmic punctuation. These are three production roles, but they
share one harmonic sentence:

**Dm7 - Cmaj9 - G - Dm7**

Against the piece's declared D-Dorian center, hear this as
**i - VII - IV - i**. The G-major chord exposes Dorian's raised sixth, B
natural. The sixteen-bar pace is deliberately slow: each harmony occupies four
bars, so timbre, groove, and small arrangement changes can do more work than
harmonic turnover.

Until this chapter, it would have been possible to spell each layer as parallel
MIDI numbers. Do not do that. MIDI numbers can make sound, but they cannot tell
the compiler whether two stacks are two voicings of one sonority, whether a
voice should remain common between chords, or whether a different instrument
range should produce a different answer. Here you will state sonority and
voicing policy separately, then let the tonal package realize the result.

## Import the tonal vocabulary

Near the top of your work file, after the directives, add:

```neume
use org.neume.tonal.western as tonal exposing [chord_symbol, keyboard_voicing_plan]
```

`chord_symbol` is a package-owned notation parser. It does not return a MIDI
pattern or an untyped string; it returns a spelling-aware structural sonority.
`keyboard_voicing_plan` accepts those sonorities and a realization policy.

## Name harmonic meaning once

Add the three sonorities and the two phrase-length progressions:

```neume
d_minor = chord_symbol('Dm7')
c_major_nine = chord_symbol('Cmaj9')
g_major = chord_symbol('G')
harmonic_cycle = [d_minor, d_minor, d_minor, d_minor, c_major_nine, c_major_nine, c_major_nine, c_major_nine, g_major, g_major, g_major, g_major, d_minor, d_minor, d_minor, d_minor]
harmonic_half_cycle = [d_minor, d_minor, d_minor, d_minor, c_major_nine, c_major_nine, c_major_nine, c_major_nine]
```

The repeated structural values are duration at the phrase level: one plan
position lasts one bar, so four references give one chord four bars. They are
not four hand-authored voicings. The realization engine can choose a different
inversion at each position when that produces a smoother global path.

The separate eight-bar half-cycle is intentional. The stab's active windows are
24, 40, and 24 bars, and an explicit half-cycle preserves that arithmetic
without pretending that deleting events shortens a pattern's span.

## Request three realizations

Now add three full-cycle plans and one half-cycle plan:

```neume
pad_harmony = keyboard_voicing_plan(harmonic_cycle, texture=:drop2, low=52, high=84, voices=4, doubling=:root, inversion=:any, voice_leading_weight=8, common_tone_weight=5, maximum_candidates=32)
air_harmony = keyboard_voicing_plan(harmonic_cycle, texture=:open, low=60, high=96, voices=3, doubling=:none, inversion=:any, voice_leading_weight=10, common_tone_weight=6, maximum_candidates=32)
stab_harmony = keyboard_voicing_plan(harmonic_cycle, texture=:shell, low=60, high=84, voices=3, doubling=:none, inversion=:any, phrase=:strum, step_ticks=18, voice_leading_weight=9, common_tone_weight=4, maximum_candidates=32)
stab_half_harmony = keyboard_voicing_plan(harmonic_half_cycle, texture=:shell, low=60, high=84, voices=3, doubling=:none, inversion=:any, phrase=:strum, step_ticks=18, voice_leading_weight=9, common_tone_weight=4, maximum_candidates=32)
```

Read each plan from musical intent toward implementation:

- `pad_harmony` asks for four-voice drop-2 space in the middle register. Its
  voice-leading weight is stronger than its common-tone weight, so a small
  move may beat literal pitch retention.
- `air_harmony` asks for only three voices in a higher, open texture. It does
  not duplicate a pitch merely to fill a nominal voice count.
- `stab_harmony` asks for three-note shells and a tiny 18-tick strum. The shell
  leaves spectral room for the D-root bass and makes the FM preset less dense.
- `maximum_candidates=32` is a finite search bound, not a hidden choice of
  voicing. The registered generator enumerates candidates; hard range rules
  reject infeasible ones; the global policy compares whole paths through the
  progression.

The important consequence is that the plan is inspectable before playback.
Changing `low`, `high`, or `texture` requests a new realization of the same
sonorities. You no longer edit twelve unrelated integers and hope they still
mean the intended chords.

## Keep the stab rhythm in the composition

Pitch choice belongs to the tonal plan. The off-beat articulation remains a
microhouse arrangement decision:

```neume
let stab_cycle = (stab_harmony |> delay(720, :ticks)) || (stab_harmony |> delay(1680, :ticks))
let stab_half_cycle = (stab_half_harmony |> delay(720, :ticks)) || (stab_half_harmony |> delay(1680, :ticks))
```

Both delayed copies use `:ticks`, so the delay shifts attacks inside each
already-established bar without extending the sixteen- or eight-bar binding
span. The `fm_epiano` preset supplies the short, decaying Rhodes-like envelope;
the two attacks and the dotted-eighth delay send supply the dub motion. None of
those genre-specific choices belongs inside a universal chord type.

This separation is the architectural point:

| Concern | Where it lives |
|---|---|
| Dm7, Cmaj9, G | structural tonal sonorities |
| register, texture, doubling, continuity | voicing plan and realization policy |
| two delayed attacks | composition-level pattern expression |
| FM decay, room, slap delay, gain | synth and mix declarations |
| entry, breakdowns, return | arrangement |

## Place the pad and air across the form

Replace the old manually stacked pad and air cycles in the voice declarations:

```neume
voice pad on pad = (rest(32) >> (pad_harmony |> repeat(6) |> pad_breath |> fade_in(0, 8, 0) |> fade_out(88, 96, 0)))
fx pad : compressor threshold=-16 ratio=3 knee=8 attack=80 release=500 makeup_db=0

voice pad_air on air = (rest(16) >> (air_harmony |> repeat(7) |> fade_in(0, 8, 0) |> fade_out(104, 112, 0)))
```

The pad still occupies $32 + 96 = 128$ bars. Its local fade-in runs from global
bar 32 to 40, and its local fade-out runs from global bar 120 to 128. It stays
present through both drum breakdowns. The slow 1.35-second synth attack from
the mix chapter and the insert compressor still control the swell; structural
voicing has not absorbed either production decision.

The air voice still occupies $16 + 112 = 128$ bars. Its higher three-note plan
is independent from the pad plan, so reducing the air range or changing its
texture cannot silently rewrite the pad.

## Preserve the stab's asymmetric windows

Keep the arrangement expression:

```neume
voice stab on stab = (rest(24) >> ((stab_cycle >> stab_half_cycle) |> stab_swell |> fade_in(0, 4, 0)) >> rest(8) >> (((stab_cycle |> repeat(2)) >> stab_half_cycle) |> stab_swell) >> rest(8) >> ((stab_cycle >> stab_half_cycle) |> stab_swell |> fade_out(16, 24, 0)))
```

The six segments remain $24 + 24 + 8 + 40 + 8 + 24 = 128$. The stab drops out
with the kick during both breakdowns, while the bass, pad, and air preserve the
harmonic floor. Structural harmony changes how pitches are chosen, not the
piece's breath or section timing.

## Verify and listen

Parse the complete score:

```text
cargo run -p neume-cli -- parse examples/work/microhouse.neu
```

Then play it:

```text
cargo run -p neume-cli -- play examples/work/microhouse.neu --audio-profile /path/to/studio.toml
```

Listen at bars 16, 24, and 32. The air, stab, and pad should still enter in that
order. At bars 48 and 96, the stab and drums should clear while the sustained
harmonic floor remains. Also listen across chord boundaries: the upper parts
should move as one planned path rather than jumping because each chord was
independently hard-coded.

Try one controlled change: set `pad_harmony` to `texture=:open` and replay.
The chord identities and arrangement stay fixed while the realization changes.
Restore `:drop2`, then lower `high=84` to `high=76`. If no candidate can satisfy
the range, the realization stage reports infeasibility instead of clipping or
silently transposing notes.

## What the model does and does not claim

The chord symbols are a Western-tonal view used deliberately for this modal
electronic composition. Calling the cycle i-VII-IV-i describes its relation to
the chosen D center; it does not turn Dorian practice into common-practice
functional harmony. Likewise, a keyboard voicing policy is appropriate for the
pad, air, and stab targets in this score. It is not a universal representation
of spectral balance, studio technique, or microhouse style.

The realized MIDI pitches are output evidence. Harmonic identity, voicing
constraints, candidate choice, and source-to-output provenance survive so a
later view can explain why those pitches were selected.

## What you have so far

Drums, sub, pad, air, and stab now cover the complete 128-bar form. The harmony
has more meaning and less duplicated implementation detail: one structural
cycle feeds three independently realized production roles. Next you will shape
the arrangement, then balance the resulting synth layers in the mix.

## See also

- [Reference: package declarations](../../reference/declarations.md)
- [Reference: composition operators (`>>`, `||`, `|>`)](../../reference/composition-operators.md)
- [Explanation: representing traditions](../../explanation/representing-traditions.md)
- [Previous: sub bass](./03-sub-bass.md)
- [Next: arrangement](./05-arrangement.md)
