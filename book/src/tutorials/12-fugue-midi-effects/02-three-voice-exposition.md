# Stagger a three-voice exposition

Play the second stage:

```text
cargo run --release -p neume-cli -- play examples/book/fugue/02-three-voice-exposition.neu --audio-profile /path/to/studio.toml
```

Listen for entries at bars 0, 4, and 8.

```neume
{{#include ../../../../examples/book/fugue/02-three-voice-exposition.neu}}
```

## Build time with spans, not offsets

The soprano begins immediately. `rest(4)` occupies four bars before the alto
answer, and `rest(8)` occupies eight before the bass subject:

```text
voice alto on inner_manual = rest(4) >> answer >> countersubject
voice bass on pedal = rest(8) >> (subject |> octave(-1))
```

`>>` concatenates patterns. It is structural composition, not an effect:
each right-hand pattern begins after the left-hand pattern's span.

`octave(-1)`, by contrast, is a pitch transform. It subtracts twelve semitones from
the bass subject without changing its rhythm. `octave` and `transpose` are
useful in imitative writing because they preserve the source material's
timing exactly.

## Give each voice a register

The three `instrument` declarations select built-in Neume presets. The
electric piano supplies a clear attack for the upper entry, the organ sustains
the inner line, and the bass preset limits low-register masking. Pan, cutoff,
and gain clarify the lines; those are synth parameters, not MIDI effects.

Do not judge the counterpoint from a single soloed voice. Play the full
exposition and check that:

- each new entry remains identifiable;
- the previous voice becomes accompaniment without disappearing;
- the bass entry grounds the texture rather than crossing the alto.

The next stage holds the subject constant and changes only its MIDI events,
making four effect families easy to compare.
