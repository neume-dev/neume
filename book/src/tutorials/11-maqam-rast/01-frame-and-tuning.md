# 1. Hear the registered frame

In this chapter you will schedule a two-bar line, force it through the Rast
frame, and verify that the source is executable.

## Start from the complete diagnostic program

Open `examples/book/maqam-rast/01-frame.neu`:

```neume
{{#include ../../../../examples/book/maqam-rast/01-frame.neu}}
```

Run the documentation contract:

```text
cargo test -p neume-dsl --test book_examples
```

Then render MIDI:

```text
cargo run -p neume-cli -- export \
  -i examples/book/maqam-rast/01-frame.neu \
  -o /tmp/rast-frame.mid -f midi
```

The program has three layers.

## Make the pitch grid explicit

`@tuning 'maqam_24edo'` selects a 24-step equal division of the octave.
This lets the scheduler and output layers carry pitch positions unavailable
in ordinary 12-EDO. It is a stable grid for a tutorial and a test.

Do not read the directive as "Arabic intonation equals 24-EDO." Performed
intonation varies with musical context, historical practice, region,
instrument, and performer. The 24-tone system is useful notation and
machinery, but it does not replace learning by ear. MaqamWorld similarly
notes that even instruments adapted for Arabic music provide a
["close enough version" of the intended intonation](https://maqamworld.com/en/instr.php),
while fretless instruments allow continuous control.

## Select the melodic frame

`@scale 'rast'` declares the composition's frame. The explicit
`|> quantize(:rast)` then performs the transformation. Keeping both is useful:
the directive records intent for the whole schedule, while the lens makes the
voice-level operation visible.

The modal frame is backed by `neume-genres`, but the transformation is the
ordinary registered `quantize` lens. This is an example of the workspace's
preferred design: tradition data are resolved at the DSL boundary and passed
through a general musical abstraction.

## Read the source as a probe

The source pitches rise and fall in a simple stepwise contour. They are input
coordinates, not a transcription. `quantize(:rast)` maps them onto admissible
degrees. The lens still observes local direction, but the current Rast frame
uses the same carrier degrees for ascent and descent. This gives you a quick
test of the registered pitch material without claiming that the line is a
Rast phrase.

Parse and schedule the source:

```text
cargo run -p neume-cli -- parse examples/book/maqam-rast/01-frame.neu
```

Listen for three things:

1. the line resolves to its starting area;
2. the middle of the line has a distinct upper pole;
3. ascent and descent remain a single coherent contour.

If your MIDI player ignores tuning information, use Neume's audio renderer
instead:

```text
cargo run -p neume-cli -- play examples/book/maqam-rast/01-frame.neu \
  --output /tmp/rast-frame.wav
```

## Checkpoint

You now have a technically valid Rast-frame diagnostic. It is deliberately
plain. In the next chapter you will replace scale traversal with phrases that
establish and leave the lower area before returning.

Continue to [Write phrases around structural poles](./02-phrases-and-poles.md).
