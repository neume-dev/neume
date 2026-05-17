# Drive neume from external MIDI input

neume can open one or more external MIDI input ports at session
start and route inbound events to instrument buses, plugin parameter
mapping targets, transport commands, or scene / clip launches.

## DSL surface

Declare each external source with `input <name> : midi '<port>'`. The
port string is a substring match against the OS-advertised port name;
case is ignored. Add `channel <N>` (1-based) to drop messages from
other channels at the input boundary.

```neume
input keys : midi 'IAC Driver Bus 1' channel 1
input pads : midi 'Push 2'
```

Then add `route` statements to dispatch events from those sources.
Every route takes the source name, an optional filter (`note ...` or
`cc <number>`), and a target:

```neume
# Pass every channel-voice message through to a bus / voice.
route keys -> lead

# CC#1 -> plugin parameter target by name (or quoted name).
route keys cc 1 -> lead.'Filter Frequency'

# Transport buttons on a pad surface.
route pads cc 113 -> command 'play'
route pads cc 114 -> command 'stop'
route pads cc 115 -> command 'rewind'

# A specific pad note launches a scene column.
route pads note 36 channel 16 -> scene 0

# A range of pad notes launches one clip cell each.
route pads note 60..72 -> launch track 'melody' scene 0
```

## CLI

The MIDI ports the host advertises are listed with:

```sh
neume midi list-inputs
neume midi list-outputs
```

`neume play` accepts ad-hoc input declarations and routes without
editing the source:

```sh
neume play piece.neu \
    --midi-in 'keys=IAC Driver Bus 1@1' \
    --midi-route 'keys cc 1 -> lead.Cutoff'
```

`--midi-in` takes `<name>=<port>[@<channel>]`. `--midi-route` takes
the body of a `route ...` statement, exactly as you would write it in
the source.

## TUI

`:midi-input list` prints every available port; `:midi-activity`
shows the per-input event counter since runtime start; `:midi-route
keys cc 1 -> lead.'Cutoff'` installs a route on the running session.

## What happens on the audio thread

Each audio block drains every open input's ring buffer, evaluates the
session-declared routes plus any extras installed at runtime, and
dispatches each matched message:

- `RouteTarget::Bus`: emits a `SchedEvent::NoteOn / NoteOff / Cc /
  PitchBend / ChannelPressure / PolyAftertouch` on the bus's
  resolved track output.
- `RouteTarget::Param`: looks up the plugin parameter id by name and
  pushes a normalised value into the host's event queue.
- `RouteTarget::Command`: re-queues `play` / `stop` / `rewind` on the
  runtime's control channel.
- `RouteTarget::Scene`: launches the scene column.
- `RouteTarget::LaunchClip`: launches a specific `(track, scene)`
  cell.

Input ports that didn't match any OS device are kept in the registry
so the UI can display them as `(missing)`; the rest of the session
loads and plays normally.
