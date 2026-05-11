# First sound

End-to-end: write a one-line `.neu` source, run `neume play`, hear
the built-in synth.

## Prerequisites

- Rust toolchain, `cargo --version >= 1.85`.
- This repo, cloned.
- A working audio output. On macOS the default device works out of
  the box; on Linux you need a working ALSA / pipewire setup.

## 1. Build the CLI

```bash
cd neume-rust
cargo build -p neume-cli --release
./target/release/neume --help
```

## 2. The shortest audible file

`scratch.neu`:

```text
@bpm 120

voice kick on drums = "bd ~ bd ~"
voice hat  on drums = "hh*8"
voice bass on bass  = "c2 ~ eb2 ~"

section 'A' bars 0..8 voices all
```

Three voices. No external MIDI configured. The bus names `drums`
and `bass` are undeclared, so `from_program` falls back to the
built-in synth, routes the `drums` voices to MIDI channel 10 (the
GM drum kit) and the `bass` voice to channel 1 with the
synth's default preset.

## 3. Play it

```bash
./target/release/neume play scratch.neu
```

Expected output:

```text
neume play: device sample rate 48000 Hz, 2 channels, built-in synth on
neume play: external MIDI ports: (none)
neume play: press Ctrl-C to stop
neume play: launched scene 0
  tick      230 | bpm 120.00 | voices  2 | peak L 0.17 R 0.15
  tick      470 | bpm 120.00 | voices  2 | peak L 0.09 R 0.10
  ...
```

You should hear the kick / hat / bass loop. `voices N` is the live
synth voice count; it rises during dense passages and falls back
to 0 between phrases.

`Ctrl-C` stops the transport, releases held notes, and exits.

## 4. What just happened

1. `neume-cli` parsed `scratch.neu` via tree-sitter
   (`neume-grammar`).
2. `neume-dsl::schedule` walked the AST and produced a
   `Schedule { bpm: 120, voices: { kick, hat, bass }, sections:
   [A] }`.
3. `neume-live::from_program` lifted that schedule into a
   `Session` with three tracks. Each track got a `output` routing
   string derived from its bus declaration:
   `kick.output = "synth:drums"` on MIDI channel 9 (drum kit
   heuristic), same for `hat`, `bass.output = "synth:default"` on
   MIDI channel 0.
4. `LiveRuntime::start` opened the default cpal output, lazily
   allocated `DefaultSynth(48000.0)`, and spawned the cpal callback
   thread.
5. `neume play` sent `Command::Play` and `Command::LaunchScene { 0 }`
   to the runtime. The launcher fired every clip in scene 0 at
   tick 0.
6. The clips loop on bar boundaries (`Launcher::flush` requeues
   each fired clip at `fire_at + loop_ticks`).

## 5. The included examples

The repo ships several `.neu` files under `examples/dsl/`. The two
that exercise the audio runtime end-to-end are:

```bash
./target/release/neume play examples/dsl/drum_loop.neu
./target/release/neume play examples/dsl/fugue_a_minor.neu
```

`drum_loop.neu` is a session-view loop: it declares
`bus drums : midi 'IAC'` and two `loop` cells. The first loop
launches on start and self-requeues until you stop the transport.
With IAC enabled and a softsynth listening, the events go to that
softsynth; otherwise the runtime auto-falls-back to the built-in
synth (`no MIDI port matched [...]` on stderr).

`fugue_a_minor.neu` is a 24-bar three-voice arrangement: it
declares `section 'fugue' bars 0..24 voices all`. `neume play`
detects the arrangement, schedules every voice at the section's
`start_bar`, and the piece plays through once and ends naturally.
Pass `--loop` to repeat it.

See [Arrangement vs session](../explanation/arrangement-vs-session.md)
for the full model and how to write each mode.

`hello.neu` is the same shape with a single humanized hat line
and an `@key` directive; it plays end-to-end.

`full_surface.neu` and `lens_pipeline.neu` parse but reference
DSL surface that the runtime does not yet evaluate (theory
declarations, kwarg-style `let` bodies, `device` instantiation,
some lens compositions). They are useful for inspecting the AST
(`neume parse FILE --json`) but currently fail at the schedule
or runtime layer. See
[Implementation status](../explanation/implementation-status.md).

## 6. Common failures

| Symptom | Cause | Fix |
|---|---|---|
| `voices 0` stays at zero forever. | Scene 0 didn't auto-launch (e.g. you used `--scene -1`), or the program has no clips. | `:launch 0` from the TUI, or remove the `--scene -1` flag. |
| `device sample rate 48000 Hz, 8 channels` and audio is garbled. | The fix landed in commit `9c02973`; rebuild from a current `main`. | `cargo build -p neume-cli --release` again. |
| `bpm 120.00` instead of the `@bpm` value. | The runtime reads `@bpm` via `neume_dsl::schedule`. If your file fails to schedule, the fallback is `120.0`. | Run `./target/release/neume parse FILE` to check for schedule errors. |
| Nothing audible at all, no errors. | Output is muted at the OS level, or routed to a different device. | `./target/release/neume play --list-devices`, then route accordingly. |
