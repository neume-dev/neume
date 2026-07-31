# Derive subject and answer

Start by playing the complete first stage:

```text
cargo run --release -p neume-cli -- play examples/book/fugue/01-subject-and-answer.neu --audio-profile /path/to/studio.toml
```

You should hear four bars in A minor followed by the same contour a perfect
fifth higher.

```neume
{{#include ../../../../examples/book/fugue/01-subject-and-answer.neu}}
```

## Name the musical identity once

`subject` holds the four-bar identity of the fugue. Brackets divide one beat
among several notes, while unbracketed notes take one beat. Its four visible
strings each contribute one bar, so the subject can be concatenated with
other four-bar material without hand-counting ticks. `@bars 4` sets the
arrangement horizon; it does not stretch any of those strings.

The answer is a derivation:

```text
let real_answer = subject |> transpose(7)
```

`transpose(7)` is the first MIDI effect in the tutorial. It adds seven
semitones to every pitched event but preserves onset, duration, velocity, and
the four-bar span. The source phrase therefore remains the single point of
revision.

The example uses a real answer: every interval is transposed exactly. A tonal
answer would alter selected intervals to preserve tonic-dominant relations;
write that as its own phrase when the musical design requires it.

## Check the event result

Exporting MIDI lets you inspect the transformed notes independently of the
synth:

```text
cargo run -p neume-cli -- export \
  -i examples/book/fugue/01-subject-and-answer.neu \
  -o /tmp/neume-fugue-subject-answer.mid \
  -f midi \
  --track-name subject_then_answer
```

The organ preset affects only playback timbre. It does not alter the exported
pitch sequence.

Next, stagger this material across three registers.
