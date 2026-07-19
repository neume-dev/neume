# Your first sound

Time budget: about five minutes.

You will write a six-line `.neu` file, type one command, and hear a kick drum play through the built-in synth. By the end you will have a working setup and the smallest possible mental model of what a neume program is.

## Prerequisite

You have built the workspace (`cargo build --release` from the repo root). If `cargo run --release -p neume-cli -- --help` prints a usage screen, you are set.

## Write the program

Make a new file `hello.neu` somewhere outside the repo (your home directory is fine) with this content:

```neume
@bpm 120
@key 'C'

bus drums @ ch=10 : synth 'default'

voice kick on drums = "bd ~ bd ~"

section 'A' bars 0..4 voices [kick]
```

Six lines. Reading top to bottom:

- `@bpm 120` sets the global tempo to 120 beats per minute.
- `@key 'C'` is composition metadata; it documents the key but does not constrain anything (the file would play identically without it).
- `bus drums @ ch=10 : synth 'default'` declares a bus named `drums`, routed to the built-in synth's drum kit on MIDI channel 10. The neume engine's drum dispatch keys on channel 10 specifically; any voice playing on this bus will be interpreted as drum hits.
- `voice kick on drums = "bd ~ bd ~"` declares a voice. `kick` is the voice's name; `drums` is the bus it plays on; `"bd ~ bd ~"` is a mini-notation pattern: four equally-spaced slots, with `bd` (bass drum) on the first and third, `~` (silence) on the second and fourth. That works out to a kick on beats 1 and 3 of a bar in 4/4. The mini-notation `bd` and other named drum tokens get resolved in the engine; see [Reference: mini-notation](../reference/mini-notation.md) for the full alias table.
- `section 'A' bars 0..4 voices [kick]` declares a four-bar section that includes the kick voice. With this section in place the playback knows when to start and stop.

Save the file.

## Play it

```text
cargo run --release -p neume-cli -- play hello.neu
```

The CLI parses the file, builds a schedule from it, opens the default audio output, and plays the four bars. You should hear: kick, rest, kick, rest, kick, rest, kick, rest, kick, rest, kick, rest, kick, rest, kick, rest. Sixteen events over four bars, at 120 BPM that is eight seconds. Press Ctrl-C to stop.

If you hear no sound, run `cargo run --release -p neume-cli -- play --list-devices` to see what cpal sees as your output devices. If you see your speakers in the list but hear nothing, your system audio output may be set to a different device than the default.

## What just happened

The CLI's `play` command did six things for you, in order:

1. Loaded the file at `hello.neu`.
2. Ran the tree-sitter grammar at [`crates/neume-grammar`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-grammar) over the bytes to produce a parse tree.
3. Walked the parse tree into a typed AST (the `Program` type in [`crates/neume-dsl/src/ast.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/ast.rs)).
4. Ran the schedule pass ([`crates/neume-dsl/src/schedule.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/schedule.rs)) which turned the voice declaration into a `Pattern<MidiEvent>`: a list of MIDI events tagged with start tick, duration, pitch, velocity, and channel.
5. Built a live session (a track per voice, a scene per section) and an audio engine that synthesises the MIDI events through the built-in synth's GM drum path.
6. Opened the audio output device and pumped audio blocks at 48 kHz until the section finished (and looped until Ctrl-C, because the file has only one section).

That pipeline is the same for every `.neu` file, whether it has one voice or eleven, whether it plays for four bars or four minutes.

## What to read next

You have heard a sound. The natural next step is to write a track with multiple voices.

- [Tutorial: your first track](./02-first-track.md) writes a small four-voice loop.
- If you want to skip ahead to the deep end, [Tutorial: building Microhouse in D Dorian](./03-microhouse/index.md) is the flagship walkthrough.
- For reference on what `bd`, `~`, `hh` and other mini-notation tokens mean, [Reference: mini-notation](../reference/mini-notation.md).

## See also

- [Reference: directives](../reference/directives.md)
- [Reference: bus targets](../reference/bus-targets.md)
- [How-to: play through the built-in synth](../how-to/play-with-builtin-synth.md)
