# Play a file through the built-in synth

You have a `.neu` source. You want audible output without any
external MIDI configuration.

## Single command

```bash
cargo run -p neume-cli --release -- play path/to/file.neu
```

The runtime opens the default cpal output, instantiates
`DefaultSynth` at the device sample rate, and starts the transport.
Scene 0 is auto-launched on start (`--scene N` selects a different
scene; `--scene -1` disables auto-launch).

Press `Ctrl-C` to stop. The transport stops, the synth releases
held notes, the audio stream is paused and joined cleanly.

## Required bus configuration

The synth answers to any track whose `Track.output` starts with
`synth:`, or to any track whose bus declaration is missing (in
which case `from_program` falls back to `synth:default`). The
following all produce audible output through the built-in synth:

```text
# Explicit synth bus with a named preset.
bus piano : synth 'epiano'
voice melody on piano = "60 62 64 67 69 67 64 62"

# Explicit synth bus, default preset.
bus lead : synth
voice lead_part on lead = "..."

# No bus declaration; the voice's bus name is the fallback hint.
voice kick on drums = "bd ~ bd ~"   # drums -> channel 10 = drum kit
voice melody on keys = "c4 d4 e4 f4"  # keys -> channel 0 = default preset
```

## Choosing a preset

Available preset names: `default`, `piano`, `epiano`, `organ`,
`strings`, `brass`, `pad`, `lead`, `bass`, `pluck`, `bell`,
`choir`, `synth`. Aliases: `e_piano` and `rhodes` map to `epiano`.

`bus name : synth 'NAME'` sets the preset for channel `0` (or
channel `9` if the bus name matches the drum heuristic). Unknown
names fall back to `default`.

To re-assign a preset at runtime from the TUI:

```text
:synth-program <track> <preset>
```

## Re-routing percussion

MIDI channel 10 is the drum kit. Any voice routed there hears the
GM drum map regardless of the configured channel-10 preset.

`from_program` picks channel 10 automatically when the bus name
contains `drum`, `kit`, `perc`, or `percussion`. To force the drum
kit on a bus with a different name, set the channel attribute:

```text
bus claps @ ch=10 : synth
voice clap on claps = "~ ~ cp ~"
```

## Disabling the synth

`--no-synth` suppresses `DefaultSynth` entirely. The runtime still
opens cpal so the transport ticks, but no internal voice ever
sounds. Useful when you only want to drive an external MIDI
instrument and need silence on the host audio output.
