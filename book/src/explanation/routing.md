# Routing

Every event carries a destination string. The routing model is a
small two-stage pipeline: the DSL maps bus declarations to
destination strings (a `from_program` concern), and the audio
thread interprets those strings to decide which sink (synth, MIDI,
OSC) receives the event.

## Stage 1: bus declaration to destination string

`crates/neume-live/src/from_program.rs::collect_buses` walks every
`Stmt::BusDecl` in the program and produces a
`HashMap<bus_name, BusRoute { output, midi_channel }>`.

For each voice, `from_program` looks up the bus name and copies
the resulting `BusRoute` onto the `Track`. Voices on undeclared
buses fall back to the synth, with the drum channel selected
automatically for percussion-flavoured bus names.

| `bus name : ...` source | `Track.output` | `Track.midi_channel` |
|---|---|---|
| `synth 'piano'` | `synth:piano` | `0`, or `9` if `name` matches drum heuristic. |
| `synth` (no preset) | `synth:default` or `synth:drums` (heuristic). | same. |
| `midi 'PORT'` | `midi:PORT` | `0`, or `9` if `name` matches drum heuristic. |
| `osc '/path'` | `osc:/path` | `0`. |
| `device 'profile'` | `device:profile` | `0`, or `9` if `name` matches drum heuristic. |
| `cv pin` | `cv:pin` | `0`. |
| `bus name = expr` (projection) | `synth:default` (fallback). | per heuristic. |
| (no declaration, voice references the name anyway) | `synth:default` or `synth:drums` | per heuristic. |

The drum heuristic (`is_percussion_name`) lower-cases the bus name
and tests for `drum`, `kit`, `perc`. An explicit `@ ch=N`
attribute on the bus declaration overrides the inferred channel.

The destination string is plain text. It is the routing tag that
flows with each event through the engine. Anything downstream can
look at it; nothing is forced to.

## Stage 2: scheduling

When a clip launches, `schedule_clip` (in `launcher.rs`) calls:

```rust
engine.schedule_pattern(pattern, base_tick, &destination);
```

`Scheduler::schedule_pattern` walks the pattern's events and emits
`SchedEvent::NoteOn` / `NoteOff` records that carry the
destination string verbatim.

## Stage 3: dispatch

`Engine::pump_block_window` returns the full batch of dispatched
events to the audio thread. Internally it also forwards
`NoteOn / NoteOff / Cc` to its attached `MidiSink` (which filters
by port-name substring against the destination tag).

The audio thread's `block_fn` then inspects each event:

```rust
fn event_goes_to_synth(ev: &SchedEvent, external_midi_open: bool) -> bool {
    match ev {
        SchedEvent::NoteOn { destination, .. }
        | SchedEvent::NoteOff { destination, .. }
        | SchedEvent::Cc { destination, .. } => {
            if destination.is_empty() || destination.starts_with("synth:") {
                return true;
            }
            !external_midi_open && destination.starts_with("midi:")
        }
        SchedEvent::Osc { .. } => false,
    }
}
```

Truth table:

| destination | `external_midi_open` | synth? | external MIDI? |
|---|---|---|---|
| `""` (broadcast) | any | yes | yes (every port) |
| `synth:foo` | any | yes | no (MidiSink finds no port containing `synth:foo`) |
| `midi:IAC` | `true` | no | yes |
| `midi:IAC` | `false` | yes (fallback) | no |
| `osc:...` (on a non-Osc event) | any | no | no (port substring will not match) |

OSC events are handled separately: `Engine::dispatch_one` fans
`SchedEvent::Osc` to every attached `OscSink`. The destination
field of NoteOn / NoteOff / Cc has no effect on OSC routing.

## Fallback for absent external MIDI

`MidiSink::open(&["IAC"])` returns `Ok` even when no system port's
name contains `IAC`. `LiveRuntime::start` post-checks
`MidiSink::open_ports()`. If the returned slice is empty:

- the sink is dropped (engine has no MIDI sink),
- `external_midi_open` is set to `false`,
- a `no MIDI port matched [...]` message is printed to stderr,
- the audio thread's `event_goes_to_synth` returns `true` for
  `midi:*` destinations, so the built-in synth picks them up.

This keeps zero-setup audibility for examples that declare
external MIDI buses on systems without those ports configured.
A `MidiSink::open` that returns an `Err` (no MIDI subsystem at
all) follows the same fallback path.

## Per-channel preset selection

The synth holds one preset per MIDI channel (`ChannelState`). On
runtime start, `LiveRuntime::start` walks every track whose
`output` begins with `synth:` and queues
`Command::SetSynthProgram { channel, preset }` so the channel is
configured before the first note arrives.

`Command::SetSynthProgram` is the only way the preset on a channel
changes during a session; the destination string on individual
events is not re-inspected for preset hints. Multiple voices on
the same channel share the channel's preset.

Channel 10 (`DRUM_CHANNEL = 9`) is always the drum kit; the
configured preset on that channel is read but has no audible
effect because every note triggers a drum-kit voice regardless.

## OSC

`SchedEvent::Osc { address, value }` is scheduled by user code that
writes raw `Engine::schedule(tick, event)`. There is currently no
DSL path that produces `SchedEvent::Osc` automatically; the OSC bus
target produces a destination tag, but the schedule's
mini-notation emitter only generates `NoteOn` / `NoteOff`.
Sending CC or OSC requires interleaving direct
`Engine::schedule(...)` calls from a higher layer. See
[Implementation status](implementation-status.md#dsl-surface).
