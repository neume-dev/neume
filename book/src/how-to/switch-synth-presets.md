# Switch synth presets live

Three ways to assign a preset to a synth channel.

## At declaration time

In your `.neu`:

```text
bus piano : synth 'epiano'
voice melody on piano = "..."
```

`from_program` walks the bus declarations and queues
`Command::SetSynthProgram { channel: 0, preset: "epiano" }` on
runtime start, before the first note is dispatched.

## At runtime, from the TUI

```text
:synth-program melody bass
```

Resolves the track name (`melody`) to its MIDI channel, sends
`Command::SetSynthProgram` to the live runtime, the audio thread
applies it on the next block. Existing voices on that channel
finish their release at the previous preset's envelope; new
note-ons get the new preset.

## At runtime, from a host application

```rust
let runtime = neume_live::LiveRuntime::start(session, &options)?;

runtime.set_synth_program(0, "epiano");
runtime.set_synth_program(1, "bass");
runtime.set_synth_program(9, "kit");      // channel 10; preset name is ignored for drums
```

`set_synth_program` is a `try_send` into the command channel; it
returns `()` and does not block. The audio thread applies it the
next time it drains commands (within one block of cpal latency).

## Caveats

- One preset per MIDI channel at a time. If two voices share a
  channel (the default for two voices on `synth:` buses without
  `@ ch=N`), the most-recently-set preset wins.
- Channel 10 (`DRUM_CHANNEL = 9`) is always the drum kit. Setting
  a preset there changes `ChannelState.preset` but does not
  change audible behaviour.
- Pitch bend, mod wheel, CC7 volume, CC10 pan, and CC91 reverb
  send are channel state. `Command::SetSynthProgram` resets all
  of them to the new preset's defaults (volume = 0.8, pan and
  reverb_send = patch defaults, bend = 0, mod = 0, sustain off).
  If you want to keep the live mixer position across a preset
  change, re-send the CCs after the program change.
- The preset registry is closed at compile time. The available
  names are `default`, `piano`, `epiano` / `e_piano` / `rhodes`,
  `organ`, `strings`, `brass`, `pad`, `lead`, `bass`, `pluck`,
  `bell`, `choir`, `synth`. Unknown names silently fall back to
  `default`.
