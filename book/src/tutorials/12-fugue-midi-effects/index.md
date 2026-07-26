# Compose a fugue and shape its MIDI events

In this tutorial you will build a three-voice fugue in A minor and use it as
an audible laboratory for Neume's MIDI-effect layer. The final score plays
entirely through the built-in synth, so it does not require a DAW, a plug-in,
or an external MIDI device.

The musical model is intentionally modest: a four-bar subject, a real answer
at the fifth, two countersubjects, an episode, and a cadence. It borrows the
entry plan of a short keyboard fugue without claiming to reproduce the
voice-leading practice of a particular composer or period.

You will:

1. derive a real answer from one named subject;
2. stagger three entries into an exposition;
3. hear pitch, velocity, timing, and note-insertion transforms separately;
4. apply restrained versions of those effects to the complete fugue.

## Before you begin

Run commands from the repository root. Confirm that the first program parses:

```text
cargo run -p neume-cli -- parse examples/book/fugue/01-subject-and-answer.neu
```

Then follow the four chapters:

- [Derive subject and answer](./01-subject-and-answer.md)
- [Stagger a three-voice exposition](./02-three-voice-exposition.md)
- [Hear four kinds of MIDI effect](./03-midi-effects.md)
- [Play and inspect the complete fugue](./04-complete-fugue.md)

## What “MIDI effect” means here

A Neume transform receives a `Pattern<MidiEvent>` and returns a transformed
pattern. It can change notes, onset times, or velocities before an instrument
sees them. The built-in synth then turns those events into audio. That is a
different stage from a DSP effect such as reverb, which processes audio after
synthesis.

By the end, you will be able to choose an effect by musical purpose instead
of treating every transform as interchangeable.
