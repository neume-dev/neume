# Your first sound

Time budget: about five minutes after one-time audio setup.

You will write a six-line `.neu` file, run one playback command with the audio
profile prepared during one-time host setup, and hear a kick drum through the
built-in synth. By the end you will have the smallest useful mental model of a
Neume program.

## Prerequisite

You have built the workspace (`cargo build --release` from the repo root). If `cargo run --release -p neume-cli -- --help` prints a usage screen, you are set.

## Write the program

Make a new file `hello.neu` somewhere outside the repo (your home directory is fine) with this content:

```neume
@bpm 120
@key 'C'

percussion drums = kit :default

voice kick on drums = "bd ~ bd ~"

section 'A' bars 0..4 voices [kick]
```

Six lines. Reading top to bottom:

- `@bpm 120` sets the global tempo to 120 beats per minute.
- `@key 'C'` is composition metadata; it documents the key but does not constrain anything (the file would play identically without it).
- `percussion drums = kit :default` declares a typed percussion target named
  `drums`. The lowering pass handles its runtime channel; the source does not
  need to remember a magic channel number.
- `voice kick on drums = "bd ~ bd ~"` declares a voice. `kick` is the voice's name; `drums` is the bus it plays on; `"bd ~ bd ~"` is a mini-notation pattern: four equally-spaced slots, with `bd` (bass drum) on the first and third, `~` (silence) on the second and fourth. That works out to a kick on beats 1 and 3 of a bar in 4/4. The mini-notation `bd` and other named drum tokens get resolved in the engine; see [Reference: mini-notation](../reference/mini-notation.md) for the full alias table.
- `section 'A' bars 0..4 voices [kick]` declares a four-bar section that includes the kick voice. With this section in place the playback knows when to start and stop.

Save the file.

## Play it

First create a host-specific profile by following
[Play through the built-in synth](../how-to/play-with-builtin-synth.md). Then
replace the placeholder path below with that file.

```text
cargo run --release -p neume-cli -- play hello.neu --audio-profile /path/to/studio.toml
```

The CLI parses the file, builds a schedule from it, resolves the exact output
declared by your [audio profile](../reference/audio-profiles.md), and plays the
four bars. You should hear: kick, rest, kick, rest, kick, rest, kick, rest,
kick, rest, kick, rest, kick, rest, kick, rest. Sixteen events over four bars,
at 120 BPM that is eight seconds. The arrangement ends after bar four and the
command returns. Press Ctrl-C only if you want to stop early.

If you hear no sound, run
`cargo run --release -p neume-cli -- play --list-devices --json` and compare the
catalog with the persistent device identity and exact configuration in your
profile. Neume does not silently substitute the system default.

## What just happened

The CLI's `play` command did six things for you, in order:

1. Loaded the file at `hello.neu`.
2. Ran the tree-sitter grammar at [`crates/neume-grammar`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-grammar) over the bytes to produce a parse tree.
3. Walked the parse tree into a typed AST (the `Program` type in [`crates/neume-dsl/src/ast.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/ast.rs)).
4. Ran the schedule pass ([`crates/neume-dsl/src/schedule.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/schedule.rs)) which turned the voice declaration into a `Pattern<MidiEvent>`: a list of MIDI events tagged with start tick, duration, pitch, velocity, and channel.
5. Built a live session (a track per voice, a scene per section) and an audio engine that synthesises the MIDI events through the built-in synth's GM drum path.
6. Opened the exact output and format negotiated from the profile, pumped audio
   blocks at that negotiated sample rate, and stopped when the one-shot
   arrangement section ended.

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
