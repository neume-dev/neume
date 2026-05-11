# Compose a multi-voice piece

Use the composition operators (`let`, `>>`, `||`, `|>`) to build a
piece from named phrases. This is the same model as
[Composing a fugue](../tutorials/03-composing-a-fugue.md), applied
to other forms.

## Recipe: canon at the octave

A canon is a repeating subject played by N voices, each entering
after a fixed delay, all transposed.

```text
@bpm 100
@bars 8

bus piano : synth 'epiano'

let subj =
    "60 62 64 65 67 65 64 62  60 64 67 72 71 67 64 60  60 65 69 72 71 69 65 62  60 ~ ~ ~ ~ ~ ~ ~"
# 32 quarter-note slots = 8 bars

voice voice1 on piano = subj
voice voice2 on piano = rest(2) >> (subj |> octave(1))
voice voice3 on piano = rest(4) >> (subj |> octave(-1))

section 'canon' bars 0..12 voices all
```

Voice 1 enters at bar 0, voice 2 at bar 2 one octave up, voice 3
at bar 4 one octave down. The section runs 12 bars so every voice
gets to play through.

## Recipe: ostinato with development

An ostinato is a short repeating phrase. Layer a development line
on top by `||`-stacking inside one voice declaration, or as
separate voices.

```text
@bpm 110
@bars 2

bus piano : synth 'pluck'
bus bass  : synth 'bass'

let ost = "60 62 64 62 60 62 64 62  60 62 64 62 60 62 64 62"  # 16 eighths over 2 bars

voice pluck on piano = ost >> ost >> ost >> ost >> ost >> ost >> ost >> ost
voice low   on bass  = "c2 ~ ~ ~  c2 ~ ~ ~" >> "c2 ~ ~ ~  eb2 ~ ~ ~" >> "c2 ~ ~ ~  c2 ~ ~ ~" >> "c2 ~ ~ ~  eb2 ~ ~ ~"

section 'A' bars 0..16 voices all
```

Eight repeats of the ostinato (16 bars total) with a bass that
varies every other 2-bar phrase.

## Recipe: stretto (overlapping subject entries)

Stretto is a fugal technique where a subject enters in a second
voice before the first has finished. Just shrink the rest delay:

```text
@bpm 90
@bars 4

bus organ : synth 'organ'

let subj = "..."   # 4-bar subject

voice s1 on organ = subj >> subj
voice s2 on organ = rest(1) >> subj >> rest(3)   # enters one bar in
voice s3 on organ = rest(2) >> subj >> rest(2)   # enters two bars in
voice s4 on organ = rest(3) >> subj >> rest(1)   # enters three bars in

section 'stretto' bars 0..8 voices all
```

`rest(1) >> subj >> rest(3)` is 8 bars long, matching the others.
Use `rest(N)` to pad voices that are silent at the start or end so
every voice declares the same total length; otherwise
`from_program` derives different `loop_ticks` per voice and the
voices drift apart on loop.

## Recipe: per-voice independent loop length

If you genuinely want voices that loop at different rates (a
3-against-4 polymeter, for example):

```text
@bpm 100
@bars 1

bus drums : synth

voice fours   on drums = "bd ~ bd ~"            # 1 bar
voice threes  on drums = "[bd ~ bd] [~ bd ~] [bd ~ bd]"  # also 1 bar but with triplet feel
```

Both loop every bar; the polymetric feel comes from how the
content fits the slot. To force genuinely different loop lengths,
use different `@bars` per file is not possible (it is a global
directive), but you can write longer voices that include their own
repeats:

```text
@bars 12   # common multiple

voice threes = "..." >> "..." >> "..." >> "..."  # 4 x 3 bars
voice fours  = "..." >> "..." >> "..."           # 3 x 4 bars
```

Both span 12 bars, but their internal subdivision lands on
different beats.

## Tips

- **Span first, content second.** Pick `@bars` to match your
  longest phrase. Pad shorter phrases with `rest` or repeated
  ostinati so every voice spans the same total length.
- **Name the derivations.** If a voice is `subj |> transpose(7)`,
  give it a name (`let answer = subj |> transpose(7)`) so the
  intent reads at a glance and so you can override the answer's
  semitone count in one place.
- **Use `octave` for low-register entries.** `subj |> octave(-1)`
  is clearer than `subj |> transpose(-12)`.
- **Use `delay(N)` inside lens chains, `rest(N) >>` outside.** A
  lens-chain delay shifts the events while keeping the expression
  in pipe-form; the outside `rest(N) >>` is clearer when the
  delay is structural (a voice entry, not a phrase-internal
  shift).

See [Composition operators](../reference/composition-operators.md)
for the full operator reference.
