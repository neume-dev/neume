# Route events to external MIDI

To send events out a system MIDI port, declare the bus with a `midi` target:

```neume
bus ext_synth : midi 'IAC Driver Bus 1'
voice lead on ext_synth = "c4 e4 g4 c5"
```

The port name is matched case-insensitively as a substring; the first matching system MIDI output port wins.

## List available output ports

```text
cargo run --release -p neume-cli -- midi list-outputs
```

Prints every output port your operating system exposes. Use the printed name (or a unique substring) as the `bus : midi 'NAME'` value.

## On macOS

Create a virtual MIDI port through Audio MIDI Setup → MIDI Studio → IAC Driver → enable + add a bus. Then `bus ext : midi 'IAC Driver Bus 1'` will reach it.

## Adding a runtime port

`neume play FILE.neu --audio-profile PROFILE.toml --midi PORT_SUBSTRING` adds
an extra port at runtime without modifying the source. It may be repeated for
multiple destinations.

## Channel and velocity

`bus ext @ ch=5, vel=80 : midi 'PORT'` pins the bus to MIDI channel 5 and uses 80 as the default note velocity (when the pattern does not specify one).

## See also

- [Reference: bus targets (`midi`)](../reference/bus-targets.md#midi)
- [How-to: drive neume from external MIDI input](./route-midi-in.md)
- Implementation: [`crates/neume-rt/src/midi_out.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-rt/src/midi_out.rs).
