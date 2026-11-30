# Drive neume from external MIDI input

Suppose you want to play Neume's `lead` bus from a KeyStep. We need to tell
Neume where the notes come from and where they should go. An `input` names
the source, and a `route` connects it to a destination in the score.

## List available input ports

```console
neume midi list-inputs
```

Look for the port that sends notes from your keyboard. I'll use
`Arturia KeyStep` below. Substitute the name you see on your machine.

## Route notes and controllers

With a bus named `lead` in the score, add these two lines and start playback
with your usual audio profile.

```neume
input keys : midi 'Arturia KeyStep' channel 1
route keys -> lead
```

`keys` is the name we'll use for this input in the score. With `channel 1`
on the declaration, Neume hears events on that channel. If the keyboard uses
several channels, omit the channel qualifier to accept all of them.

We can get more specific about what goes where. For instance, suppose you
want the bottom octave to play a percussion bus and one knob to change a
filter. Replace the broad route with routes like these, using the names in
your own score.

```neume
route keys note 36..47 -> bus_kick
route keys cc 74 -> stab.'Cutoff'
route keys note 60 -> scene 2
```

A `note 60` filter selects MIDI note number 60, while `note 36..47` includes
both endpoints. `cc 74` selects control changes numbered 74. You can add
`channel K` to a note-range or CC filter. The target can be a bus, a quoted
host parameter, `command 'NAME'`, `scene N`, or
`launch track 'NAME' scene N`. [Input and route declarations](../reference/declarations.md#input--route-midi-input)

## Runtime opening

If you want to give an existing score an extra input for one run, pass its
name and a substring of the port name to the CLI. The optional `@1` selects
channel 1. Add a route for this run with `--midi-route`.

```console
neume play piece.neu --audio-profile studio.toml \
  --midi-in 'keys=KeyStep@1' --midi-route 'keys -> lead'
```

## Inspect MIDI activity

In the TUI, press `Alt-Shift-M` and play a note. The monitor shows the source
port, channel, status, pitch, and velocity. If the note appears there and you
hear nothing, compare its channel and note number with the route filter, then
check that the target bus can play a note from the score.

[Route notes out to another instrument](route-midi-out.md)
