# Drive neume from external MIDI input

To accept incoming MIDI from a controller or another DAW, declare an input and a route:

```neume
input keys : midi 'Arturia KeyStep' channel 1

route keys -> lead              # all events to bus `lead`
route keys note 36..47 -> bus_kick
route keys cc 74 -> stab.'Cutoff'
route keys note 60 -> scene 2
```

`input NAME : midi 'PORT' [channel K]` opens the named port at runtime. The optional `channel K` restricts the input to one channel.

`route SOURCE [FILTER] -> TARGET` defines a routing rule:

| Filter | Selects |
| --- | --- |
| (none) | All events from the source. |
| `note N` | Events with pitch == N. |
| `note A..B` | Events with pitch in `[A, B]`. |
| `note A..B channel K` | Events in pitch range on the named channel. |
| `cc N` | CC events for controller N. |
| `cc N channel K` | CC events on channel K. |

Targets:

| Target | Effect |
| --- | --- |
| `bus_name` | Route events to that bus. |
| `host.'PARAM'` | Drive a parameter (typically CC routes). |
| `command 'NAME'` | Fire a named TUI command (note routes). |
| `scene N` | Launch a scene (note routes). |
| `launch track 'NAME' scene N` | Launch a specific cell. |

## List available input ports

```text
cargo run --release -p neume-cli -- midi list-inputs
```

## Runtime opening

`neume play FILE.neu --audio-profile PROFILE.toml --midi-in 'keys=KeyStep@1'`
opens an additional MIDI input at runtime without declaring it in the file. The
flag value is `<name>=<port_substr>[@channel]`.

## Inspect MIDI activity

In the TUI, `Alt-Shift-M` opens the MIDI monitor: every incoming event scrolls past with the source port, channel, status, pitch, velocity.

## See also

- [Reference: declarations (`input`, `route`)](../reference/declarations.md)
- [How-to: route events to external MIDI](./route-midi-out.md)
- Implementation: [`crates/neume-rt/src/midi_in.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-rt/src/midi_in.rs).
